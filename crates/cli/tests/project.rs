mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use common::{Home, assert_exit, json_stdout, registry, run, stderr, stdout};
use serde_json::{Value, json};

fn config(project: &Path) -> Value {
    serde_json::from_slice(&fs::read(project.join("celesta.config.json")).unwrap()).unwrap()
}

fn lock(project: &Path) -> Value {
    serde_json::from_slice(&fs::read(project.join("celesta.lock")).unwrap()).unwrap()
}

fn locked_version(project: &Path, id: &str) -> Option<String> {
    lock(project)["plugins"][id]["version"]
        .as_str()
        .map(str::to_owned)
}

#[test]
fn add_writes_config_lock_and_store() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);
    assert_exit(&output, 0);
    assert_eq!(
        config(&project)["plugins"]["dependencies"]["acme.charts"],
        "1.2.3"
    );
    assert_eq!(
        locked_version(&project, "acme.charts").as_deref(),
        Some("1.2.3")
    );
    assert!(home.store().join("acme.charts").join("1.2.3").is_dir());
    let stdout = stdout(&output);
    assert!(
        stdout.contains("added acme.charts 1.2.3, locked 1.2.3"),
        "{stdout}"
    );
    assert!(stdout.contains("installed acme.charts 1.2.3"), "{stdout}");
    assert_eq!(stderr(&output), "");
}

#[test]
fn add_works_from_a_subfolder_and_with_project() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    let inner = project.join("src");
    fs::create_dir_all(&inner).unwrap();

    assert_exit(&run(&home, &registry, &inner, &["add", "acme.charts"]), 0);
    assert!(project.join("celesta.lock").is_file());
    assert!(!inner.join("celesta.lock").exists());

    let output = home
        .with_registry(&registry)
        .args(["plugin", "remove", "acme.charts", "--project"])
        .arg(&inner)
        .output()
        .unwrap();
    assert_exit(&output, 0);
    assert_eq!(config(&project), json!({}));
}

#[test]
fn add_with_a_requirement_writes_it() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    registry.publish("acme.charts", "2.0.0", &["any"]);
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "acme.charts@1.2"]);
    assert_exit(&output, 0);
    assert_eq!(
        config(&project)["plugins"]["dependencies"]["acme.charts"],
        "1.2"
    );
    assert_eq!(
        locked_version(&project, "acme.charts").as_deref(),
        Some("1.2.3")
    );
    assert!(
        stdout(&output).contains("added acme.charts 1.2, locked 1.2.3"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_failed_add_leaves_the_project_as_it_was() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let text = "{\n    \"name\": \"demo\",\n    \"render\": { \"fps\": 30 }\n}\n";
    let project = home.project(text);

    for spec in ["acme.missing", "acme.charts@9"] {
        let output = run(&home, &registry, &project, &["add", spec]);
        assert_exit(&output, 1);
        assert!(
            stderr(&output).contains("celesta: error: "),
            "{}",
            stderr(&output)
        );
        assert_eq!(
            fs::read_to_string(project.join("celesta.config.json")).unwrap(),
            text,
            "{spec}"
        );
        assert!(!project.join("celesta.lock").exists(), "{spec}");
    }
}

#[test]
fn a_failed_add_puts_the_previous_lock_back() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    let config_before = fs::read(project.join("celesta.config.json")).unwrap();
    let lock_before = fs::read(project.join("celesta.lock")).unwrap();

    let output = run(&home, &registry, &project, &["add", "acme.charts@9"]);
    assert_exit(&output, 1);
    assert_eq!(
        fs::read(project.join("celesta.config.json")).unwrap(),
        config_before
    );
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), lock_before);
}

#[test]
fn add_refuses_a_media_plugin_without_pin() {
    let home = Home::new();
    let registry = registry();
    registry.publish_with_roles("acme.codec", "1.0.0", &["any"], &["media"]);
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "acme.codec"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains(
            "celesta: error: acme.codec is a media plugin; install it for every project with `celesta plugin install --global acme.codec`, or pin it to this project with --pin"
        ),
        "{}",
        stderr(&output)
    );
    assert_eq!(config(&project), json!({}));
    assert!(!project.join("celesta.lock").exists());
}

