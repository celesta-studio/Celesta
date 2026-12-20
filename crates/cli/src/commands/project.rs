//! The commands that change one project's plugins: `add`, `remove`,
//! `install` (without `--global`), and `update`. Each takes the project
//! root, the nearest folder holding `celesta.config.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use celesta_plugin_host::{LOCK_FILE, Lockfile, check_lock, project_dependencies};
use celesta_react_bridge::{PROJECT_TYPES_DIR, refresh_plugin_types};
use celesta_registry_client::{
    EditError, ProjectError, ResolveWarning, Update, add_dependency as add_to_project,
    added_version, check_pin, install_locked, local_lock_is_current, lock_project,
    remove_dependency as remove_from_project,
};
use semver::{Version, VersionReq};
use serde_json::json;

use super::{Failure, finish, skills};
use crate::args::parse_spec;
use crate::json::{Error, Output, Scope};
use crate::session::Session;
use crate::{USAGE, advisories, report};

fn not_a_dependency(id: &str) -> Failure {
    Failure(format!("{id} is not a dependency of this project"))
}

/// Adds `spec` (`id[@req]`) to the project's dependencies, locks it, and
/// installs it. Without a requirement, the version that resolving the whole
/// project with `id` at any version chooses is written, so `acme.charts`
/// 1.2.3 is written as `"1.2.3"` (`^1.2.3`). A
/// media plugin needs `pin`, and `pin` needs a media plugin. On any failure
/// `celesta.config.json` and `celesta.lock` are put back as they were.
pub fn add(session: &Session, root: &Path, spec: &str, pin: bool) -> ExitCode {
    let (id, requirement) = match parse_spec(spec) {
        Ok(parsed) => parsed,
        Err(message) => {
            report::error(message);
            return ExitCode::from(USAGE);
        }
    };
    // As the user wrote it, which `parse_spec` accepted.
    let written = requirement.map(|_| &spec[id.len() + 1..]);
    advisories::refresh(session);
    finish_and_sync(root, add_dependency(session, root, &id, written, pin))
}

/// [`finish`], then syncs the project's agent skills and plugin
/// declarations when `result` is a success.
fn finish_and_sync(root: &Path, result: Result<(), Failure>) -> ExitCode {
    let succeeded = result.is_ok();
    let exit = finish(result);
    if succeeded {
        skills::sync_after_change(root);
        refresh_types_after_change(root);
    }
    exit
}

/// Puts the declarations of every plugin the project can use in its
/// `.celesta/`, when its TypeScript support is set up there, so that
/// editors and `tsc` see a plugin as soon as it is added. It never fails
/// the command: what goes wrong is a warning.
fn refresh_types_after_change(root: &Path) {
    match refresh_plugin_types(root) {
        Ok(problems) => {
            for problem in problems {
                report::warn(format!(
                    "the plugin declarations in {PROJECT_TYPES_DIR} may miss plugins: {problem}"
                ));
            }
        }
        Err(error) => report::warn(format!(
            "could not update the plugin declarations in {PROJECT_TYPES_DIR}: {error}"
        )),
    }
}

fn add_dependency(
    session: &Session,
    root: &Path,
    id: &str,
    written: Option<&str>,
    pin: bool,
) -> Result<(), Failure> {
    let requirement = match written {
        Some(text) => text.to_owned(),
        None => {
            // Checked before choosing a version, as a media plugin may have
            // none that suits the project.
            let index = session.registry.index(id, session.now)?;
            check_pin(&index, id, pin).map_err(edit_failure)?;
            added_version(&session.environment(), root, id)?.to_string()
        }
    };
    let previous = Lockfile::load(root)?;
    let outcome = add_to_project(&session.environment(), root, id, &requirement, pin)
        .map_err(edit_failure)?;

    report::resolve_warnings(&outcome.warnings);
    println!(
        "added {id} {requirement}, locked {}",
        added_lock(&outcome.lock, id)
    );
    let direct = project_dependencies(root)?.dependencies;
    print_transitive_locks(previous.as_ref(), &outcome.lock, &direct);
    print_installed(&outcome.installed);
    warn_record_error(outcome.record_error.as_deref());
    Ok(())
}

