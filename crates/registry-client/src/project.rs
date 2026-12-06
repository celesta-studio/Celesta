//! The project and global operations the `celesta` command and the desktop
//! app call: resolving a project's dependencies into `celesta.lock` and
//! installing them, installing what a lock names without changing it, and
//! installing or uninstalling a plugin for the user alone, with what it
//! needs. An id that a plugin in the
//! project's own folders (`plugins.paths`) takes is locked from there,
//! without the registry.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use celesta_plugin_host::{
    LocalPlugin, LockError, LockProblem, LockedArtifact, Lockfile, MANIFEST, Manifest, PluginEntry,
    PluginRole, PluginSource, ProjectConfigError, RegistryPlugin, Requirer, SearchPath,
    SettingsError, UserSettings, check_lock, discover_in, is_build, listed_project_plugin_paths,
    project_dependencies,
};
use celesta_registry_format::{AdvisoryList, Artifact, Hash, Index, Target, is_plugin_id};
use semver::{Version, VersionReq};
use time::OffsetDateTime;

use crate::error::ClientError;
use crate::registry::Registry;
use crate::resolve::{
    LocalCandidate, Resolution, ResolveError, ResolveInput, ResolveWarning, Update, resolve,
};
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
    /// The entries recorded for what it needs, installed for it or kept,
    /// in id order.
    pub dependencies: Vec<RegistryPlugin>,
    /// What resolution said about the versions chosen, such as a
    /// deprecation.
    pub warnings: Vec<ResolveWarning>,
}

/// What [`uninstall_global`] removed.
#[derive(Debug)]
pub struct UninstallOutcome {
    /// The ids whose `registryPlugins` entries were removed: the one asked
    /// for, then those installed only for it, in the order removed. Empty
    /// when it was not installed.
    pub removed: Vec<String>,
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
    /// A global plugin whose installed manifest needs `id`.
    #[error(
        "{id} is needed by {}; uninstall {} first",
        .dependents.join(", "),
        .dependents.first().map_or("", String::as_str)
    )]
    NeededBy {
        id: String,
        /// The ids of the global plugins that need it, in settings order.
        dependents: Vec<String>,
    },
    /// The build of a locked plugin needs a plugin the lock does not pin
    /// within the requirement, as a lock written before the plugin's
    /// dependencies were known (format 1) may.
    #[error(
        "celesta.lock is out of date: {id} needs {dependency} {requirement}, which it does not lock; run `celesta plugin update {id}`"
    )]
    UnlockedDependency {
        id: String,
        dependency: String,
        requirement: VersionReq,
    },
    /// A media plugin of the project's folders that the project lists
    /// declares `dependencies`: media plugins run as programs of their own
    /// and cannot import a plugin's module.
    #[error("{id} is a media plugin; media plugins cannot have dependencies")]
    MediaWithDependencies { id: String },
    /// The global plugins in the settings changed while `id` was being
    /// installed, so what was resolved may not suit them.
    #[error(
        "the plugins installed for every project changed while {id} was being installed; run the command again"
    )]
    GlobalPluginsChanged { id: String },
}

/// A plugin in one of the project's own folders: the one that takes its id
/// there, as discovery finds it.
struct FolderPlugin {
    candidate: LocalCandidate,
    media: bool,
}

/// Every plugin in the project's own folders (`plugins.paths`, searched as
/// discovery does), by id. Only manifests are read; nothing runs.
fn folder_plugins(root: &Path) -> Result<BTreeMap<String, FolderPlugin>, ProjectError> {
    let mut found = BTreeMap::new();
    for entry in project_plugins(root)? {
        let Ok(version) = Version::parse(&entry.manifest.version) else {
            continue;
        };
        let Some(path) = relative_path(root, &entry.directory) else {
            continue;
        };
        found.insert(
            entry.manifest.id.clone(),
            FolderPlugin {
                media: entry.has_role(PluginRole::Media),
                candidate: LocalCandidate {
                    path,
                    version,
                    dependencies: entry.manifest.dependencies.clone(),
                },
            },
        );
    }
    Ok(found)
}

