//! Agent Skills a plugin ships: reading a skill folder, hashing it, and the
//! marker that records which plugin a copied skill came from.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use celesta_registry_format::{AdvisoryList, Target};

use crate::lock::{LockError, Lockfile};
use crate::manifest::{
    MANIFEST, Manifest, SKILLS_NOT_A_LIST, manifest_path, skill_leaves_plugin, skills_type_problem,
};
use crate::{cached_advisories, is_build, is_valid_id, registry_store_dir};

/// The file that marks a skill folder as one Celesta copied.
pub const SKILL_MARKER: &str = ".celesta-skill.json";

/// Where skills are copied, relative to the project root.
pub const SKILL_TARGETS: [&str; 2] = [".claude/skills", ".agents/skills"];

const PREFIX: &[u8] = b"celesta-skill-v1\n";

/// What a skill's `SKILL.md` front matter says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    #[error("{} has no SKILL.md", dir.display())]
    Missing { dir: PathBuf },
    #[error("{}: SKILL.md is a symbolic link or not a file", dir.display())]
    NotAFile { dir: PathBuf },
    #[error("{}: {reason}", dir.display())]
    FrontMatter { dir: PathBuf, reason: String },
    #[error("{}: skill name `{name}` must be the folder name, lowercase letters, digits and `-`, at most 64 characters", dir.display())]
    BadName { dir: PathBuf, name: String },
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

/// Whether `name` is a valid skill name: lowercase ASCII letters, digits and
/// `-`, one to 64 characters.
pub fn is_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn io_err(path: &Path, source: io::Error) -> SkillError {
    SkillError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn unquote(value: &str) -> &str {
    let v = value.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return &v[1..v.len() - 1];
        }
    }
    v
}

/// Whether a front matter value is a YAML block scalar header (`>`, `|`,
/// `>-`, `|+2`), whose text is on the lines after it: `[>|][+-]?\d*[+-]?`,
/// as `packages/plugin-build/src/skills.ts` checks.
fn is_block_scalar(value: &str) -> bool {
    let rest = match value.as_bytes() {
        [b'>' | b'|', rest @ ..] => rest,
        _ => return false,
    };
    let rest = rest
        .strip_prefix(b"+")
        .or(rest.strip_prefix(b"-"))
        .unwrap_or(rest);
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let rest = &rest[digits..];
    rest.is_empty() || rest == b"+" || rest == b"-"
}

/// Reads `SKILL.md` in `dir`: the `name:` and `description:` of its front
/// matter, each a single-line value (a block scalar is an error). The name
/// must be a valid skill name equal to the folder name. A `SKILL.md` that is
/// a symbolic link, which could lead out of the skill, or not a file is
/// refused, as the build refuses it.
pub fn read_skill(dir: &Path) -> Result<SkillInfo, SkillError> {
    let file = dir.join("SKILL.md");
    match fs::symlink_metadata(&file) {
        Ok(meta) if !meta.file_type().is_file() => {
            return Err(SkillError::NotAFile {
                dir: dir.to_path_buf(),
            });
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(SkillError::Missing {
                dir: dir.to_path_buf(),
            });
        }
        Err(e) => return Err(io_err(&file, e)),
    }
    let text = match fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(SkillError::Missing {
                dir: dir.to_path_buf(),
            });
        }
        Err(e) => return Err(io_err(&file, e)),
    };
    let front = |reason: &str| SkillError::FrontMatter {
        dir: dir.to_path_buf(),
        reason: reason.to_string(),
    };

    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Err(front("SKILL.md does not start with `---` front matter"));
    }
    let (mut name, mut description) = (None, None);
    let mut closed = false;
    for line in lines {
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        for (key, slot) in [("name", &mut name), ("description", &mut description)] {
            let Some(v) = line.strip_prefix(key).and_then(|v| v.strip_prefix(':')) else {
                continue;
            };
            let raw = v.trim();
            if is_block_scalar(raw) {
                return Err(front(&format!(
                    "{key} must be on one line, not a block scalar (`{raw}`)"
                )));
            }
            *slot = Some(unquote(raw).to_string());
        }
    }
    if !closed {
        return Err(front("front matter is not closed by `---`"));
    }
    let name = name
        .filter(|n| !n.is_empty())
        .ok_or_else(|| front("front matter has no `name:`"))?;
    let description = description
        .filter(|d| !d.is_empty())
        .ok_or_else(|| front("front matter has no `description:`"))?;

    let folder = dir.file_name().and_then(|f| f.to_str());
    if !is_skill_name(&name) || folder != Some(name.as_str()) {
        return Err(SkillError::BadName {
            dir: dir.to_path_buf(),
            name,
        });
    }
    Ok(SkillInfo { name, description })
}