#[test]
fn add_pin_locks_a_media_plugin() {
    let home = Home::new();
    let registry = registry();
    registry.publish_with_roles("acme.codec", "1.0.0", &["any"], &["media"]);
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "acme.codec", "--pin"]);
    assert_exit(&output, 0);
    assert_eq!(
        locked_version(&project, "acme.codec").as_deref(),
        Some("1.0.0")
    );

    let output = run(&home, &registry, &project, &["add", "acme.charts", "--pin"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("celesta: error: --pin is for media plugins"),
        "{}",
        stderr(&output)
    );
    assert!(locked_version(&project, "acme.charts").is_none());
}

#[test]
fn remove_drops_config_and_lock_entries() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    registry.publish("acme.graphs", "0.1.0", &["any"]);
    let project = home.project("{ \"name\": \"demo\" }\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    assert_exit(&run(&home, &registry, &project, &["add", "acme.graphs"]), 0);

    // Without a registry: remove needs no network.
    let output = home
        .command()
        .current_dir(&project)
        .args(["plugin", "remove", "acme.charts"])
        .output()
        .unwrap();
    assert_exit(&output, 0);
    assert_eq!(stdout(&output), "removed acme.charts\n");
    assert_eq!(
        config(&project),
        json!({ "name": "demo", "plugins": { "dependencies": { "acme.graphs": "0.1.0" } } })
    );
    assert!(locked_version(&project, "acme.charts").is_none());
    assert_eq!(
        locked_version(&project, "acme.graphs").as_deref(),
        Some("0.1.0")
    );

    let output = home
        .command()
        .current_dir(&project)
        .args(["plugin", "remove", "acme.charts"])
        .output()
        .unwrap();
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("celesta: error: acme.charts is not a dependency of this project"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn install_locked_fails_on_an_orphan_entry() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    fs::write(project.join("celesta.config.json"), "{}\n").unwrap();
    let lock_before = fs::read(project.join("celesta.lock")).unwrap();

    let output = run(&home, &registry, &project, &["install", "--locked"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("celesta.lock does not match celesta.config.json for acme.charts"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), lock_before);
}

#[test]
fn install_locked_refuses_a_blocked_held_version() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    registry.advisories(json!([{
        "id": "CELESTA-2026-0009",
        "plugin": "acme.charts",
        "versions": "<1.2.4",
        "title": "Bad",
        "description": "Does bad things.",
        "fixed": "1.2.4",
        "published": "2026-11-01T00:00:00Z",
    }]));

    // The store holds the locked version, which the advisory now blocks.
    for args in [&["install", "--locked"][..], &["install"]] {
        let output = run(&home, &registry, &project, args);
        assert_exit(&output, 1);
        assert!(
            stderr(&output).contains(
                "celesta: error: acme.charts 1.2.3 is blocked by advisory CELESTA-2026-0009; run `celesta plugin update acme.charts`"
            ),
            "{}",
            stderr(&output)
        );
        assert!(
            !stdout(&output).contains("is satisfied"),
            "{}",
            stdout(&output)
        );
    }
}

#[test]
fn install_offline_fails_for_a_missing_version() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    // Another user, whose store is empty.
    let other = Home::new();
    let output = run(&other, &registry, &project, &["install", "--offline"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("acme.charts 1.2.3"),
        "{}",
        stderr(&output)
    );
    assert!(!other.store().join("acme.charts").exists());

    let output = run(
        &other,
        &registry,
        &project,
        &["install", "--offline", "--json"],
    );
    assert_exit(&output, 1);
    assert_eq!(stderr(&output), "");
    let report = json_stdout(&output);
    assert_eq!(report["status"], "error");
    assert_eq!(report["error"]["code"], "plugin_missing");
    assert_eq!(
        report["plugins"],
        json!([
            { "scope": "project", "id": "acme.charts", "version": "1.2.3", "status": "missing" }
        ])
    );
}

#[test]
fn install_without_the_registry_uses_the_store() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    let install = |home: &Home| {
        home.command()
            .current_dir(&project)
            .args(["plugin", "install"])
            .output()
            .unwrap()
    };
    let output = install(&home);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("celesta.lock is satisfied"),
        "{}",
        stdout(&output)
    );

    // A store without the locked version needs the registry.
    let output = install(&Home::new());
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("celesta: error: could not fetch "),
        "{}",
        stderr(&output)
    );
}

