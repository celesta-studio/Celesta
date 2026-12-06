//! Copying the Agent Skills of a project's locked plugins into the project's
//! agent folders (`.claude/skills`, `.agents/skills`), and reporting how
//! those copies compare with what the plugins ship.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use semver::Version;

use celesta_registry_format::is_os_junk_name;

use crate::project::agent_skills_enabled;
use crate::skills::{
    PluginSkill, ProjectSkills, SKILL_MARKER, SKILL_TARGETS, SkillMarker, is_skill_name, skill_hash,
};

/// The name prefix of the folder a copy is written to before it is renamed
/// into place. Not a skill name, so agents do not load it as a skill.
const TEMP_PREFIX: &str = ".celesta-tmp-";

/// Why a sync runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncMode {
    /// After a plugin command: writes only into targets whose parent folder
    /// exists, and not at all when `celesta.config.json` says
    /// `"agentSkills": false`.
    Automatic,
    /// `celesta skills sync`: also creates `.claude/skills` when neither
    /// `.claude/` nor `.agents/` exists.
    Explicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncOptions {
    pub mode: SyncMode,
    /// Replace or delete copies that were changed after Celesta wrote them.
    pub force: bool,
    /// Report the changes without writing anything.
    pub dry_run: bool,
}

/// One change a sync made (or, in a dry run, would make).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillChange {
    Added {
        target: String,
        name: String,
        plugin: String,
        version: Version,
    },
    Updated {
        target: String,
        name: String,
        plugin: String,
        version: Version,
    },
    Removed {
        target: String,
        name: String,
    },
}

impl fmt::Display for SkillChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkillChange::Added {
                target,
                name,
                plugin,
                version,
            } => write!(f, "added {name} ({plugin} {version}) to {target}"),
            SkillChange::Updated {
                target,
                name,
                plugin,
                version,
            } => write!(f, "updated {name} ({plugin} {version}) in {target}"),
            SkillChange::Removed { target, name } => write!(f, "removed {name} from {target}"),
        }
    }
}

/// What a sync did: its changes, and the warnings to print (those of the
/// [`ProjectSkills`] first).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub changes: Vec<SkillChange>,
    pub warnings: Vec<String>,
}

/// Copies `skills.wanted` into `root`'s agent folders and deletes the copies
/// no plugin wants any more.
///
/// Only folders named like a skill are looked at. A folder without a valid
/// marker is never written or deleted; a copy changed after Celesta wrote it
/// is kept with a warning unless `options.force`; a copy whose plugin is in
/// `skills.kept` is left exactly as it is. Each copy is written to a
/// temporary folder that is renamed into place, and temporary folders an
/// interrupted sync left are removed first. A target reached twice through a
/// symbolic link is synced once, under its first name; one that leads
/// outside the project is skipped with a warning.
pub fn sync_skills(
    root: &Path,
    skills: &ProjectSkills,
    options: SyncOptions,
) -> io::Result<SyncReport> {
    let automatic = options.mode == SyncMode::Automatic;
    if automatic && !agent_skills_enabled(root) {
        return Ok(SyncReport::default());
    }
    let Targets { targets, outside } = targets(root, !automatic);
    if targets.is_empty() && outside.is_empty() {
        return Ok(SyncReport::default());
    }
    let hashes = skills
        .wanted
        .iter()
        .map(|skill| skill_hash(&skill.dir).map_err(io::Error::other))
        .collect::<io::Result<Vec<_>>>()?;

    let mut report = SyncReport {
        changes: Vec::new(),
        warnings: skills.warnings.clone(),
    };
    report.warnings.extend(outside);
    for target in &targets {
        sync_target(target, skills, &hashes, options, &mut report)?;
    }
    Ok(report)
}

/// A folder skills are copied into: its name as written in
/// [`SKILL_TARGETS`] and its path.
struct Target {
    text: &'static str,
    dir: PathBuf,
}

/// The targets to sync, and a warning for each that leads outside the
/// project.
struct Targets {
    targets: Vec<Target>,
    outside: Vec<String>,
}

/// The targets whose parent folder exists, each distinct folder once; with
/// `create` and none, `.claude/skills`. A target is used only when its
/// canonical path (or, when it does not exist yet, its parent's, which is
/// where it would be created) is inside the project's: a `.claude` or
/// `.agents/skills` that is a symbolic link out of the project (to the
/// user's own `~/.claude`) is skipped with a warning, so a sync never writes
/// or deletes there. A target that exists but cannot be canonicalized (a
/// dangling link) is skipped.
fn targets(root: &Path, create: bool) -> Targets {
    let mut seen = BTreeSet::new();
    let mut out = Targets {
        targets: Vec::new(),
        outside: Vec::new(),
    };
    let Ok(project) = fs::canonicalize(root) else {
        return out;
    };
    for text in SKILL_TARGETS {
        let dir = root.join(text);
        let (Some(parent), Some(leaf)) = (dir.parent(), dir.file_name()) else {
            continue;
        };
        if !parent.is_dir() {
            continue;
        }
        let canonical = match fs::canonicalize(&dir) {
            Ok(canonical) => Ok(canonical),
            Err(_) if fs::symlink_metadata(&dir).is_err() => {
                fs::canonicalize(parent).map(|parent| parent.join(leaf))
            }
            Err(e) => Err(e),
        };
        let Ok(canonical) = canonical else {
            continue;
        };
        if !canonical.starts_with(&project) {
            out.outside
                .push(format!("{text} leads outside the project; skipped"));
            continue;
        }
        if seen.insert(canonical) {
            out.targets.push(Target { text, dir });
        }
    }
    // `.claude` itself is checked above when it exists, so the folder this
    // creates is the project's.
    if out.targets.is_empty() && out.outside.is_empty() && create {
        out.targets.push(Target {
            text: SKILL_TARGETS[0],
            dir: root.join(SKILL_TARGETS[0]),
        });
    }
    out
}