/// The hash of a skill folder: SHA-256, as lowercase hex, over the files in
/// the layout of `celesta_registry_format::tree_hash` with the prefix
/// `celesta-skill-v1\n`. The top-level marker, OS junk files and symbolic
/// links are skipped, and `\r\n` in contents counts as `\n`, so a checkout
/// that converted line endings still matches.
pub fn skill_hash(dir: &Path) -> Result<String, SkillError> {
    let mut entries = Vec::new();
    walk(dir, "", &mut entries)?;
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));

    let mut hasher = Sha256::new();
    hasher.update(PREFIX);
    for (key, path) in entries {
        let raw = fs::read(&path).map_err(|e| io_err(&path, e))?;
        let mut contents = Vec::with_capacity(raw.len());
        let mut i = 0;
        while i < raw.len() {
            if raw[i] == b'\r' && raw.get(i + 1) == Some(&b'\n') {
                i += 1;
                continue;
            }
            contents.push(raw[i]);
            i += 1;
        }
        hasher.update((key.len() as u64).to_le_bytes());
        hasher.update(key.as_bytes());
        hasher.update((contents.len() as u64).to_le_bytes());
        hasher.update(&contents);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> Result<(), SkillError> {
    for entry in fs::read_dir(dir).map_err(|e| io_err(dir, e))? {
        let entry = entry.map_err(|e| io_err(dir, e))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ty = fs::symlink_metadata(&path)
            .map_err(|e| io_err(&path, e))?
            .file_type();
        if ty.is_symlink() || skip_name(&name, prefix) {
            continue;
        }
        let key = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if ty.is_dir() {
            walk(&path, &key, out)?;
        } else if ty.is_file() {
            out.push((key, path));
        }
    }
    Ok(())
}

fn skip_name(name: &str, prefix: &str) -> bool {
    celesta_registry_format::is_os_junk_name(name) || (prefix.is_empty() && name == SKILL_MARKER)
}

/// What `.celesta-skill.json` records about a copied skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillMarker {
    pub plugin: String,
    pub version: semver::Version,
    pub hash: String,
    /// The skill's name: the name of the folder Celesta wrote the copy to.
    /// A copy of that folder under another name (a user's fork) keeps the
    /// marker but is not Celesta's.
    pub name: String,
}

impl SkillMarker {
    /// The marker in `dir`; `None` when missing, unparsable, naming an
    /// invalid plugin id, or naming a skill other than `dir`'s folder name.
    pub fn read(dir: &Path) -> Option<SkillMarker> {
        let bytes = fs::read(dir.join(SKILL_MARKER)).ok()?;
        let marker: SkillMarker = serde_json::from_slice(&bytes).ok()?;
        let folder = dir.file_name().and_then(|f| f.to_str());
        (is_valid_id(&marker.plugin) && folder == Some(marker.name.as_str())).then_some(marker)
    }

    pub fn write(&self, dir: &Path) -> io::Result<()> {
        let mut bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        bytes.push(b'\n');
        fs::write(dir.join(SKILL_MARKER), bytes)
    }
}

/// One skill a project's locked plugins bring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSkill {
    /// The plugin's id.
    pub plugin: String,
    pub version: semver::Version,
    pub info: SkillInfo,
    /// The skill's folder in the plugin's own folder.
    pub dir: PathBuf,
}