#[test]
fn install_without_a_lock_locks() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project(r#"{ "plugins": { "dependencies": { "acme.charts": "1" } } }"#);

    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert_eq!(
        locked_version(&project, "acme.charts").as_deref(),
        Some("1.2.3")
    );
    let stdout = stdout(&output);
    assert!(stdout.contains("installed acme.charts 1.2.3"), "{stdout}");
    assert!(stdout.contains("wrote celesta.lock"), "{stdout}");

    // The lock now checks out, so a second run installs nothing.
    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert_eq!(trimmed_stdout(&output), "celesta.lock is satisfied");
}

/// Stdout without its trailing newline.
fn trimmed_stdout(output: &Output) -> String {
    stdout(output).trim_end().to_owned()
}

#[test]
fn install_downloads_what_the_lock_names() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    // A newer version does not move the lock.
    registry.publish("acme.charts", "1.3.0", &["any"]);
    let lock_before = fs::read(project.join("celesta.lock")).unwrap();

    let other = Home::new();
    let output = run(&other, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert_eq!(
        trimmed_stdout(&output),
        "installed acme.charts 1.2.3\ncelesta.lock is satisfied"
    );
    assert!(other.store().join("acme.charts").join("1.2.3").is_dir());
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), lock_before);
}

#[test]
fn update_moves_to_the_newest_match() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    registry.publish("acme.charts", "1.3.0", &["any"]);
    registry.publish("acme.charts", "2.0.0", &["any"]);

    let output = run(&home, &registry, &project, &["update"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("acme.charts 1.2.3 -> 1.3.0"),
        "{}",
        stdout(&output)
    );
    assert_eq!(
        locked_version(&project, "acme.charts").as_deref(),
        Some("1.3.0")
    );

    let output = run(&home, &registry, &project, &["update", "acme.charts"]);
    assert_exit(&output, 0);
    assert_eq!(trimmed_stdout(&output), "celesta.lock is up to date");

    let output = run(&home, &registry, &project, &["update", "acme.graphs"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains("celesta: error: acme.graphs is not a dependency of this project"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn update_outside_a_project_does_nothing() {
    let home = Home::new();
    let registry = registry();
    let folder = home.path().join("loose");
    fs::create_dir_all(&folder).unwrap();

    let output = run(&home, &registry, &folder, &["update"]);
    assert_exit(&output, 0);
    assert_eq!(
        trimmed_stdout(&output),
        "this project has no registry plugins"
    );
    assert_eq!(stderr(&output), "");
    assert!(!folder.join("celesta.lock").exists());
    assert!(!home.store().join(".projects.json").exists());
}

#[test]
fn yanked_locked_version_is_warned_about() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    registry.edit("acme.charts", "1.2.3", |entry| {
        entry["yanked"] = json!(true)
    });

    // Another user installs the locked version, yanked or not.
    let other = Home::new();
    let output = run(&other, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert!(
        stderr(&output)
            .contains("celesta: warning: acme.charts 1.2.3 is locked and has been yanked"),
        "{}",
        stderr(&output)
    );
    assert!(other.store().join("acme.charts").join("1.2.3").is_dir());
}

#[test]
fn deprecation_names_the_replacement() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.charts", "1.2.3", &["any"]);
    registry.edit("acme.charts", "1.2.3", |entry| {
        entry["deprecated"] = json!({ "message": "no longer kept", "replacement": "acme.graphs" });
    });
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);
    assert_exit(&output, 0);
    let expected = "celesta: warning: acme.charts 1.2.3 is deprecated: no longer kept (use acme.graphs instead)";
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));

    let other = Home::new();
    let output = run(&other, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
}

#[test]
fn install_without_any_plugins_does_nothing() {
    let home = Home::new();
    let registry = registry();
    let project = home.project("{ \"name\": \"demo\" }\n");

    // With a registry and without one to reach.
    let with_registry = run(&home, &registry, &project, &["install"]);
    let without_registry = home
        .command()
        .current_dir(&project)
        .args(["plugin", "install"])
        .output()
        .unwrap();
    for output in [with_registry, without_registry] {
        assert_exit(&output, 0);
        assert_eq!(
            trimmed_stdout(&output),
            "this project has no registry plugins"
        );
        assert_eq!(stderr(&output), "");
    }
    assert!(!project.join("celesta.lock").exists());
}

#[test]
fn install_json_reports_the_lock_and_each_plugin() {
    let home = Home::new();
    let registry = registry();
    let other_target = if cfg!(windows) {
        "linux-x86_64"
    } else {
        "windows-x86_64"
    };
    registry.publish("acme.charts", "1.2.3", &["any"]);
    registry.publish_with_roles("acme.codec", "1.0.0", &[other_target], &["media"]);
    let project = home.project(
        &json!({
            "plugins": {
                "dependencies": { "acme.charts": "1", "acme.codec": "1" },
                "targets": [other_target],
            }
        })
        .to_string(),
    );
    let output = run(&home, &registry, &project, &["install", "--json"]);
    assert_exit(&output, 0);
    let report = json_stdout(&output);
    assert_eq!(report["command"], "install");
    assert_eq!(report["scope"], "project");
    assert_eq!(report["lockfile"], "written");
    assert_eq!(
        report["plugins"],
        json!([
            { "scope": "project", "id": "acme.charts", "version": "1.2.3", "status": "installed" },
            { "scope": "project", "id": "acme.codec", "version": "1.0.0", "status": "skipped", "reason": "no_build" }
        ])
    );

    let output = run(
        &home,
        &registry,
        &project,
        &["install", "--locked", "--offline", "--json"],
    );
    assert_exit(&output, 0);
    let report = json_stdout(&output);
    assert_eq!(report["lockfile"], "satisfied");
    assert_eq!(report["plugins"][0]["status"], "already_installed");
    assert_eq!(report["plugins"][1]["status"], "skipped");
}

#[test]
fn install_json_reports_a_written_lock_even_if_download_fails() {
    let home = Home::new();
    let registry = registry();
    let project = home.project(r#"{ "plugins": { "dependencies": { "acme.charts": "1" } } }"#);
    let output = run(&home, &registry, &project, &["install", "--json"]);
    assert_exit(&output, 1);
    let report = json_stdout(&output);
    assert_eq!(report["error"]["code"], "plugin_not_found");
    assert!(report.get("lockfile").is_none());
    assert!(!project.join("celesta.lock").exists());

    registry.publish("acme.charts", "1.2.3", &["any"]);
    fs::remove_file(
        registry
            .served_dir()
            .join("archives/acme.charts/1.2.3/any.zip"),
    )
    .unwrap();
    let output = run(&home, &registry, &project, &["install", "--json"]);
    assert_exit(&output, 1);
    let report = json_stdout(&output);
    assert_eq!(report["error"]["code"], "install_failed");
    assert_eq!(report["lockfile"], "written");
    assert_eq!(
        locked_version(&project, "acme.charts").as_deref(),
        Some("1.2.3")
    );
}

/// `sharevox` 1.0.0 needing `voicevox` `^0.12.0`, both in `registry`.
fn publish_sharevox(registry: &celesta_registry_client::testing::TestRegistry) {
    registry.publish("voicevox", "0.12.0", &["any"]);
    registry.publish("sharevox", "1.0.0", &["any"]);
    registry.edit("sharevox", "1.0.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^0.12.0" })
    });
}