/// What the lock pins `id` at after adding it: a version from the registry,
/// or one from a project folder, which a local plugin of the same id that
/// meets the requirement takes over the registry's.
fn added_lock(lock: &Lockfile, id: &str) -> String {
    match (lock.plugins.get(id), lock.local.get(id)) {
        (Some(locked), _) => locked.version.to_string(),
        (None, Some(local)) => format!("{} from {}", local.version, local.path),
        (None, None) => "nothing".to_owned(),
    }
}

/// The failure for `error`, warning first about each file that could not
/// be put back as it was.
fn edit_failure(error: EditError) -> Failure {
    if let EditError::NotPutBack { failed, .. } = &error {
        for (name, error) in failed {
            report::warn(format_args!("could not put {name} back as it was: {error}"));
        }
    }
    Failure::from(error)
}

/// Removes `id` from the project's dependencies and from `celesta.lock`,
/// without the registry.
pub fn remove(root: &Path, id: &str) -> ExitCode {
    finish_and_sync(root, remove_dependency(root, id))
}

fn remove_dependency(root: &Path, id: &str) -> Result<(), Failure> {
    let outcome = remove_from_project(root, id).map_err(edit_failure)?;
    println!("removed {id}");
    match outcome.still_needed_by.as_slice() {
        [] => {}
        [only] => println!("{id} stays locked: {only} needs it"),
        several => println!("{id} stays locked: {} need it", several.join(", ")),
    }
    Ok(())
}

/// Installs what `celesta.lock` names when `locked` or `offline` is asked
/// for, or when the lock covers `celesta.config.json`; otherwise locks the
/// project again, keeping every entry that still holds, and installs that.
/// A lock that covers the config but misses a plugin an installed build
/// needs, as one written before dependencies were known may, is locked
/// again too, unless `locked` or `offline` is asked for.
/// Without a registry key, only what the store already holds can be used.
/// A project with no dependencies and no lock has nothing to install.
pub(crate) fn install(
    session: &Session,
    root: &Path,
    locked: bool,
    offline: bool,
    output: Output,
) -> ExitCode {
    match has_registry_plugins(root) {
        Ok(true) => {}
        Ok(false) => {
            // Its own plugin folders (`plugins.paths`) may still have
            // declarations to copy.
            refresh_types_after_change(root);
            if output.json {
                return output.write(
                    [] as [(); 0],
                    json!({ "target": session.host.as_str(), "lockfile": "unchanged" }),
                    None,
                );
            }
            println!("this project has no registry plugins");
            return ExitCode::SUCCESS;
        }
        Err(error) => return output.fail(Error::new("project_config", error)),
    }
    if !offline {
        advisories::refresh(session);
    }
    match install_project(session, root, locked, offline, output) {
        Ok(exit) => {
            if exit == ExitCode::SUCCESS {
                skills::sync_after_change_to(root, output.json);
                refresh_types_after_change(root);
            }
            exit
        }
        Err(error) => output.fail(Error::project(error, Scope::Project)),
    }
}

/// Whether the project has dependencies or a `celesta.lock`.
fn has_registry_plugins(root: &Path) -> Result<bool, celesta_plugin_host::ProjectConfigError> {
    Ok(root.join(LOCK_FILE).exists() || !project_dependencies(root)?.dependencies.is_empty())
}

