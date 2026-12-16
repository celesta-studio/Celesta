//! Resolution: turns a project's plugin requirements and the registry's
//! indexes into the lock.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use celesta_plugin_host::{
    LocalPlugin, LockedArtifact, LockedPlugin, Lockfile, Requirer, celesta_range_includes,
};
use celesta_registry_format::{AdvisoryList, Index, Target, VersionEntry};
use semver::{Comparator, Op, Version, VersionReq};

/// Which locked plugins may move to a newer version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// Keep every lock entry that still holds.
    Keep,
    /// Re-resolve every dependency.
    All,
    /// Re-resolve only these ids.
    Only(BTreeSet<String>),
}

impl Update {
    fn names(&self, id: &str) -> bool {
        match self {
            Update::Keep => false,
            Update::All => true,
            Update::Only(ids) => ids.contains(id),
        }
    }
}

/// What resolution reads.
pub struct ResolveInput<'a> {
    /// The project's requirements, by plugin id.
    pub dependencies: &'a BTreeMap<String, VersionReq>,
    /// The registry's index of every dependency, by plugin id.
    pub indexes: &'a BTreeMap<String, Index>,
    pub advisories: Option<&'a AdvisoryList>,
    /// The running Celesta.
    pub celesta: &'a Version,
    /// The project's targets.
    pub targets: &'a [Target],
    /// The target of the running process.
    pub host: &'a Target,
    /// The registry's base URL, recorded in each lock entry.
    pub registry: &'a str,
    pub previous: Option<&'a Lockfile>,
    pub update: &'a Update,
    /// The plugin of a project folder that takes each id, and the kept
    /// `local` entries of folders not built yet.
    pub local: &'a BTreeMap<String, LocalCandidate>,
    /// The ids the registry does not have.
    pub absent: &'a BTreeSet<String>,
    /// The versions to try first, by id, such as those already installed.
    pub prefer: &'a BTreeMap<String, Version>,
    /// Requirements that hold on an id once something else requires it,
    /// by id, such as those of plugins installed beside the ones resolved.
    /// They never require an id by themselves. One whose requirer is an id
    /// the resolution chooses gives way to the chosen version's own. They
    /// are checked on each complete resolution, as whether their requirer
    /// is chosen is known only then; they do not prune the search.
    pub constraints: &'a BTreeMap<String, Vec<(Requirer, VersionReq)>>,
}

/// A plugin in one of the project's own folders that can take its id.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalCandidate {
    /// The folder, relative to the project root, with `/` between its parts.
    pub path: String,
    pub version: Version,
    /// The plugins its manifest needs, by id.
    pub dependencies: BTreeMap<String, VersionReq>,
}

/// The most steps the search takes before it gives up.
pub const STEPS: usize = 10_000;

/// The new lock and what the user should be told about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolution {
    pub lock: Lockfile,
    pub warnings: Vec<ResolveWarning>,
}

/// Something worth telling the user that does not stop resolution.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ResolveWarning {
    #[error("{id} {version} has no build for {}", join_targets(targets))]
    MissingTargets {
        id: String,
        version: Version,
        targets: Vec<Target>,
    },
    #[error(
        "{id} {version} is deprecated: {message}{}",
        replacement_note(replacement)
    )]
    Deprecated {
        id: String,
        version: Version,
        message: String,
        replacement: Option<String>,
    },
    #[error("{id} {version} is locked and has been yanked")]
    LockedYanked { id: String, version: Version },
    #[error("{id} {version} is locked but is no longer distributed; it was resolved again")]
    LockedWithdrawn { id: String, version: Version },
    #[error("{id} {version} is locked but blocked by advisory {advisory}; it was resolved again")]
    LockedBlocked {
        id: String,
        version: Version,
        advisory: String,
    },
}

