mod common;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use celesta_plugin_host::{
    CELESTA_VERSION, LOCK_FILE, LockProblem, Lockfile, PROJECT_CONFIG, RELEASE_TARGETS,
    UserSettings, project_dependencies,
};
use celesta_registry_client::{
    ClientError, Environment, PROJECTS_FILE, ProjectError, Registry, Store, Transport,
    TransportError, Update, install_global, install_locked, local_lock_is_current, lock_project,
};
use celesta_registry_format::{Hash, Target, tree_hash};
use common::{BASE, TestRegistry, at, plugin_files, tree_of, write_files};
use semver::{Version, VersionReq};
use serde_json::json;
use tempfile::TempDir;
use time::OffsetDateTime;

const ID: &str = "acme.tool";
const MAC: &str = "macos-aarch64";
const WIN: &str = "windows-x86_64";
/// Every target a project without `plugins.targets` builds for.
const RELEASE: [&str; 5] = RELEASE_TARGETS;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn now() -> OffsetDateTime {
    at("2026-11-20T01:00:00Z")
}

fn host() -> Target {
    Target::parse(MAC).unwrap()
}

/// A transport that fails the test if anything is fetched.
struct Panicking;

impl Transport for Panicking {
    fn open(&self, url: &str) -> Result<Box<dyn Read + Send + '_>, TransportError> {
        panic!("fetched {url}");
    }
}

/// One machine: its registry cache and store, in folders of their own.
struct Machine {
    home: TempDir,
    registry: Registry,
    store: Store,
    celesta: Version,
    host: Target,
    bundled: Option<PathBuf>,
}

impl Machine {
    fn new(registry: &TestRegistry) -> Self {
        let home = TempDir::new().unwrap();
        let client = registry.client(&home.path().join("registry-cache"));
        Self::with_registry(home, client)
    }

    /// A machine whose registry fetches nothing.
    fn offline(registry: &TestRegistry) -> Self {
        let home = TempDir::new().unwrap();
        let client = Registry::new(
            BASE,
            registry.root_key(),
            Box::new(Panicking),
            home.path().join("registry-cache"),
        );
        Self::with_registry(home, client)
    }

    fn with_registry(home: TempDir, registry: Registry) -> Self {
        let store = Store::new(home.path().join("registry"));
        Self {
            home,
            registry,
            store,
            celesta: v(CELESTA_VERSION),
            host: host(),
            bundled: None,
        }
    }

    fn env(&self) -> Environment<'_> {
        Environment {
            registry: &self.registry,
            store: &self.store,
            celesta: &self.celesta,
            host: &self.host,
            bundled: self.bundled.as_deref(),
            now: now(),
            progress: None,
        }
    }

    fn installed(&self, id: &str, version: &str) -> Option<Hash> {
        tree_hash(&self.store.path(id, &v(version))).ok()
    }
}

/// A project folder whose `celesta.config.json` depends on `dependencies`.
fn project(dependencies: &[(&str, &str)]) -> TempDir {
    let root = TempDir::new().unwrap();
    write_config(root.path(), dependencies);
    root
}

fn write_config(root: &Path, dependencies: &[(&str, &str)]) {
    let dependencies: serde_json::Map<_, _> = dependencies
        .iter()
        .map(|(id, req)| ((*id).to_owned(), json!(req)))
        .collect();
    fs::write(
        root.join(PROJECT_CONFIG),
        serde_json::to_vec(&json!({ "plugins": { "dependencies": dependencies } })).unwrap(),
    )
    .unwrap();
}

/// The tree hash of the host build of `version` as published.
fn host_tree(version: &str) -> Hash {
    tree_of(&plugin_files(ID, version, MAC))
}

/// A registry with `acme.tool` 1.0.0 for every release target, a project
/// depending on it, and the project locked on a first machine.
fn locked() -> (TestRegistry, TempDir) {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project(&[(ID, "1")]);
    let first = Machine::new(&registry);
    lock_project(&first.env(), root.path(), &Update::Keep).unwrap();
    (registry, root)
}

#[test]
fn lock_then_install_on_another_machine() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project(&[(ID, "1")]);

    let first = Machine::new(&registry);
    let outcome = lock_project(&first.env(), root.path(), &Update::Keep).unwrap();
    assert_eq!(outcome.installed, vec![(ID.to_owned(), v("1.0.0"))]);
    assert!(outcome.warnings.is_empty(), "{:?}", outcome.warnings);
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock, outcome.lock);
    assert_eq!(lock.celesta, v(CELESTA_VERSION));
    let locked = &lock.plugins[ID];
    assert_eq!(locked.version, v("1.0.0"));
    assert_eq!(locked.registry, BASE);
    assert_eq!(locked.targets.len(), RELEASE.len());
    let expected = lock.artifact(ID, &host()).unwrap().tree_hash;
    assert_eq!(expected, host_tree("1.0.0"));
    assert_eq!(first.installed(ID, "1.0.0"), Some(expected));

    // Locking again keeps the lock and installs nothing.
    let again = lock_project(&first.env(), root.path(), &Update::Keep).unwrap();
    assert!(again.installed.is_empty());
    assert_eq!(again.lock, lock);

    // The first machine's store is gone; a second one installs the same
    // folder from the lock.
    fs::remove_dir_all(first.home.path().join("registry")).unwrap();
    let lock_bytes = fs::read(root.path().join(LOCK_FILE)).unwrap();
    let second = Machine::new(&registry);
    let outcome = install_locked(&second.env(), root.path(), false).unwrap();
    assert_eq!(outcome.installed, vec![(ID.to_owned(), v("1.0.0"))]);
    assert!(outcome.skipped.is_empty());
    assert_eq!(second.installed(ID, "1.0.0"), Some(expected));
    assert_eq!(fs::read(root.path().join(LOCK_FILE)).unwrap(), lock_bytes);
}

#[test]
fn a_satisfied_lock_needs_no_network() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project(&[(ID, "1")]);
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();

    let offline = Machine {
        store: machine.store.clone(),
        ..Machine::offline(&registry)
    };
    let outcome = install_locked(&offline.env(), root.path(), false).unwrap();
    assert!(outcome.installed.is_empty());
    assert!(outcome.skipped.is_empty());
}

#[test]
fn a_bundled_copy_satisfies_install() {
    let (registry, root) = locked();
    let bundled = TempDir::new().unwrap();
    write_files(&bundled.path().join(ID), &plugin_files(ID, "1.0.0", MAC));

    let mut machine = Machine::offline(&registry);
    machine.bundled = Some(bundled.path().to_path_buf());
    let outcome = install_locked(&machine.env(), root.path(), false).unwrap();
    assert!(outcome.installed.is_empty());
    assert_eq!(machine.installed(ID, "1.0.0"), None);

    // A bundled copy with other files does not.
    write_files(
        &bundled.path().join(ID),
        &[("data/extra.txt".to_owned(), b"x".to_vec())],
    );
    let error = install_locked(&machine.env(), root.path(), true).unwrap_err();
    assert!(matches!(error, ProjectError::Missing { .. }), "{error}");
}