fn install_project(
    session: &Session,
    root: &Path,
    locked: bool,
    offline: bool,
    output: Output,
) -> Result<ExitCode, ProjectError> {
    let lock = Lockfile::load(root)?;
    let checks_out = match &lock {
        // A project folder's plugin rebuilt at another version needs the
        // lock written again, though its version is within its requirement.
        Some(lock) => {
            let project = project_dependencies(root)?;
            check_lock(Some(lock), &project, &session.celesta).is_ok()
                && local_lock_is_current(root, lock, &project.dependencies)?
        }
        None => false,
    };
    let env = session.environment();
    let as_locked = if locked || offline || checks_out {
        match install_locked(&env, root, offline) {
            Err(ProjectError::UnlockedDependency { .. }) if !(locked || offline) => None,
            other => Some(other?),
        }
    } else {
        None
    };
    let Some(outcome) = as_locked else {
        let outcome = match lock_project(&env, root, &Update::Keep) {
            Ok(outcome) => outcome,
            // In lock_project only install_as_locked returns these errors, after saving the lock.
            Err(
                error @ (ProjectError::Install { .. }
                | ProjectError::LockMismatch { .. }
                | ProjectError::Withdrawn { .. }
                | ProjectError::Blocked { .. }),
            ) if output.json => {
                return Ok(output.fail_with_details(
                    Error::project(error, Scope::Project),
                    json!({ "target": session.host.as_str(), "lockfile": "written" }),
                ));
            }
            Err(error) => return Err(error),
        };
        report::resolve_warnings(&outcome.warnings);
        if output.json {
            warn_record_error(outcome.record_error.as_deref());
            return Ok(install_report(
                output,
                session,
                Some(&outcome.lock),
                &outcome.installed,
                "written",
            ));
        }
        let direct = project_dependencies(root)?.dependencies;
        print_transitive_locks(lock.as_ref(), &outcome.lock, &direct);
        print_installed(&outcome.installed);
        println!("wrote {LOCK_FILE}");
        warn_record_error(outcome.record_error.as_deref());
        return Ok(ExitCode::SUCCESS);
    };

    if !output.json {
        print_installed(&outcome.installed);
        for (id, version, reason) in &outcome.skipped {
            println!("skipped {id} {version}: {reason}");
        }
        println!("{LOCK_FILE} is satisfied");
    }
    // After the installs, which fetched the indexes of what they downloaded.
    if let Some(lock) = &lock {
        warn_about_locked_states(session, lock);
    }
    warn_record_error(outcome.record_error.as_deref());
    Ok(if output.json {
        install_report(
            output,
            session,
            lock.as_ref(),
            &outcome.installed,
            "satisfied",
        )
    } else {
        ExitCode::SUCCESS
    })
}

fn install_report(
    output: Output,
    session: &Session,
    lock: Option<&Lockfile>,
    installed: &[(String, Version)],
    lockfile: &str,
) -> ExitCode {
    let installed: BTreeSet<_> = installed.iter().map(|(id, _)| id.as_str()).collect();
    let plugins: Vec<_> = lock
        .into_iter()
        .flat_map(|lock| {
            lock.plugins.iter().map(|(id, plugin)| {
                let mut entry =
                    json!({ "scope": Scope::Project, "id": id, "version": plugin.version });
                if lock.artifact(id, &session.host).is_none() {
                    entry["status"] = json!("skipped");
                    entry["reason"] = json!("no_build");
                } else if installed.contains(id.as_str()) {
                    entry["status"] = json!("installed");
                } else {
                    entry["status"] = json!("already_installed");
                }
                entry
            })
        })
        .collect();
    output.write(
        plugins,
        json!({ "lockfile": lockfile, "target": session.host.as_str() }),
        None,
    )
}

/// Warns about each locked version that the cached index marks yanked or
/// deprecated.
fn warn_about_locked_states(session: &Session, lock: &Lockfile) {
    for (id, locked) in &lock.plugins {
        let Some(index) = session.registry.cached_index(id) else {
            continue;
        };
        let Some(entry) = index
            .versions
            .iter()
            .find(|entry| entry.version == locked.version)
        else {
            continue;
        };
        if entry.yanked {
            report::warn(ResolveWarning::LockedYanked {
                id: id.clone(),
                version: entry.version.clone(),
            });
        }
        if let Some(deprecation) = index.deprecation(entry) {
            report::warn(ResolveWarning::Deprecated {
                id: id.clone(),
                version: entry.version.clone(),
                message: deprecation.message.clone(),
                replacement: deprecation.replacement.clone(),
            });
        }
    }
}