#[test]
fn an_added_dependency_names_its_transitive_locks() {
    let home = Home::new();
    let registry = registry();
    publish_sharevox(&registry);
    let project = home.project("{}\n");

    let output = run(&home, &registry, &project, &["add", "sharevox"]);
    assert_exit(&output, 0);
    let stdout = stdout(&output);
    assert!(
        stdout.contains("locked voicevox 0.12.0 (needed by sharevox)\n"),
        "{stdout}"
    );
    assert!(!stdout.contains("locked sharevox"), "{stdout}");
    assert_eq!(
        locked_version(&project, "voicevox").as_deref(),
        Some("0.12.0")
    );
}

#[test]
fn removing_a_needed_plugin_says_it_stays() {
    let home = Home::new();
    let registry = registry();
    publish_sharevox(&registry);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "voicevox"]), 0);
    assert_exit(&run(&home, &registry, &project, &["add", "sharevox"]), 0);

    let output = run(&home, &registry, &project, &["remove", "voicevox"]);
    assert_exit(&output, 0);
    assert_eq!(
        stdout(&output),
        "removed voicevox\nvoicevox stays locked: sharevox needs it\n"
    );
    assert_eq!(
        locked_version(&project, "voicevox").as_deref(),
        Some("0.12.0")
    );
}