#[test]
fn offline_reports_what_is_missing() {
    let (registry, root) = locked();
    let machine = Machine::offline(&registry);
    let error = install_locked(&machine.env(), root.path(), true).unwrap_err();
    assert!(matches!(error, ProjectError::Missing { .. }), "{error:?}");
    assert_eq!(
        error.to_string(),
        "acme.tool 1.0.0 is not installed, and this run is offline"
    );
}

#[test]
fn a_withdrawn_locked_version_fails() {
    let (registry, root) = locked();
    registry.edit(ID, "1.0.0", |entry| {
        entry["yanked"] = json!(true);
        entry["withdrawn"] = json!(true);
    });
    let machine = Machine::new(&registry);
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(matches!(error, ProjectError::Withdrawn { .. }), "{error:?}");
    assert_eq!(
        error.to_string(),
        "acme.tool 1.0.0 is no longer distributed"
    );
    assert_eq!(machine.installed(ID, "1.0.0"), None);
}

#[test]
fn a_blocked_locked_version_fails() {
    let (registry, root) = locked();
    registry.advisories(json!([{
        "id": "CELESTA-2026-0009",
        "plugin": ID,
        "versions": "<1.0.1",
        "title": "Bad",
        "description": "Does bad things.",
        "fixed": "1.0.1",
        "published": "2026-11-20T00:00:00Z",
    }]));
    let machine = Machine::new(&registry);
    machine.registry.refresh_advisories(now()).unwrap();
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    match &error {
        ProjectError::Blocked {
            id,
            version,
            advisory,
        } => {
            assert_eq!((id.as_str(), version), (ID, &v("1.0.0")));
            assert_eq!(advisory, "CELESTA-2026-0009");
        }
        other => panic!("expected Blocked, got {other:?}"),
    }
    assert!(error.to_string().contains("CELESTA-2026-0009"), "{error}");
    assert_eq!(machine.installed(ID, "1.0.0"), None);
}

#[test]
fn a_lock_the_index_contradicts_is_refused() {
    let (registry, root) = locked();
    registry.edit(ID, "1.0.0", |entry| {
        entry["targets"][MAC]["treeHash"] = json!(Hash([0x07; 32]).to_string());
    });
    let machine = Machine::new(&registry);
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(&error, ProjectError::LockMismatch { id, .. } if id == ID),
        "{error:?}"
    );
    assert_eq!(machine.installed(ID, "1.0.0"), None);
}

#[test]
fn an_unusable_advisory_cache_stops_install_locked() {
    let (registry, root) = locked();
    let machine = Machine::new(&registry);
    let cache = machine.home.path().join("registry-cache");
    fs::create_dir_all(&cache).unwrap();
    let file = cache.join("advisories.json");
    fs::write(&file, "not an advisory list").unwrap();
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(&error, ProjectError::Client(ClientError::Cache { path, .. }) if path == &file),
        "{error:?}"
    );
    assert_eq!(machine.installed(ID, "1.0.0"), None);
}

#[test]
fn a_version_that_gains_a_host_build_is_not_a_lock_mismatch() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &["any"]);
    let root = project(&[(ID, "1")]);
    lock_project(&Machine::new(&registry).env(), root.path(), &Update::Keep).unwrap();
    // Later the version gains a build for the host, with other files.
    registry.edit(ID, "1.0.0", |entry| {
        let any = entry["targets"]["any"].clone();
        let mut host = any;
        host["treeHash"] = json!(Hash([0x09; 32]).to_string());
        entry["targets"][MAC] = host;
    });
    let machine = Machine::new(&registry);
    let outcome = install_locked(&machine.env(), root.path(), false).unwrap();
    assert_eq!(outcome.installed, vec![(ID.to_owned(), v("1.0.0"))]);
}

#[test]
fn a_locked_yanked_version_still_installs() {
    let (registry, root) = locked();
    registry.edit(ID, "1.0.0", |entry| entry["yanked"] = json!(true));
    let machine = Machine::new(&registry);
    let outcome = install_locked(&machine.env(), root.path(), false).unwrap();
    assert_eq!(outcome.installed, vec![(ID.to_owned(), v("1.0.0"))]);
    assert_eq!(machine.installed(ID, "1.0.0"), Some(host_tree("1.0.0")));
}

#[test]
fn install_locked_refuses_another_celesta_minor() {
    let (registry, root) = locked();
    let mut machine = Machine::new(&registry);
    // The next major release, which the published range leaves out.
    let running = v(CELESTA_VERSION);
    let next = Version::new(running.major + 1, 0, 0);
    machine.celesta = next.clone();
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(&error, ProjectError::LockCheck(LockProblem::OtherCelesta { ids, .. }) if ids == &[ID.to_owned()]),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "celesta.lock was resolved with Celesta {running}, and this is Celesta {next}; \
             acme.tool cannot load with it. Run `celesta plugin update` to resolve them again"
        )
    );
}

#[test]
fn install_locked_refuses_a_stale_lock() {
    let (registry, root) = locked();
    write_config(root.path(), &[(ID, "2"), ("acme.other", "1")]);
    let machine = Machine::new(&registry);
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(&error, ProjectError::LockCheck(LockProblem::OutOfDate { ids }) if ids == &["acme.other", ID]),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "celesta.lock does not match celesta.config.json for acme.other, acme.tool; \
         run `celesta plugin install`"
    );
}

#[test]
fn install_locked_refuses_orphan_entries() {
    let (registry, root) = locked();
    registry.publish("acme.b", "1.0.0", &["any"]);
    let machine = Machine::new(&registry);
    // Add `b` to the lock, then drop it from the config.
    write_config(root.path(), &[(ID, "1"), ("acme.b", "1")]);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    write_config(root.path(), &[(ID, "1")]);
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(&error, ProjectError::LockCheck(LockProblem::OutOfDate { ids }) if ids == &["acme.b"]),
        "{error:?}"
    );
}

#[test]
fn install_locked_without_a_lock_fails() {
    let registry = TestRegistry::new();
    let root = project(&[(ID, "1")]);
    let machine = Machine::offline(&registry);
    let error = install_locked(&machine.env(), root.path(), false).unwrap_err();
    assert!(
        matches!(error, ProjectError::LockCheck(LockProblem::NoLock)),
        "{error:?}"
    );
}

#[test]
fn a_pinned_media_plugin_without_a_host_build_is_skipped() {
    let registry = TestRegistry::new();
    registry.publish_with_roles("acme.codec", "1.0.0", &[WIN], &["media"]);
    let root = project(&[("acme.codec", "1")]);
    let machine = Machine::new(&registry);
    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    assert!(outcome.installed.is_empty());
    assert!(outcome.lock.plugins.contains_key("acme.codec"));

    let outcome = install_locked(&machine.env(), root.path(), false).unwrap();
    assert!(outcome.installed.is_empty());
    assert_eq!(
        outcome.skipped,
        vec![(
            "acme.codec".to_owned(),
            v("1.0.0"),
            "no build for macos-aarch64".to_owned()
        )]
    );
}