/// Resolves the project's dependencies again, `id` alone when given, to the
/// newest versions their requirements allow, and installs them. `id` may be
/// a plugin the lock holds only because a locked plugin needs it. A project
/// with no dependencies and no lock has nothing to update, and no lock is
/// written for it.
pub fn update(session: &Session, root: &Path, id: Option<&str>) -> ExitCode {
    let update = match id {
        None => match has_registry_plugins(root) {
            Ok(true) => Update::All,
            Ok(false) => {
                println!("this project has no registry plugins");
                refresh_types_after_change(root);
                return ExitCode::SUCCESS;
            }
            Err(error) => return finish(Err(error.into())),
        },
        Some(id) => match is_locked_or_required(root, id) {
            Ok(true) => Update::Only(BTreeSet::from([id.to_owned()])),
            Ok(false) => return finish(Err(not_a_dependency(id))),
            Err(error) => return finish(Err(error)),
        },
    };
    advisories::refresh(session);
    finish_and_sync(root, update_project(session, root, &update))
}

/// Whether the project needs `id`: it lists it, or the lock reaches it
/// from what the project lists, as a dependency of a locked plugin.
fn is_locked_or_required(root: &Path, id: &str) -> Result<bool, Failure> {
    let project = project_dependencies(root)?;
    if project.dependencies.contains_key(id) {
        return Ok(true);
    }
    let lock = Lockfile::load(root)?;
    Ok(lock.is_some_and(|lock| lock.requirements(&project.dependencies).contains_key(id)))
}

fn update_project(session: &Session, root: &Path, update: &Update) -> Result<(), Failure> {
    let previous = Lockfile::load(root)?;
    let outcome = lock_project(&session.environment(), root, update)?;
    report::resolve_warnings(&outcome.warnings);
    let changes = changes(previous.as_ref(), &outcome.lock);
    if changes.is_empty() {
        println!("{LOCK_FILE} is up to date");
    }
    for change in changes {
        println!("{change}");
    }
    print_installed(&outcome.installed);
    warn_record_error(outcome.record_error.as_deref());
    Ok(())
}

/// What moved from `previous` to `lock`: `{id} {old} -> {new}` for each
/// version that changed, `locked {id} {new}` for each id newly locked
/// (with ` from {path}` for one locked from a project folder), and
/// `unlocked {id} {old}` for each id no longer locked. A line for an id
/// another locked plugin needs ends ` (needed by {ids})`.
fn changes(previous: Option<&Lockfile>, lock: &Lockfile) -> Vec<String> {
    let before = |id: &str| previous.and_then(|previous| previous.version(id));
    let registered = lock
        .plugins
        .iter()
        .map(|(id, locked)| (id, &locked.version, None));
    let local = lock
        .local
        .iter()
        .map(|(id, local)| (id, &local.version, Some(&local.path)));
    let mut now: Vec<_> = registered.chain(local).collect();
    now.sort_by_key(|(id, ..)| *id);
    let mut changes = Vec::new();
    for (id, new, path) in now {
        let from = path.map(|path| format!(" from {path}")).unwrap_or_default();
        let needed = lock.needed_by(id);
        let needed = if needed.is_empty() {
            String::new()
        } else {
            format!(" (needed by {})", needed.join(", "))
        };
        match before(id) {
            Some(old) if old == new => {}
            Some(old) => changes.push(format!("{id} {old} -> {new}{from}{needed}")),
            None => changes.push(format!("locked {id} {new}{from}{needed}")),
        }
    }
    let previously = previous.into_iter().flat_map(|previous| {
        let registered = previous
            .plugins
            .iter()
            .map(|(id, locked)| (id, &locked.version));
        let local = previous
            .local
            .iter()
            .map(|(id, local)| (id, &local.version));
        registered.chain(local)
    });
    for (id, old) in previously {
        if !lock.contains(id) {
            changes.push(format!("unlocked {id} {old}"));
        }
    }
    changes
}

/// `locked {id} {version} (needed by {ids})` for each entry of `lock` that
/// `direct`, the project's own requirements, does not list, and that is
/// new or at another version than in `previous`.
fn print_transitive_locks(
    previous: Option<&Lockfile>,
    lock: &Lockfile,
    direct: &BTreeMap<String, VersionReq>,
) {
    for line in transitive_locks(previous, lock, direct) {
        println!("{line}");
    }
}