/// The skills a project's lock brings, and what could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectSkills {
    /// The skills to copy into the project: registry plugins' first, then
    /// the project's own plugins', each by id (the lock's order).
    pub wanted: Vec<PluginSkill>,
    /// Plugins whose existing copies must be left as they are: not on this
    /// computer, or stopped by an advisory.
    pub kept: BTreeSet<String>,
    pub warnings: Vec<String>,
}

/// The skills `root`'s lock brings: those of each registry plugin, then of
/// each project plugin, by id. A registry plugin counts only when its folder
/// in `store` is the locked build; one that is not downloaded, or that
/// `advisories` stop, is listed in `kept`, so its copies are left alone. No
/// lock means no skills. A skill that cannot be read, or whose name another
/// plugin took first, is a warning.
pub fn project_skills(
    root: &Path,
    store: Option<&Path>,
    advisories: Option<&AdvisoryList>,
) -> Result<ProjectSkills, LockError> {
    let mut out = ProjectSkills::default();
    let Some(lock) = Lockfile::load(root)? else {
        return Ok(out);
    };
    let host = Target::host();
    let mut taken: BTreeMap<String, String> = BTreeMap::new();

    for (id, locked) in &lock.plugins {
        let version = &locked.version;
        if advisories.is_some_and(|list| list.blocking(id, version).is_some()) {
            out.kept.insert(id.clone());
            out.warnings.push(format!(
                "{id} {version} is stopped by a security advisory; its skills were not updated"
            ));
            continue;
        }
        let folder = store.map(|store| store.join(id).join(version.to_string()));
        let build = folder.filter(|folder| {
            lock.artifact(id, &host)
                .is_some_and(|artifact| is_build(folder, id, version, &artifact.tree_hash))
        });
        let Some(folder) = build else {
            out.kept.insert(id.clone());
            out.warnings.push(format!(
                "{id} {version} is not downloaded; its skills were left as they are"
            ));
            continue;
        };
        collect(&mut out, &mut taken, id, version.clone(), &folder);
    }

    for (id, local) in &lock.local {
        let folder = local.directory(root);
        let manifest = folder
            .as_deref()
            .and_then(|folder| read_manifest_file(id, folder, &mut out));
        let (Some(folder), Some(manifest)) = (folder, manifest) else {
            out.kept.insert(id.clone());
            out.warnings.push(format!(
                "{id} is not in {}; its skills were left as they are",
                local.path
            ));
            continue;
        };
        // Discovery treats a folder whose manifest names another id as
        // another plugin, so its skills are not this one's.
        if manifest.id != *id {
            out.kept.insert(id.clone());
            out.warnings.push(format!(
                "{id}: {} holds {}, not {id}; its skills were left as they are",
                local.path, manifest.id
            ));
            continue;
        }
        let version = semver::Version::parse(&manifest.version).unwrap_or(local.version.clone());
        collect_from(&mut out, &mut taken, id, version, &folder, &manifest);
    }
    Ok(out)
}

/// The manifest in `folder`. A `skills` value that is not a list reads as
/// no skills, with a warning in `out`.
fn read_manifest_file(id: &str, folder: &Path, out: &mut ProjectSkills) -> Option<Manifest> {
    let text = fs::read_to_string(folder.join(MANIFEST)).ok()?;
    let manifest: Manifest = serde_json::from_str(&text).ok()?;
    if let Some(value) = skills_type_problem(&text) {
        out.warnings
            .push(format!("{id}: skills {value} {SKILLS_NOT_A_LIST}"));
    }
    Some(manifest)
}

fn collect(
    out: &mut ProjectSkills,
    taken: &mut BTreeMap<String, String>,
    id: &str,
    version: semver::Version,
    folder: &Path,
) {
    match read_manifest_file(id, folder, out) {
        Some(manifest) => collect_from(out, taken, id, version, folder, &manifest),
        None => {
            out.kept.insert(id.to_string());
            out.warnings.push(format!(
                "{id} {version} has no readable manifest; its skills were left as they are"
            ));
        }
    }
}