#[test]
fn install_global_records_the_tree_hash() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &[MAC]);
    let machine = Machine::new(&registry);
    let settings = machine.home.path().join("settings/settings.json");

    let first = install_global(
        &machine.env(),
        &settings,
        ID,
        &VersionReq::parse("1").unwrap(),
    )
    .unwrap()
    .plugin;
    assert_eq!(first.id, ID);
    assert_eq!(first.version, v("1.0.0"));
    assert_eq!(first.tree_hash, host_tree("1.0.0"));
    assert_eq!(machine.installed(ID, "1.0.0"), Some(first.tree_hash));
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(
        saved["registryPlugins"],
        json!([{ "id": ID, "version": "1.0.0", "treeHash": first.tree_hash.to_string() }])
    );

    registry.publish(ID, "1.1.0", &["any"]);
    let second = install_global(
        &machine.env(),
        &settings,
        ID,
        &VersionReq::parse("1").unwrap(),
    )
    .unwrap()
    .plugin;
    assert_eq!(second.version, v("1.1.0"));
    assert_eq!(second.tree_hash, tree_of(&plugin_files(ID, "1.1.0", "any")));
    assert_eq!(
        UserSettings::load(&settings).unwrap().registry_plugins,
        vec![second]
    );
}

#[test]
fn install_global_needs_a_host_build() {
    let registry = TestRegistry::new();
    registry.publish_with_roles("acme.codec", "1.0.0", &[WIN], &["media"]);
    let machine = Machine::new(&registry);
    let settings = machine.home.path().join("settings.json");
    let error = install_global(
        &machine.env(),
        &settings,
        "acme.codec",
        &VersionReq::parse("1").unwrap(),
    )
    .unwrap_err();
    assert!(matches!(error, ProjectError::Resolve(_)), "{error:?}");
    assert!(
        error.to_string().contains("no build for macos-aarch64"),
        "{error}"
    );
    assert!(!settings.exists());
}

#[test]
fn a_failed_install_locked_still_records_the_project() {
    let (registry, root) = locked();
    let machine = Machine::offline(&registry);
    let error = install_locked(&machine.env(), root.path(), true).unwrap_err();
    assert!(matches!(error, ProjectError::Missing { .. }), "{error:?}");
    let record = fs::read_to_string(machine.store.root().join(PROJECTS_FILE)).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&record).unwrap()["projects"],
        json!([fs::canonicalize(root.path()).unwrap()])
    );
}

#[test]
fn lock_project_records_the_project() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project(&[(ID, "1")]);
    let machine = Machine::new(&registry);

    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    assert_eq!(outcome.record_error, None);
    let record = fs::read_to_string(machine.store.root().join(PROJECTS_FILE)).unwrap();
    let record: serde_json::Value = serde_json::from_str(&record).unwrap();
    let canonical = fs::canonicalize(root.path()).unwrap();
    assert_eq!(record["projects"], json!([canonical]));

    // Installing from the lock records it once, and a failed record is
    // reported without failing the install.
    let again = install_locked(&machine.env(), root.path(), false).unwrap();
    assert_eq!(again.record_error, None);
    let record = fs::read_to_string(machine.store.root().join(PROJECTS_FILE)).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&record).unwrap()["projects"],
        json!([canonical])
    );
    fs::write(machine.store.root().join(PROJECTS_FILE), "not json").unwrap();
    let broken = install_locked(&machine.env(), root.path(), false).unwrap();
    assert!(broken.record_error.is_some());
}

/// A project depending on `dependencies`, whose plugin folder `plugins`
/// (`plugins.paths`) holds each `(id, version)` of `local`.
fn project_with_local(dependencies: &[(&str, &str)], local: &[(&str, &str)]) -> TempDir {
    let root = TempDir::new().unwrap();
    let dependencies: serde_json::Map<_, _> = dependencies
        .iter()
        .map(|(id, req)| ((*id).to_owned(), json!(req)))
        .collect();
    fs::write(
        root.path().join(PROJECT_CONFIG),
        serde_json::to_vec(&json!({
            "plugins": { "dependencies": dependencies, "paths": ["./plugins"] }
        }))
        .unwrap(),
    )
    .unwrap();
    fs::create_dir_all(root.path().join("plugins")).unwrap();
    for (id, version) in local {
        write_files(
            &root.path().join("plugins").join(id),
            &plugin_files(id, version, MAC),
        );
    }
    root
}

#[test]
fn a_dependency_the_registry_lacks_is_locked_from_a_project_folder() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project_with_local(&[(ID, "1"), ("flag", "0.1.0")], &[("flag", "0.1.0")]);
    let machine = Machine::new(&registry);
    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    assert_eq!(outcome.installed, [(ID.to_owned(), v("1.0.0"))]);
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.plugins.keys().collect::<Vec<_>>(), [ID]);
    let flag = &lock.local["flag"];
    assert_eq!(flag.path, "plugins/flag");
    assert_eq!(flag.version, v("0.1.0"));

    // The lock pins both, and installing what it names needs nothing for
    // the local one.
    let outcome = install_locked(&machine.env(), root.path(), true).unwrap();
    assert!(
        outcome.installed.is_empty() && outcome.skipped.is_empty(),
        "{outcome:?}"
    );
}

#[test]
fn a_project_folder_is_used_without_the_registry() {
    let registry = TestRegistry::new();
    let root = project_with_local(&[("flag", "0.1")], &[("flag", "0.1.2")]);
    // Nothing is fetched: the one dependency is the project's own.
    let machine = Machine::offline(&registry);
    lock_project(&machine.env(), root.path(), &Update::All).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.plugins.is_empty());
    assert_eq!(lock.local["flag"].version, v("0.1.2"));
}

#[test]
fn a_project_folder_takes_precedence_over_the_registry() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project_with_local(&[(ID, "1")], &[(ID, "1.0.0")]);
    let machine = Machine::offline(&registry);
    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    assert!(outcome.installed.is_empty());
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.plugins.is_empty());
    assert_eq!(lock.local[ID].path, format!("plugins/{ID}"));
}

#[test]
fn a_dependency_neither_has_names_what_the_project_folder_holds() {
    let registry = TestRegistry::new();
    let root = project_with_local(&[("flag", "0.2")], &[("flag", "0.1.0")]);
    let machine = Machine::new(&registry);
    let error = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap_err();
    assert!(matches!(error, ProjectError::NotFound { ref id, .. } if id == "flag"));
    assert_eq!(
        error.to_string(),
        "flag is not in the registry, and plugins/flag holds version 0.1.0, which ^0.2 does not allow"
    );
    assert!(!root.path().join(LOCK_FILE).exists());

    let root = project_with_local(&[("flag", "0.2")], &[]);
    let error = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap_err();
    assert_eq!(
        error.to_string(),
        "flag is not in the registry, and no plugin folder of the project (plugins.paths) holds it"
    );
}

#[test]
fn a_project_folder_not_built_yet_leaves_the_registry_dependencies_alone() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project_with_local(&[(ID, "1")], &[]);
    // A fresh checkout: plugins.paths names build output that is not there.
    fs::remove_dir(root.path().join("plugins")).unwrap();
    let machine = Machine::new(&registry);
    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    assert_eq!(outcome.installed, [(ID.to_owned(), v("1.0.0"))]);
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.local.is_empty());
}

