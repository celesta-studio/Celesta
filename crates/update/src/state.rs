//! When the editor last looked for a newer Celesta and which version it
//! last told the user about, kept in [`STATE_FILE`] beside `settings.json`
//! so that a check never rewrites the user's settings.

use semver::Version;
use serde::{Deserialize, Serialize};
use std::io::{self, Write as _};
use std::path::Path;
use time::{Duration, OffsetDateTime};

/// The file in the user's Celesta settings folder.
pub const STATE_FILE: &str = "update-check.json";

/// How long the editor waits after a check before it checks on its own
/// again.
pub const CHECK_INTERVAL: Duration = Duration::hours(24);

/// What the last checks left behind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckState {
    /// When the editor last asked, whatever the answer.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub last_check: Option<OffsetDateTime>,
    /// The newer version the user was last told about, so each version is
    /// announced once.
    #[serde(default)]
    pub notified_version: Option<Version>,
}

impl CheckState {
    /// The state in `path`; a file that is missing or cannot be read reads
    /// as never checked, so a broken file cannot stop the checks.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes the state to `path` whole, replacing the old file at once,
    /// and makes its folder if needed.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let folder = path
            .parent()
            .ok_or_else(|| io::Error::other("the state file has no folder"))?;
        std::fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.write_all(b"\n")?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    /// Whether the editor should check on its own at `now`: never checked,
    /// [`CHECK_INTERVAL`] or more since, or a last check that is ahead of
    /// `now` (the clock was set back).
    pub fn is_due(&self, now: OffsetDateTime) -> bool {
        match self.last_check {
            None => true,
            Some(last) => last > now || now - last >= CHECK_INTERVAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;
    use time::macros::datetime;

    #[test]
    fn a_missing_file_reads_as_never_checked() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(
            CheckState::load(&folder.path().join(STATE_FILE)),
            CheckState::default()
        );
    }

    #[test]
    fn a_broken_file_reads_as_never_checked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(STATE_FILE);
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(CheckState::load(&path), CheckState::default());
    }

    #[test]
    fn state_round_trips() {
        let folder = tempfile::tempdir().unwrap();
        // The settings folder may not exist yet.
        let path = folder.path().join("Celesta").join(STATE_FILE);
        let state = CheckState {
            last_check: Some(datetime!(2026-12-06 12:00 UTC)),
            notified_version: Some("0.12.0".parse().unwrap()),
        };
        state.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"lastCheck\""), "{text}");
        assert!(text.contains("\"notifiedVersion\""), "{text}");
        assert_eq!(CheckState::load(&path), state);
    }

    #[test]
    fn due_after_a_day_not_before() {
        let now = datetime!(2026-12-06 12:00 UTC);
        let at = |time| CheckState {
            last_check: Some(time),
            notified_version: None,
        };
        assert!(CheckState::default().is_due(now));
        assert!(!at(now - Duration::hours(23)).is_due(now));
        assert!(at(now - Duration::hours(24)).is_due(now));
        // The clock was set back since: a stamp ahead of now does not hold
        // the checks off.
        assert!(at(now + Duration::hours(1)).is_due(now));
    }
}