/// What locking takes from the project's own folders.
pub(crate) struct ProjectFolders {
    /// What resolution may lock an id from: each plugin of the folders
    /// that is not a media plugin, and the entries `previous` took from a
    /// folder not built yet ([`unbuilt_local`]). Resolution takes one
    /// whenever its version meets every requirement on its id in the final
    /// resolution, even when that makes resolution fail because the
    /// plugin's own dependencies cannot be met; the registry's versions of
    /// the id are tried only when the folder's version fails a requirement
    /// on the id. One nothing requires is not locked, and brings no
    /// dependencies.
    pub candidates: BTreeMap<String, LocalCandidate>,
    /// The media plugins of the folders whose version meets the project's
    /// own requirement on their id. They are locked from there for the
    /// project alone, outside resolution, as no plugin may depend on a
    /// media plugin: such a dependency reaches the registry's index, which
    /// refuses it.
    pub media: BTreeMap<String, LocalCandidate>,
}

impl ProjectFolders {
    /// Whether a folder takes the project's dependency on `id` at
    /// `requirement`, so the registry is not asked for it.
    pub fn takes(&self, id: &str, requirement: &VersionReq) -> bool {
        self.candidates
            .get(id)
            .or_else(|| self.media.get(id))
            .is_some_and(|candidate| requirement.matches(&candidate.version))
    }
}

/// What the project in `root`, depending on `dependencies`, takes from its
/// own folders, with `previous` its lock.
pub(crate) fn project_folders(
    root: &Path,
    previous: Option<&Lockfile>,
    dependencies: &BTreeMap<String, VersionReq>,
) -> Result<ProjectFolders, ProjectError> {
    let found = folder_plugins(root)?;
    let mut folders = ProjectFolders {
        candidates: unbuilt_local(root, previous, &found)?,
        media: BTreeMap::new(),
    };
    for (id, folder) in found {
        if !folder.media {
            folders.candidates.insert(id, folder.candidate);
        } else if dependencies
            .get(&id)
            .is_some_and(|requirement| requirement.matches(&folder.candidate.version))
        {
            folders.media.insert(id, folder.candidate);
        }
    }
    Ok(folders)
}

/// Whether `lock` already pins each plugin its project's own folders hold
/// now for an id the lock requires (the project's dependencies, and theirs
/// through the locked entries), at the folder, version, and dependencies
/// they hold, when that version meets every requirement on the id. A
/// plugin rebuilt there at another version within its requirements, or
/// needing other plugins, or one built there for an id the registry
/// satisfied, is not locked yet: discovery would refuse it until the lock
/// is written again. A folder not built yet changes nothing here;
/// discovery reports it.
pub fn local_lock_is_current(
    root: &Path,
    lock: &Lockfile,
    dependencies: &BTreeMap<String, VersionReq>,
) -> Result<bool, ProjectError> {
    let required = lock.requirements(dependencies);
    Ok(folder_plugins(root)?.into_iter().all(|(id, folder)| {
        let found = &folder.candidate;
        let takes = required.get(&id).is_some_and(|requirements| {
            requirements
                .iter()
                .all(|(_, requirement)| requirement.matches(&found.version))
        }) && (!folder.media || dependencies.contains_key(&id));
        !takes
            || lock.local.get(&id).is_some_and(|locked| {
                locked.path == found.path
                    && locked.version == found.version
                    && locked.dependencies == found.dependencies
            })
    }))
}

/// The entries of `previous`'s `local` that stay candidates though their
/// folder is not built yet, as in a fresh checkout: the folder is still
/// one discovery searches for the project's plugin folders
/// (`plugins.paths`: a listed folder, or a child of one). Without them,
/// locking there would hand the id to a registry plugin of the same id.
/// `found` are the plugins the folders hold now, which take precedence. A
/// folder that exists without the plugin, or one discovery no longer
/// searches (deeper than a child of a listed folder), keeps nothing.
/// Whether the locked version still meets the requirements on its id is
/// resolution's to say.
fn unbuilt_local(
    root: &Path,
    previous: Option<&Lockfile>,
    found: &BTreeMap<String, FolderPlugin>,
) -> Result<BTreeMap<String, LocalCandidate>, ProjectError> {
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
                && locked
                    .directory(root)
                    .is_some_and(|folder| !folder.exists() && searched(&folder))
        })
        .map(|(id, locked)| {
            (
                id.clone(),
                LocalCandidate {
                    path: locked.path.clone(),
                    version: locked.version.clone(),
                    dependencies: locked.dependencies.clone(),
                },
            )
        })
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