#[test]
fn a_plugin_at_the_project_root_is_locked_as_the_root() {
    let registry = TestRegistry::new();
    let root = TempDir::new().unwrap();
    write_files(root.path(), &plugin_files("flag", "0.1.0", MAC));
    fs::write(
        root.path().join(PROJECT_CONFIG),
        serde_json::to_vec(&json!({
            "plugins": { "dependencies": { "flag": "0.1" }, "paths": ["."] }
        }))
        .unwrap(),
    )
    .unwrap();
    let machine = Machine::offline(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local["flag"].path, ".");
    assert_eq!(
        lock.local["flag"].directory(root.path()),
        Some(root.path().to_path_buf())
    );
}

#[test]
fn a_local_plugin_rebuilt_within_its_requirement_needs_the_lock_written_again() {
    let registry = TestRegistry::new();
    let root = project_with_local(&[("flag", "0.1")], &[("flag", "0.1.0")]);
    let machine = Machine::offline(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let dependencies = project_dependencies(root.path()).unwrap().dependencies;
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(local_lock_is_current(root.path(), &lock, &dependencies).unwrap());

    let folder = root.path().join("plugins").join("flag");
    fs::remove_dir_all(&folder).unwrap();
    write_files(&folder, &plugin_files("flag", "0.1.1", MAC));
    assert!(!local_lock_is_current(root.path(), &lock, &dependencies).unwrap());
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local["flag"].version, v("0.1.1"));
    assert!(local_lock_is_current(root.path(), &lock, &dependencies).unwrap());

    // A folder not built yet is discovery's to report, not a reason to lock.
    fs::remove_dir_all(&folder).unwrap();
    assert!(local_lock_is_current(root.path(), &lock, &dependencies).unwrap());
}

#[test]
fn an_update_before_the_build_keeps_a_local_entry_from_the_registry() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    // The registry also has a plugin with the local one's id.
    registry.publish("flag", "0.1.0", &RELEASE);
    let root = project_with_local(&[(ID, "1"), ("flag", "0.1")], &[("flag", "0.1.0")]);
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let committed = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(committed.local["flag"].path, "plugins/flag");

    // A fresh checkout: plugins.paths still lists the build output, which
    // is not there yet, and another dependency is updated.
    fs::remove_dir_all(root.path().join("plugins")).unwrap();
    let only = Update::Only([ID.to_owned()].into_iter().collect());
    lock_project(&machine.env(), root.path(), &only).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local, committed.local);
    assert!(!lock.plugins.contains_key("flag"), "{:?}", lock.plugins);

    // Once plugins.paths no longer lists the folder, the registry has it.
    fs::write(
        root.path().join(PROJECT_CONFIG),
        serde_json::to_vec(&json!({
            "plugins": { "dependencies": { ID: "1", "flag": "0.1" } }
        }))
        .unwrap(),
    )
    .unwrap();
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.local.is_empty());
    assert_eq!(lock.plugins["flag"].version, v("0.1.0"));
}

#[test]
fn a_local_entry_discovery_no_longer_searches_goes_to_the_registry() {
    let registry = TestRegistry::new();
    registry.publish("flag", "0.1.0", &RELEASE);
    let root = TempDir::new().unwrap();
    let config = |paths: &[&str]| {
        fs::write(
            root.path().join(PROJECT_CONFIG),
            serde_json::to_vec(&json!({
                "plugins": { "dependencies": { "flag": "0.1" }, "paths": paths }
            }))
            .unwrap(),
        )
        .unwrap();
    };
    config(&["plugins", "plugins/legacy"]);
    fs::create_dir_all(root.path().join("plugins")).unwrap();
    write_files(
        &root.path().join("plugins").join("legacy").join("flag"),
        &plugin_files("flag", "0.1.0", MAC),
    );
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local["flag"].path, "plugins/legacy/flag");

    // Unbuilt, and plugins/legacy is no longer listed: discovery reads only
    // plugins and its children, so plugins/legacy/flag is never searched.
    fs::remove_dir_all(root.path().join("plugins").join("legacy")).unwrap();
    config(&["plugins"]);
    let only = Update::Only(["flag".to_owned()].into_iter().collect());
    lock_project(&machine.env(), root.path(), &only).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.local.is_empty(), "{:?}", lock.local);
    assert_eq!(lock.plugins["flag"].version, v("0.1.0"));
}

/// Writes a built plugin `id` at `version` into `folder`, needing
/// `dependencies`, with `roles` as its kind.
fn write_plugin(folder: &Path, id: &str, version: &str, dependencies: serde_json::Value) {
    write_plugin_with_roles(folder, id, version, dependencies, &["content"]);
}

fn write_plugin_with_roles(
    folder: &Path,
    id: &str,
    version: &str,
    dependencies: serde_json::Value,
    roles: &[&str],
) {
    let manifest = json!({
        "id": id,
        "version": version,
        "name": "Tool",
        "protocol": if roles.contains(&"media") { 2 } else { 1 },
        "celesta": common::celesta_range(),
        "roles": roles,
        "dependencies": dependencies,
    });
    if folder.exists() {
        fs::remove_dir_all(folder).unwrap();
    }
    write_files(
        folder,
        &[(
            "celesta-plugin.json".to_owned(),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )],
    );
}

/// Publishes `version` of `id` for every release target, needing
/// `dependencies`.
fn publish_needing(
    registry: &TestRegistry,
    id: &str,
    version: &str,
    dependencies: serde_json::Value,
) {
    registry.publish(id, version, &RELEASE);
    registry.edit(id, version, |entry| entry["dependencies"] = dependencies);
}

#[test]
fn a_project_folder_plugin_brings_its_registry_dependency() {
    let registry = TestRegistry::new();
    registry.publish("voicevox", "0.12.0", &RELEASE);
    registry.publish("acme.extra", "1.0.0", &RELEASE);
    let root = project_with_local(&[("sharevox", "1")], &[]);
    let plugins = root.path().join("plugins");
    write_plugin(
        &plugins.join("sharevox"),
        "sharevox",
        "1.0.0",
        json!({ "voicevox": "^0.12.0" }),
    );
    // A folder plugin nothing requires brings nothing.
    write_plugin(
        &plugins.join("unlisted"),
        "unlisted",
        "1.0.0",
        json!({ "acme.extra": "1" }),
    );
    let machine = Machine::new(&registry);

    let outcome = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();

    assert_eq!(outcome.installed, [("voicevox".to_owned(), v("0.12.0"))]);
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.plugins.keys().collect::<Vec<_>>(), ["voicevox"]);
    assert_eq!(lock.local.keys().collect::<Vec<_>>(), ["sharevox"]);
    let sharevox = &lock.local["sharevox"];
    assert_eq!(sharevox.path, "plugins/sharevox");
    assert_eq!(
        sharevox.dependencies,
        [("voicevox".to_owned(), VersionReq::parse("^0.12.0").unwrap())].into()
    );
}

