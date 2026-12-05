//! The project and global operations the `celesta` command and the desktop
//! app call: resolving a project's dependencies into `celesta.lock` and
//! installing them, installing what a lock names without changing it, and
//! installing a plugin for the user alone. A dependency that a plugin in
//! the project's own folders (`plugins.paths`) satisfies is locked from
//! there, without the registry ([`local_dependencies`]).

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use celesta_plugin_host::{
    LocalPlugin, LockError, LockProblem, LockedArtifact, Lockfile, MANIFEST, PluginEntry,
    PluginSource, ProjectConfigError, RegistryPlugin, SearchPath, SettingsError, UserSettings,
    check_lock, discover_in, is_build, listed_project_plugin_paths, project_dependencies,
};
use celesta_registry_format::{AdvisoryList, Artifact, Hash, Index, Target};
use semver::{Version, VersionReq};
use time::OffsetDateTime;

use crate::error::ClientError;
use crate::registry::Registry;
use crate::resolve::{ResolveError, ResolveInput, ResolveWarning, Update, resolve};
use crate::store::{InstallError, InstallRequest, Store};

/// What the operations work with: the registry, the store, the running
/// Celesta and its target, and the folder of bundled plugins.
pub struct Environment<'a> {
    pub registry: &'a Registry,
    pub store: &'a Store,
    pub celesta: &'a Version,
    pub host: &'a Target,
    /// The bundled plugins' folder ([`celesta_plugin_host::bundled_plugin_dir`]
    /// in production): a copy there with a locked version's tree hash
    /// satisfies the lock without a download.
    pub bundled: Option<&'a Path>,
    pub now: OffsetDateTime,
    /// Told how far each download has come; nothing is told if `None`.
    pub progress: Option<&'a (dyn Fn(Progress) + Sync)>,
}

/// How much of one plugin version's archive has been downloaded.
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    pub id: &'a str,
    pub version: &'a Version,
    pub done: u64,
    pub total: u64,
}

/// What [`lock_project`] wrote and installed.
#[derive(Debug)]
pub struct LockOutcome {
    pub lock: Lockfile,
    pub warnings: Vec<ResolveWarning>,
    /// The versions downloaded into the store, in id order.
    pub installed: Vec<(String, Version)>,
    /// Why the project could not be recorded as a user of the store, so
    /// that `celesta plugin gc` may not know of it; the lock and the
    /// installs are done.
    pub record_error: Option<String>,
}

/// What [`install_locked`] installed and passed over.
#[derive(Debug)]
pub struct InstallOutcome {
    /// The versions downloaded into the store, in id order.
    pub installed: Vec<(String, Version)>,
    /// The locked versions with no build for this host, with why.
    pub skipped: Vec<(String, Version, String)>,
    /// Why the project could not be recorded as a user of the store; see
    /// [`LockOutcome::record_error`].
    pub record_error: Option<String>,
}

/// What [`install_global`] installed and recorded.
#[derive(Debug)]
pub struct GlobalOutcome {
    /// The entry recorded in `registryPlugins`.
    pub plugin: RegistryPlugin,
    /// What resolution said about the version chosen, such as a
    /// deprecation.
    pub warnings: Vec<ResolveWarning>,
}