/// `error`, or, when it is about a dependency of the project that neither
/// the registry nor a project folder has, what the folders hold of it.
fn with_folders(
    root: &Path,
    dependencies: &BTreeMap<String, VersionReq>,
    error: ProjectError,
) -> ProjectError {
    let id = match &error {
        ProjectError::Resolve(ResolveError::NotInIndex(id)) => id,
        // The project's requirement alone, and no index: a folder holds the
        // id at a version the requirement leaves out, and the registry does
        // not have it. With an index, resolution says `NoVersion`.
        ProjectError::Resolve(ResolveError::Conflict {
            id, requirements, ..
        }) if matches!(requirements[..], [(Requirer::Project, _)]) => id,
        _ => return error,
    };
    match dependencies.get(id) {
        Some(requirement) => not_found(root, id, requirement),
        None => error,
    }
}

/// [`resolve`]s `base`, fetching each index resolution asks for
/// (`IndexNeeded`, or a dependency of the project whose index `base` does
/// not hold); an id the registry does not have goes to `absent`. Returns
/// the resolution with every index it read: `base`'s and those fetched.
pub fn resolve_fetching(
    env: &Environment,
    base: ResolveInput<'_>,
) -> Result<(Resolution, BTreeMap<String, Index>), ProjectError> {
    let mut indexes = base.indexes.clone();
    let mut absent = base.absent.clone();
    let mut asked = BTreeSet::new();
    loop {
        let input = ResolveInput {
            indexes: &indexes,
            absent: &absent,
            ..base
        };
        let id = match resolve(&input) {
            Ok(resolution) => return Ok((resolution, indexes)),
            Err(ResolveError::IndexNeeded(id)) => id,
            Err(ResolveError::NotInIndex(id)) if !absent.contains(&id) => id,
            Err(error) => return Err(error.into()),
        };
        // Resolution has what it asked for since, so asking again would
        // only go round.
        if !asked.insert(id.clone()) {
            return Err(ResolveError::IndexNeeded(id).into());
        }
        match env.registry.index(&id, env.now) {
            Ok(index) => {
                indexes.insert(id, index);
            }
            Err(ClientError::NoSuchPlugin(_)) => {
                absent.insert(id);
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// What [`resolve_project`] found.
struct ProjectResolution {
    resolution: Resolution,
    /// Every index resolution read.
    indexes: BTreeMap<String, Index>,
    folders: ProjectFolders,
    advisories: Option<AdvisoryList>,
}

/// Resolves the project in `root` as [`lock_project`] does, with
/// `dependencies` as its requirements and `previous` its lock: the media
/// plugins its folders take are left out of resolution, and the other
/// plugins of its folders are candidates. A media plugin its folders take
/// that declares `dependencies` is refused
/// ([`ProjectError::MediaWithDependencies`]). Writes nothing.
fn resolve_project(
    env: &Environment,
    root: &Path,
    dependencies: &BTreeMap<String, VersionReq>,
    targets: &[Target],
    previous: Option<&Lockfile>,
    update: &Update,
) -> Result<ProjectResolution, ProjectError> {
    let folders = project_folders(root, previous, dependencies)?;
    if let Some((id, _)) = folders
        .media
        .iter()
        .find(|(_, media)| !media.dependencies.is_empty())
    {
        return Err(ProjectError::MediaWithDependencies { id: id.clone() });
    }
    let mut resolved = dependencies.clone();
    resolved.retain(|id, _| !folders.media.contains_key(id));
    let advisories = env.registry.cached_advisories()?;
    let (resolution, indexes) = resolve_fetching(
        env,
        ResolveInput {
            dependencies: &resolved,
            indexes: &BTreeMap::new(),
            advisories: advisories.as_ref(),
            celesta: env.celesta,
            targets,
            host: env.host,
            registry: env.registry.base(),
            previous,
            update,
            local: &folders.candidates,
            absent: &BTreeSet::new(),
            prefer: &BTreeMap::new(),
            constraints: &BTreeMap::new(),
        },
    )
    .map_err(|error| with_folders(root, dependencies, error))?;
    Ok(ProjectResolution {
        resolution,
        indexes,
        folders,
        advisories,
    })
}

/// The version of `id` that locking the project in `root` chooses once
/// `id` is added to its dependencies at any version, as `add` without a
/// requirement asks: the project's requirements, its lock, and its own
/// folders all count, and `id` takes the newest version they allow.
/// Writes nothing.
pub fn added_version(env: &Environment, root: &Path, id: &str) -> Result<Version, ProjectError> {
    let project = project_dependencies(root)?;
    let previous = Lockfile::load(root)?;
    let mut dependencies = project.dependencies.clone();
    dependencies.insert(id.to_owned(), VersionReq::STAR);
    let resolved = resolve_project(
        env,
        root,
        &dependencies,
        &project.project_targets(),
        previous.as_ref(),
        &Update::Only(BTreeSet::from([id.to_owned()])),
    )?;
    let version = resolved
        .resolution
        .lock
        .version(id)
        .or_else(|| resolved.folders.media.get(id).map(|media| &media.version))
        .expect("resolution locks every dependency of the project");
    Ok(version.clone())
}

/// Resolves the project's dependencies and what they need, writes
/// `celesta.lock`, and installs each locked version's build for the host
/// (else its `any` build) that the store or a bundled copy does not
/// already hold. An id a project folder's plugin takes is locked from
/// there and needs neither the
/// registry nor an install; the others are resolved from their indexes,
/// fetched here as resolution reaches them. A folder entry that stays
/// keeps its fields this build does not know. A locked version with no
/// such build, such as a pinned media plugin for another OS, is left out
/// quietly.
pub fn lock_project(
    env: &Environment,
    root: &Path,
    update: &Update,
) -> Result<LockOutcome, ProjectError> {
    let project = project_dependencies(root)?;
    let previous = Lockfile::load(root)?;
    let ProjectResolution {
        resolution,
        indexes,
        folders,
        advisories,
    } = resolve_project(
        env,
        root,
        &project.dependencies,
        &project.project_targets(),
        previous.as_ref(),
        update,
    )?;
    let mut lock = resolution.lock;
    lock.local
        .extend(folders.media.into_iter().map(|(id, media)| {
            let entry = LocalPlugin {
                dependencies: media.dependencies,
                path: media.path,
                version: media.version,
                other: Default::default(),
            };
            (id, entry)
        }));
    if let Some(previous) = &previous {
        for (id, entry) in &mut lock.local {
            if let Some(kept) = previous.local.get(id) {
                entry.other = kept.other.clone();
            }
        }
    }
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
        // Resolution read the index of every version it took from the
        // registry.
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
/// fetch anything. Once every build is held, each one's manifest must need
/// only plugins the lock pins within the requirement, which a lock written
/// before dependencies were known may not
/// ([`ProjectError::UnlockedDependency`]); the lock is not changed.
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
    // The folder of each locked build held or installed.
    let mut builds = Vec::new();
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
        if let Some(directory) = held_build(env.store, &bundled, id, version, &artifact.tree_hash) {
            builds.push((id, directory));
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
        builds.push((id, env.store.path(id, version)));
        outcome.installed.push((id.clone(), version.clone()));
    }
    for (id, directory) in builds {
        for (dependency, requirement) in manifest_dependencies(&directory) {
            if !lock
                .version(&dependency)
                .is_some_and(|locked| requirement.matches(locked))
            {
                return Err(ProjectError::UnlockedDependency {
                    id: id.clone(),
                    dependency,
                    requirement,
                });
            }
        }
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

/// Resolves `id` against `requirement` for the host alone, with what it
/// needs, installs each chosen version the store does not hold, and
/// records them in `settings_path`'s `registryPlugins`. Each chosen
/// version must have a build for the host or `any`, a media plugin's too.
/// A global plugin already installed at a version that meets every
/// requirement is kept, and the other global plugins' installed manifests
/// constrain what is chosen, unless the resolution replaces them: a
/// version one of them cannot use is a [`ResolveError::Conflict`].
///
/// `id`'s entry is replaced and its `for` emptied, as the user asked for
/// it by name. An entry of a dependency with an empty `for` (one the user
/// asked for) keeps it; any other gains `id` in its `for`. Each entry keeps
/// the keys this build does not know.
///
/// The settings are read again after the downloads, and only these entries
/// change in what is saved, so a change another process saved meanwhile,
/// such as a plugin turned off, stays. When the other global plugins
/// changed meanwhile, nothing is recorded:
/// [`ProjectError::GlobalPluginsChanged`].
pub fn install_global(
    env: &Environment,
    settings_path: &Path,
    id: &str,
    requirement: &VersionReq,
) -> Result<GlobalOutcome, ProjectError> {
    install_global_as(env, settings_path, id, requirement, true)
}

/// [`install_global`] for an update of `id`, which is not asking for it by
/// name: its entry keeps its `for`.
pub fn update_global(
    env: &Environment,
    settings_path: &Path,
    id: &str,
    requirement: &VersionReq,
) -> Result<GlobalOutcome, ProjectError> {
    install_global_as(env, settings_path, id, requirement, false)
}

/// [`install_global`]; `by_name` empties `id`'s `for`.
fn install_global_as(
    env: &Environment,
    settings_path: &Path,
    id: &str,
    requirement: &VersionReq,
    by_name: bool,
) -> Result<GlobalOutcome, ProjectError> {
    let settings = UserSettings::load(settings_path)?;
    let mut index = env.registry.index(id, env.now)?;
    // Resolution lets a project pin a media plugin without a build for
    // every target; installed for this host alone, it needs one here.
    index.kind.roles.retain(|role| role != "media");
    let advisories = env.registry.cached_advisories()?;
    let dependencies = BTreeMap::from([(id.to_owned(), requirement.clone())]);
    let others = || {
        settings
            .registry_plugins
            .iter()
            .filter(|installed| installed.id != id)
    };
    // The asked-for plugin takes the newest version it may.
    let prefer: BTreeMap<String, Version> = others()
        .map(|installed| (installed.id.clone(), installed.version.clone()))
        .collect();
    // What the other global plugins need holds on any id chosen.
    let mut constraints: BTreeMap<String, Vec<(Requirer, VersionReq)>> = BTreeMap::new();
    for installed in others() {
        for (dependency, needed) in installed_dependencies(env.store, installed) {
            let requirer = Requirer::Plugin {
                id: installed.id.clone(),
                version: installed.version.clone(),
            };
            constraints
                .entry(dependency)
                .or_default()
                .push((requirer, needed));
        }
    }
    let (resolution, indexes) = resolve_fetching(
        env,
        ResolveInput {
            dependencies: &dependencies,
            indexes: &BTreeMap::from([(id.to_owned(), index)]),
            advisories: advisories.as_ref(),
            celesta: env.celesta,
            targets: std::slice::from_ref(env.host),
            host: env.host,
            registry: env.registry.base(),
            previous: None,
            update: &Update::All,
            local: &BTreeMap::new(),
            absent: &BTreeSet::new(),
            prefer: &prefer,
            constraints: &constraints,
        },
    )?;

    // Every build is found before anything is installed.
    let requirements = resolution.lock.requirements(&dependencies);
    let mut chosen = Vec::new();
    for (plugin, locked) in &resolution.lock.plugins {
        let (target, artifact) =
            locked_artifact(&resolution.lock, plugin, env.host).ok_or_else(|| {
                ResolveError::NoVersion {
                    id: plugin.clone(),
                    requirement: requirements
                        .get(plugin)
                        .and_then(|on| on.first())
                        .map_or(VersionReq::STAR, |(_, requirement)| requirement.clone()),
                    reason: format!("no build for {}", env.host.as_str()),
                }
            })?;
        chosen.push((plugin, &locked.version, target, artifact));
    }
    for &(plugin, version, target, artifact) in &chosen {
        if !env.store.contains(plugin, version, &artifact.tree_hash) {
            // Resolution read the index of every version it chose.
            install_as_locked(
                env,
                &indexes[plugin],
                advisories.as_ref(),
                plugin,
                version,
                (target, artifact),
            )?;
        }
    }

    // Another process, such as the app, may have saved the settings while
    // the builds downloaded: what is saved is the settings as they are now
    // with this install's entries merged in. The other global plugins,
    // whose manifests constrained the resolution, must be as they were.
    let resolved_with = global_versions(&settings, id);
    let mut settings = UserSettings::load(settings_path)?;
    if global_versions(&settings, id) != resolved_with {
        return Err(ProjectError::GlobalPluginsChanged { id: id.to_owned() });
    }
    let mut plugin = None;
    let mut needed = Vec::new();
    for (chosen_id, version, _, artifact) in chosen {
        let existing = settings
            .registry_plugins
            .iter()
            .position(|installed| installed.id == *chosen_id);
        let at = existing.unwrap_or_else(|| {
            settings.registry_plugins.push(RegistryPlugin {
                needed_for: Vec::new(),
                other: Default::default(),
                id: chosen_id.clone(),
                version: version.clone(),
                tree_hash: artifact.tree_hash,
            });
            settings.registry_plugins.len() - 1
        });
        let entry = &mut settings.registry_plugins[at];
        entry.version = version.clone();
        entry.tree_hash = artifact.tree_hash;
        if chosen_id == id {
            if by_name {
                entry.needed_for.clear();
            }
            plugin = Some(entry.clone());
            continue;
        }
        // One the user asked for stays theirs.
        if (existing.is_none() || !entry.needed_for.is_empty())
            && !entry.needed_for.iter().any(|by| by == id)
        {
            entry.needed_for.push(id.to_owned());
        }
        needed.push(entry.clone());
    }
    let outcome = GlobalOutcome {
        plugin: plugin.expect("resolution locks the plugin asked for"),
        dependencies: needed,
        warnings: resolution.warnings,
    };
    settings.save(settings_path)?;
    Ok(outcome)
}

/// The version of each global plugin in `settings` other than `id`.
fn global_versions(settings: &UserSettings, id: &str) -> BTreeMap<String, Version> {
    settings
        .registry_plugins
        .iter()
        .filter(|installed| installed.id != id)
        .map(|installed| (installed.id.clone(), installed.version.clone()))
        .collect()
}

/// Drops `id`'s entry from `settings_path`'s `registryPlugins` and takes
/// `id` out of every other entry's `for`; an entry whose `for` empties so
/// goes too, in the same way. One whose `for` was empty already, which the
/// user asked for, stays, as does one the installed manifest of a global
/// plugin that stays needs: its `for` then names those plugins. The store
/// keeps their files until `celesta plugin gc`.
///
/// Refused when the manifest in `store` of a global plugin that stays
/// needs `id`, whether that plugin was asked for or installed for another:
/// an older Celesta wrote no `for`. One that goes with `id`, such as a
/// dependency installed for it that needs it back, does not count. A
/// manifest missing or unreadable there needs nothing.
pub fn uninstall_global(
    store: &Store,
    settings_path: &Path,
    id: &str,
) -> Result<UninstallOutcome, ProjectError> {
    let mut settings = UserSettings::load(settings_path)?;
    let plugins = &settings.registry_plugins;
    if !plugins.iter().any(|installed| installed.id == id) {
        return Ok(UninstallOutcome {
            removed: Vec::new(),
        });
    }
    let needs: BTreeMap<&str, BTreeSet<String>> = plugins
        .iter()
        .map(|installed| {
            let ids = installed_dependencies(store, installed).into_keys();
            (installed.id.as_str(), ids.collect())
        })
        .collect();
    // The entries other than `of` and those `gone` whose manifests need
    // `of`, in settings order.
    let needers = |of: &str, gone: &BTreeSet<String>| -> Vec<String> {
        plugins
            .iter()
            .filter(|other| {
                other.id != of && !gone.contains(&other.id) && needs[other.id.as_str()].contains(of)
            })
            .map(|other| other.id.clone())
            .collect()
    };
    // `id` and the entries installed only for what goes, but for those an
    // entry that stays still needs; keeping one may keep what it needs.
    let mut kept = BTreeSet::new();
    let gone = loop {
        let mut gone = BTreeSet::from([id.to_owned()]);
        loop {
            let orphans: Vec<String> = plugins
                .iter()
                .filter(|installed| {
                    !gone.contains(&installed.id)
                        && !kept.contains(&installed.id)
                        && !installed.needed_for.is_empty()
                        && installed.needed_for.iter().all(|by| gone.contains(by))
                })
                .map(|installed| installed.id.clone())
                .collect();
            if orphans.is_empty() {
                break;
            }
            gone.extend(orphans);
        }
        let still_needed: Vec<String> = gone
            .iter()
            .filter(|leaving| *leaving != id && !needers(leaving, &gone).is_empty())
            .cloned()
            .collect();
        if still_needed.is_empty() {
            break gone;
        }
        kept.extend(still_needed);
    };
    // Only `id` itself may still be needed by an entry that stays.
    let dependents = needers(id, &gone);
    if !dependents.is_empty() {
        return Err(ProjectError::NeededBy {
            id: id.to_owned(),
            dependents,
        });
    }
    let kept_for: BTreeMap<String, Vec<String>> = kept
        .iter()
        .map(|stays| (stays.clone(), needers(stays, &gone)))
        .collect();
    let removed: Vec<String> = std::iter::once(id.to_owned())
        .chain(
            plugins
                .iter()
                .filter(|installed| installed.id != id && gone.contains(&installed.id))
                .map(|installed| installed.id.clone()),
        )
        .collect();

    settings
        .registry_plugins
        .retain(|installed| !gone.contains(&installed.id));
    for installed in &mut settings.registry_plugins {
        installed.needed_for.retain(|by| !gone.contains(by));
        for by in kept_for.get(&installed.id).into_iter().flatten() {
            if !installed.needed_for.contains(by) {
                installed.needed_for.push(by.clone());
            }
        }
    }
    settings.save(settings_path)?;
    Ok(UninstallOutcome { removed })
}

/// The plugins `installed`'s manifest in `store` depends on; none when it
/// is missing or unreadable there.
fn installed_dependencies(
    store: &Store,
    installed: &RegistryPlugin,
) -> BTreeMap<String, VersionReq> {
    // An id that is not one path part could name a folder outside the
    // store.
    if !is_plugin_id(&installed.id) {
        return BTreeMap::new();
    }
    manifest_dependencies(&store.path(&installed.id, &installed.version))
}

/// The plugins the manifest in `directory` depends on; none when it is
/// missing or unreadable.
fn manifest_dependencies(directory: &Path) -> BTreeMap<String, VersionReq> {
    std::fs::read(directory.join(MANIFEST))
        .ok()
        .and_then(|text| serde_json::from_slice::<Manifest>(&text).ok())
        .map(|manifest| manifest.dependencies)
        .unwrap_or_default()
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

/// The folder of the build of `version` of `id` with `tree_hash` that
/// `store` or a bundled copy holds, if either does.
fn held_build(
    store: &Store,
    bundled: &BundledPlugins,
    id: &str,
    version: &Version,
    tree_hash: &Hash,
) -> Option<PathBuf> {
    if store.contains(id, version, tree_hash) {
        Some(store.path(id, version))
    } else {
        bundled.find(id, version, tree_hash)
    }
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
        self.find(id, version, tree_hash).is_some()
    }

    /// The folder of the bundled plugin with this id, version, and tree
    /// hash, if there is one.
    fn find(&self, id: &str, version: &Version, tree_hash: &Hash) -> Option<PathBuf> {
        let folder = self.folder?;
        let entries = self.entries.get_or_init(|| {
            discover_in(&[SearchPath {
                path: folder.to_path_buf(),
                source: PluginSource::Bundled,
            }])
            .0
        });
        entries
            .iter()
            .find(|entry| is_build(&entry.directory, id, version, tree_hash))
            .map(|entry| entry.directory.clone())
    }
}