fn transitive_locks(
    previous: Option<&Lockfile>,
    lock: &Lockfile,
    direct: &BTreeMap<String, VersionReq>,
) -> Vec<String> {
    let registered = lock
        .plugins
        .iter()
        .map(|(id, locked)| (id, &locked.version, None));
    let local = lock
        .local
        .iter()
        .map(|(id, local)| (id, &local.version, Some(&local.path)));
    let mut now: Vec<_> = registered.chain(local).collect();
    now.sort_by_key(|(id, ..)| *id);
    now.into_iter()
        .filter(|(id, version, _)| {
            !direct.contains_key(*id)
                && previous.and_then(|previous| previous.version(id)) != Some(*version)
        })
        .map(|(id, version, path)| {
            let from = path.map(|path| format!(" from {path}")).unwrap_or_default();
            let needed = lock.needed_by(id);
            if needed.is_empty() {
                format!("locked {id} {version}{from}")
            } else {
                format!(
                    "locked {id} {version}{from} (needed by {})",
                    needed.join(", ")
                )
            }
        })
        .collect()
}

fn print_installed(installed: &[(String, Version)]) {
    for (id, version) in installed {
        println!("installed {id} {version}");
    }
}

fn warn_record_error(error: Option<&str>) {
    if let Some(error) = error {
        report::warn(format_args!(
            "could not record this project for celesta plugin gc: {error}"
        ));
    }
}

#[cfg(test)]
mod tests {
    use celesta_plugin_host::LockedPlugin;

    use super::*;

    fn lock(plugins: &[(&str, &str)]) -> Lockfile {
        Lockfile {
            local: Default::default(),
            celesta: Version::new(0, 9, 0),
            plugins: plugins
                .iter()
                .map(|(id, version)| {
                    let locked = LockedPlugin {
                        dependencies: Default::default(),
                        celesta: VersionReq::STAR,
                        registry: "https://registry.test".to_owned(),
                        targets: BTreeMap::new(),
                        version: Version::parse(version).unwrap(),
                        other: Default::default(),
                    };
                    ((*id).to_owned(), locked)
                })
                .collect(),
            targets: Vec::new(),
            other: Default::default(),
        }
    }

    #[test]
    fn changes_name_where_a_local_entry_is_locked_from() {
        let previous = lock(&[("flag", "0.1.0")]);
        let mut next = lock(&[]);
        next.local.insert(
            "flag".to_owned(),
            celesta_plugin_host::LocalPlugin {
                dependencies: Default::default(),
                path: "plugins/flag".to_owned(),
                version: Version::new(0, 2, 0),
                other: Default::default(),
            },
        );
        assert_eq!(
            changes(Some(&previous), &next),
            ["flag 0.1.0 -> 0.2.0 from plugins/flag"]
        );
        assert_eq!(
            changes(None, &next),
            ["locked flag 0.2.0 from plugins/flag"]
        );
        assert_eq!(changes(Some(&next), &lock(&[])), ["unlocked flag 0.2.0"]);
    }

    #[test]
    fn an_added_dependency_names_where_it_is_locked_from() {
        let mut locked = lock(&[("acme.a", "1.0.0")]);
        locked.local.insert(
            "flag".to_owned(),
            celesta_plugin_host::LocalPlugin {
                dependencies: Default::default(),
                path: "plugins/flag".to_owned(),
                version: Version::new(0, 1, 0),
                other: Default::default(),
            },
        );
        assert_eq!(added_lock(&locked, "acme.a"), "1.0.0");
        assert_eq!(added_lock(&locked, "flag"), "0.1.0 from plugins/flag");
    }

    #[test]
    fn changes_name_moved_new_and_dropped_ids() {
        let previous = lock(&[
            ("acme.a", "1.0.0"),
            ("acme.b", "1.0.0"),
            ("acme.c", "2.0.0"),
        ]);
        let next = lock(&[
            ("acme.a", "1.1.0"),
            ("acme.b", "1.0.0"),
            ("acme.d", "0.1.0"),
        ]);
        assert_eq!(
            changes(Some(&previous), &next),
            [
                "acme.a 1.0.0 -> 1.1.0",
                "locked acme.d 0.1.0",
                "unlocked acme.c 2.0.0"
            ]
        );
        assert!(changes(Some(&next), &next).is_empty());
        assert_eq!(changes(None, &next).len(), 3);
    }
}