/// A folder in a target named like a skill.
enum Existing {
    /// No valid marker, a marker naming another folder (a user's copy of a
    /// skill folder), or not a real folder: never Celesta's to touch.
    Foreign,
    /// A copy Celesta wrote; `modified` when its files no longer hash to
    /// the marker's hash.
    Marked { marker: SkillMarker, modified: bool },
}

/// The folders in `dir` named like a skill, by name; none when `dir` does
/// not exist. An entry whose name is a skill name only in lowercase
/// (`Chart-Help`) is the same folder on a case-insensitive file system, so
/// it takes that name as [`Existing::Foreign`] unless the exact name is
/// there too.
fn existing(dir: &Path) -> io::Result<BTreeMap<String, Existing>> {
    let mut out = BTreeMap::new();
    let mut variants = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !is_skill_name(&name) {
            let lower = name.to_ascii_lowercase();
            if is_skill_name(&lower) {
                variants.push(lower);
            }
            continue;
        }
        let path = entry.path();
        // `file_type` does not follow a symbolic link: a linked folder is
        // not a copy Celesta wrote.
        let marker = if entry.file_type()?.is_dir() {
            SkillMarker::read(&path)
        } else {
            None
        };
        let state = match marker {
            Some(marker) => {
                let modified = skill_hash(&path).map_err(io::Error::other)? != marker.hash;
                Existing::Marked { marker, modified }
            }
            None => Existing::Foreign,
        };
        out.insert(name, state);
    }
    for name in variants {
        out.entry(name).or_insert(Existing::Foreign);
    }
    Ok(out)
}

/// Whether a copy recorded by `marker` is not `skill`, whose files hash to
/// `hash`.
fn differs(marker: &SkillMarker, skill: &PluginSkill, hash: &str) -> bool {
    marker.plugin != skill.plugin || marker.version != skill.version || marker.hash != hash
}

fn sync_target(
    target: &Target,
    skills: &ProjectSkills,
    hashes: &[String],
    options: SyncOptions,
    report: &mut SyncReport,
) -> io::Result<()> {
    if !options.dry_run {
        remove_temporaries(target, report)?;
    }
    let existing = existing(&target.dir)?;
    let text = target.text;
    let changed = |name: &str, action: &str| {
        format!(
            "{text}/{name} was changed after Celesta wrote it; skipped (use --force to {action} it)"
        )
    };
    let not_ours =
        |name: &str| format!("{text}/{name} exists and was not written by Celesta; skipped");

    for (skill, hash) in skills.wanted.iter().zip(hashes) {
        let name = &skill.info.name;
        let update = match existing.get(name) {
            // Something the listing did not show is at the destination.
            None if fs::symlink_metadata(target.dir.join(name)).is_ok() => {
                report.warnings.push(not_ours(name));
                continue;
            }
            None => false,
            Some(Existing::Foreign) => {
                report.warnings.push(not_ours(name));
                continue;
            }
            Some(Existing::Marked { marker, .. }) if skills.kept.contains(&marker.plugin) => {
                report.warnings.push(format!(
                    "{text}/{name} belongs to {}, whose skills were left as they are; skipped",
                    marker.plugin
                ));
                continue;
            }
            Some(Existing::Marked { modified: true, .. }) if !options.force => {
                report.warnings.push(changed(name, "replace"));
                continue;
            }
            Some(Existing::Marked { marker, modified }) => {
                if !modified && !differs(marker, skill, hash) {
                    continue;
                }
                true
            }
        };
        if !options.dry_run && !write_copy(&target.dir, skill, update)? {
            report.warnings.push(not_ours(name));
            continue;
        }
        let (target, name, plugin, version) = (
            text.to_string(),
            name.clone(),
            skill.plugin.clone(),
            skill.version.clone(),
        );
        report.changes.push(if update {
            SkillChange::Updated {
                target,
                name,
                plugin,
                version,
            }
        } else {
            SkillChange::Added {
                target,
                name,
                plugin,
                version,
            }
        });
    }

    let wanted: BTreeSet<&str> = skills.wanted.iter().map(|s| s.info.name.as_str()).collect();
    for (name, state) in &existing {
        let Existing::Marked { marker, modified } = state else {
            continue;
        };
        if wanted.contains(name.as_str()) || skills.kept.contains(&marker.plugin) {
            continue;
        }
        if *modified && !options.force {
            report.warnings.push(changed(name, "remove"));
            continue;
        }
        if !options.dry_run {
            remove_copy(&target.dir, name)?;
        }
        report.changes.push(SkillChange::Removed {
            target: text.to_string(),
            name: name.clone(),
        });
    }
    Ok(())
}

/// Removes the temporary folders (and files) an interrupted sync left in
/// `target`. One that cannot be removed is a warning, not a failure: it is
/// not a skill, so it keeps no copy from being synced.
fn remove_temporaries(target: &Target, report: &mut SyncReport) -> io::Result<()> {
    let entries = match fs::read_dir(&target.dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(TEMP_PREFIX) {
            continue;
        }
        let removed = entry
            .file_type()
            .and_then(|ty| remove_entry(&entry.path(), ty.is_dir()));
        if let Err(error) = removed {
            report
                .warnings
                .push(format!("could not remove {}/{name}: {error}", target.text));
        }
    }
    Ok(())
}

