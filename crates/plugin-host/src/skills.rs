//! Agent Skills a plugin ships: reading a skill folder, hashing it, and the
//! marker that records which plugin a copied skill came from.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::is_valid_id;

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

/// Reads `SKILL.md` in `dir`: the `name:` and `description:` of its front
/// matter. The name must be a valid skill name equal to the folder name.
pub fn read_skill(dir: &Path) -> Result<SkillInfo, SkillError> {
    let file = dir.join("SKILL.md");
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
        if let Some(v) = line.strip_prefix("name:") {
            name = Some(unquote(v).to_string());
        } else if let Some(v) = line.strip_prefix("description:") {
            description = Some(unquote(v).to_string());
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
}

impl SkillMarker {
    /// The marker in `dir`; `None` when missing, unparsable, or naming an
    /// invalid plugin id.
    pub fn read(dir: &Path) -> Option<SkillMarker> {
        let bytes = fs::read(dir.join(SKILL_MARKER)).ok()?;
        let marker: SkillMarker = serde_json::from_slice(&bytes).ok()?;
        is_valid_id(&marker.plugin).then_some(marker)
    }

    pub fn write(&self, dir: &Path) -> io::Result<()> {
        let mut bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        bytes.push(b'\n');
        fs::write(dir.join(SKILL_MARKER), bytes)
    }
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
        let marker = SkillMarker {
            plugin: "my-plugin".into(),
            version: semver::Version::new(1, 2, 3),
            hash: "ab".repeat(32),
        };
        marker.write(t.path()).unwrap();
        let text = fs::read_to_string(t.path().join(SKILL_MARKER)).unwrap();
        assert!(text.ends_with('\n'));
        assert_eq!(SkillMarker::read(t.path()), Some(marker));
    }

    #[test]
    fn corrupt_marker_reads_as_none() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(SkillMarker::read(t.path()), None);
        fs::write(t.path().join(SKILL_MARKER), "not json").unwrap();
        assert_eq!(SkillMarker::read(t.path()), None);
        fs::write(
            t.path().join(SKILL_MARKER),
            r#"{"plugin":"Bad Id","version":"1.0.0","hash":"x"}"#,
        )
        .unwrap();
        assert_eq!(SkillMarker::read(t.path()), None);
    }
}