#[test]
fn a_project_folder_plugin_whose_dependency_fails_is_not_replaced_by_the_registry() {
    let registry = TestRegistry::new();
    registry.publish("voicevox", "0.12.1", &RELEASE);
    registry.publish("core", "1.2.0", &RELEASE);
    let root = project_with_local(&[("voicevox", "*")], &[]);
    write_plugin(
        &root.path().join("plugins").join("voicevox"),
        "voicevox",
        "0.12.5",
        json!({ "core": "^2" }),
    );
    let machine = Machine::new(&registry);

    let error = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no version of core meets every requirement: voicevox 0.12.5 asks for ^2"
    );
    assert!(Lockfile::load(root.path()).unwrap().is_none());

    // Once its dependency can be met, the folder's plugin is locked, and a
    // second `celesta plugin install` finds the lock current.
    registry.publish("core", "2.0.0", &RELEASE);
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local["voicevox"].version, v("0.12.5"));
    assert!(!lock.plugins.contains_key("voicevox"));
    assert_eq!(lock.plugins["core"].version, v("2.0.0"));
    let project = project_dependencies(root.path()).unwrap();
    assert!(celesta_plugin_host::check_lock(Some(&lock), &project, &machine.celesta).is_ok());
    assert!(local_lock_is_current(root.path(), &lock, &project.dependencies).unwrap());
}

#[test]
fn a_project_folder_plugin_that_stays_keeps_its_unknown_fields() {
    let registry = TestRegistry::new();
    let root = project_with_local(&[("flag", "0.1")], &[("flag", "0.1.0")]);
    let machine = Machine::offline(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let path = root.path().join(LOCK_FILE);
    let mut written: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    written["local"]["flag"]["note"] = json!("kept");
    fs::write(&path, serde_json::to_vec_pretty(&written).unwrap()).unwrap();

    write_plugin(
        &root.path().join("plugins").join("flag"),
        "flag",
        "0.1.1",
        json!({}),
    );
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();

    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.local["flag"].version, v("0.1.1"));
    assert_eq!(lock.local["flag"].other["note"], json!("kept"));
}

