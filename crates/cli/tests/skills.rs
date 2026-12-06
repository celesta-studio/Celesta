mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use celesta_registry_client::testing::TestRegistry;
use common::{Home, assert_exit, json_stdout, registry, run, stderr, stdout};
use serde_json::json;

const SKILL: &str = "---\nname: acme-charts\ndescription: Draw charts.\n---\nBody\n";

fn publish_skill(registry: &TestRegistry, version: &str) {
    registry.publish_with_files(
        "acme.charts",
        version,
        &["any"],
        json!({ "skills": ["skills/acme-charts"] }),
        &[(
            "skills/acme-charts/SKILL.md".to_owned(),
            SKILL.as_bytes().to_vec(),
        )],
    );
}

fn skills(home: &Home, project: &Path, args: &[&str]) -> Output {
    home.command()
        .current_dir(project)
        .arg("skills")
        .args(args)
        .output()
        .unwrap()
}

fn project_with_claude(home: &Home) -> std::path::PathBuf {
    let project = home.project("{}\n");
    fs::create_dir_all(project.join(".claude")).unwrap();
    project
}

#[test]
fn add_syncs_skills_into_existing_claude_folder() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = project_with_claude(&home);

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);
    assert_exit(&output, 0);
    let dir = project.join(".claude/skills/acme-charts");
    assert!(dir.join("SKILL.md").is_file());
    assert!(dir.join(".celesta-skill.json").is_file());
    assert!(
        stdout(&output).contains("added acme-charts (acme.charts 1.2.3) to .claude/skills"),
        "{}",
        stdout(&output)
    );
    assert!(!project.join(".agents").exists());
}

#[test]
fn add_without_agent_folders_writes_none() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = home.project("{}\n");

    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    assert!(!project.join(".claude").exists());
    assert!(!project.join(".agents").exists());
}

#[test]
fn remove_deletes_the_copy() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = project_with_claude(&home);
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    let output = run(&home, &registry, &project, &["remove", "acme.charts"]);
    assert_exit(&output, 0);
    assert!(!project.join(".claude/skills/acme-charts").exists());
    assert!(
        stdout(&output).contains("removed acme-charts from .claude/skills"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn install_json_sends_skill_changes_to_stderr() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    fs::create_dir_all(project.join(".claude")).unwrap();

    // Another user, whose store is empty, installs the lock.
    let other = Home::new();
    let output = run(&other, &registry, &project, &["install", "--json"]);
    assert_exit(&output, 0);
    let report = json_stdout(&output);
    assert_eq!(report["status"], "ok", "{report}");
    assert!(
        !stdout(&output).contains("added acme-charts"),
        "{}",
        stdout(&output)
    );
    assert!(
        stderr(&output).contains("added acme-charts (acme.charts 1.2.3) to .claude/skills"),
        "{}",
        stderr(&output)
    );
    assert!(
        project
            .join(".claude/skills/acme-charts/SKILL.md")
            .is_file()
    );
}

#[test]
fn skills_sync_creates_claude_skills() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    assert!(!project.join(".claude").exists());

    let output = skills(&home, &project, &["sync"]);
    assert_exit(&output, 0);
    assert!(
        project
            .join(".claude/skills/acme-charts/SKILL.md")
            .is_file()
    );
    assert!(
        stdout(&output).contains("added acme-charts (acme.charts 1.2.3) to .claude/skills"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn skills_sync_dry_run() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    let output = skills(&home, &project, &["sync", "--dry-run"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("acme-charts (acme.charts 1.2.3) to .claude/skills"),
        "{}",
        stdout(&output)
    );
    assert!(!project.join(".claude").exists());
}

#[test]
fn skills_list_states() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = project_with_claude(&home);
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    let output = skills(&home, &project, &["list"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains(".claude/skills/acme-charts  acme.charts 1.2.3  current"),
        "{}",
        stdout(&output)
    );

    fs::write(
        project.join(".claude/skills/acme-charts/SKILL.md"),
        "edited\n",
    )
    .unwrap();
    assert!(stdout(&skills(&home, &project, &["list"])).contains("modified"));

    fs::remove_dir_all(project.join(".claude/skills/acme-charts")).unwrap();
    assert!(stdout(&skills(&home, &project, &["list"])).contains("not synced"));
}

#[test]
fn skills_list_without_agent_folders_reports_not_synced() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    let output = skills(&home, &project, &["list"]);
    assert_exit(&output, 0);
    assert_eq!(
        stdout(&output).trim(),
        ".claude/skills/acme-charts  acme.charts 1.2.3  not synced"
    );
    assert!(!project.join(".claude").exists());
}

#[test]
fn skills_list_without_plugin_skills() {
    let home = Home::new();
    let project = home.project("{}\n");
    let output = skills(&home, &project, &["list"]);
    assert_exit(&output, 0);
    assert_eq!(stdout(&output).trim(), "no plugin skills");
}

#[test]
fn a_sync_failure_does_not_fail_add() {
    let home = Home::new();
    let registry = registry();
    publish_skill(&registry, "1.2.3");
    let project = project_with_claude(&home);
    fs::write(project.join(".claude/skills"), "not a folder").unwrap();

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);
    assert_exit(&output, 0);
    assert!(
        stderr(&output).contains("could not sync agent skills:"),
        "{}",
        stderr(&output)
    );
}