/// Why a project's plugins, or a global one, could not be locked or
/// installed.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{0}")]
    Config(#[from] ProjectConfigError),
    #[error("{0}")]
    Lock(#[from] LockError),
    #[error("{0}")]
    Client(#[from] ClientError),
    #[error("{0}")]
    Resolve(#[from] ResolveError),
    #[error("could not install {id} {version}: {source}")]
    Install {
        id: String,
        version: Version,
        /// Boxed, as it would make every `ProjectError` large.
        source: Box<InstallError>,
    },
    #[error("{0}")]
    LockCheck(#[from] LockProblem),
    #[error("{id} {version} is not installed, and this run is offline")]
    Missing { id: String, version: Version },
    #[error("{id} {version} is no longer distributed")]
    Withdrawn { id: String, version: Version },
    #[error("{id} {version} is blocked by advisory {advisory}; run `celesta plugin update {id}`")]
    Blocked {
        id: String,
        version: Version,
        advisory: String,
    },
    #[error("celesta.lock's hashes for {id} {version} are not the ones the registry lists")]
    LockMismatch { id: String, version: Version },
    #[error("{0}")]
    Settings(#[from] SettingsError),
    /// A dependency neither the registry nor a project folder has.
    #[error("{id} is not in the registry, and {local}")]
    NotFound {
        id: String,
        /// What the project's folders hold of it.
        local: String,
    },
}

/// The dependencies of the project in `root` that a plugin in its own
/// folders (`plugins.paths`, searched as discovery does) satisfies: for
/// each id, the plugin that takes the id there, when its version meets
/// the requirement. They are locked from there rather than the registry,
/// so a project's own plugin is never replaced by a registry plugin of
/// the same id. Only manifests are read; nothing runs.
pub fn local_dependencies(
    root: &Path,
    dependencies: &BTreeMap<String, VersionReq>,
) -> Result<BTreeMap<String, LocalPlugin>, ProjectError> {
    let mut local = BTreeMap::new();
    for entry in project_plugins(root)? {
        let id = &entry.manifest.id;
        let Some(requirement) = dependencies.get(id) else {
            continue;
        };
        let Ok(version) = Version::parse(&entry.manifest.version) else {
            continue;
        };
        if !requirement.matches(&version) {
            continue;
        }
        let Some(path) = relative_path(root, &entry.directory) else {
            continue;
        };
        local.insert(
            id.clone(),
            LocalPlugin {
                dependencies: Default::default(),
                path,
                version,
                other: Default::default(),
            },
        );
    }
    Ok(local)
}

/// Whether `lock` already pins every dependency of the project in `root`
/// that its own folders satisfy now, at the folder and version they hold.
/// A plugin rebuilt there at another version within its requirement, or
/// one built there for a dependency the registry satisfied, is not locked
/// yet: discovery would refuse it until the lock is written again. A
/// folder not built yet changes nothing here; discovery reports it.
pub fn local_lock_is_current(
    root: &Path,
    lock: &Lockfile,
    dependencies: &BTreeMap<String, VersionReq>,
) -> Result<bool, ProjectError> {
    Ok(local_dependencies(root, dependencies)?
        .iter()
        .all(|(id, found)| {
            lock.local
                .get(id)
                .is_some_and(|locked| locked.path == found.path && locked.version == found.version)
        }))
}

/// The dependencies locked from the project's folders: those the folders
/// satisfy now ([`local_dependencies`]), and those `previous` took from a
/// folder that is not built yet ([`unbuilt_local`]).
pub(crate) fn locked_local(
    root: &Path,
    previous: Option<&Lockfile>,
    dependencies: &BTreeMap<String, VersionReq>,
) -> Result<BTreeMap<String, LocalPlugin>, ProjectError> {
    let mut local = local_dependencies(root, dependencies)?;
    local.extend(unbuilt_local(root, previous, dependencies, &local)?);
    Ok(local)
}

/// The entries of `previous`'s `local` that stay locked though their
/// folder is not built yet, as in a fresh checkout: the folder is still
/// one discovery searches for the project's plugin folders
/// (`plugins.paths`: a listed folder, or a child of one), and the locked
/// version still meets the dependency's requirement. Without them, locking there would hand the id
/// to a registry plugin of the same id. `found` are those the folders
/// satisfy now, which take precedence. A folder that exists without the
/// plugin, or one discovery no longer searches (deeper than a child of a
/// listed folder), keeps nothing.
fn unbuilt_local(
    root: &Path,
    previous: Option<&Lockfile>,
    dependencies: &BTreeMap<String, VersionReq>,
    found: &BTreeMap<String, LocalPlugin>,
) -> Result<BTreeMap<String, LocalPlugin>, ProjectError> {
    let Some(previous) = previous.filter(|previous| !previous.local.is_empty()) else {
        return Ok(BTreeMap::new());
    };
    let listed = listed_project_plugin_paths(root)?;
    // Where discovery would look for it: a listed folder itself, or a
    // child of one that is not itself a plugin (discovery reads such a
    // folder alone, without its children).
    let searched = |folder: &Path| {
        listed
            .existing
            .iter()
            .chain(listed.missing.iter().map(|(path, _)| path))
            .any(|path| {
                folder == path
                    || (folder.parent() == Some(path.as_path()) && !path.join(MANIFEST).is_file())
            })
    };
    Ok(previous
        .local
        .iter()
        .filter(|(id, locked)| {
            !found.contains_key(*id)
                && dependencies
                    .get(*id)
                    .is_some_and(|requirement| requirement.matches(&locked.version))
                && locked
                    .directory(root)
                    .is_some_and(|folder| !folder.exists() && searched(&folder))
        })
        .map(|(id, locked)| (id.clone(), locked.clone()))
        .collect())
}

/// The plugins in the project's own folders, one for each id, as discovery
/// finds them there. A folder not made yet (unbuilt output in a fresh
/// checkout) holds none, so it does not stop the registry's dependencies.
fn project_plugins(root: &Path) -> Result<Vec<PluginEntry>, ProjectError> {
    let folders: Vec<SearchPath> = listed_project_plugin_paths(root)?
        .existing
        .into_iter()
        .map(|path| SearchPath {
            path,
            source: PluginSource::Project,
        })
        .collect();
    Ok(discover_in(&folders).0)
}

/// `directory` relative to `root`, its parts joined by `/` (`.` for the root
/// itself); `None` when it is not under `root` or a part is not text.
fn relative_path(root: &Path, directory: &Path) -> Option<String> {
    let parts = directory
        .strip_prefix(root)
        .ok()?
        .components()
        .filter_map(|part| match part {
            Component::Normal(part) => Some(part.to_str()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    })
}

/// Why the project's folders do not satisfy `id` at `requirement`, for a
/// dependency the registry does not have either.
fn not_found(root: &Path, id: &str, requirement: &VersionReq) -> ProjectError {
    let found = project_plugins(root)
        .ok()
        .and_then(|entries| entries.into_iter().find(|entry| entry.manifest.id == id));
    let local = match found {
        Some(entry) => format!(
            "{} holds version {}, which {requirement} does not allow",
            relative_path(root, &entry.directory)
                .unwrap_or_else(|| entry.directory.display().to_string()),
            entry.manifest.version
        ),
        None => "no plugin folder of the project (plugins.paths) holds it".to_owned(),
    };
    ProjectError::NotFound {
        id: id.to_owned(),
        local,
    }
}

/// Resolves the project's dependencies, writes `celesta.lock`, and
/// installs each locked version's build for the host (else its `any`
/// build) that the store or a bundled copy does not already hold. A
/// dependency a project folder satisfies ([`local_dependencies`]) is
/// locked from there and needs neither the registry nor an install; the
/// others are resolved from their indexes, fetched here. A locked version
/// with no such build, such as a pinned media plugin for another OS, is
/// left out quietly.
pub fn lock_project(
    env: &Environment,
    root: &Path,
    update: &Update,
) -> Result<LockOutcome, ProjectError> {
    let project = project_dependencies(root)?;
    let previous = Lockfile::load(root)?;
    let local = locked_local(root, previous.as_ref(), &project.dependencies)?;
    let mut registered = project.dependencies.clone();
    registered.retain(|id, _| !local.contains_key(id));
    let indexes = registered
        .iter()
        .map(|(id, requirement)| match env.registry.index(id, env.now) {
            Ok(index) => Ok((id.clone(), index)),
            Err(ClientError::NoSuchPlugin(_)) => Err(not_found(root, id, requirement)),
            Err(error) => Err(error.into()),
        })
        .collect::<Result<BTreeMap<_, _>, ProjectError>>()?;
    let advisories = env.registry.cached_advisories()?;
    let resolution = resolve(&ResolveInput {
        dependencies: &registered,
        indexes: &indexes,
        advisories: advisories.as_ref(),
        celesta: env.celesta,
        targets: &project.project_targets(),
        host: env.host,
        registry: env.registry.base(),
        previous: previous.as_ref(),
        update,
        local: &BTreeMap::new(),
        absent: &BTreeSet::new(),
        prefer: &BTreeMap::new(),
    })?;
    let mut lock = resolution.lock;
    lock.local = local;
    lock.save(root)?;
    // Before the installs, so a failed one still leaves the project known.
    let record_error = record_error(env, root);

    let bundled = BundledPlugins::new(env.bundled);
    let mut installed = Vec::new();
    for (id, locked) in &lock.plugins {
        let Some((target, artifact)) = locked_artifact(&lock, id, env.host) else {
            continue;
        };
        if holds_locked_build(
            env.store,
            &bundled,
            id,
            &locked.version,
            &artifact.tree_hash,
        ) {
            continue;
        }
        install_as_locked(
            env,
            &indexes[id],
            advisories.as_ref(),
            id,
            &locked.version,
            (target, artifact),
        )?;
        installed.push((id.clone(), locked.version.clone()));
    }
    Ok(LockOutcome {
        lock,
        warnings: resolution.warnings,
        installed,
        record_error,
    })
}

/// Installs what `celesta.lock` names, never changing it.
///
/// Fails when there is no lock, when it names versions the running
/// Celesta cannot load, when it does not cover `celesta.config.json`, and
/// when the cached advisories block a locked version, held or not. Then
/// each locked version's build for the host (else its `any` build) is
/// installed unless the store or a bundled copy already holds it; one with
/// no such build is skipped. A dependency locked from a project folder
/// (`local`) has nothing to install. A version the registry no longer lists or
/// withdrew fails, as does one whose hashes the registry contradicts.
/// `offline` fails on the first version not already held rather than
/// fetch anything.
pub fn install_locked(
    env: &Environment,
    root: &Path,
    offline: bool,
) -> Result<InstallOutcome, ProjectError> {
    let lock = Lockfile::load(root)?.ok_or(LockProblem::NoLock)?;
    let project = project_dependencies(root)?;
    check_lock(Some(&lock), &project, env.celesta)?;
    // Before the installs, as in `lock_project`.
    let record_error = record_error(env, root);

    let advisories = env.registry.cached_advisories()?;
    let bundled = BundledPlugins::new(env.bundled);
    let mut outcome = InstallOutcome {
        installed: Vec::new(),
        skipped: Vec::new(),
        record_error,
    };
    for (id, locked) in &lock.plugins {
        let version = &locked.version;
        if let Some(advisory) = advisories
            .as_ref()
            .and_then(|list| list.blocking(id, version))
        {
            return Err(ProjectError::Blocked {
                id: id.clone(),
                version: version.clone(),
                advisory: advisory.id.clone(),
            });
        }
        let Some((target, artifact)) = locked_artifact(&lock, id, env.host) else {
            outcome.skipped.push((
                id.clone(),
                version.clone(),
                format!("no build for {}", env.host.as_str()),
            ));
            continue;
        };
        if holds_locked_build(env.store, &bundled, id, version, &artifact.tree_hash) {
            continue;
        }
        if offline {
            return Err(ProjectError::Missing {
                id: id.clone(),
                version: version.clone(),
            });
        }
        let index = match env.registry.index(id, env.now) {
            Err(ClientError::NoSuchPlugin(_)) => {
                return Err(ProjectError::Withdrawn {
                    id: id.clone(),
                    version: version.clone(),
                });
            }
            other => other?,
        };
        install_as_locked(
            env,
            &index,
            advisories.as_ref(),
            id,
            version,
            (target, artifact),
        )?;
        outcome.installed.push((id.clone(), version.clone()));
    }
    Ok(outcome)
}

/// Records `root` in the store; a failure is returned as text, as it does
/// not undo the operation it follows.
fn record_error(env: &Environment, root: &Path) -> Option<String> {
    env.store
        .record_project(root)
        .err()
        .map(|error| format!("could not record {} as a project: {error}", root.display()))
}

/// Resolves `id` against `requirement` for the host alone, installs it,
/// and records it in `settings_path`'s `registryPlugins`, replacing that
/// id's entry, with what resolution warned about. The version chosen must have a build for the host or
/// `any`, a media plugin's too.
pub fn install_global(
    env: &Environment,
    settings_path: &Path,
    id: &str,
    requirement: &VersionReq,
) -> Result<GlobalOutcome, ProjectError> {
    let mut index = env.registry.index(id, env.now)?;
    // Resolution lets a project pin a media plugin without a build for
    // every target; installed for this host alone, it needs one here.
    index.kind.roles.retain(|role| role != "media");
    let advisories = env.registry.cached_advisories()?;
    let dependencies = BTreeMap::from([(id.to_owned(), requirement.clone())]);
    let indexes = BTreeMap::from([(id.to_owned(), index)]);
    let resolution = resolve(&ResolveInput {
        dependencies: &dependencies,
        indexes: &indexes,
        advisories: advisories.as_ref(),
        celesta: env.celesta,
        targets: std::slice::from_ref(env.host),
        host: env.host,
        registry: env.registry.base(),
        previous: None,
        update: &Update::All,
        local: &BTreeMap::new(),
        absent: &BTreeSet::new(),
        prefer: &BTreeMap::new(),
    })?;
    let version = resolution.lock.plugins[id].version.clone();
    let (target, artifact) = locked_artifact(&resolution.lock, id, env.host)
        .map(|(target, artifact)| (target.clone(), *artifact))
        .ok_or_else(|| ResolveError::NoVersion {
            id: id.to_owned(),
            requirement: requirement.clone(),
            reason: format!("no build for {}", env.host.as_str()),
        })?;
    install_as_locked(
        env,
        &indexes[id],
        advisories.as_ref(),
        id,
        &version,
        (&target, &artifact),
    )?;

    let installed = RegistryPlugin {
        needed_for: Default::default(),
        other: Default::default(),
        id: id.to_owned(),
        version,
        tree_hash: artifact.tree_hash,
    };
    let mut settings = UserSettings::load(settings_path)?;
    settings.registry_plugins.retain(|plugin| plugin.id != id);
    settings.registry_plugins.push(installed.clone());
    settings.save(settings_path)?;
    Ok(GlobalOutcome {
        plugin: installed,
        warnings: resolution.warnings,
    })
}

/// Whether `store` or a bundled copy already holds the build of `version`
/// of `id` with `tree_hash`.
pub fn holds_locked_build(
    store: &Store,
    bundled: &BundledPlugins,
    id: &str,
    version: &Version,
    tree_hash: &Hash,
) -> bool {
    store.contains(id, version, tree_hash) || bundled.holds(id, version, tree_hash)
}

/// The locked plugin's artifact for `host`, else the one for `any`, with
/// the target it is locked under.
fn locked_artifact<'a>(
    lock: &'a Lockfile,
    id: &str,
    host: &'a Target,
) -> Option<(&'a Target, &'a LockedArtifact)> {
    let targets = &lock.plugins.get(id)?.targets;
    targets
        .get_key_value(host)
        .or_else(|| targets.get_key_value(&Target::ANY))
}

/// Installs `version` of `id` from `index`, which must list it as
/// distributed, unblocked, and with the locked hashes for the host's build.
fn install_as_locked(
    env: &Environment,
    index: &Index,
    advisories: Option<&AdvisoryList>,
    id: &str,
    version: &Version,
    (target, locked): (&Target, &LockedArtifact),
) -> Result<(), ProjectError> {
    let entry = index
        .versions
        .iter()
        .find(|entry| entry.version == *version && !entry.withdrawn)
        .ok_or_else(|| ProjectError::Withdrawn {
            id: id.to_owned(),
            version: version.clone(),
        })?;
    if let Some(advisory) = advisories.and_then(|list| list.blocking(id, version)) {
        return Err(ProjectError::Blocked {
            id: id.to_owned(),
            version: version.clone(),
            advisory: advisory.id.clone(),
        });
    }
    // The build the lock chose, under the same target key: a version that
    // gained a host build since is not a mismatch.
    let artifact: &Artifact = entry
        .targets
        .get(target)
        .filter(|artifact| {
            artifact.sha256 == locked.sha256 && artifact.tree_hash == locked.tree_hash
        })
        .ok_or_else(|| ProjectError::LockMismatch {
            id: id.to_owned(),
            version: version.clone(),
        })?;
    let report = |done| {
        if let Some(progress) = env.progress {
            progress(Progress {
                id,
                version,
                done,
                total: artifact.size,
            });
        }
    };
    env.store
        .install(
            env.registry.transport(),
            &InstallRequest {
                id,
                version,
                url: &artifact.url,
                size: artifact.size,
                sha256: &artifact.sha256,
                tree_hash: &artifact.tree_hash,
                progress: Some(&report),
            },
        )
        .map_err(|source| ProjectError::Install {
            id: id.to_owned(),
            version: version.clone(),
            source: Box::new(source),
        })?;
    Ok(())
}

/// The bundled plugins, discovered the first time one is asked for.
pub struct BundledPlugins<'a> {
    folder: Option<&'a Path>,
    entries: OnceCell<Vec<PluginEntry>>,
}

impl<'a> BundledPlugins<'a> {
    /// The plugins in `folder`, the bundled plugin folder; none without one.
    pub fn new(folder: Option<&'a Path>) -> Self {
        Self {
            folder,
            entries: OnceCell::new(),
        }
    }

    /// Whether a bundled plugin has this id, version, and tree hash.
    pub fn holds(&self, id: &str, version: &Version, tree_hash: &Hash) -> bool {
        let Some(folder) = self.folder else {
            return false;
        };
        let entries = self.entries.get_or_init(|| {
            discover_in(&[SearchPath {
                path: folder.to_path_buf(),
                source: PluginSource::Bundled,
            }])
            .0
        });
        entries
            .iter()
            .any(|entry| is_build(&entry.directory, id, version, tree_hash))
    }
}