#[test]
fn install_names_the_transitive_locks_it_writes() {
    let home = Home::new();
    let registry = registry();
    publish_sharevox(&registry);
    let project = home.project("{ \"plugins\": { \"dependencies\": { \"sharevox\": \"1\" } } }\n");

    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    let stdout = stdout(&output);
    assert!(
        stdout.contains("locked voicevox 0.12.0 (needed by sharevox)\n"),
        "{stdout}"
    );
}

#[test]
fn update_moves_a_plugin_locked_only_as_a_dependency() {
    let home = Home::new();
    let registry = registry();
    publish_sharevox(&registry);
    let project = home.project("{}\n");
    assert_exit(&run(&home, &registry, &project, &["add", "sharevox"]), 0);
    registry.publish("voicevox", "0.12.1", &["any"]);
    registry.publish("sharevox", "1.1.0", &["any"]);
    registry.edit("sharevox", "1.1.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^0.12.0" })
    });

    let output = run(&home, &registry, &project, &["update", "voicevox"]);
    assert_exit(&output, 0);
    assert_eq!(
        trimmed_stdout(&output),
        "voicevox 0.12.0 -> 0.12.1 (needed by sharevox)\ninstalled voicevox 0.12.1"
    );
    assert_eq!(
        locked_version(&project, "sharevox").as_deref(),
        Some("1.0.0")
    );
    // The config still lists only what the project asked for.
    assert_eq!(
        config(&project)["plugins"]["dependencies"],
        json!({ "sharevox": "1.0.0" })
    );
}

#[test]
fn a_lock_with_transitive_entries_is_satisfied_and_installs_locked() {
    let home = Home::new();
    let registry = registry();
    publish_sharevox(&registry);
    let project = home.project("{ \"plugins\": { \"dependencies\": { \"sharevox\": \"1\" } } }\n");
    assert_exit(&run(&home, &registry, &project, &["install"]), 0);
    let lock_before = fs::read(project.join("celesta.lock")).unwrap();

    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert_eq!(trimmed_stdout(&output), "celesta.lock is satisfied");
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), lock_before);

    let other = Home::new();
    let output = run(&other, &registry, &project, &["install", "--locked"]);
    assert_exit(&output, 0);
    assert!(other.store().join("voicevox").join("0.12.0").is_dir());
    assert!(other.store().join("sharevox").join("1.0.0").is_dir());
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), lock_before);
}

#[test]
fn updating_a_plugin_moves_a_dependency_whose_id_sorts_first() {
    let home = Home::new();
    let registry = registry();
    registry.publish("acme.lib", "1.0.0", &["any"]);
    registry.publish("acme.tool", "1.0.0", &["any"]);
    let project = home.project(
        "{ \"plugins\": { \"dependencies\": { \"acme.lib\": \"*\", \"acme.tool\": \"^1\" } } }\n",
    );
    assert_exit(&run(&home, &registry, &project, &["install"]), 0);
    registry.publish("acme.lib", "2.0.0", &["any"]);
    registry.publish("acme.tool", "1.1.0", &["any"]);
    registry.edit("acme.tool", "1.1.0", |entry| {
        entry["dependencies"] = json!({ "acme.lib": "^2" })
    });

    let output = run(&home, &registry, &project, &["update", "acme.tool"]);
    assert_exit(&output, 0);
    assert_eq!(
        trimmed_stdout(&output),
        "acme.lib 1.0.0 -> 2.0.0 (needed by acme.tool)\nacme.tool 1.0.0 -> 1.1.0\n\
         installed acme.lib 2.0.0\ninstalled acme.tool 1.1.0"
    );
    assert_eq!(
        locked_version(&project, "acme.lib").as_deref(),
        Some("2.0.0")
    );
    assert_eq!(
        locked_version(&project, "acme.tool").as_deref(),
        Some("1.1.0")
    );
}