fn join_targets(targets: &[Target]) -> String {
    targets
        .iter()
        .map(Target::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

fn replacement_note(replacement: &Option<String>) -> String {
    match replacement {
        Some(r) => format!(" (use {r} instead)"),
        None => String::new(),
    }
}

/// Why a dependency could not be resolved.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ResolveError {
    #[error("{0} is not in the registry")]
    NotInIndex(String),
    #[error("no version of {id} satisfies {requirement}: {reason}")]
    NoVersion {
        id: String,
        requirement: VersionReq,
        reason: String,
    },
    /// The caller fetches this id's index, or adds it to `absent`, and
    /// resolves again.
    #[error("the registry's index of {0} is needed")]
    IndexNeeded(String),
    #[error(
        "no version of {id} meets every requirement: {}{}",
        asks(requirements),
        reason_note(reason)
    )]
    Conflict {
        id: String,
        requirements: Vec<(Requirer, VersionReq)>,
        /// Why the newest version that meets every requirement was
        /// refused; empty when no version meets them.
        reason: String,
    },
    #[error("{needed_by} depends on {id}, which is a media plugin; a plugin cannot depend on one")]
    MediaDependency { id: String, needed_by: String },
    #[error(
        "the plugins' requirements are too tangled to resolve within {} steps",
        STEPS
    )]
    TooComplex,
    #[error(
        "{id} is neither in the registry nor in a plugin folder of the project (needed by {})",
        join_requirers(needed_by)
    )]
    NotFound {
        id: String,
        needed_by: Vec<Requirer>,
    },
}