#[test]
fn a_plugin_cannot_take_a_media_plugin_from_a_project_folder() {
    let registry = TestRegistry::new();
    registry.publish_with_roles("acme.codec", "1.0.0", &RELEASE, &["media"]);
    let root = project_with_local(&[("sharevox", "1")], &[]);
    let plugins = root.path().join("plugins");
    write_plugin(
        &plugins.join("sharevox"),
        "sharevox",
        "1.0.0",
        json!({ "acme.codec": "1" }),
    );
    write_plugin_with_roles(
        &plugins.join("codec"),
        "acme.codec",
        "1.0.0",
        json!({}),
        &["media"],
    );
    let machine = Machine::new(&registry);

    let error = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap_err();
    assert_eq!(
        error.to_string(),
        "sharevox 1.0.0 depends on acme.codec, which is a media plugin; a plugin cannot depend on one"
    );

    // The project itself still takes it from its folder.
    write_config_with_paths(root.path(), &[("acme.codec", "1")]);
    let machine = Machine::offline(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(lock.plugins.is_empty(), "{:?}", lock.plugins);
    assert_eq!(lock.local["acme.codec"].path, "plugins/codec");
}

#[test]
fn a_media_plugin_in_a_project_folder_cannot_have_dependencies() {
    let registry = TestRegistry::new();
    registry.publish("acme.helper", "1.0.0", &RELEASE);
    let root = project_with_local(&[("acme.codec", "1")], &[]);
    write_plugin_with_roles(
        &root.path().join("plugins").join("codec"),
        "acme.codec",
        "1.0.0",
        json!({ "acme.helper": "^1" }),
        &["media"],
    );
    let machine = Machine::offline(&registry);

    let error = lock_project(&machine.env(), root.path(), &Update::Keep).unwrap_err();
    assert!(
        matches!(&error, ProjectError::MediaWithDependencies { id } if id == "acme.codec"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "acme.codec is a media plugin; media plugins cannot have dependencies"
    );
    assert!(!root.path().join(LOCK_FILE).exists());
}

fn write_config_with_paths(root: &Path, dependencies: &[(&str, &str)]) {
    let dependencies: serde_json::Map<_, _> = dependencies
        .iter()
        .map(|(id, req)| ((*id).to_owned(), json!(req)))
        .collect();
    fs::write(
        root.join(PROJECT_CONFIG),
        serde_json::to_vec(&json!({
            "plugins": { "dependencies": dependencies, "paths": ["./plugins"] }
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn a_resolved_lock_with_transitive_entries_passes_check_lock() {
    let registry = TestRegistry::new();
    registry.publish("core", "1.0.0", &RELEASE);
    publish_needing(&registry, "voicevox", "0.12.0", json!({ "core": "^1" }));
    publish_needing(
        &registry,
        "sharevox",
        "0.12.0",
        json!({ "voicevox": "^0.12.0" }),
    );
    let root = project(&[("sharevox", "^0.12.0")]);
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();

    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(
        lock.plugins.keys().collect::<Vec<_>>(),
        ["core", "sharevox", "voicevox"]
    );
    let project = project_dependencies(root.path()).unwrap();
    assert_eq!(
        celesta_plugin_host::check_lock(Some(&lock), &project, &machine.celesta),
        Ok(())
    );
}

#[test]
fn install_locked_accepts_a_lock_with_transitive_entries() {
    let registry = TestRegistry::new();
    registry.publish("voicevox", "0.12.0", &RELEASE);
    publish_needing(
        &registry,
        "sharevox",
        "0.12.0",
        json!({ "voicevox": "^0.12.0" }),
    );
    let root = project(&[("sharevox", "^0.12.0")]);
    lock_project(&Machine::new(&registry).env(), root.path(), &Update::Keep).unwrap();

    let machine = Machine::new(&registry);
    let outcome = install_locked(&machine.env(), root.path(), false).unwrap();

    assert_eq!(
        outcome.installed,
        [
            ("sharevox".to_owned(), v("0.12.0")),
            ("voicevox".to_owned(), v("0.12.0")),
        ]
    );
}

#[test]
fn a_rebuilt_local_plugin_with_new_dependencies_needs_the_lock_written_again() {
    let registry = TestRegistry::new();
    registry.publish(ID, "1.0.0", &RELEASE);
    let root = project_with_local(&[("flag", "0.1")], &[("flag", "0.1.0")]);
    let machine = Machine::new(&registry);
    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let dependencies = project_dependencies(root.path()).unwrap().dependencies;
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert!(local_lock_is_current(root.path(), &lock, &dependencies).unwrap());

    // Rebuilt at the same version, now needing a registry plugin.
    write_plugin(
        &root.path().join("plugins").join("flag"),
        "flag",
        "0.1.0",
        json!({ ID: "1" }),
    );
    assert!(!local_lock_is_current(root.path(), &lock, &dependencies).unwrap());

    lock_project(&machine.env(), root.path(), &Update::Keep).unwrap();
    let lock = Lockfile::load(root.path()).unwrap().unwrap();
    assert_eq!(lock.plugins[ID].version, v("1.0.0"));
    assert!(lock.local["flag"].dependencies.contains_key(ID));
    assert!(local_lock_is_current(root.path(), &lock, &dependencies).unwrap());
}

/// Installs and uninstalls for the user alone, which follow dependencies.
mod global {
    use super::*;
    use celesta_plugin_host::Requirer;
    use celesta_registry_client::{ResolveError, uninstall_global, update_global};

    const ANY_HASH: &str =
        "sha256:0000000000000000000000000000000000000000000000000000000000000000";

    fn any_version() -> VersionReq {
        VersionReq::STAR
    }

    /// Each `registryPlugins` entry as its id, version, and `for`.
    fn recorded(settings: &Path) -> Vec<(String, String, Vec<String>)> {
        UserSettings::load(settings)
            .unwrap()
            .registry_plugins
            .into_iter()
            .map(|plugin| (plugin.id, plugin.version.to_string(), plugin.needed_for))
            .collect()
    }

    fn entry(id: &str, version: &str, needed_for: &[&str]) -> (String, String, Vec<String>) {
        (
            id.to_owned(),
            version.to_owned(),
            needed_for.iter().map(|id| (*id).to_owned()).collect(),
        )
    }

    /// Writes `settings` with `plugins` (id, version, `for`) as its
    /// `registryPlugins`.
    fn write_settings(settings: &Path, plugins: &[(&str, &str, &[&str])]) {
        let plugins: Vec<_> = plugins
            .iter()
            .map(|(id, version, needed_for)| {
                let mut plugin = json!({ "id": id, "version": version, "treeHash": ANY_HASH });
                if !needed_for.is_empty() {
                    plugin["for"] = json!(needed_for);
                }
                plugin
            })
            .collect();
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        fs::write(
            settings,
            serde_json::to_vec_pretty(&json!({ "registryPlugins": plugins })).unwrap(),
        )
        .unwrap();
    }

    /// A registry with `voicevox` 0.12.0 and `sharevox` 0.12.0 needing it.
    fn sharevox_registry() -> TestRegistry {
        let registry = TestRegistry::new();
        registry.publish("voicevox", "0.12.0", &RELEASE);
        publish_needing(
            &registry,
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12.0" }),
        );
        registry
    }

    #[test]
    fn a_global_install_installs_its_dependencies() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");

        let outcome =
            install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();

        assert_eq!(outcome.plugin.id, "sharevox");
        assert!(outcome.plugin.needed_for.is_empty());
        let dependencies: Vec<_> = outcome
            .dependencies
            .iter()
            .map(|plugin| (plugin.id.as_str(), plugin.needed_for.clone()))
            .collect();
        assert_eq!(dependencies, [("voicevox", vec!["sharevox".to_owned()])]);
        assert_eq!(
            recorded(&settings),
            [
                entry("sharevox", "0.12.0", &[]),
                entry("voicevox", "0.12.0", &["sharevox"]),
            ]
        );
        assert!(machine.installed("sharevox", "0.12.0").is_some());
        assert!(machine.installed("voicevox", "0.12.0").is_some());
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!(saved["registryPlugins"][1]["for"], json!(["sharevox"]));
    }

    #[test]
    fn an_installed_global_dependency_that_fits_is_kept() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "voicevox", &any_version()).unwrap();
        registry.publish("voicevox", "0.12.1", &RELEASE);

        let outcome =
            install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();

        // Kept at the version installed, and still the user's own choice.
        let kept: Vec<_> = outcome
            .dependencies
            .iter()
            .map(|plugin| (plugin.id.as_str(), plugin.version.to_string()))
            .collect();
        assert_eq!(kept, [("voicevox", "0.12.0".to_owned())]);
        assert_eq!(
            recorded(&settings),
            [
                entry("voicevox", "0.12.0", &[]),
                entry("sharevox", "0.12.0", &[]),
            ]
        );
        assert!(machine.installed("voicevox", "0.12.1").is_none());
    }

    #[test]
    fn installing_a_dependency_by_name_clears_for() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();
        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        saved["registryPlugins"][1]["note"] = json!("kept");
        fs::write(&settings, serde_json::to_vec_pretty(&saved).unwrap()).unwrap();

        let outcome =
            install_global(&machine.env(), &settings, "voicevox", &any_version()).unwrap();

        assert!(outcome.plugin.needed_for.is_empty());
        assert!(outcome.dependencies.is_empty());
        assert_eq!(
            recorded(&settings),
            [
                entry("sharevox", "0.12.0", &[]),
                entry("voicevox", "0.12.0", &[]),
            ]
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!(saved["registryPlugins"][1]["note"], json!("kept"));
        assert!(saved["registryPlugins"][1].get("for").is_none());
    }

    #[test]
    fn uninstalling_a_needed_plugin_is_refused() {
        let registry = TestRegistry::new();
        let machine = Machine::offline(&registry);
        let settings = machine.home.path().join("settings.json");
        // An older Celesta wrote no `for`; the manifests in the store say
        // what needs what. One entry has no manifest there at all.
        write_settings(
            &settings,
            &[
                ("voicevox", "0.12.0", &[]),
                ("sharevox", "0.12.0", &[]),
                ("acme.gone", "1.0.0", &[]),
                ("acme.x", "1.0.0", &[]),
            ],
        );
        let store = |id, version| machine.store.path(id, &v(version));
        write_plugin(
            &store("voicevox", "0.12.0"),
            "voicevox",
            "0.12.0",
            json!({}),
        );
        write_plugin(
            &store("sharevox", "0.12.0"),
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12.0" }),
        );
        write_plugin(
            &store("acme.x", "1.0.0"),
            "acme.x",
            "1.0.0",
            json!({ "voicevox": "0.12" }),
        );
        let before = fs::read(&settings).unwrap();

        let error = uninstall_global(&machine.store, &settings, "voicevox").unwrap_err();

        assert!(matches!(error, ProjectError::NeededBy { .. }), "{error:?}");
        assert_eq!(
            error.to_string(),
            "voicevox is needed by sharevox, acme.x; uninstall sharevox first"
        );
        assert_eq!(fs::read(&settings).unwrap(), before);

        // What nothing needs goes, though its manifest is missing.
        let outcome = uninstall_global(&machine.store, &settings, "acme.gone").unwrap();
        assert_eq!(outcome.removed, ["acme.gone"]);
    }

    #[test]
    fn uninstalling_a_dependent_removes_what_only_it_needed() {
        let registry = TestRegistry::new();
        let machine = Machine::offline(&registry);
        let settings = machine.home.path().join("settings.json");
        write_settings(
            &settings,
            &[
                ("sharevox", "0.12.0", &[]),
                ("voicevox", "0.12.0", &["sharevox"]),
                ("acme.core", "1.0.0", &["sharevox"]),
                ("acme.shared", "1.0.0", &["sharevox", "acme.tool"]),
                ("acme.tool", "1.0.0", &[]),
            ],
        );
        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        saved["registryPlugins"][3]["note"] = json!("kept");
        fs::write(&settings, serde_json::to_vec_pretty(&saved).unwrap()).unwrap();
        let store = |id, version| machine.store.path(id, &v(version));
        write_plugin(
            &store("sharevox", "0.12.0"),
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12.0", "acme.shared": "1" }),
        );
        write_plugin(
            &store("voicevox", "0.12.0"),
            "voicevox",
            "0.12.0",
            json!({ "acme.core": "1" }),
        );
        write_plugin(
            &store("acme.tool", "1.0.0"),
            "acme.tool",
            "1.0.0",
            json!({ "acme.shared": "1" }),
        );

        let outcome = uninstall_global(&machine.store, &settings, "sharevox").unwrap();

        assert_eq!(outcome.removed, ["sharevox", "voicevox", "acme.core"]);
        assert_eq!(
            recorded(&settings),
            [
                entry("acme.shared", "1.0.0", &["acme.tool"]),
                entry("acme.tool", "1.0.0", &[]),
            ]
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!(saved["registryPlugins"][0]["note"], json!("kept"));
        // The store keeps the files until `celesta plugin gc`.
        assert!(store("voicevox", "0.12.0").exists());
    }

    #[test]
    fn uninstalling_a_dependent_keeps_a_dependency_asked_for_by_name() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "voicevox", &any_version()).unwrap();
        install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();

        let outcome = uninstall_global(&machine.store, &settings, "sharevox").unwrap();

        assert_eq!(outcome.removed, ["sharevox"]);
        assert_eq!(recorded(&settings), [entry("voicevox", "0.12.0", &[])]);
    }

    /// Makes the store manifest of `version` of `id` need `dependencies`,
    /// as a published build that declares them would.
    fn declare(machine: &Machine, id: &str, version: &str, dependencies: serde_json::Value) {
        let manifest = machine
            .store
            .path(id, &v(version))
            .join("celesta-plugin.json");
        let mut written: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        written["dependencies"] = dependencies;
        fs::write(&manifest, serde_json::to_vec_pretty(&written).unwrap()).unwrap();
    }

    #[test]
    fn uninstalling_keeps_a_dependency_another_global_plugin_needs() {
        let registry = TestRegistry::new();
        let machine = Machine::offline(&registry);
        let settings = machine.home.path().join("settings.json");
        // An older Celesta installed acme.tool, writing no `for` on what it
        // needs; this build installed sharevox, and voicevox for it.
        write_settings(
            &settings,
            &[
                ("acme.tool", "1.0.0", &[]),
                ("sharevox", "0.12.0", &[]),
                ("voicevox", "0.12.0", &["sharevox"]),
                ("acme.core", "1.0.0", &["sharevox"]),
            ],
        );
        let store = |id, version| machine.store.path(id, &v(version));
        // What a dependency that stays needs stays too.
        write_plugin(
            &store("voicevox", "0.12.0"),
            "voicevox",
            "0.12.0",
            json!({ "acme.core": "1" }),
        );
        write_plugin(
            &store("acme.tool", "1.0.0"),
            "acme.tool",
            "1.0.0",
            json!({ "voicevox": "0.12" }),
        );
        write_plugin(
            &store("sharevox", "0.12.0"),
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12.0" }),
        );

        let outcome = uninstall_global(&machine.store, &settings, "sharevox").unwrap();

        assert_eq!(outcome.removed, ["sharevox"]);
        assert_eq!(
            recorded(&settings),
            [
                entry("acme.tool", "1.0.0", &[]),
                entry("voicevox", "0.12.0", &["acme.tool"]),
                entry("acme.core", "1.0.0", &["voicevox"]),
            ]
        );
    }

    #[test]
    fn updating_a_dependency_keeps_its_for() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();
        registry.publish("voicevox", "0.12.1", &RELEASE);

        let outcome = update_global(
            &machine.env(),
            &settings,
            "voicevox",
            &VersionReq::parse("=0.12.1").unwrap(),
        )
        .unwrap();

        assert_eq!(outcome.plugin.needed_for, ["sharevox"]);
        assert_eq!(
            recorded(&settings),
            [
                entry("sharevox", "0.12.0", &[]),
                entry("voicevox", "0.12.1", &["sharevox"]),
            ]
        );

        // Updating what the user asked for leaves its `for` empty.
        update_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();
        assert_eq!(recorded(&settings)[0], entry("sharevox", "0.12.0", &[]));
    }

    #[test]
    fn a_global_install_keeps_what_other_global_plugins_need() {
        let registry = sharevox_registry();
        registry.publish("voicevox", "0.11.0", &RELEASE);
        publish_needing(&registry, "acme.x", "1.0.0", json!({ "voicevox": "^0.11" }));
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();
        declare(
            &machine,
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12" }),
        );
        let before = fs::read(&settings).unwrap();

        let error =
            install_global(&machine.env(), &settings, "acme.x", &any_version()).unwrap_err();

        let ProjectError::Resolve(ResolveError::Conflict {
            id, requirements, ..
        }) = &error
        else {
            panic!("{error:?}");
        };
        assert_eq!(id, "voicevox");
        assert!(
            requirements.contains(&(
                Requirer::Plugin {
                    id: "sharevox".to_owned(),
                    version: v("0.12.0"),
                },
                VersionReq::parse("^0.12").unwrap(),
            )),
            "{requirements:?}"
        );
        assert_eq!(fs::read(&settings).unwrap(), before);
        assert!(machine.installed("acme.x", "1.0.0").is_none());
        assert!(machine.installed("voicevox", "0.11.0").is_none());
    }

    #[test]
    fn an_update_stays_within_what_other_global_plugins_need() {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "sharevox", &any_version()).unwrap();
        declare(
            &machine,
            "sharevox",
            "0.12.0",
            json!({ "voicevox": "^0.12" }),
        );
        registry.publish("voicevox", "0.12.1", &RELEASE);
        registry.publish("voicevox", "0.13.0", &RELEASE);

        // The editor's Update asks for exactly the version it offers.
        let error = update_global(
            &machine.env(),
            &settings,
            "voicevox",
            &VersionReq::parse("=0.13.0").unwrap(),
        )
        .unwrap_err();
        assert!(
            matches!(&error, ProjectError::Resolve(ResolveError::Conflict { id, .. }) if id == "voicevox"),
            "{error:?}"
        );
        assert!(error.to_string().contains("sharevox"), "{error}");
        assert!(machine.installed("voicevox", "0.13.0").is_none());

        // A wider requirement takes the newest version sharevox allows.
        let outcome = update_global(&machine.env(), &settings, "voicevox", &any_version()).unwrap();
        assert_eq!(outcome.plugin.version, v("0.12.1"));
        assert_eq!(outcome.plugin.needed_for, ["sharevox"]);
    }

    #[test]
    fn a_global_install_replaces_what_holds_back_an_installed_plugin() {
        // Installed `acme.tool` 1.0.0 needs `acme.lib` ^1. `acme.app` needs
        // `acme.lib` ^2 and `acme.wrapper`, which needs `acme.tool` ^2, and
        // `acme.tool` 2.0.0 works with `acme.lib` ^2.
        let registry = TestRegistry::new();
        registry.publish("acme.lib", "1.0.0", &RELEASE);
        publish_needing(&registry, "acme.tool", "1.0.0", json!({ "acme.lib": "^1" }));
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "acme.tool", &any_version()).unwrap();
        declare(&machine, "acme.tool", "1.0.0", json!({ "acme.lib": "^1" }));
        registry.publish("acme.lib", "2.0.0", &RELEASE);
        publish_needing(&registry, "acme.tool", "2.0.0", json!({ "acme.lib": "^2" }));
        publish_needing(
            &registry,
            "acme.wrapper",
            "1.0.0",
            json!({ "acme.tool": "^2" }),
        );
        publish_needing(
            &registry,
            "acme.app",
            "1.0.0",
            json!({ "acme.lib": "^2", "acme.wrapper": "*" }),
        );

        let outcome =
            install_global(&machine.env(), &settings, "acme.app", &any_version()).unwrap();

        assert_eq!(outcome.plugin.version, v("1.0.0"));
        let installed: Vec<_> = outcome
            .dependencies
            .iter()
            .map(|plugin| (plugin.id.as_str(), plugin.version.to_string()))
            .collect();
        assert_eq!(
            installed,
            [
                ("acme.lib", "2.0.0".to_owned()),
                ("acme.tool", "2.0.0".to_owned()),
                ("acme.wrapper", "1.0.0".to_owned()),
            ]
        );
        assert!(machine.installed("acme.tool", "2.0.0").is_some());
        assert!(machine.installed("acme.lib", "2.0.0").is_some());
    }

    /// Settings with `acme.a` 1.1.0, asked for by name and needing
    /// `acme.b`, and `acme.b` 1.0.0 installed for it and needing `acme.a`
    /// back, plus `others` (id, version, what its manifest needs), each
    /// asked for by name.
    fn cycle(others: &[(&str, &str, serde_json::Value)]) -> (Machine, PathBuf) {
        let registry = TestRegistry::new();
        let machine = Machine::offline(&registry);
        let settings = machine.home.path().join("settings.json");
        let mut plugins: Vec<(&str, &str, &[&str])> =
            vec![("acme.a", "1.1.0", &[]), ("acme.b", "1.0.0", &["acme.a"])];
        plugins.extend(
            others
                .iter()
                .map(|(id, version, _)| (*id, *version, &[][..])),
        );
        write_settings(&settings, &plugins);
        let store = |id, version| machine.store.path(id, &v(version));
        write_plugin(
            &store("acme.a", "1.1.0"),
            "acme.a",
            "1.1.0",
            json!({ "acme.b": "^1" }),
        );
        write_plugin(
            &store("acme.b", "1.0.0"),
            "acme.b",
            "1.0.0",
            json!({ "acme.a": "^1" }),
        );
        for (id, version, dependencies) in others {
            write_plugin(&store(id, version), id, version, dependencies.clone());
        }
        (machine, settings)
    }

    #[test]
    fn uninstalling_a_plugin_removes_a_dependency_that_needs_it_back() {
        let (machine, settings) = cycle(&[]);

        let outcome = uninstall_global(&machine.store, &settings, "acme.a").unwrap();

        assert_eq!(outcome.removed, ["acme.a", "acme.b"]);
        assert!(recorded(&settings).is_empty());
    }

    #[test]
    fn a_plugin_installed_apart_still_blocks_uninstalling_a_cycle() {
        for needed in ["acme.a", "acme.b"] {
            let (machine, settings) = cycle(&[("acme.c", "1.0.0", json!({ needed: "^1" }))]);
            let before = fs::read(&settings).unwrap();

            let error = uninstall_global(&machine.store, &settings, "acme.a").unwrap_err();

            assert!(matches!(error, ProjectError::NeededBy { .. }), "{error:?}");
            assert_eq!(fs::read(&settings).unwrap(), before, "{needed}");
        }

        // The dependency itself stays while the plugin asked for needs it.
        let (machine, settings) = cycle(&[]);
        let error = uninstall_global(&machine.store, &settings, "acme.b").unwrap_err();
        assert_eq!(
            error.to_string(),
            "acme.b is needed by acme.a; uninstall acme.a first"
        );
    }

    /// Installs `sharevox` globally with `change` applied to the saved
    /// settings while its first download runs, as another process would.
    fn install_while_settings_change(
        change: impl Fn(&mut serde_json::Value) + Sync,
    ) -> (
        Machine,
        PathBuf,
        Result<celesta_registry_client::GlobalOutcome, ProjectError>,
    ) {
        let registry = sharevox_registry();
        let machine = Machine::new(&registry);
        let settings = machine.home.path().join("settings.json");
        install_global(&machine.env(), &settings, "voicevox", &any_version()).unwrap();
        registry.publish("voicevox", "0.12.1", &RELEASE);
        let once = std::sync::Once::new();
        let progress = |_: celesta_registry_client::Progress| {
            once.call_once(|| {
                let mut saved: serde_json::Value =
                    serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
                change(&mut saved);
                fs::write(&settings, serde_json::to_vec_pretty(&saved).unwrap()).unwrap();
            });
        };
        let env = Environment {
            progress: Some(&progress),
            ..machine.env()
        };
        let result = install_global(&env, &settings, "sharevox", &any_version());
        assert!(once.is_completed());
        (machine, settings, result)
    }

    #[test]
    fn a_global_install_keeps_settings_changed_during_its_download() {
        // Loading keeps only absolute directories, and `/plugins/off` is not
        // one on Windows.
        let directory = std::env::temp_dir().join("acme-off");
        let (_machine, settings, result) = install_while_settings_change(|saved| {
            saved["disabledPlugins"] = json!([{ "id": "acme.off", "directory": directory }]);
        });

        result.unwrap();
        let saved = UserSettings::load(&settings).unwrap();
        assert_eq!(saved.disabled_plugins.len(), 1);
        assert_eq!(saved.disabled_plugins[0].id, "acme.off");
        assert_eq!(
            recorded(&settings),
            [
                entry("voicevox", "0.12.0", &[]),
                entry("sharevox", "0.12.0", &[]),
            ]
        );
    }

    #[test]
    fn a_global_install_refuses_global_plugins_changed_during_its_download() {
        let (machine, settings, result) = install_while_settings_change(|saved| {
            saved["registryPlugins"][0]["version"] = json!("0.12.1");
        });

        let error = result.unwrap_err();
        assert!(
            matches!(error, ProjectError::GlobalPluginsChanged { .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "the plugins installed for every project changed while sharevox was being installed; \
             run the command again"
        );
        // The other change stays, and nothing is recorded for sharevox.
        assert_eq!(recorded(&settings), [entry("voicevox", "0.12.1", &[])]);
        drop(machine);
    }

    #[test]
    fn uninstalling_what_is_not_installed_changes_nothing() {
        let registry = TestRegistry::new();
        let machine = Machine::offline(&registry);
        let settings = machine.home.path().join("settings.json");
        let outcome = uninstall_global(&machine.store, &settings, "voicevox").unwrap();
        assert!(outcome.removed.is_empty());
        assert!(!settings.exists());
    }
}