fn collect_from(
    out: &mut ProjectSkills,
    taken: &mut BTreeMap<String, String>,
    id: &str,
    version: semver::Version,
    folder: &Path,
    manifest: &Manifest,
) {
    let canonical = fs::canonicalize(folder).ok();
    for path in &manifest.skills {
        let dir = manifest_path(folder, path);
        if skill_leaves_plugin(canonical.as_deref(), path, &dir) {
            out.warnings
                .push(format!("{id}: skill {path} leaves the plugin folder"));
            continue;
        }
        let info = match read_skill(&dir) {
            Ok(info) => info,
            Err(error) => {
                out.warnings.push(format!("{id}: {error}"));
                continue;
            }
        };
        if let Some(other) = taken.get(&info.name) {
            out.warnings.push(format!(
                "{} from {id} was skipped: {other} has a skill of that name",
                info.name
            ));
            continue;
        }
        taken.insert(info.name.clone(), id.to_string());
        out.wanted.push(PluginSkill {
            plugin: id.to_string(),
            version: version.clone(),
            info,
            dir,
        });
    }
}

/// [`project_skills`] with the registry store and the cached advisories.
pub fn read_project_skills(root: &Path) -> Result<ProjectSkills, LockError> {
    project_skills(
        root,
        registry_store_dir().as_deref(),
        cached_advisories().0.as_ref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(root: &Path, name: &str, front: &str) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), front).unwrap();
        dir
    }

    #[test]
    fn reads_name_and_description() {
        let t = tempfile::tempdir().unwrap();
        let dir = skill(
            t.path(),
            "my-skill",
            "---\nname: my-skill\ndescription: \"Does things: well\"\nother: x\n---\n# Body\n",
        );
        let info = read_skill(&dir).unwrap();
        assert_eq!(info.name, "my-skill");
        assert_eq!(info.description, "Does things: well");
    }

    #[test]
    fn rejects_block_scalars() {
        let t = tempfile::tempdir().unwrap();
        for (key, header) in [
            ("description", ">-"),
            ("description", "|"),
            ("description", ">"),
            ("description", "|+"),
            ("description", "|2"),
            ("description", ">2-"),
            ("description", "|-12"),
            ("name", "|"),
            ("name", ">+"),
        ] {
            let front = if key == "name" {
                format!("---\nname: {header}\n  s\ndescription: d\n---\n")
            } else {
                format!("---\nname: s\ndescription: {header}\n  Does things.\n---\n")
            };
            let dir = skill(t.path(), "s", &front);
            match read_skill(&dir) {
                Err(SkillError::FrontMatter { reason, .. }) => assert_eq!(
                    reason,
                    format!("{key} must be on one line, not a block scalar (`{header}`)")
                ),
                other => panic!("{header}: {other:?}"),
            }
        }
        // Text that only starts like one is a value.
        for value in ["> quoted", "|pipe", ">-x", "\">-\""] {
            let dir = skill(
                t.path(),
                "s",
                &format!("---\nname: s\ndescription: {value}\n---\n"),
            );
            assert!(read_skill(&dir).is_ok(), "{value}");
        }
    }

    #[test]
    fn rejects_a_name_unlike_its_folder() {
        let t = tempfile::tempdir().unwrap();
        let dir = skill(
            t.path(),
            "folder",
            "---\nname: other\ndescription: d\n---\n",
        );
        assert!(matches!(read_skill(&dir), Err(SkillError::BadName { .. })));
    }

    #[test]
    fn rejects_a_skill_md_that_is_a_link_or_a_folder() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("s");
        fs::create_dir_all(dir.join("SKILL.md")).unwrap();
        assert!(matches!(read_skill(&dir), Err(SkillError::NotAFile { .. })));
        #[cfg(unix)]
        {
            let outside = t.path().join("outside.md");
            fs::write(&outside, "---\nname: l\ndescription: d\n---\n").unwrap();
            let dir = t.path().join("l");
            fs::create_dir(&dir).unwrap();
            std::os::unix::fs::symlink(&outside, dir.join("SKILL.md")).unwrap();
            match read_skill(&dir) {
                Err(error @ SkillError::NotAFile { .. }) => assert_eq!(
                    error.to_string(),
                    format!(
                        "{}: SKILL.md is a symbolic link or not a file",
                        dir.display()
                    )
                ),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn rejects_uppercase_and_long_names() {
        let t = tempfile::tempdir().unwrap();
        let dir = skill(t.path(), "Upper", "---\nname: Upper\ndescription: d\n---\n");
        assert!(matches!(read_skill(&dir), Err(SkillError::BadName { .. })));
        let long = "a".repeat(65);
        let dir = skill(
            t.path(),
            &long,
            &format!("---\nname: {long}\ndescription: d\n---\n"),
        );
        assert!(matches!(read_skill(&dir), Err(SkillError::BadName { .. })));
        assert!(is_skill_name(&"a".repeat(64)));
    }

    #[test]
    fn hash_ignores_the_marker_and_junk() {
        let t = tempfile::tempdir().unwrap();
        let dir = skill(t.path(), "s", "---\nname: s\ndescription: d\n---\n");
        let before = skill_hash(&dir).unwrap();
        assert_eq!(before.len(), 64);
        fs::write(dir.join(SKILL_MARKER), "{}").unwrap();
        fs::write(dir.join(".DS_Store"), "x").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("Thumbs.db"), "x").unwrap();
        assert_eq!(skill_hash(&dir).unwrap(), before);
    }

    #[test]
    fn hash_is_the_same_for_crlf_and_lf() {
        let t = tempfile::tempdir().unwrap();
        let a = skill(t.path(), "a", "line one\nline two\n");
        let b = t.path().join("b");
        fs::create_dir(&b).unwrap();
        fs::write(b.join("SKILL.md"), "line one\r\nline two\r\n").unwrap();
        assert_eq!(skill_hash(&a).unwrap(), skill_hash(&b).unwrap());
    }

    #[test]
    fn hash_changes_with_content() {
        let t = tempfile::tempdir().unwrap();
        let dir = skill(t.path(), "s", "one");
        let before = skill_hash(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), "two").unwrap();
        assert_ne!(skill_hash(&dir).unwrap(), before);
        fs::write(dir.join("SKILL.md"), "one").unwrap();
        fs::write(dir.join("extra.md"), "x").unwrap();
        assert_ne!(skill_hash(&dir).unwrap(), before);
    }

    #[test]
    fn marker_round_trips() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("my-skill");
        fs::create_dir(&dir).unwrap();
        let marker = SkillMarker {
            plugin: "my-plugin".into(),
            version: semver::Version::new(1, 2, 3),
            hash: "ab".repeat(32),
            name: "my-skill".into(),
        };
        marker.write(&dir).unwrap();
        let text = fs::read_to_string(dir.join(SKILL_MARKER)).unwrap();
        assert!(text.ends_with('\n'));
        assert!(text.contains(r#""name": "my-skill""#), "{text}");
        assert_eq!(SkillMarker::read(&dir), Some(marker));
    }

    #[test]
    fn corrupt_marker_reads_as_none() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("s");
        fs::create_dir(&dir).unwrap();
        assert_eq!(SkillMarker::read(&dir), None);
        for text in [
            "not json",
            r#"{"plugin":"Bad Id","version":"1.0.0","hash":"x","name":"s"}"#,
            // No name, or another folder's name: a user's copy of a skill.
            r#"{"plugin":"my-plugin","version":"1.0.0","hash":"x"}"#,
            r#"{"plugin":"my-plugin","version":"1.0.0","hash":"x","name":"other"}"#,
            r#"{"plugin":"my-plugin","version":"1.0.0","hash":"x","name":"S"}"#,
        ] {
            fs::write(dir.join(SKILL_MARKER), text).unwrap();
            assert_eq!(SkillMarker::read(&dir), None, "{text}");
        }
        fs::write(
            dir.join(SKILL_MARKER),
            r#"{"plugin":"my-plugin","version":"1.0.0","hash":"x","name":"s"}"#,
        )
        .unwrap();
        assert!(SkillMarker::read(&dir).is_some());
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;
    use crate::{LocalPlugin, LockedArtifact, LockedPlugin, PROJECT_CONFIG, agent_skills_enabled};
    use celesta_registry_format::{Hash, tree_hash};
    use serde_json::{Map, json};

    fn write_skill(plugin: &Path, name: &str) {
        let dir = plugin.join("skills").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: About {name}\n---\n"),
        )
        .unwrap();
    }

    fn write_plugin(dir: &Path, id: &str, version: &str, skills: &[&str]) {
        fs::create_dir_all(dir).unwrap();
        let listed: Vec<String> = skills.iter().map(|s| format!("skills/{s}")).collect();
        fs::write(
            dir.join(MANIFEST),
            json!({ "id": id, "version": version, "protocol": 1, "skills": listed }).to_string(),
        )
        .unwrap();
        for name in skills {
            write_skill(dir, name);
        }
    }

    fn empty_lock() -> Lockfile {
        Lockfile {
            celesta: "0.9.0".parse().unwrap(),
            local: BTreeMap::new(),
            plugins: BTreeMap::new(),
            targets: vec![Target::ANY],
            other: Map::new(),
        }
    }

    fn registry_plugin(version: &str, tree: Hash) -> LockedPlugin {
        LockedPlugin {
            celesta: ">=0.9.0".parse().unwrap(),
            registry: "https://registry.celesta.studio".into(),
            targets: BTreeMap::from([(
                Target::ANY,
                LockedArtifact {
                    sha256: Hash([1; 32]),
                    tree_hash: tree,
                },
            )]),
            version: version.parse().unwrap(),
            dependencies: BTreeMap::new(),
            other: Map::new(),
        }
    }

    fn local_plugin(path: &str, version: &str) -> LocalPlugin {
        LocalPlugin {
            path: path.into(),
            version: version.parse().unwrap(),
            dependencies: BTreeMap::new(),
            other: Map::new(),
        }
    }

    fn names(skills: &ProjectSkills) -> Vec<(String, String)> {
        skills
            .wanted
            .iter()
            .map(|s| (s.plugin.clone(), s.info.name.clone()))
            .collect()
    }

    /// A project with one registry plugin `acme.charts` 1.0.0 in a store.
    fn stored(t: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let (root, store) = (t.join("project"), t.join("store"));
        fs::create_dir_all(&root).unwrap();
        let build = store.join("acme.charts").join("1.0.0");
        write_plugin(&build, "acme.charts", "1.0.0", &["chart-help"]);
        let mut lock = empty_lock();
        lock.plugins.insert(
            "acme.charts".into(),
            registry_plugin("1.0.0", tree_hash(&build).unwrap()),
        );
        lock.save(&root).unwrap();
        (root, store, build)
    }

    #[test]
    fn no_lock_no_skills() {
        let t = tempfile::tempdir().unwrap();
        let skills = project_skills(t.path(), None, None).unwrap();
        assert_eq!(skills, ProjectSkills::default());
    }

    #[test]
    fn registry_plugin_skills_come_from_the_store() {
        let t = tempfile::tempdir().unwrap();
        let (root, store, build) = stored(t.path());
        let skills = project_skills(&root, Some(&store), None).unwrap();
        assert_eq!(
            names(&skills),
            [("acme.charts".into(), "chart-help".into())]
        );
        let skill = &skills.wanted[0];
        assert_eq!(skill.version, semver::Version::new(1, 0, 0));
        assert_eq!(skill.info.description, "About chart-help");
        assert_eq!(skill.dir, build.join("skills").join("chart-help"));
        assert!(skills.kept.is_empty() && skills.warnings.is_empty());
    }

    #[test]
    fn a_store_copy_with_other_files_is_kept_not_read() {
        let t = tempfile::tempdir().unwrap();
        let (root, store, build) = stored(t.path());
        fs::write(build.join("extra.txt"), "changed").unwrap();
        let skills = project_skills(&root, Some(&store), None).unwrap();
        assert!(skills.wanted.is_empty());
        assert_eq!(skills.kept, BTreeSet::from(["acme.charts".to_string()]));
        assert_eq!(
            skills.warnings,
            ["acme.charts 1.0.0 is not downloaded; its skills were left as they are"]
        );
        // No store at all is the same.
        let skills = project_skills(&root, None, None).unwrap();
        assert!(skills.kept.contains("acme.charts"));
    }

    #[test]
    fn local_plugin_skills_come_from_the_project() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("project");
        write_plugin(
            &root.join("plugins/flag"),
            "local.flag",
            "0.3.0",
            &["flag-help"],
        );
        let mut lock = empty_lock();
        lock.local
            .insert("local.flag".into(), local_plugin("plugins/flag", "0.3.0"));
        lock.save(&root).unwrap();
        let skills = project_skills(&root, None, None).unwrap();
        assert_eq!(names(&skills), [("local.flag".into(), "flag-help".into())]);
        assert_eq!(skills.wanted[0].version, semver::Version::new(0, 3, 0));
        assert_eq!(
            skills.wanted[0].dir,
            root.join("plugins/flag/skills/flag-help")
        );

        // A missing folder is kept with a warning.
        fs::remove_dir_all(root.join("plugins/flag")).unwrap();
        let skills = project_skills(&root, None, None).unwrap();
        assert!(skills.wanted.is_empty());
        assert!(skills.kept.contains("local.flag"));
        assert_eq!(skills.warnings.len(), 1);
        assert!(skills.warnings[0].starts_with("local.flag is not in "));
        assert!(skills.warnings[0].ends_with("; its skills were left as they are"));
    }

    #[test]
    fn a_local_folder_holding_another_id_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("project");
        write_plugin(
            &root.join("plugins/charts"),
            "acme.charts-next",
            "2.0.0",
            &["chart-help"],
        );
        let mut lock = empty_lock();
        lock.local.insert(
            "acme.charts".into(),
            local_plugin("plugins/charts", "1.0.0"),
        );
        lock.save(&root).unwrap();
        let skills = project_skills(&root, None, None).unwrap();
        assert!(skills.wanted.is_empty(), "{skills:?}");
        assert_eq!(skills.kept, BTreeSet::from(["acme.charts".to_string()]));
        assert_eq!(
            skills.warnings,
            [
                "acme.charts: plugins/charts holds acme.charts-next, not acme.charts; its skills were left as they are"
            ]
        );
    }

    #[test]
    fn a_skills_value_that_is_not_a_list_is_a_warning() {
        let t = tempfile::tempdir().unwrap();
        let (root, store, build) = stored(t.path());
        fs::write(
            build.join(MANIFEST),
            json!({ "id": "acme.charts", "version": "1.0.0", "protocol": 1, "skills": "skills/chart-help" })
                .to_string(),
        )
        .unwrap();
        let mut lock = Lockfile::load(&root).unwrap().unwrap();
        lock.plugins.insert(
            "acme.charts".into(),
            registry_plugin("1.0.0", tree_hash(&build).unwrap()),
        );
        let plugin = root.join("plugins/flag");
        write_plugin(&plugin, "local.flag", "0.3.0", &["flag-help"]);
        fs::write(
            plugin.join(MANIFEST),
            json!({ "id": "local.flag", "version": "0.3.0", "protocol": 1, "skills": {"a": 1} })
                .to_string(),
        )
        .unwrap();
        lock.local
            .insert("local.flag".into(), local_plugin("plugins/flag", "0.3.0"));
        lock.save(&root).unwrap();

        let skills = project_skills(&root, Some(&store), None).unwrap();
        assert!(skills.wanted.is_empty());
        // Read, not kept: their copies are not wanted any more.
        assert!(skills.kept.is_empty(), "{skills:?}");
        assert_eq!(
            skills.warnings,
            [
                r#"acme.charts: skills "skills/chart-help" is not a list of folders"#,
                r#"local.flag: skills {"a":1} is not a list of folders"#,
            ]
        );
    }

    #[test]
    fn blocked_plugins_are_kept() {
        let t = tempfile::tempdir().unwrap();
        let (root, store, _) = stored(t.path());
        let list = AdvisoryList::parse(
            json!({
                "format": 1, "generated": "2026-12-01T00:00:00Z",
                "advisories": [{
                    "id": "CEL-2026-0001", "plugin": "acme.charts", "versions": "<1.1.0",
                    "title": "t", "description": "d", "fixed": "1.1.0",
                    "published": "2026-11-01T00:00:00Z",
                }],
            })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let skills = project_skills(&root, Some(&store), Some(&list)).unwrap();
        assert!(skills.wanted.is_empty());
        assert_eq!(skills.kept, BTreeSet::from(["acme.charts".to_string()]));
        assert_eq!(
            skills.warnings,
            ["acme.charts 1.0.0 is stopped by a security advisory; its skills were not updated"]
        );
    }

    #[test]
    fn duplicate_names_keep_the_first() {
        let t = tempfile::tempdir().unwrap();
        let (root, store, _) = stored(t.path());
        write_plugin(
            &root.join("plugins/dup"),
            "local.dup",
            "0.1.0",
            &["chart-help", "other"],
        );
        let mut lock = Lockfile::load(&root).unwrap().unwrap();
        lock.local
            .insert("local.dup".into(), local_plugin("plugins/dup", "0.1.0"));
        lock.save(&root).unwrap();
        let skills = project_skills(&root, Some(&store), None).unwrap();
        assert_eq!(
            names(&skills),
            [
                ("acme.charts".into(), "chart-help".into()),
                ("local.dup".into(), "other".into())
            ]
        );
        assert_eq!(
            skills.warnings,
            ["chart-help from local.dup was skipped: acme.charts has a skill of that name"]
        );
    }

    #[test]
    fn a_skill_entry_outside_the_plugin_is_never_read() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("project");
        let plugin = root.join("plugins/p");
        write_plugin(&plugin, "local.p", "1.0.0", &[]);
        write_skill(&root, "secret"); // root/skills/secret, outside the plugin
        // The link is made, and listed, only where the test can make one.
        #[cfg(unix)]
        let listed = ["../../skills/secret", "linked"].as_slice();
        #[cfg(not(unix))]
        let listed = ["../../skills/secret"].as_slice();
        fs::write(
            plugin.join(MANIFEST),
            json!({
                "id": "local.p", "version": "1.0.0", "protocol": 1,
                "skills": listed,
            })
            .to_string(),
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("skills/secret"), plugin.join("linked")).unwrap();
        let mut lock = empty_lock();
        lock.local
            .insert("local.p".into(), local_plugin("plugins/p", "1.0.0"));
        lock.save(&root).unwrap();
        let skills = project_skills(&root, None, None).unwrap();
        assert!(skills.wanted.is_empty(), "{skills:?}");
        #[cfg(unix)]
        assert_eq!(skills.warnings.len(), 2, "{:?}", skills.warnings);
        #[cfg(not(unix))]
        assert_eq!(skills.warnings.len(), 1, "{:?}", skills.warnings);
        assert!(
            skills
                .warnings
                .iter()
                .all(|w| w.contains("leaves the plugin folder"))
        );
    }

    #[test]
    fn agent_skills_false_disables_automatic_sync() {
        let t = tempfile::tempdir().unwrap();
        assert!(agent_skills_enabled(t.path()));
        let config = t.path().join(PROJECT_CONFIG);
        fs::write(&config, "{}").unwrap();
        assert!(agent_skills_enabled(t.path()));
        fs::write(&config, r#"{"agentSkills": true}"#).unwrap();
        assert!(agent_skills_enabled(t.path()));
        fs::write(&config, r#"{"agentSkills": false}"#).unwrap();
        assert!(!agent_skills_enabled(t.path()));
        fs::write(&config, "not json").unwrap();
        assert!(agent_skills_enabled(t.path()));
        for typo in [r#""false""#, r#""no""#, "0", "null"] {
            fs::write(&config, format!(r#"{{"agentSkills": {typo}}}"#)).unwrap();
            assert!(agent_skills_enabled(t.path()), "{typo}");
            assert!(crate::project_dependencies(t.path()).is_ok(), "{typo}");
            assert!(crate::project_plugin_paths(t.path()).is_ok(), "{typo}");
        }
    }
}