/// Removes a real folder with its contents, or a file or symbolic link
/// without following it.
fn remove_entry(path: &Path, is_dir: bool) -> io::Result<()> {
    if is_dir {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Removes whatever is at `path`, if anything, without following a link.
fn clear(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => remove_entry(path, meta.is_dir()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Where a copy being replaced or removed is moved before it is deleted, so
/// a deletion that stops halfway leaves only a temporary folder.
fn old_path(target: &Path, name: &str) -> PathBuf {
    target.join(format!("{TEMP_PREFIX}old-{name}"))
}

/// Removes the copy `<target>/<name>`: renamed out of place, then deleted.
fn remove_copy(target: &Path, name: &str) -> io::Result<()> {
    let old = old_path(target, name);
    clear(&old)?;
    fs::rename(target.join(name), &old)?;
    fs::remove_dir_all(&old)
}

/// Writes `skill` into `target` as `<target>/<name>`: copied with its marker
/// into a temporary folder that is renamed into place. With `replace`, the
/// old copy (one the plan found marked) is renamed out of the way first and
/// deleted afterwards. Without it, nothing at the destination is ever
/// removed: when something is there, nothing is written and the result is
/// `false`.
fn write_copy(target: &Path, skill: &PluginSkill, replace: bool) -> io::Result<bool> {
    fs::create_dir_all(target)?;
    let name = &skill.info.name;
    let dest = target.join(name);
    if !replace && fs::symlink_metadata(&dest).is_ok() {
        return Ok(false);
    }
    let temp = target.join(format!("{TEMP_PREFIX}{name}"));
    clear(&temp)?;
    let written = copy_tree(&skill.dir, &temp, true).and_then(|()| {
        let hash = skill_hash(&temp).map_err(io::Error::other)?;
        SkillMarker {
            plugin: skill.plugin.clone(),
            version: skill.version.clone(),
            hash,
            name: name.clone(),
        }
        .write(&temp)
    });
    if let Err(e) = written {
        let _ = fs::remove_dir_all(&temp);
        return Err(e);
    }
    if !replace {
        fs::rename(&temp, &dest)?;
        return Ok(true);
    }
    let old = old_path(target, name);
    let moved = clear(&old).and_then(|()| fs::rename(&dest, &old));
    if let Err(e) = moved {
        let _ = fs::remove_dir_all(&temp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&temp, &dest) {
        let _ = fs::rename(&old, &dest);
        return Err(e);
    }
    fs::remove_dir_all(&old)?;
    Ok(true)
}

/// Copies the files and folders of `from` into a new folder `to`, skipping
/// symbolic links, OS junk files and, at the top, a marker.
fn copy_tree(from: &Path, to: &Path, top: bool) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if is_os_junk_name(&text) || (top && text == SKILL_MARKER) {
            continue;
        }
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_tree(&entry.path(), &to.join(&name), false)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// How a target's copy of a wanted skill compares with the plugin's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillState {
    /// The copy is the plugin's current skill.
    Current,
    /// The copy is unchanged but from another version or content.
    Outdated,
    /// The copy was changed after Celesta wrote it.
    Modified,
    /// There is no copy.
    NotSynced,
    /// The name is taken by a folder Celesta does not manage.
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillStatus {
    pub target: String,
    pub name: String,
    pub plugin: String,
    pub version: Version,
    pub state: SkillState,
}

/// What [`list_skills`] found: each skill's state in each target, and a
/// warning for each target that leads outside the project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillList {
    pub statuses: Vec<SkillStatus>,
    pub warnings: Vec<String>,
}

/// The state of each wanted skill in each target whose parent folder
/// exists, skill by skill; with no such target, in `.claude/skills` (where
/// `celesta skills sync` would write), so each skill is
/// [`SkillState::NotSynced`]. A target that cannot be read is left out, and
/// one that leads outside the project is left out with a warning.
pub fn list_skills(root: &Path, skills: &ProjectSkills) -> SkillList {
    let Targets { targets, outside } = targets(root, true);
    let targets: Vec<_> = targets
        .into_iter()
        .filter_map(|target| Some((target.text, existing(&target.dir).ok()?)))
        .collect();
    let mut out = Vec::new();
    for skill in &skills.wanted {
        let hash = skill_hash(&skill.dir).ok();
        for (text, existing) in &targets {
            let state = match existing.get(&skill.info.name) {
                None => SkillState::NotSynced,
                Some(Existing::Foreign) => SkillState::Skipped,
                Some(Existing::Marked { marker, .. }) if skills.kept.contains(&marker.plugin) => {
                    SkillState::Skipped
                }
                Some(Existing::Marked { modified: true, .. }) => SkillState::Modified,
                Some(Existing::Marked { marker, .. }) => match &hash {
                    Some(hash) if !differs(marker, skill, hash) => SkillState::Current,
                    _ => SkillState::Outdated,
                },
            };
            out.push(SkillStatus {
                target: text.to_string(),
                name: skill.info.name.clone(),
                plugin: skill.plugin.clone(),
                version: skill.version.clone(),
                state,
            });
        }
    }
    SkillList {
        statuses: out,
        warnings: outside,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::PROJECT_CONFIG;
    use crate::skills::{PluginSkill, SKILL_MARKER, SkillMarker, read_skill, skill_hash};

    const AUTO: SyncOptions = SyncOptions {
        mode: SyncMode::Automatic,
        force: false,
        dry_run: false,
    };
    const EXPLICIT: SyncOptions = SyncOptions {
        mode: SyncMode::Explicit,
        force: false,
        dry_run: false,
    };
    const FORCE: SyncOptions = SyncOptions {
        mode: SyncMode::Automatic,
        force: true,
        dry_run: false,
    };

    struct Fixture {
        _temp: tempfile::TempDir,
        root: PathBuf,
        plugins: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("project");
            let plugins = temp.path().join("plugins");
            fs::create_dir_all(&root).unwrap();
            Fixture {
                _temp: temp,
                root,
                plugins,
            }
        }

        /// A skill `name` of `plugin` `version` whose SKILL.md ends in `body`.
        fn skill(&self, plugin: &str, version: &str, name: &str, body: &str) -> PluginSkill {
            let dir = self.plugins.join(plugin).join(version).join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: About {name}\n---\n{body}"),
            )
            .unwrap();
            PluginSkill {
                plugin: plugin.into(),
                version: version.parse().unwrap(),
                info: read_skill(&dir).unwrap(),
                dir,
            }
        }

        fn mkdir(&self, path: &str) {
            fs::create_dir_all(self.root.join(path)).unwrap();
        }

        fn path(&self, path: &str) -> PathBuf {
            self.root.join(path)
        }

        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.root.join(path)).unwrap()
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    fn wanted(skills: &[&PluginSkill]) -> ProjectSkills {
        ProjectSkills {
            wanted: skills.iter().map(|s| (*s).clone()).collect(),
            ..ProjectSkills::default()
        }
    }

    fn lines(report: &SyncReport) -> Vec<String> {
        report.changes.iter().map(ToString::to_string).collect()
    }

    const NOT_OURS: &str =
        ".claude/skills/chart-help exists and was not written by Celesta; skipped";
    const CHANGED: &str = ".claude/skills/chart-help was changed after Celesta wrote it; skipped (use --force to replace it)";
    const CHANGED_UNWANTED: &str = ".claude/skills/chart-help was changed after Celesta wrote it; skipped (use --force to remove it)";

    #[test]
    fn automatic_writes_nothing_without_agent_folders() {
        let f = Fixture::new();
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let report = sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert!(!f.path(".claude").exists());
        assert!(!f.path(".agents").exists());
    }

    #[test]
    fn explicit_creates_claude_skills() {
        let f = Fixture::new();
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let report = sync_skills(&f.root, &wanted(&[&s]), EXPLICIT).unwrap();
        assert_eq!(
            lines(&report),
            ["added chart-help (acme.charts 1.0.0) to .claude/skills"]
        );
        assert!(
            f.read(".claude/skills/chart-help/SKILL.md")
                .ends_with("body")
        );
        assert!(!f.path(".agents").exists());
    }

    #[test]
    fn writes_into_both_existing_targets() {
        let f = Fixture::new();
        f.mkdir(".claude");
        f.mkdir(".agents");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let report = sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        assert_eq!(
            lines(&report),
            [
                "added chart-help (acme.charts 1.0.0) to .claude/skills",
                "added chart-help (acme.charts 1.0.0) to .agents/skills",
            ]
        );
        assert!(f.path(".claude/skills/chart-help/SKILL.md").is_file());
        assert!(f.path(".agents/skills/chart-help/SKILL.md").is_file());
    }

    #[test]
    fn copies_carry_a_marker_with_the_hash() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        fs::create_dir(s.dir.join("references")).unwrap();
        fs::write(s.dir.join("references/a.md"), "reference").unwrap();
        fs::write(s.dir.join(".DS_Store"), "junk").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(s.dir.join("references/a.md"), s.dir.join("link.md")).unwrap();

        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        let copy = f.path(".claude/skills/chart-help");
        assert_eq!(
            f.read(".claude/skills/chart-help/references/a.md"),
            "reference"
        );
        assert!(!copy.join(".DS_Store").exists());
        assert!(fs::symlink_metadata(copy.join("link.md")).is_err());
        let marker = SkillMarker::read(&copy).unwrap();
        assert_eq!(
            marker,
            SkillMarker {
                plugin: "acme.charts".into(),
                version: Version::new(1, 0, 0),
                hash: skill_hash(&s.dir).unwrap(),
                name: "chart-help".into(),
            }
        );
        assert_eq!(skill_hash(&copy).unwrap(), marker.hash);
        // No temporary folder is left behind.
        let names: Vec<_> = fs::read_dir(f.path(".claude/skills"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["chart-help"]);
    }

    #[test]
    fn unchanged_copies_are_left_alone() {
        let f = Fixture::new();
        f.mkdir(".claude");
        f.mkdir(".agents");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let skills = wanted(&[&s]);
        assert_eq!(
            sync_skills(&f.root, &skills, AUTO).unwrap().changes.len(),
            2
        );
        assert_eq!(
            sync_skills(&f.root, &skills, AUTO).unwrap(),
            SyncReport::default()
        );
    }

    #[test]
    fn a_new_version_updates_the_copy() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        sync_skills(&f.root, &wanted(&[&v1]), AUTO).unwrap();

        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        let report = sync_skills(&f.root, &wanted(&[&v2]), AUTO).unwrap();
        assert_eq!(
            lines(&report),
            ["updated chart-help (acme.charts 1.1.0) in .claude/skills"]
        );
        assert!(
            f.read(".claude/skills/chart-help/SKILL.md")
                .ends_with("new")
        );
        let marker = SkillMarker::read(&f.path(".claude/skills/chart-help")).unwrap();
        assert_eq!(marker.version, Version::new(1, 1, 0));

        // A new version with the same files is still recorded.
        let v3 = f.skill("acme.charts", "1.2.0", "chart-help", "new");
        let report = sync_skills(&f.root, &wanted(&[&v3]), AUTO).unwrap();
        assert_eq!(
            lines(&report),
            ["updated chart-help (acme.charts 1.2.0) in .claude/skills"]
        );
    }

    #[test]
    fn a_removed_plugin_s_copy_is_deleted() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let a = f.skill("acme.charts", "1.0.0", "chart-help", "a");
        let b = f.skill("acme.charts", "1.0.0", "chart-style", "b");
        sync_skills(&f.root, &wanted(&[&a, &b]), AUTO).unwrap();

        // A newer version drops a skill.
        let a2 = f.skill("acme.charts", "2.0.0", "chart-help", "a");
        let report = sync_skills(&f.root, &wanted(&[&a2]), AUTO).unwrap();
        assert_eq!(
            lines(&report),
            [
                "updated chart-help (acme.charts 2.0.0) in .claude/skills",
                "removed chart-style from .claude/skills",
            ]
        );
        assert!(!f.path(".claude/skills/chart-style").exists());

        // The plugin leaves the lock.
        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert_eq!(lines(&report), ["removed chart-help from .claude/skills"]);
        assert!(!f.path(".claude/skills/chart-help").exists());
        assert!(f.path(".claude/skills").is_dir());
    }

    #[test]
    fn kept_plugins_keep_their_copies() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        let before = fs::read(f.path(".claude/skills/chart-help/.celesta-skill.json")).unwrap();

        let warning = "acme.charts 1.0.0 is not downloaded; its skills were left as they are";
        let kept = ProjectSkills {
            kept: ["acme.charts".to_string()].into(),
            warnings: vec![warning.into()],
            ..ProjectSkills::default()
        };
        let report = sync_skills(&f.root, &kept, FORCE).unwrap();
        assert!(report.changes.is_empty());
        assert_eq!(report.warnings, [warning]);

        // Even edited, and even when another plugin offers the name.
        f.write(".claude/skills/chart-help/SKILL.md", "edited");
        let other = f.skill("other.plugin", "1.0.0", "chart-help", "other");
        let both = ProjectSkills {
            wanted: vec![other],
            ..kept.clone()
        };
        for options in [AUTO, FORCE] {
            let report = sync_skills(&f.root, &both, options).unwrap();
            assert!(report.changes.is_empty(), "{report:?}");
            assert_eq!(report.warnings[0], warning);
        }
        assert_eq!(f.read(".claude/skills/chart-help/SKILL.md"), "edited");
        assert_eq!(
            fs::read(f.path(".claude/skills/chart-help/.celesta-skill.json")).unwrap(),
            before
        );
    }

    #[test]
    fn an_unmarked_folder_is_never_touched() {
        let f = Fixture::new();
        f.write(".claude/skills/chart-help/SKILL.md", "mine");
        f.write(".claude/skills/own-skill/SKILL.md", "mine too");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        for options in [AUTO, FORCE] {
            let report = sync_skills(&f.root, &wanted(&[&s]), options).unwrap();
            assert!(report.changes.is_empty());
            assert_eq!(report.warnings, [NOT_OURS]);
        }
        assert_eq!(f.read(".claude/skills/chart-help/SKILL.md"), "mine");
        assert_eq!(f.read(".claude/skills/own-skill/SKILL.md"), "mine too");
    }

    #[test]
    fn a_folder_without_a_skill_name_is_ignored() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        // A marked, unmodified copy under a name that is not a skill name.
        fs::rename(
            f.path(".claude/skills/chart-help"),
            f.path(".claude/skills/Chart_Help"),
        )
        .unwrap();
        let report = sync_skills(&f.root, &ProjectSkills::default(), FORCE).unwrap();
        assert_eq!(report, SyncReport::default());
        assert!(f.path(".claude/skills/Chart_Help/SKILL.md").is_file());
    }

    #[test]
    fn an_edited_copy_is_kept_without_force() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        sync_skills(&f.root, &wanted(&[&v1]), AUTO).unwrap();
        f.write(".claude/skills/chart-help/SKILL.md", "edited");

        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        for skills in [wanted(&[&v1]), wanted(&[&v2])] {
            let report = sync_skills(&f.root, &skills, AUTO).unwrap();
            assert!(report.changes.is_empty());
            assert_eq!(report.warnings, [CHANGED]);
        }
        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert!(report.changes.is_empty());
        assert_eq!(report.warnings, [CHANGED_UNWANTED]);
        assert_eq!(f.read(".claude/skills/chart-help/SKILL.md"), "edited");
    }

    #[test]
    fn a_differently_cased_folder_is_not_replaced() {
        // On a case-insensitive file system (macOS, Windows) `Chart-Help`
        // is the folder `chart-help` would be written to; on any file
        // system the name counts as taken.
        let f = Fixture::new();
        f.write(".claude/skills/Chart-Help/SKILL.md", "mine");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        for options in [AUTO, FORCE] {
            let report = sync_skills(&f.root, &wanted(&[&s]), options).unwrap();
            assert!(report.changes.is_empty(), "{report:?}");
            assert_eq!(report.warnings, [NOT_OURS]);
        }
        assert_eq!(f.read(".claude/skills/Chart-Help/SKILL.md"), "mine");
        let statuses = list_skills(&f.root, &wanted(&[&s])).statuses;
        assert_eq!(statuses[0].state, SkillState::Skipped);
    }

    #[test]
    fn adding_never_removes_what_is_at_the_destination() {
        let f = Fixture::new();
        f.write(".claude/skills/chart-help/SKILL.md", "mine");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let target = f.path(".claude/skills");
        assert!(!write_copy(&target, &s, false).unwrap());
        assert_eq!(f.read(".claude/skills/chart-help/SKILL.md"), "mine");
        assert_eq!(entries(&target), ["chart-help"]);

        // Not even a link that leads nowhere.
        #[cfg(unix)]
        {
            fs::remove_dir_all(target.join("chart-help")).unwrap();
            std::os::unix::fs::symlink(f.path("nowhere"), target.join("chart-help")).unwrap();
            assert!(!write_copy(&target, &s, false).unwrap());
            assert!(
                fs::symlink_metadata(target.join("chart-help"))
                    .unwrap()
                    .is_symlink()
            );
            assert_eq!(entries(&target), ["chart-help"]);
        }
    }

    /// Makes `dir`'s contents undeletable (unix) until the guard drops.
    #[cfg(unix)]
    struct Locked(PathBuf);

    #[cfg(unix)]
    impl Locked {
        fn new(dir: PathBuf) -> Self {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
            Locked(dir)
        }
    }

    #[cfg(unix)]
    impl Drop for Locked {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    #[test]
    fn an_update_that_cannot_delete_the_old_copy_still_swaps_it() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        fs::create_dir(v1.dir.join("references")).unwrap();
        fs::write(v1.dir.join("references/a.md"), "a").unwrap();
        sync_skills(&f.root, &wanted(&[&v1]), AUTO).unwrap();

        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        {
            let mut locked = Locked::new(f.path(".claude/skills/chart-help/references"));
            assert!(sync_skills(&f.root, &wanted(&[&v2]), AUTO).is_err());
            // The new copy is complete and marked; only a temporary is left.
            let copy = f.path(".claude/skills/chart-help");
            assert!(
                f.read(".claude/skills/chart-help/SKILL.md")
                    .ends_with("new")
            );
            assert_eq!(
                SkillMarker::read(&copy).unwrap().version,
                Version::new(1, 1, 0)
            );
            let names = entries(&f.path(".claude/skills"));
            assert_eq!(names.len(), 2, "{names:?}");
            assert!(names[0].starts_with(".celesta-tmp-"), "{names:?}");
            // The undeletable folder moved with the old copy.
            locked.0 = f.path(".claude/skills").join(&names[0]).join("references");
        }
        let report = sync_skills(&f.root, &wanted(&[&v2]), AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert_eq!(entries(&f.path(".claude/skills")), ["chart-help"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_removal_that_cannot_finish_leaves_no_half_copy() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        fs::create_dir(s.dir.join("references")).unwrap();
        fs::write(s.dir.join("references/a.md"), "a").unwrap();
        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        {
            let mut locked = Locked::new(f.path(".claude/skills/chart-help/references"));
            assert!(sync_skills(&f.root, &ProjectSkills::default(), AUTO).is_err());
            let names = entries(&f.path(".claude/skills"));
            assert_eq!(names.len(), 1, "{names:?}");
            assert!(names[0].starts_with(".celesta-tmp-"), "{names:?}");
            // The undeletable folder moved with the old copy.
            locked.0 = f.path(".claude/skills").join(&names[0]).join("references");
        }
        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert!(entries(&f.path(".claude/skills")).is_empty());
    }

    #[test]
    fn force_replaces_an_edited_copy() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        f.write(".claude/skills/chart-help/SKILL.md", "edited");
        f.write(".claude/skills/chart-help/notes.md", "added");

        let report = sync_skills(&f.root, &wanted(&[&s]), FORCE).unwrap();
        assert_eq!(
            lines(&report),
            ["updated chart-help (acme.charts 1.0.0) in .claude/skills"]
        );
        assert!(report.warnings.is_empty());
        assert!(
            f.read(".claude/skills/chart-help/SKILL.md")
                .ends_with("body")
        );
        assert!(!f.path(".claude/skills/chart-help/notes.md").exists());

        // Force deletes an edited copy no plugin wants.
        f.write(".claude/skills/chart-help/SKILL.md", "edited");
        let report = sync_skills(&f.root, &ProjectSkills::default(), FORCE).unwrap();
        assert_eq!(lines(&report), ["removed chart-help from .claude/skills"]);
        assert!(!f.path(".claude/skills/chart-help").exists());
    }

    #[test]
    fn a_corrupt_marker_is_not_celesta_s() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        let marker = f.path(".claude/skills/chart-help").join(SKILL_MARKER);
        let corrupt = [
            "not json".to_string(),
            "{}".to_string(),
            format!(
                r#"{{"plugin":"Bad Id","version":"1.0.0","hash":"{}","name":"chart-help"}}"#,
                skill_hash(&v1.dir).unwrap()
            ),
            // A marker without `name` (or naming another folder) is not
            // Celesta's, however well it matches otherwise.
            format!(
                r#"{{"plugin":"acme.charts","version":"1.0.0","hash":"{}"}}"#,
                skill_hash(&v1.dir).unwrap()
            ),
            format!(
                r#"{{"plugin":"acme.charts","version":"1.0.0","hash":"{}","name":"other"}}"#,
                skill_hash(&v1.dir).unwrap()
            ),
        ];
        for text in corrupt {
            sync_skills(&f.root, &wanted(&[&v1]), AUTO).unwrap();
            fs::write(&marker, &text).unwrap();

            for options in [AUTO, FORCE] {
                let report = sync_skills(&f.root, &wanted(&[&v2]), options).unwrap();
                assert!(report.changes.is_empty(), "{text}");
                assert_eq!(report.warnings, [NOT_OURS], "{text}");
                let report = sync_skills(&f.root, &ProjectSkills::default(), options).unwrap();
                assert_eq!(report, SyncReport::default(), "{text}");
            }
            assert!(
                f.read(".claude/skills/chart-help/SKILL.md")
                    .ends_with("old")
            );
            assert_eq!(fs::read_to_string(&marker).unwrap(), text);
            // Start the next round from a folder Celesta owns again.
            fs::remove_dir_all(f.path(".claude/skills/chart-help")).unwrap();
        }
    }

    /// Copies the folder `from` to `to` in the project, marker included, as
    /// `cp -r` would.
    fn fork(f: &Fixture, from: &str, to: &str) {
        let (from, to) = (f.path(from), f.path(to));
        fs::create_dir_all(&to).unwrap();
        for entry in fs::read_dir(&from).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }

    #[test]
    fn a_user_s_copy_of_a_skill_folder_is_not_celesta_s() {
        let f = Fixture::new();
        f.mkdir(".claude");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let other = f.skill("acme.charts", "1.0.0", "my-charts", "other");
        sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();

        // Unedited and unwanted: left alone, without a word.
        fork(&f, ".claude/skills/chart-help", ".claude/skills/my-charts");
        let copy = f.read(".claude/skills/my-charts/SKILL.md");
        let report = sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        // Unedited and wanted by name: not written by Celesta.
        let report = sync_skills(&f.root, &wanted(&[&s, &other]), AUTO).unwrap();
        assert!(report.changes.is_empty(), "{report:?}");
        assert_eq!(
            report.warnings,
            [".claude/skills/my-charts exists and was not written by Celesta; skipped"]
        );
        assert_eq!(f.read(".claude/skills/my-charts/SKILL.md"), copy);

        // Edited: not even --force touches it, wanted or not.
        f.write(".claude/skills/my-charts/SKILL.md", "my edits");
        for skills in [wanted(&[&s]), ProjectSkills::default()] {
            let report = sync_skills(&f.root, &skills, FORCE).unwrap();
            assert!(
                report
                    .changes
                    .iter()
                    .all(|c| !c.to_string().contains("my-charts")),
                "{report:?}"
            );
        }
        assert_eq!(f.read(".claude/skills/my-charts/SKILL.md"), "my edits");
        let statuses = list_skills(&f.root, &wanted(&[&other])).statuses;
        assert_eq!(statuses[0].state, SkillState::Skipped);
    }

    #[test]
    fn stale_temporary_folders_are_removed() {
        let f = Fixture::new();
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        // An interrupted sync left a full copy, marker included.
        f.write(".claude/skills/.celesta-tmp-chart-help/SKILL.md", "half");
        f.write(
            ".claude/skills/.celesta-tmp-chart-help/.celesta-skill.json",
            "{}",
        );
        f.write(".claude/skills/.celesta-tmp-gone/SKILL.md", "half");
        f.write(".agents/skills/.celesta-tmp-other", "a file");

        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert!(!f.path(".claude/skills/.celesta-tmp-chart-help").exists());
        assert!(!f.path(".claude/skills/.celesta-tmp-gone").exists());
        assert!(!f.path(".agents/skills/.celesta-tmp-other").exists());

        f.write(".claude/skills/.celesta-tmp-chart-help/SKILL.md", "half");
        let report = sync_skills(&f.root, &wanted(&[&s]), AUTO).unwrap();
        assert_eq!(report.changes.len(), 2);
        assert!(!f.path(".claude/skills/.celesta-tmp-chart-help").exists());
        assert!(
            f.read(".claude/skills/chart-help/SKILL.md")
                .ends_with("body")
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_undeletable_temporary_folder_is_a_warning() {
        let f = Fixture::new();
        f.write(".claude/skills/.celesta-tmp-gone/references/a.md", "half");
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let skills = wanted(&[&s]);
        {
            let _locked = Locked::new(f.path(".claude/skills/.celesta-tmp-gone/references"));
            let report = sync_skills(&f.root, &skills, AUTO).unwrap();
            assert_eq!(
                lines(&report),
                ["added chart-help (acme.charts 1.0.0) to .claude/skills"]
            );
            assert_eq!(report.warnings.len(), 1, "{report:?}");
            assert!(
                report.warnings[0]
                    .starts_with("could not remove .claude/skills/.celesta-tmp-gone: "),
                "{report:?}"
            );
            assert!(f.path(".claude/skills/chart-help/SKILL.md").is_file());
            // Every sync warns until it can be removed.
            let report = sync_skills(&f.root, &skills, AUTO).unwrap();
            assert!(report.changes.is_empty());
            assert_eq!(report.warnings.len(), 1, "{report:?}");
        }
        let report = sync_skills(&f.root, &skills, AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert_eq!(entries(&f.path(".claude/skills")), ["chart-help"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_target_is_synced_once() {
        let f = Fixture::new();
        f.mkdir(".claude");
        f.mkdir(".agents/skills");
        std::os::unix::fs::symlink(f.path(".agents/skills"), f.path(".claude/skills")).unwrap();
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let skills = wanted(&[&s]);

        let report = sync_skills(&f.root, &skills, AUTO).unwrap();
        assert_eq!(
            lines(&report),
            ["added chart-help (acme.charts 1.0.0) to .claude/skills"]
        );
        assert!(report.warnings.is_empty());
        assert!(f.path(".agents/skills/chart-help/SKILL.md").is_file());
        assert_eq!(
            sync_skills(&f.root, &skills, AUTO).unwrap(),
            SyncReport::default()
        );

        let statuses = list_skills(&f.root, &skills).statuses;
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].state, SkillState::Current);

        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert_eq!(lines(&report), ["removed chart-help from .claude/skills"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_target_leading_outside_the_project_is_skipped() {
        const OUTSIDE: &str = ".claude/skills leads outside the project; skipped";
        let f = Fixture::new();
        // The user's own agent folder, outside the project, holding a copy
        // Celesta wrote for another project.
        let home = f._temp.path().join("home");
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        fs::create_dir_all(home.join(".claude")).unwrap();
        sync_skills(&home, &wanted(&[&v1]), AUTO).unwrap();
        let theirs = home.join(".claude/skills/chart-help/SKILL.md");
        assert!(fs::read_to_string(&theirs).unwrap().ends_with("old"));

        // `.claude` itself a link out of the project: nothing is written,
        // replaced, or deleted there, and an explicit sync creates nothing.
        std::os::unix::fs::symlink(home.join(".claude"), f.path(".claude")).unwrap();
        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        for (skills, options) in [
            (wanted(&[&v2]), AUTO),
            (wanted(&[&v2]), FORCE),
            (ProjectSkills::default(), AUTO),
            (ProjectSkills::default(), EXPLICIT),
        ] {
            let report = sync_skills(&f.root, &skills, options).unwrap();
            assert!(report.changes.is_empty(), "{report:?}");
            assert_eq!(report.warnings, [OUTSIDE]);
            assert!(fs::read_to_string(&theirs).unwrap().ends_with("old"));
        }
        let list = list_skills(&f.root, &wanted(&[&v2]));
        assert!(list.statuses.is_empty(), "{list:?}");
        assert_eq!(list.warnings, [OUTSIDE]);

        // `.claude/skills` a link out, `.agents/skills` the project's own:
        // only the latter is synced.
        fs::remove_file(f.path(".claude")).unwrap();
        f.mkdir(".claude");
        f.mkdir(".agents");
        std::os::unix::fs::symlink(home.join(".claude/skills"), f.path(".claude/skills")).unwrap();
        let report = sync_skills(&f.root, &wanted(&[&v2]), AUTO).unwrap();
        assert_eq!(
            lines(&report),
            ["added chart-help (acme.charts 1.1.0) to .agents/skills"]
        );
        assert_eq!(report.warnings, [OUTSIDE]);
        assert!(fs::read_to_string(&theirs).unwrap().ends_with("old"));
        let list = list_skills(&f.root, &wanted(&[&v2]));
        let got: Vec<_> = list
            .statuses
            .iter()
            .map(|s| (s.target.as_str(), s.state))
            .collect();
        assert_eq!(got, [(".agents/skills", SkillState::Current)]);
        assert_eq!(list.warnings, [OUTSIDE]);
        let report = sync_skills(&f.root, &ProjectSkills::default(), AUTO).unwrap();
        assert_eq!(lines(&report), ["removed chart-help from .agents/skills"]);
        assert!(theirs.is_file());
    }

    #[test]
    fn dry_run_writes_nothing() {
        let f = Fixture::new();
        let v1 = f.skill("acme.charts", "1.0.0", "chart-help", "old");
        let dry = SyncOptions {
            dry_run: true,
            ..EXPLICIT
        };
        let report = sync_skills(&f.root, &wanted(&[&v1]), dry).unwrap();
        assert_eq!(
            lines(&report),
            ["added chart-help (acme.charts 1.0.0) to .claude/skills"]
        );
        assert!(!f.path(".claude").exists());

        sync_skills(&f.root, &wanted(&[&v1]), EXPLICIT).unwrap();
        f.write(".claude/skills/.celesta-tmp-chart-help/SKILL.md", "half");
        let v2 = f.skill("acme.charts", "1.1.0", "chart-help", "new");
        let report = sync_skills(&f.root, &wanted(&[&v2]), dry).unwrap();
        assert_eq!(
            lines(&report),
            ["updated chart-help (acme.charts 1.1.0) in .claude/skills"]
        );
        let report = sync_skills(&f.root, &ProjectSkills::default(), dry).unwrap();
        assert_eq!(lines(&report), ["removed chart-help from .claude/skills"]);
        assert!(
            f.read(".claude/skills/chart-help/SKILL.md")
                .ends_with("old")
        );
        assert!(f.path(".claude/skills/.celesta-tmp-chart-help").exists());
    }

    #[test]
    fn agent_skills_false_skips_automatic_only() {
        let f = Fixture::new();
        f.mkdir(".claude");
        f.write(PROJECT_CONFIG, r#"{"agentSkills": false}"#);
        let s = f.skill("acme.charts", "1.0.0", "chart-help", "body");
        let skills = ProjectSkills {
            warnings: vec!["a warning".into()],
            ..wanted(&[&s])
        };
        let report = sync_skills(&f.root, &skills, AUTO).unwrap();
        assert_eq!(report, SyncReport::default());
        assert!(!f.path(".claude/skills").exists());

        let report = sync_skills(&f.root, &skills, EXPLICIT).unwrap();
        assert_eq!(
            lines(&report),
            ["added chart-help (acme.charts 1.0.0) to .claude/skills"]
        );
        assert_eq!(report.warnings, ["a warning"]);
    }

    #[test]
    fn list_reports_each_state() {
        let f = Fixture::new();
        f.mkdir(".claude");
        f.mkdir(".agents");
        let current = f.skill("acme.charts", "1.0.0", "current", "c");
        let old = f.skill("acme.charts", "1.0.0", "outdated", "o");
        let modified = f.skill("acme.charts", "1.0.0", "modified", "m");
        sync_skills(&f.root, &wanted(&[&current, &old, &modified]), AUTO).unwrap();

        let new = f.skill("acme.charts", "1.1.0", "outdated", "o2");
        f.write(".claude/skills/modified/SKILL.md", "edited");
        let missing = f.skill("acme.charts", "1.0.0", "missing", "n");
        let taken = f.skill("acme.charts", "1.0.0", "taken", "t");
        f.write(".claude/skills/taken/SKILL.md", "the user's own");

        let statuses = list_skills(
            &f.root,
            &wanted(&[&current, &new, &modified, &missing, &taken]),
        )
        .statuses;
        let got: Vec<_> = statuses
            .iter()
            .map(|s| (s.target.as_str(), s.name.as_str(), s.state))
            .collect();
        use SkillState::*;
        assert_eq!(
            got,
            [
                (".claude/skills", "current", Current),
                (".agents/skills", "current", Current),
                (".claude/skills", "outdated", Outdated),
                (".agents/skills", "outdated", Outdated),
                (".claude/skills", "modified", Modified),
                (".agents/skills", "modified", Current),
                (".claude/skills", "missing", NotSynced),
                (".agents/skills", "missing", NotSynced),
                (".claude/skills", "taken", Skipped),
                (".agents/skills", "taken", NotSynced),
            ]
        );
        let outdated = &statuses[2];
        assert_eq!(outdated.plugin, "acme.charts");
        assert_eq!(outdated.version, Version::new(1, 1, 0));

        // No agent folder: the target an explicit sync would create.
        let g = Fixture::new();
        let statuses = list_skills(&g.root, &wanted(&[&current, &missing])).statuses;
        let got: Vec<_> = statuses
            .iter()
            .map(|s| (s.target.as_str(), s.name.as_str(), s.state))
            .collect();
        assert_eq!(
            got,
            [
                (".claude/skills", "current", NotSynced),
                (".claude/skills", "missing", NotSynced),
            ]
        );
        assert!(!g.path(".claude").exists());
        assert_eq!(
            list_skills(&g.root, &ProjectSkills::default()),
            SkillList::default()
        );
    }
}
