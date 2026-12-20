//! The plugin commands keep a project's `.celesta/plugins/` declarations in
//! step with what the project uses.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use celesta_registry_client::testing::TestRegistry;
use common::{Home, assert_exit, registry, run, stderr};
use serde_json::json;

const TYPES: &str = "export declare function chart(): void;\n";
const PART: &str = "export type Axis = 'x' | 'y';\n";

fn publish_typed(registry: &TestRegistry, id: &str, version: &str) {
    registry.publish_with_files(
        id,
        version,
        &["any"],
        json!({ "module": "js/index.js", "types": "js/index.d.ts" }),
        &[
            (
                "js/index.js".to_owned(),
                b"export function chart() {}\n".to_vec(),
            ),
            ("js/index.d.ts".to_owned(), TYPES.as_bytes().to_vec()),
            ("js/axis.d.ts".to_owned(), PART.as_bytes().to_vec()),
        ],
    );
}

/// A project whose TypeScript support was set up: `.celesta/version.json`
/// marks it. The project is not trusted.
fn project_with_types(home: &Home) -> PathBuf {
    let project = home.project("{}\n");
    fs::create_dir_all(project.join(".celesta")).unwrap();
    fs::write(project.join(".celesta/version.json"), "{}\n").unwrap();
    project
}

fn declarations(project: &Path, id: &str) -> PathBuf {
    project.join(".celesta/plugins").join(id)
}

#[test]
fn add_copies_the_plugin_declarations_into_celesta() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = project_with_types(&home);

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);
    assert_exit(&output, 0);
    assert_eq!(stderr(&output), "");

    let folder = declarations(&project, "acme.charts");
    assert_eq!(
        fs::read_to_string(folder.join("index.d.ts")).unwrap(),
        TYPES
    );
    assert_eq!(fs::read_to_string(folder.join("axis.d.ts")).unwrap(), PART);
    assert!(!folder.join("index.js").exists());
}

#[test]
fn remove_drops_the_plugin_declarations() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = project_with_types(&home);
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    assert!(declarations(&project, "acme.charts").is_dir());

    assert_exit(
        &run(&home, &registry, &project, &["remove", "acme.charts"]),
        0,
    );

    assert!(!declarations(&project, "acme.charts").exists());
}

#[test]
fn install_copies_the_locked_plugin_declarations() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = project_with_types(&home);
    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);
    fs::remove_dir_all(project.join(".celesta/plugins")).unwrap();

    let output = run(&home, &registry, &project, &["install"]);
    assert_exit(&output, 0);
    assert_eq!(stderr(&output), "");

    assert!(
        declarations(&project, "acme.charts")
            .join("index.d.ts")
            .is_file()
    );
}

#[test]
fn a_project_without_typescript_support_gets_none() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = home.project("{}\n");

    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

    assert!(!project.join(".celesta").exists());
}

#[test]
fn a_plugin_missing_its_declarations_leaves_the_others_typed() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "zeta.charts", "1.0.0");
    // Names declarations it does not ship.
    registry.publish_with_files(
        "acme.widgets",
        "1.0.0",
        &["any"],
        json!({ "module": "js/index.js", "types": "js/index.d.ts" }),
        &[("js/index.js".to_owned(), b"export {};\n".to_vec())],
    );
    let project = project_with_types(&home);
    assert_exit(&run(&home, &registry, &project, &["add", "zeta.charts"]), 0);

    let output = run(&home, &registry, &project, &["add", "acme.widgets"]);

    assert_exit(&output, 0);
    assert_eq!(stderr(&output), "");
    assert_eq!(
        fs::read_to_string(declarations(&project, "zeta.charts").join("index.d.ts")).unwrap(),
        TYPES
    );
    assert!(!declarations(&project, "acme.widgets").exists());
}

/// A project that brings `acme.palette` in its own `plugins/` folder and
/// depends on nothing from the registry.
fn project_with_a_folder_plugin(home: &Home) -> PathBuf {
    let project = project_with_types(home);
    fs::write(
        project.join("celesta.config.json"),
        r#"{ "plugins": { "paths": ["./plugins"] } }"#,
    )
    .unwrap();
    let plugin = project.join("plugins/palette");
    fs::create_dir_all(plugin.join("js")).unwrap();
    let manifest = json!({
        "id": "acme.palette",
        "version": "0.1.0",
        "protocol": 1,
        "celesta": celesta_registry_client::testing::celesta_range(),
        "module": "js/index.js",
        "types": "js/index.d.ts",
    });
    fs::write(
        plugin.join("celesta-plugin.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(plugin.join("js/index.js"), "export {};\n").unwrap();
    fs::write(plugin.join("js/index.d.ts"), TYPES).unwrap();
    project
}

#[test]
fn install_and_update_type_a_project_with_only_its_own_plugin_folders() {
    let home = Home::new();
    let registry = registry();
    let project = project_with_a_folder_plugin(&home);
    let typed = declarations(&project, "acme.palette").join("index.d.ts");

    for args in [&["install"][..], &["install", "--json"], &["update"]] {
        let _ = fs::remove_dir_all(project.join(".celesta/plugins"));
        assert_exit(&run(&home, &registry, &project, args), 0);
        assert_eq!(fs::read_to_string(&typed).unwrap(), TYPES, "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_failed_refresh_warns_and_does_not_fail_the_command() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = project_with_types(&home);
    let outside = home.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, project.join(".celesta/node_modules")).unwrap();

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);

    assert_exit(&output, 0);
    let stderr = stderr(&output);
    assert!(
        stderr.contains("could not update the plugin declarations in .celesta"),
        "{stderr}"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn unreadable_settings_are_warned_about() {
    let home = Home::new();
    let registry = registry();
    publish_typed(&registry, "acme.charts", "1.2.3");
    let project = project_with_types(&home);
    let settings = home.settings();
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "{ not json").unwrap();

    let output = run(&home, &registry, &project, &["add", "acme.charts"]);

    assert_exit(&output, 0);
    let stderr = stderr(&output);
    assert!(
        stderr.contains("the plugin declarations in .celesta may miss plugins"),
        "{stderr}"
    );
    // The project's own plugins are still typed.
    assert!(
        declarations(&project, "acme.charts")
            .join("index.d.ts")
            .is_file()
    );
}