fn asks(requirements: &[(Requirer, VersionReq)]) -> String {
    requirements
        .iter()
        .map(|(requirer, requirement)| format!("{requirer} asks for {requirement}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn reason_note(reason: &str) -> String {
    if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    }
}

fn join_requirers(requirers: &[Requirer]) -> String {
    requirers
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Resolves every dependency and what each chosen version needs, giving up
/// after [`STEPS`] steps of the search.
pub fn resolve(input: &ResolveInput) -> Result<Resolution, ResolveError> {
    resolve_with_bound(input, STEPS)
}

/// [`resolve`], giving up after `steps` steps of each search.
///
/// The search is depth-first: it takes the smallest id something requires
/// and has no version yet, tries its candidates best first, and backtracks
/// when an id is left with none that meets every requirement on it. With
/// [`Update::Only`], an id whose entry in the previous lock needs a named
/// one goes first, then the named ids, then the others: a plugin that
/// needs a named id keeps its locked version unless nothing else works,
/// and the named id then takes its newest version within that plugin's
/// requirement, before a kept entry it would need to move is pinned.
///
/// A project folder's plugin takes its id whenever its version meets every
/// requirement on the id in the resolution found. A complete resolution
/// that gives such an id to the registry, because the folder's own
/// dependencies could not be met there, is refused and the search goes on,
/// so another branch, where other requirements rule the folder out, may
/// still take the registry's version. When no branch works and one was
/// refused so, the error is the one the search gives with the folder as
/// those ids' only candidate, which names the failing dependency.
pub fn resolve_with_bound(input: &ResolveInput, steps: usize) -> Result<Resolution, ResolveError> {
    let mut targets = input.targets.to_vec();
    targets.sort();
    targets.dedup();

    let early = early_ids(input);
    let none = BTreeSet::new();
    let mut search = Search::new(input, &targets, &early, steps, &none);
    let mut chosen = BTreeMap::new();
    match search.search(&mut chosen) {
        Ok(()) => {}
        Err(Stop::Abort(error)) => return Err(error),
        Err(Stop::Dead) => {
            let folder = if search.passed_over.is_empty() {
                None
            } else {
                folder_error(input, &targets, &early, steps, search.passed_over.clone())
            };
            let why = folder.or(search.first).or(search.clash);
            return Err(why.expect("every dead end records why"));
        }
    }

    let mut plugins = BTreeMap::new();
    let mut local = BTreeMap::new();
    let mut warnings = Vec::new();
    for (id, candidate) in chosen {
        warnings.extend(candidate.warnings);
        match candidate.choice {
            Choice::Registry(locked) => {
                plugins.insert(id, locked);
            }
            Choice::Local(entry) => {
                local.insert(id, entry);
            }
        }
    }

    let other = input
        .previous
        .map(|previous| previous.other.clone())
        .unwrap_or_default();
    Ok(Resolution {
        lock: Lockfile {
            local,
            celesta: input.celesta.clone(),
            targets,
            plugins,
            other,
        },
        warnings,
    })
}

/// Why no resolution works, told with the folder as the only candidate of
/// each id in `folder_only`: ids whose folder plugin a complete resolution
/// passed over. `None` when that search finds no reason.
fn folder_error(
    input: &ResolveInput,
    targets: &[Target],
    early: &BTreeMap<String, u8>,
    steps: usize,
    mut folder_only: BTreeSet<String>,
) -> Option<ResolveError> {
    loop {
        let mut search = Search::new(input, targets, early, steps, &folder_only);
        match search.search(&mut BTreeMap::new()) {
            Ok(()) => return None,
            Err(Stop::Abort(error)) => return Some(error),
            Err(Stop::Dead) => {
                if let Some(why) = search.first.or(search.clash) {
                    return Some(why);
                }
                if search.passed_over.is_subset(&folder_only) {
                    return None;
                }
                folder_only.extend(search.passed_over);
            }
        }
    }
}

/// The ids the search takes first, each with its rank: 0 for an id whose
/// entry in the previous lock needs an id `update` names alone
/// ([`Update::Only`]), directly or through others, and is not named
/// itself; 1 for a named id. An id a named one needs in turn, in a cycle
/// with it, is not ranked: pinning it first would hold the named id back.
fn early_ids(input: &ResolveInput) -> BTreeMap<String, u8> {
    let Update::Only(named) = input.update else {
        return BTreeMap::new();
    };
    let mut early: BTreeMap<String, u8> = named.iter().map(|id| (id.clone(), 1)).collect();
    let Some(previous) = input.previous else {
        return early;
    };
    // What the named ids need in the previous lock, directly or through
    // others.
    let mut reached = BTreeSet::new();
    let mut queue: Vec<String> = named.iter().cloned().collect();
    while let Some(id) = queue.pop() {
        let dependencies = previous
            .plugins
            .get(&id)
            .map(|locked| &locked.dependencies)
            .or_else(|| previous.local.get(&id).map(|local| &local.dependencies));
        for dependency in dependencies.into_iter().flat_map(BTreeMap::keys) {
            if reached.insert(dependency.clone()) {
                queue.push(dependency.clone());
            }
        }
    }
    let mut followed: BTreeSet<String> = named.clone();
    let mut queue: Vec<String> = named.iter().cloned().collect();
    while let Some(id) = queue.pop() {
        for needer in previous.needed_by(&id) {
            if followed.insert(needer.clone()) {
                if !reached.contains(&needer) {
                    early.insert(needer.clone(), 0);
                }
                queue.push(needer);
            }
        }
    }
    early
}

/// Every requirement on an id, and where it comes from.
type Requirements = [(Requirer, VersionReq)];

fn meets(requirements: &Requirements, version: &Version) -> bool {
    requirements
        .iter()
        .all(|(_, requirement)| requirement.matches(version))
}

/// A version an id can take, with what the user is told if it is kept.
struct Candidate {
    choice: Choice,
    warnings: Vec<ResolveWarning>,
}

enum Choice {
    Registry(LockedPlugin),
    Local(LocalPlugin),
}

impl Candidate {
    fn version(&self) -> &Version {
        match &self.choice {
            Choice::Registry(locked) => &locked.version,
            Choice::Local(local) => &local.version,
        }
    }

    fn dependencies(&self) -> &BTreeMap<String, VersionReq> {
        match &self.choice {
            Choice::Registry(locked) => &locked.dependencies,
            Choice::Local(local) => &local.dependencies,
        }
    }
}

/// Why a branch of the search ended.
enum Stop {
    /// The search cannot go on at all.
    Abort(ResolveError),
    /// This branch has no solution; [`Search::first`] or [`Search::clash`]
    /// already says why.
    Dead,
}

struct Search<'s> {
    input: &'s ResolveInput<'s>,
    /// The project's targets, sorted.
    targets: &'s [Target],
    /// The ids taken before the others ([`early_ids`]).
    early: &'s BTreeMap<String, u8>,
    bound: usize,
    steps: usize,
    /// The first id met with no candidate at all, which is what the user
    /// is told when no branch works.
    first: Option<ResolveError>,
    /// The first chosen version a later requirement left out while another
    /// version met them all, told when no id was ever left without one.
    clash: Option<ResolveError>,
    /// The ids only their project folder's plugin may take.
    folder_only: &'s BTreeSet<String>,
    /// The ids a complete resolution gave to the registry although their
    /// project folder's plugin met every requirement on them.
    passed_over: BTreeSet<String>,
}

impl<'s> Search<'s> {
    fn new(
        input: &'s ResolveInput<'s>,
        targets: &'s [Target],
        early: &'s BTreeMap<String, u8>,
        bound: usize,
        folder_only: &'s BTreeSet<String>,
    ) -> Self {
        Self {
            input,
            targets,
            early,
            bound,
            steps: 0,
            first: None,
            clash: None,
            folder_only,
            passed_over: BTreeSet::new(),
        }
    }

    fn search(&mut self, chosen: &mut BTreeMap<String, Candidate>) -> Result<(), Stop> {
        self.steps += 1;
        if self.steps > self.bound {
            return Err(Stop::Abort(ResolveError::TooComplex));
        }
        // Worked out at most once per step, for every id that needs it.
        let reachable = OnceCell::new();
        for (id, candidate) in chosen.iter() {
            let requirements = self.required(chosen, id);
            if meets(&requirements, candidate.version()) {
                let settled = self.settled(chosen, id, &reachable);
                if meets(&settled, candidate.version()) {
                    continue;
                }
                // A constraint whose requirer can no longer take part.
                let mut requirements = requirements;
                requirements.extend(settled);
                self.refused(id, &requirements);
                return Err(Stop::Dead);
            }
            if self.folder(id, &requirements).is_none()
                && self.registry(id, &requirements)?.is_empty()
            {
                return Err(self.no_candidate(id, &requirements));
            }
            // Another version meets them all, which backtracking may reach.
            self.clash.get_or_insert_with(|| ResolveError::Conflict {
                id: id.clone(),
                requirements: requirements.clone(),
                reason: String::new(),
            });
            return Err(Stop::Dead);
        }
        let Some(id) = self.next(chosen) else {
            return self.complete(chosen);
        };
        let mut requirements = self.required(chosen, &id);
        // A constraint whose requirer can no longer take part holds now.
        requirements.extend(self.settled(chosen, &id, &reachable));
        // A project folder's plugin goes first, and the registry is read
        // only when that branch fails, so a folder that works needs no
        // index.
        let folder = self.folder(&id, &requirements);
        let tried_folder = folder.is_some();
        if let Some(candidate) = folder
            && self.attempt(chosen, &id, candidate)?
        {
            return Ok(());
        }
        let mut candidates = self.registry(&id, &requirements)?;
        // The other constraints are checked only on a complete
        // resolution, but the versions that meet those that apply now go
        // first, keeping their order, so the search rarely has to come
        // back for them.
        let constraints = self.constraints(chosen, &id);
        candidates.sort_by_key(|candidate| !meets(&constraints, candidate.version()));
        if candidates.is_empty() && !tried_folder {
            return Err(self.no_candidate(&id, &requirements));
        }
        for candidate in candidates {
            if self.attempt(chosen, &id, candidate)? {
                return Ok(());
            }
        }
        Err(Stop::Dead)
    }

    /// Whether `chosen`, which gives every id required a version, is a
    /// resolution: it gives no id to the registry whose project folder's
    /// plugin meets every requirement and constraint on it, and each
    /// chosen version meets the constraints on its id whose requirer is
    /// not chosen.
    fn complete(&mut self, chosen: &BTreeMap<String, Candidate>) -> Result<(), Stop> {
        let reachable = OnceCell::new();
        let passed_over: Vec<String> = chosen
            .iter()
            .filter(|(id, candidate)| {
                matches!(candidate.choice, Choice::Registry(_))
                    && self.input.local.get(*id).is_some_and(|local| {
                        // A folder plugin a constraint refuses is not
                        // passed over: the search dropped it at its step.
                        let mut requirements = self.required(chosen, id);
                        requirements.extend(self.settled(chosen, id, &reachable));
                        meets(&requirements, &local.version)
                    })
            })
            .map(|(id, _)| id.clone())
            .collect();
        if !passed_over.is_empty() {
            self.passed_over.extend(passed_over);
            return Err(Stop::Dead);
        }
        for (id, candidate) in chosen {
            let constraints = self.constraints(chosen, id);
            if meets(&constraints, candidate.version()) {
                continue;
            }
            let mut requirements = self.required(chosen, id);
            requirements.extend(constraints);
            self.refused(id, &requirements);
            return Err(Stop::Dead);
        }
        Ok(())
    }

    /// The constraints on `id` whose requirer can no longer take part in
    /// this branch ([`Self::reachable`]), so they hold whatever is chosen
    /// next: they prune at once instead of on the complete resolution.
    /// `reachable` holds [`Self::reachable`] for `chosen` once worked out.
    fn settled(
        &self,
        chosen: &BTreeMap<String, Candidate>,
        id: &str,
        reachable: &OnceCell<Option<BTreeSet<String>>>,
    ) -> Vec<(Requirer, VersionReq)> {
        let constraints = self.constraints(chosen, id);
        if constraints.is_empty() {
            return constraints;
        }
        let Some(reachable) = reachable.get_or_init(|| self.reachable(chosen)) else {
            return Vec::new();
        };
        constraints
            .into_iter()
            .filter(|(requirer, _)| match requirer {
                Requirer::Plugin { id, .. } => !reachable.contains(id),
                Requirer::Project => true,
            })
            .collect()
    }

    /// The ids that may still be chosen in this branch beside those
    /// chosen: those required and not chosen yet, and those their
    /// versions this branch can still choose may need, through the
    /// indexes held, the project folders' plugins, and the previous lock,
    /// transitively. A version is followed only when it meets what
    /// `chosen` requires of its id, which only grows along the branch.
    /// `None` when one of them has an index not fetched yet, which may
    /// need anything; no index is fetched for this.
    fn reachable(&self, chosen: &BTreeMap<String, Candidate>) -> Option<BTreeSet<String>> {
        let input = self.input;
        let mut reached: BTreeSet<String> = input
            .dependencies
            .keys()
            .chain(chosen.values().flat_map(|c| c.dependencies().keys()))
            .filter(|id| !chosen.contains_key(*id))
            .cloned()
            .collect();
        let mut queue: Vec<String> = reached.iter().cloned().collect();
        while let Some(id) = queue.pop() {
            let requirements = self.required(chosen, &id);
            let mut needs: Vec<&String> = Vec::new();
            if let Some(local) = input.local.get(&id)
                && meets(&requirements, &local.version)
            {
                needs.extend(local.dependencies.keys());
            }
            if let Some(locked) = input.previous.and_then(|p| p.plugins.get(&id))
                && meets(&requirements, &locked.version)
            {
                needs.extend(locked.dependencies.keys());
            }
            match input.indexes.get(&id) {
                Some(index) => needs.extend(
                    index
                        .versions
                        .iter()
                        .filter(|entry| meets(&requirements, &entry.version))
                        .flat_map(|entry| entry.dependencies.keys()),
                ),
                None if input.absent.contains(&id) => {}
                None => return None,
            }
            for need in needs {
                if !chosen.contains_key(need) && reached.insert(need.clone()) {
                    queue.push(need.clone());
                }
            }
        }
        Some(reached)
    }

    /// The constraints on `id` whose requirer `chosen` does not choose.
    fn constraints(
        &self,
        chosen: &BTreeMap<String, Candidate>,
        id: &str,
    ) -> Vec<(Requirer, VersionReq)> {
        self.input
            .constraints
            .get(id)
            .into_iter()
            .flatten()
            .filter(|(requirer, _)| match requirer {
                Requirer::Plugin { id, .. } => !chosen.contains_key(id),
                Requirer::Project => true,
            })
            .cloned()
            .collect()
    }

    /// Records why the version of `id` chosen does not meet
    /// `requirements`, the constraints among them, in the order the
    /// search meets it: as [`Self::first`] when no candidate meets them
    /// all, with why the version that does was refused; as
    /// [`Self::clash`] when one does, which backtracking may reach.
    fn refused(&mut self, id: &str, requirements: &Requirements) {
        let candidate = self.folder(id, requirements).is_some()
            || self.input.indexes.get(id).is_some_and(|index| {
                !choose(self.input, id, requirements, index, self.targets, &[]).is_empty()
            });
        if candidate {
            self.clash.get_or_insert_with(|| ResolveError::Conflict {
                id: id.to_owned(),
                requirements: requirements.to_vec(),
                reason: String::new(),
            });
        } else {
            let error = self.unmet(id, requirements);
            self.first.get_or_insert(error);
        }
    }

    /// Whether choosing `candidate` for `id` leads to a solution; at a dead
    /// end the choice is taken back.
    fn attempt(
        &mut self,
        chosen: &mut BTreeMap<String, Candidate>,
        id: &str,
        candidate: Candidate,
    ) -> Result<bool, Stop> {
        chosen.insert(id.to_owned(), candidate);
        match self.search(chosen) {
            Ok(()) => Ok(true),
            Err(Stop::Dead) => {
                chosen.remove(id);
                Ok(false)
            }
            Err(abort) => Err(abort),
        }
    }

    /// The project's requirement on `id`, then each chosen version's, in
    /// id order. The constraints are not among them ([`Self::complete`]).
    fn required(
        &self,
        chosen: &BTreeMap<String, Candidate>,
        id: &str,
    ) -> Vec<(Requirer, VersionReq)> {
        let project = self
            .input
            .dependencies
            .get(id)
            .map(|requirement| (Requirer::Project, requirement.clone()));
        let plugins = chosen.iter().filter_map(|(other, candidate)| {
            let requirement = candidate.dependencies().get(id)?;
            let requirer = Requirer::Plugin {
                id: other.clone(),
                version: candidate.version().clone(),
            };
            Some((requirer, requirement.clone()))
        });
        project.into_iter().chain(plugins).collect()
    }

    /// The id something requires that has no version yet: the earliest
    /// ([`early_ids`]), then the smallest.
    fn next(&self, chosen: &BTreeMap<String, Candidate>) -> Option<String> {
        let needed = chosen
            .values()
            .flat_map(|candidate| candidate.dependencies().keys());
        self.input
            .dependencies
            .keys()
            .chain(needed)
            .filter(|id| !chosen.contains_key(*id))
            .min_by_key(|id| (self.early.get(*id).copied().unwrap_or(u8::MAX), *id))
            .cloned()
    }

    /// The project folder's plugin for `id`, when it meets `requirements`.
    fn folder(&self, id: &str, requirements: &Requirements) -> Option<Candidate> {
        let local = self
            .input
            .local
            .get(id)
            .filter(|local| meets(requirements, &local.version))?;
        Some(Candidate {
            choice: Choice::Local(LocalPlugin {
                dependencies: local.dependencies.clone(),
                path: local.path.clone(),
                version: local.version.clone(),
                other: Default::default(),
            }),
            warnings: Vec::new(),
        })
    }

    /// The registry's versions `id` can take within `requirements`, best
    /// first: the kept or preferred version, then the others as [`choose`]
    /// orders them.
    fn registry(&mut self, id: &str, requirements: &Requirements) -> Result<Vec<Candidate>, Stop> {
        let input = self.input;
        if self.folder_only.contains(id) {
            return Ok(Vec::new());
        }
        let Some(index) = input.indexes.get(id) else {
            return if input.local.contains_key(id) {
                // A project folder has the id, so the index is fetched
                // only now that the folder's plugin does not do.
                if input.absent.contains(id) {
                    Ok(Vec::new())
                } else {
                    Err(Stop::Abort(ResolveError::IndexNeeded(id.to_owned())))
                }
            } else if input.dependencies.contains_key(id) {
                Err(Stop::Abort(ResolveError::NotInIndex(id.to_owned())))
            } else if input.absent.contains(id) {
                Err(self.dead(ResolveError::NotFound {
                    id: id.to_owned(),
                    needed_by: requirements.iter().map(|(r, _)| r.clone()).collect(),
                }))
            } else {
                Err(Stop::Abort(ResolveError::IndexNeeded(id.to_owned())))
            };
        };
        if index.kind.is_media()
            && let Some((requirer, _)) = requirements
                .iter()
                .find(|(requirer, _)| matches!(requirer, Requirer::Plugin { .. }))
        {
            return Err(self.dead(ResolveError::MediaDependency {
                id: id.to_owned(),
                needed_by: requirer.to_string(),
            }));
        }

        let mut rejected = Vec::new();
        let kept = keep(input, id, requirements, index, &mut rejected);
        let mut candidates = choose(input, id, requirements, index, self.targets, &rejected);
        let first = match kept {
            Some(kept) => Some(kept),
            None => input.prefer.get(id).and_then(|preferred| {
                let at = candidates.iter().position(|c| c.version() == preferred)?;
                Some(candidates.remove(at))
            }),
        };
        if let Some(first) = first {
            candidates.retain(|c| c.version() != first.version());
            candidates.insert(0, first);
        }
        Ok(candidates)
    }

    /// `id` has no candidate within `requirements`. When the project's
    /// requirement is the only one, no other choice changes that, so the
    /// search stops at once; otherwise backtracking may lift a requirement.
    fn no_candidate(&mut self, id: &str, requirements: &Requirements) -> Stop {
        let error = self.unmet(id, requirements);
        if let [(Requirer::Project, _)] = requirements {
            return Stop::Abort(error);
        }
        self.dead(error)
    }

    /// Records `error` when it is the first id met with no candidate.
    fn dead(&mut self, error: ResolveError) -> Stop {
        self.first.get_or_insert(error);
        Stop::Dead
    }

    /// Why no version of `id` meets `requirements`: the project's alone
    /// says so as it always has, several name each one.
    fn unmet(&self, id: &str, requirements: &Requirements) -> ResolveError {
        let index = self.input.indexes.get(id);
        if let ([(Requirer::Project, requirement)], Some(index)) = (requirements, index) {
            return ResolveError::NoVersion {
                id: id.to_owned(),
                requirement: requirement.clone(),
                reason: refusal(self.input, id, requirement, index),
            };
        }
        let reason = index
            .and_then(|index| {
                let newest = index
                    .versions
                    .iter()
                    .filter(|v| meets(requirements, &v.version))
                    .max_by(|a, b| a.version.cmp(&b.version))?;
                Some(refusal(self.input, id, &exactly(&newest.version), index))
            })
            .unwrap_or_default();
        ResolveError::Conflict {
            id: id.to_owned(),
            requirements: requirements.to_vec(),
            reason,
        }
    }
}

/// The requirement only `version` meets.
fn exactly(version: &Version) -> VersionReq {
    VersionReq {
        comparators: vec![Comparator {
            op: Op::Exact,
            major: version.major,
            minor: Some(version.minor),
            patch: Some(version.patch),
            pre: version.pre.clone(),
        }],
    }
}

fn deprecation(index: &Index, id: &str, entry: &VersionEntry) -> Option<ResolveWarning> {
    index
        .deprecation(entry)
        .map(|d| ResolveWarning::Deprecated {
            id: id.to_owned(),
            version: entry.version.clone(),
            message: d.message.clone(),
            replacement: d.replacement.clone(),
        })
}

/// The previous entry, when nothing asks for it to move and it still holds.
/// Why an entry that is not kept was dropped goes to `rejected`.
fn keep(
    input: &ResolveInput,
    id: &str,
    requirements: &Requirements,
    index: &Index,
    rejected: &mut Vec<ResolveWarning>,
) -> Option<Candidate> {
    if input.update.names(id) {
        return None;
    }
    let previous = input.previous?;
    let locked = previous.plugins.get(id)?;
    if !meets(requirements, &locked.version)
        || !celesta_range_includes(&locked.celesta, input.celesta)
    {
        return None;
    }
    if let Some(advisory) = blocking(input, id, &locked.version) {
        rejected.push(ResolveWarning::LockedBlocked {
            id: id.to_owned(),
            version: locked.version.clone(),
            advisory,
        });
        return None;
    }
    let entry = index.versions.iter().find(|v| v.version == locked.version);
    if let Some(entry) = entry.filter(|entry| entry.withdrawn) {
        rejected.push(ResolveWarning::LockedWithdrawn {
            id: id.to_owned(),
            version: entry.version.clone(),
        });
        return None;
    }
    // A target the lock did not know yet may have a build by now. Media
    // plugins ignore the targets, so they are kept.
    let media = index.kind.is_media();
    let new_target = !media
        && !locked.targets.contains_key(&Target::ANY)
        && input
            .targets
            .iter()
            .any(|t| !previous.targets.contains(t) && !locked.targets.contains_key(t));
    if new_target {
        return None;
    }
    let mut warnings = Vec::new();
    if let Some(entry) = entry.filter(|entry| entry.yanked) {
        warnings.push(ResolveWarning::LockedYanked {
            id: id.to_owned(),
            version: entry.version.clone(),
        });
    }
    let mut locked = locked.clone();
    if let Some(entry) = entry {
        // What a version needs is the index's to say; a lock written
        // before dependencies were known names none.
        locked.dependencies = entry.dependencies.clone();
        warnings.extend(deprecation(index, id, entry));
    }
    Some(Candidate {
        choice: Choice::Registry(locked),
        warnings,
    })
}

/// The id of the advisory that blocks `version`, if any.
fn blocking(input: &ResolveInput, id: &str, version: &Version) -> Option<String> {
    input
        .advisories
        .and_then(|list| list.blocking(id, version))
        .map(|advisory| advisory.id.clone())
}

fn blocked(input: &ResolveInput, id: &str, version: &Version) -> bool {
    blocking(input, id, version).is_some()
}

/// The index's versions that meet every requirement and can be locked,
/// best first: newest first among those with a build for every target
/// (any version of a media plugin), then newest first among those with one
/// for the host, which warn of the targets they miss. Each carries
/// `rejected`, why the previous entry was not kept.
fn choose(
    input: &ResolveInput,
    id: &str,
    requirements: &Requirements,
    index: &Index,
    targets: &[Target],
    rejected: &[ResolveWarning],
) -> Vec<Candidate> {
    let mut versions: Vec<&VersionEntry> = index
        .versions
        .iter()
        .filter(|v| {
            meets(requirements, &v.version)
                && !v.yanked
                && !v.withdrawn
                && !blocked(input, id, &v.version)
                && celesta_range_includes(&v.celesta, input.celesta)
        })
        .collect();
    versions.sort_by(|a, b| b.version.cmp(&a.version));

    let covers = |v: &VersionEntry, target: &Target| {
        v.targets.contains_key(target) || v.targets.contains_key(&Target::ANY)
    };
    let media = index.kind.is_media();
    let (full, partial): (Vec<_>, Vec<_>) = versions
        .into_iter()
        .partition(|v| media || targets.iter().all(|t| covers(v, t)));
    let partial = partial.into_iter().filter(|v| covers(v, input.host));

    full.into_iter()
        .map(|entry| (entry, Vec::new()))
        .chain(partial.map(|entry| {
            let missing = targets
                .iter()
                .filter(|t| !covers(entry, t))
                .cloned()
                .collect();
            (entry, missing)
        }))
        .map(|(entry, missing): (&VersionEntry, Vec<Target>)| {
            let mut warnings = rejected.to_vec();
            if !missing.is_empty() {
                warnings.push(ResolveWarning::MissingTargets {
                    id: id.to_owned(),
                    version: entry.version.clone(),
                    targets: missing,
                });
            }
            warnings.extend(deprecation(index, id, entry));
            Candidate {
                choice: Choice::Registry(locked_entry(input, entry)),
                warnings,
            }
        })
        .collect()
}

/// The lock entry for `entry`.
fn locked_entry(input: &ResolveInput, entry: &VersionEntry) -> LockedPlugin {
    LockedPlugin {
        dependencies: entry.dependencies.clone(),
        celesta: entry.celesta.clone(),
        registry: input.registry.to_owned(),
        targets: entry
            .targets
            .iter()
            .map(|(target, artifact)| {
                (
                    target.clone(),
                    LockedArtifact {
                        sha256: artifact.sha256,
                        tree_hash: artifact.tree_hash,
                    },
                )
            })
            .collect(),
        version: entry.version.clone(),
        other: Default::default(),
    }
}

/// The newest pre-release that `requirement` would match if it named a
/// pre-release: with Cargo's semantics `*` or `^2` match none, so a plugin
/// published only as pre-releases needs its version asked for.
fn newest_pre_release<'a>(requirement: &VersionReq, index: &'a Index) -> Option<&'a Version> {
    index
        .versions
        .iter()
        .map(|v| &v.version)
        .filter(|v| {
            !v.pre.is_empty() && requirement.matches(&Version::new(v.major, v.minor, v.patch))
        })
        .max()
}

/// Why the newest version matching the requirement was refused.
fn refusal(input: &ResolveInput, id: &str, requirement: &VersionReq, index: &Index) -> String {
    let newest = index
        .versions
        .iter()
        .filter(|v| requirement.matches(&v.version))
        .max_by(|a, b| a.version.cmp(&b.version));
    let Some(v) = newest else {
        return match newest_pre_release(requirement, index) {
            Some(pre) => format!("only pre-releases match; ask for {id}@{pre}"),
            None => "no version matches".to_owned(),
        };
    };
    if v.yanked {
        "yanked".to_owned()
    } else if v.withdrawn {
        "withdrawn".to_owned()
    } else if let Some(advisory) = input.advisories.and_then(|l| l.blocking(id, &v.version)) {
        format!("blocked by {}", advisory.id)
    } else if !celesta_range_includes(&v.celesta, input.celesta) {
        format!("works with Celesta {}, not {}", v.celesta, input.celesta)
    } else {
        format!("no build for {}", input.host.as_str())
    }
}
