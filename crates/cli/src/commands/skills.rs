//! `celesta skills`: copies the Agent Skills of the project's locked
//! plugins into its agent folders, and the same sync after a plugin
//! command.

use std::path::Path;
use std::process::ExitCode;

use celesta_plugin_host::{
    SkillState, SyncMode, SyncOptions, SyncReport, list_skills, read_project_skills, sync_skills,
};

use crate::report;

/// `celesta skills sync`: creates `.claude/skills` when the project has no
/// agent folder. Exits 1 only when the lock cannot be read or a write fails.
pub fn sync(root: &Path, force: bool, dry_run: bool) -> ExitCode {
    let options = SyncOptions {
        mode: SyncMode::Explicit,
        force,
        dry_run,
    };
    match run_sync(root, options) {
        Ok(report) => {
            print_report(&report, false);
            ExitCode::SUCCESS
        }
        Err(message) => {
            report::error(message);
            ExitCode::FAILURE
        }
    }
}

/// `celesta skills list`: one line per skill and target.
pub fn list(root: &Path) -> ExitCode {
    let skills = match read_project_skills(root) {
        Ok(skills) => skills,
        Err(error) => {
            report::error(error);
            return ExitCode::FAILURE;
        }
    };
    for warning in &skills.warnings {
        report::warn(warning);
    }
    let list = list_skills(root, &skills);
    for warning in &list.warnings {
        report::warn(warning);
    }
    let statuses = list.statuses;
    if statuses.is_empty() {
        println!("no plugin skills");
        return ExitCode::SUCCESS;
    }
    for status in statuses {
        let state = match status.state {
            SkillState::Current => "current",
            SkillState::Outdated => "outdated",
            SkillState::Modified => "modified",
            SkillState::NotSynced => "not synced",
            SkillState::Skipped => "skipped",
        };
        println!(
            "{}/{}  {} {}  {state}",
            status.target, status.name, status.plugin, status.version
        );
    }
    ExitCode::SUCCESS
}

/// The sync after a successful `add`, `remove`, project `install`, or
/// `update`. It never fails the command: what goes wrong is a warning.
pub(crate) fn sync_after_change(root: &Path) {
    sync_after_change_to(root, false);
}

/// [`sync_after_change`], printing change lines on stderr when
/// `changes_to_stderr`, so stdout can stay one JSON report.
pub(crate) fn sync_after_change_to(root: &Path, changes_to_stderr: bool) {
    let options = SyncOptions {
        mode: SyncMode::Automatic,
        force: false,
        dry_run: false,
    };
    match run_sync(root, options) {
        Ok(report) => print_report(&report, changes_to_stderr),
        Err(message) => report::warn(format!("could not sync agent skills: {message}")),
    }
}

fn run_sync(root: &Path, options: SyncOptions) -> Result<SyncReport, String> {
    let skills = read_project_skills(root).map_err(|error| error.to_string())?;
    sync_skills(root, &skills, options).map_err(|error| error.to_string())
}

fn print_report(sync: &SyncReport, changes_to_stderr: bool) {
    for warning in &sync.warnings {
        report::warn(warning);
    }
    for change in &sync.changes {
        if changes_to_stderr {
            eprintln!("{change}");
        } else {
            println!("{change}");
        }
    }
}