/// Writes a built plugin `id` at `version` into `folder`, needing
/// `dependencies`.
fn write_folder_plugin(folder: &Path, id: &str, version: &str, dependencies: Value) {
    fs::create_dir_all(folder).unwrap();
    let manifest = json!({
        "id": id,
        "version": version,
        "name": "Tool",
        "protocol": 1,
        "celesta": celesta_registry_client::testing::celesta_range(),
        "roles": ["content"],
        "dependencies": dependencies,
    });
    fs::write(
        folder.join("celesta-plugin.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
}

#[test]
fn add_without_a_version_uses_a_dependency_only_a_project_folder_has() {
    let home = Home::new();
    let registry = registry();
    registry.publish("voicevox", "2.0.0", &["any"]);
    registry.publish("sharevox", "1.0.0", &["any"]);
    registry.edit("sharevox", "1.0.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^1" })
    });
    let project = home.project("{ \"plugins\": { \"paths\": [\"./plugins\"] } }\n");
    write_folder_plugin(
        &project.join("plugins").join("voicevox"),
        "voicevox",
        "1.0.0",
        json!({}),
    );

    let output = run(&home, &registry, &project, &["add", "sharevox"]);
    assert_exit(&output, 0);
    assert_eq!(
        config(&project)["plugins"]["dependencies"],
        json!({ "sharevox": "1.0.0" })
    );
    assert_eq!(lock(&project)["local"]["voicevox"]["version"], "1.0.0");
    assert_eq!(
        locked_version(&project, "sharevox").as_deref(),
        Some("1.0.0")
    );
}

#[test]
fn add_without_a_version_stays_within_the_project_requirements() {
    let home = Home::new();
    let registry = registry();
    registry.publish("voicevox", "1.0.0", &["any"]);
    registry.publish("voicevox", "2.0.0", &["any"]);
    registry.publish("sharevox", "1.0.0", &["any"]);
    registry.edit("sharevox", "1.0.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^1" })
    });
    registry.publish("sharevox", "2.0.0", &["any"]);
    registry.edit("sharevox", "2.0.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^2" })
    });
    let project = home.project("{ \"plugins\": { \"dependencies\": { \"voicevox\": \"^1\" } } }\n");
    assert_exit(&run(&home, &registry, &project, &["install"]), 0);

    let output = run(&home, &registry, &project, &["add", "sharevox"]);
    assert_exit(&output, 0);
    assert_eq!(
        config(&project)["plugins"]["dependencies"]["sharevox"],
        "1.0.0"
    );
    assert_eq!(
        locked_version(&project, "sharevox").as_deref(),
        Some("1.0.0")
    );
    assert_eq!(
        locked_version(&project, "voicevox").as_deref(),
        Some("1.0.0")
    );
}

