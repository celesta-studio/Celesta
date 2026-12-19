//! The plugin commands keep a project's `.celesta/plugins/` declarations in
//! step with what the project uses.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use celesta_registry_client::testing::TestRegistry;
use common::{Home, assert_exit, registry, run};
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

    assert_exit(&run(&home, &registry, &project, &["add", "acme.charts"]), 0);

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

    assert_exit(&run(&home, &registry, &project, &["install"]), 0);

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