/// A project locking `sharevox` 0.12.0 in a format 1 lock, written before
/// its dependencies were known, while the build in `home`'s store needs
/// `voicevox` ^1, which the lock does not name.
fn format_one_lock_of_a_plugin_that_needs_another(
    home: &Home,
    registry: &celesta_registry_client::testing::TestRegistry,
) -> std::path::PathBuf {
    use celesta_registry_client::testing::{plugin_files, tree_of, write_files};

    registry.publish("voicevox", "1.0.0", &["any"]);
    registry.publish("sharevox", "0.12.0", &["any"]);
    registry.edit("sharevox", "0.12.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^1" })
    });
    let project =
        home.project("{ \"plugins\": { \"dependencies\": { \"sharevox\": \"^0.12\" } } }\n");
    assert_exit(&run(home, registry, &project, &["install"]), 0);

    // The build as published with its manifest's dependencies.
    let mut files = plugin_files("sharevox", "0.12.0", "any");
    let mut manifest: Value = serde_json::from_slice(&files[0].1).unwrap();
    manifest["dependencies"] = json!({ "voicevox": "^1" });
    files[0].1 = serde_json::to_vec_pretty(&manifest).unwrap();
    let build = home.store().join("sharevox").join("0.12.0");
    fs::remove_dir_all(&build).unwrap();
    write_files(&build, &files);

    let mut written = lock(&project);
    written["format"] = json!(1);
    let sharevox = &mut written["plugins"]["sharevox"];
    sharevox.as_object_mut().unwrap().remove("dependencies");
    sharevox["targets"]["any"]["treeHash"] = json!(tree_of(&files).to_string());
    written["plugins"]
        .as_object_mut()
        .unwrap()
        .remove("voicevox");
    fs::write(
        project.join("celesta.lock"),
        serde_json::to_vec_pretty(&written).unwrap(),
    )
    .unwrap();
    project
}

#[test]
fn install_locked_refuses_a_lock_that_misses_what_a_build_needs() {
    let home = Home::new();
    let registry = registry();
    let project = format_one_lock_of_a_plugin_that_needs_another(&home, &registry);
    let before = fs::read(project.join("celesta.lock")).unwrap();

    let output = run(&home, &registry, &project, &["install", "--locked"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains(
            "celesta: error: celesta.lock is out of date: sharevox needs voicevox ^1, which it does not lock; run `celesta plugin update sharevox`"
        ),
        "{}",
        stderr(&output)
    );
    assert!(
        !stdout(&output).contains("is satisfied"),
        "{}",
        stdout(&output)
    );
    assert_eq!(fs::read(project.join("celesta.lock")).unwrap(), before);

    let output = run(
        &home,
        &registry,
        &project,
        &["install", "--locked", "--json"],
    );
    assert_exit(&output, 1);
    assert_eq!(json_stdout(&output)["error"]["code"], "lock_out_of_date");
}

#[test]
fn install_locks_again_what_a_build_needs_and_the_lock_misses() {
    let home = Home::new();
    let registry = registry();
    let project = format_one_lock_of_a_plugin_that_needs_another(&home, &registry);

    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    let stdout = stdout(&output);
    assert!(
        stdout.contains("locked voicevox 1.0.0 (needed by sharevox)\n"),
        "{stdout}"
    );
    assert!(stdout.contains("wrote celesta.lock"), "{stdout}");
    assert!(!stdout.contains("is satisfied"), "{stdout}");
    assert_eq!(
        locked_version(&project, "voicevox").as_deref(),
        Some("1.0.0")
    );
}

#[test]
fn adding_a_locked_dependency_keeps_the_plugin_that_needs_it() {
    let home = Home::new();
    let registry = registry();
    registry.publish("voicevox", "1.0.0", &["any"]);
    registry.publish("sharevox", "1.0.0", &["any"]);
    registry.edit("sharevox", "1.0.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^1" })
    });
    let project = home.project("{ \"plugins\": { \"dependencies\": { \"sharevox\": \"*\" } } }\n");
    assert_exit(&run(&home, &registry, &project, &["install"]), 0);
    registry.publish("voicevox", "1.5.0", &["any"]);
    registry.publish("voicevox", "2.0.0", &["any"]);
    registry.publish("sharevox", "1.1.0", &["any"]);
    registry.edit("sharevox", "1.1.0", |entry| {
        entry["dependencies"] = json!({ "voicevox": "^2" })
    });

    let output = run(&home, &registry, &project, &["add", "voicevox"]);
    assert_exit(&output, 0);
    assert_eq!(
        config(&project)["plugins"]["dependencies"],
        json!({ "sharevox": "*", "voicevox": "1.5.0" })
    );
    assert_eq!(
        locked_version(&project, "sharevox").as_deref(),
        Some("1.0.0")
    );
    assert_eq!(
        locked_version(&project, "voicevox").as_deref(),
        Some("1.5.0")
    );
}
