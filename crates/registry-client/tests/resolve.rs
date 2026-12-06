use std::collections::{BTreeMap, BTreeSet};

use celesta_plugin_host::{LockedArtifact, LockedPlugin, Lockfile, Requirer};
use celesta_registry_client::{
    LocalCandidate, ResolveError, ResolveInput, ResolveWarning, Update, resolve, resolve_with_bound,
};
use celesta_registry_format::{AdvisoryList, Index, Target};
use semver::{Version, VersionReq};
use serde_json::{Value, json};

const REGISTRY: &str = "https://registry.test";
const MAC: &str = "macos-aarch64";
const WIN: &str = "windows-x86_64";
const LINUX: &str = "linux-x86_64";

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn req(text: &str) -> VersionReq {
    VersionReq::parse(text).unwrap()
}

fn t(text: &str) -> Target {
    Target::parse(text).unwrap()
}

fn hash(byte: u8) -> String {
    format!("sha256:{}", format!("{byte:02x}").repeat(32))
}

/// One version entry: `(version, celesta range, targets)`.
fn version(version: &str, celesta: &str, targets: &[&str]) -> Value {
    let targets: serde_json::Map<String, Value> = targets
        .iter()
        .map(|target| {
            (
                (*target).to_owned(),
                json!({
                    "url": format!("https://registry.test/{version}/{target}.zip"),
                    "size": 10,
                    "sha256": hash(1),
                    "treeHash": hash(2),
                }),
            )
        })
        .collect();
    json!({
        "version": version,
        "celesta": celesta,
        "protocol": 1,
        "published": "2026-01-01T00:00:00Z",
        "yanked": false,
        "withdrawn": false,
        "targets": targets,
    })
}

fn with(mut entry: Value, key: &str, value: Value) -> Value {
    entry[key] = value;
    entry
}

fn build(id: &str, roles: &[&str], versions: Vec<Value>) -> Index {
    let bytes = serde_json::to_vec(&json!({
        "format": 1,
        "id": id,
        "generated": "2026-01-01T00:00:00Z",
        "publisher": "example",
        "kind": { "roles": roles, "program": false, "module": true },
        "description": "test",
        "versions": versions,
    }))
    .unwrap();
    Index::parse(&bytes, id).unwrap()
}

fn all() -> [&'static str; 3] {
    [MAC, WIN, LINUX]
}

fn indexes(list: Vec<Index>) -> BTreeMap<String, Index> {
    list.into_iter().map(|i| (i.id.clone(), i)).collect()
}

fn deps(list: &[(&str, &str)]) -> BTreeMap<String, VersionReq> {
    list.iter()
        .map(|(id, r)| ((*id).to_owned(), req(r)))
        .collect()
}

fn project() -> Vec<Target> {
    all().iter().map(|s| t(s)).collect()
}

struct Case {
    dependencies: BTreeMap<String, VersionReq>,
    indexes: BTreeMap<String, Index>,
    advisories: Option<AdvisoryList>,
    celesta: Version,
    targets: Vec<Target>,
    host: Target,
    previous: Option<Lockfile>,
    update: Update,
    local: BTreeMap<String, LocalCandidate>,
    absent: BTreeSet<String>,
    prefer: BTreeMap<String, Version>,
    constraints: BTreeMap<String, Vec<(Requirer, VersionReq)>>,
}

impl Case {
    fn new(dependencies: &[(&str, &str)], list: Vec<Index>) -> Self {
        Self {
            dependencies: deps(dependencies),
            indexes: indexes(list),
            advisories: None,
            celesta: v("0.10.0"),
            targets: project(),
            host: t(MAC),
            previous: None,
            update: Update::Keep,
            local: BTreeMap::new(),
            absent: BTreeSet::new(),
            prefer: BTreeMap::new(),
            constraints: BTreeMap::new(),
        }
    }

    fn run(&self) -> Result<celesta_registry_client::Resolution, ResolveError> {
        resolve(&self.input())
    }

    fn input(&self) -> ResolveInput<'_> {
        ResolveInput {
            dependencies: &self.dependencies,
            indexes: &self.indexes,
            advisories: self.advisories.as_ref(),
            celesta: &self.celesta,
            targets: &self.targets,
            host: &self.host,
            registry: REGISTRY,
            previous: self.previous.as_ref(),
            update: &self.update,
            local: &self.local,
            absent: &self.absent,
            prefer: &self.prefer,
            constraints: &self.constraints,
        }
    }
}

fn locked_version(case: &Case, id: &str) -> Version {
    case.run().unwrap().lock.plugins[id].version.clone()
}

fn advisory(id: &str, plugin: &str, versions: &str) -> AdvisoryList {
    serde_json::from_value(json!({
        "generated": "2026-01-01T00:00:00Z",
        "advisories": [{
            "id": id,
            "plugin": plugin,
            "versions": versions,
            "title": "bad",
            "description": "bad",
            "published": "2026-01-01T00:00:00Z",
        }],
    }))
    .unwrap()
}

fn locked(version: &str, celesta: &str) -> LockedPlugin {
    let artifact = LockedArtifact {
        sha256: celesta_registry_format::Hash([1; 32]),
        tree_hash: celesta_registry_format::Hash([2; 32]),
    };
    LockedPlugin {
        dependencies: Default::default(),
        celesta: req(celesta),
        registry: REGISTRY.to_owned(),
        targets: BTreeMap::from([(t(MAC), artifact)]),
        version: v(version),
        other: Default::default(),
    }
}

fn lock(celesta: &str, plugins: Vec<(&str, LockedPlugin)>) -> Lockfile {
    Lockfile {
        local: Default::default(),
        celesta: v(celesta),
        targets: project(),
        plugins: plugins
            .into_iter()
            .map(|(i, p)| (i.to_owned(), p))
            .collect(),
        other: Default::default(),
    }
}

#[test]
fn the_newest_matching_version_is_chosen() {
    let case = Case::new(
        &[("a", "^0.2")],
        vec![build(
            "a",
            &[],
            vec![
                version("0.2.0", ">=0.10.0", &all()),
                version("0.2.3", ">=0.10.0", &all()),
                version("0.3.0", ">=0.10.0", &all()),
            ],
        )],
    );
    let resolution = case.run().unwrap();
    let entry = &resolution.lock.plugins["a"];
    assert_eq!(entry.version, v("0.2.3"));
    assert_eq!(entry.registry, REGISTRY);
    assert_eq!(entry.celesta, req(">=0.10.0"));
    assert_eq!(entry.targets.len(), 3);
    assert_eq!(resolution.lock.celesta, v("0.10.0"));
    assert!(resolution.warnings.is_empty());
}

#[test]
fn lock_targets_are_sorted() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build("a", &[], vec![version("1.0.0", "*", &all())])],
    );
    case.targets = vec![t(WIN), t(MAC), t(LINUX)];
    let targets = case.run().unwrap().lock.targets;
    assert_eq!(targets, vec![t(LINUX), t(MAC), t(WIN)]);
}

#[test]
fn yanked_withdrawn_and_blocked_versions_are_skipped() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("1.0.0", "*", &all()),
                with(version("1.1.0", "*", &all()), "yanked", json!(true)),
                with(version("1.2.0", "*", &all()), "withdrawn", json!(true)),
                version("1.3.0", "*", &all()),
            ],
        )],
    );
    case.advisories = Some(advisory("ADV-1", "a", "=1.3.0"));
    assert_eq!(locked_version(&case, "a"), v("1.0.0"));
}

#[test]
fn a_locked_yanked_version_is_kept() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                with(version("1.0.0", "*", &all()), "yanked", json!(true)),
                version("1.1.0", "*", &all()),
            ],
        )],
    );
    case.previous = Some(lock("0.10.0", vec![("a", locked("1.0.0", "*"))]));
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["a"].version, v("1.0.0"));
    assert_eq!(
        resolution.warnings,
        vec![ResolveWarning::LockedYanked {
            id: "a".into(),
            version: v("1.0.0")
        }]
    );
}

#[test]
fn a_blocked_or_withdrawn_lock_is_re_resolved() {
    let mut case = Case::new(
        &[("a", "*"), ("b", "*")],
        vec![
            build(
                "a",
                &[],
                vec![version("1.0.0", "*", &all()), version("1.1.0", "*", &all())],
            ),
            build(
                "b",
                &[],
                vec![
                    version("1.0.0", "*", &all()),
                    with(version("1.1.0", "*", &all()), "withdrawn", json!(true)),
                ],
            ),
        ],
    );
    case.advisories = Some(advisory("ADV-1", "a", "=1.1.0"));
    case.previous = Some(lock(
        "0.10.0",
        vec![("a", locked("1.1.0", "*")), ("b", locked("1.1.0", "*"))],
    ));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a"].version, v("1.0.0"));
    assert_eq!(lock.plugins["b"].version, v("1.0.0"));
}

#[test]
fn the_celesta_range_is_respected() {
    let mut case = Case::new(
        &[("a", "^0.2")],
        vec![build(
            "a",
            &[],
            vec![
                version("0.2.2", ">=0.9.0, <0.10.0", &all()),
                version("0.2.3", ">=0.10.0, <0.11.0", &all()),
            ],
        )],
    );
    case.celesta = v("0.9.5");
    assert_eq!(locked_version(&case, "a"), v("0.2.2"));
}

#[test]
fn every_project_target_is_preferred() {
    let case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("0.2.2", "*", &all()),
                version("0.2.3", "*", &[MAC, LINUX]),
            ],
        )],
    );
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["a"].version, v("0.2.2"));
    assert!(resolution.warnings.is_empty());
}

#[test]
fn missing_targets_fall_back_with_a_warning() {
    let case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("0.2.2", "*", &[MAC]),
                version("0.2.3", "*", &[MAC, LINUX]),
            ],
        )],
    );
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["a"].version, v("0.2.3"));
    assert_eq!(
        resolution.warnings,
        vec![ResolveWarning::MissingTargets {
            id: "a".into(),
            version: v("0.2.3"),
            targets: vec![t(WIN)],
        }]
    );
}

#[test]
fn any_covers_every_target() {
    let case = Case::new(
        &[("a", "*")],
        vec![build("a", &[], vec![version("1.0.0", "*", &["any"])])],
    );
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["a"].version, v("1.0.0"));
    assert!(resolution.warnings.is_empty());
    assert!(
        resolution.lock.plugins["a"]
            .targets
            .contains_key(&Target::ANY)
    );
}

#[test]
fn pinned_media_ignore_the_targets() {
    let mut case = Case::new(
        &[("codec", "*")],
        vec![build(
            "codec",
            &["media"],
            vec![version("1.0.0", "*", &[MAC])],
        )],
    );
    case.host = t(LINUX);
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["codec"].version, v("1.0.0"));
    assert!(resolution.warnings.is_empty());
}

#[test]
fn a_minor_upgrade_re_resolves_only_what_cannot_load() {
    let mut case = Case::new(
        &[("a", "*"), ("b", "*")],
        vec![
            build(
                "a",
                &[],
                vec![
                    version("1.0.0", ">=0.9.0, <0.10.0", &all()),
                    version("1.1.0", ">=0.10.0, <0.11.0", &all()),
                ],
            ),
            build(
                "b",
                &[],
                vec![
                    version("2.0.0", ">=0.9.0", &all()),
                    version("2.1.0", ">=0.9.0", &all()),
                ],
            ),
        ],
    );
    let previous = lock(
        "0.9.4",
        vec![
            ("a", locked("1.0.0", ">=0.9.0, <0.10.0")),
            ("b", locked("2.0.0", ">=0.9.0")),
        ],
    );
    let unloadable: BTreeSet<String> = previous.unloadable(&v("0.10.0")).into_iter().collect();
    assert_eq!(unloadable, BTreeSet::from(["a".to_owned()]));
    case.previous = Some(previous);
    case.update = Update::Only(unloadable);
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a"].version, v("1.1.0"));
    assert_eq!(lock.plugins["b"].version, v("2.0.0"));
    assert_eq!(lock.celesta, v("0.10.0"));
}

#[test]
fn keep_does_not_move_a_satisfied_lock() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![version("1.0.0", "*", &all()), version("1.1.0", "*", &all())],
        )],
    );
    case.previous = Some(lock("0.10.0", vec![("a", locked("1.0.0", "*"))]));
    assert_eq!(locked_version(&case, "a"), v("1.0.0"));
    case.update = Update::All;
    assert_eq!(locked_version(&case, "a"), v("1.1.0"));
}

#[test]
fn a_kept_entry_and_the_lock_keep_unknown_fields() {
    let mut entry = locked("1.0.0", "*");
    entry.other.insert("extra".into(), json!(1));
    let mut previous = lock("0.10.0", vec![("a", entry)]);
    previous.other.insert("future".into(), json!(true));
    let mut case = Case::new(
        &[("a", "*")],
        vec![build("a", &[], vec![version("1.0.0", "*", &all())])],
    );
    case.previous = Some(previous);
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a"].other["extra"], json!(1));
    assert_eq!(lock.other["future"], json!(true));
}

#[test]
fn removed_dependencies_leave_the_lock() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build("a", &[], vec![version("1.0.0", "*", &all())])],
    );
    case.previous = Some(lock(
        "0.10.0",
        vec![("a", locked("1.0.0", "*")), ("gone", locked("1.0.0", "*"))],
    ));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins.keys().collect::<Vec<_>>(), vec!["a"]);
}

#[test]
fn a_missing_index_is_an_error() {
    let case = Case::new(&[("a", "*")], vec![]);
    assert_eq!(
        case.run().unwrap_err(),
        ResolveError::NotInIndex("a".into())
    );
}

fn reason(case: &Case) -> String {
    match case.run().unwrap_err() {
        ResolveError::NoVersion { reason, .. } => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_version_says_why() {
    let yanked = Case::new(
        &[("a", "^1")],
        vec![build(
            "a",
            &[],
            vec![with(version("1.0.0", "*", &all()), "yanked", json!(true))],
        )],
    );
    assert_eq!(reason(&yanked), "yanked");

    let withdrawn = Case::new(
        &[("a", "^1")],
        vec![build(
            "a",
            &[],
            vec![with(
                version("1.0.0", "*", &all()),
                "withdrawn",
                json!(true),
            )],
        )],
    );
    assert_eq!(reason(&withdrawn), "withdrawn");

    let mut blocked = Case::new(
        &[("a", "^1")],
        vec![build("a", &[], vec![version("1.0.0", "*", &all())])],
    );
    blocked.advisories = Some(advisory("ADV-7", "a", "=1.0.0"));
    assert_eq!(reason(&blocked), "blocked by ADV-7");

    let mut range = Case::new(
        &[("a", "^1")],
        vec![build("a", &[], vec![version("1.0.0", ">=0.11.0", &all())])],
    );
    range.celesta = v("0.10.0");
    assert_eq!(reason(&range), "works with Celesta >=0.11.0, not 0.10.0");

    let mut build_missing = Case::new(
        &[("a", "^1")],
        vec![build("a", &[], vec![version("1.0.0", "*", &[WIN])])],
    );
    build_missing.host = t(LINUX);
    assert_eq!(reason(&build_missing), "no build for linux-x86_64");

    let none = Case::new(
        &[("a", "^2")],
        vec![build("a", &[], vec![version("1.0.0", "*", &all())])],
    );
    assert_eq!(reason(&none), "no version matches");
}

#[test]
fn no_version_names_the_pre_release_to_ask_for() {
    // `*` matches no pre-release, so a plugin published only as
    // pre-releases would otherwise just say "no version matches".
    let any = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("0.9.0-alpha.1", "*", &all()),
                version("0.10.0-alpha.3", "*", &all()),
                version("0.10.0-alpha.2", "*", &all()),
            ],
        )],
    );
    assert_eq!(
        reason(&any),
        "only pre-releases match; ask for a@0.10.0-alpha.3"
    );

    // A pre-release outside the requirement is not offered.
    let caret = Case::new(
        &[("a", "^2")],
        vec![build(
            "a",
            &[],
            vec![
                version("2.0.0-rc.1", "*", &all()),
                version("3.0.0-alpha.1", "*", &all()),
            ],
        )],
    );
    assert_eq!(
        reason(&caret),
        "only pre-releases match; ask for a@2.0.0-rc.1"
    );
}

#[test]
fn deprecations_are_reported() {
    let case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![with(
                version("1.0.0", "*", &all()),
                "deprecated",
                json!({ "message": "old", "replacement": "b" }),
            )],
        )],
    );
    assert_eq!(
        case.run().unwrap().warnings,
        vec![ResolveWarning::Deprecated {
            id: "a".into(),
            version: v("1.0.0"),
            message: "old".into(),
            replacement: Some("b".into()),
        }]
    );
}

/// A lock written for `targets`, holding `1.0.0` of `a` with `entry_targets`.
fn lock_for(targets: &[&str], entry_targets: &[&str]) -> Lockfile {
    let mut entry = locked("1.0.0", "*");
    entry.targets = entry_targets
        .iter()
        .map(|target| (t(target), entry.targets[&t(MAC)]))
        .collect();
    let mut lock = lock("0.10.0", vec![("a", entry)]);
    lock.targets = targets.iter().map(|target| t(target)).collect();
    lock
}

fn two_versions(roles: &[&str]) -> Vec<Index> {
    vec![build(
        "a",
        roles,
        vec![
            version("1.0.0", "*", &[LINUX]),
            version("1.1.0", "*", &[LINUX, WIN]),
        ],
    )]
}

#[test]
fn a_kept_entry_is_resolved_again_for_a_new_target() {
    let mut case = Case::new(&[("a", "*")], two_versions(&[]));
    case.host = t(LINUX);
    case.targets = vec![t(LINUX), t(WIN)];
    case.previous = Some(lock_for(&[LINUX], &[LINUX]));
    assert_eq!(locked_version(&case, "a"), v("1.1.0"));
}

#[test]
fn a_partial_entry_is_kept_while_targets_stay() {
    let mut case = Case::new(&[("a", "*")], two_versions(&[]));
    case.host = t(LINUX);
    case.targets = vec![t(LINUX)];
    case.previous = Some(lock_for(&[LINUX], &[LINUX]));
    assert_eq!(locked_version(&case, "a"), v("1.0.0"));
}

#[test]
fn a_media_entry_is_kept_for_a_new_target() {
    let mut case = Case::new(&[("a", "*")], two_versions(&["media"]));
    case.host = t(LINUX);
    case.targets = vec![t(LINUX), t(WIN)];
    case.previous = Some(lock_for(&[LINUX], &[LINUX]));
    assert_eq!(locked_version(&case, "a"), v("1.0.0"));
}

#[test]
fn a_withdrawn_lock_entry_warns() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("1.0.0", "*", &all()),
                with(version("1.1.0", "*", &all()), "withdrawn", json!(true)),
            ],
        )],
    );
    case.previous = Some(lock("0.10.0", vec![("a", locked("1.1.0", "*"))]));
    let resolution = case.run().unwrap();
    assert_eq!(
        resolution.warnings,
        vec![ResolveWarning::LockedWithdrawn {
            id: "a".into(),
            version: v("1.1.0")
        }]
    );
}

#[test]
fn a_blocked_lock_entry_warns() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![version("1.0.0", "*", &all()), version("1.1.0", "*", &all())],
        )],
    );
    case.advisories = Some(advisory("ADV-1", "a", "=1.1.0"));
    case.previous = Some(lock("0.10.0", vec![("a", locked("1.1.0", "*"))]));
    let resolution = case.run().unwrap();
    assert_eq!(
        resolution.warnings,
        vec![ResolveWarning::LockedBlocked {
            id: "a".into(),
            version: v("1.1.0"),
            advisory: "ADV-1".into()
        }]
    );
    assert_eq!(
        resolution.warnings[0].to_string(),
        "a 1.1.0 is locked but blocked by advisory ADV-1; it was resolved again"
    );
}

#[test]
fn a_yanked_entry_dropped_for_a_new_target_does_not_warn_yanked() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                with(version("1.0.0", "*", &[LINUX]), "yanked", json!(true)),
                version("1.1.0", "*", &[LINUX, WIN]),
            ],
        )],
    );
    case.host = t(LINUX);
    case.targets = vec![t(LINUX), t(WIN)];
    case.previous = Some(lock_for(&[LINUX], &[LINUX]));
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["a"].version, v("1.1.0"));
    assert!(resolution.warnings.is_empty(), "{:?}", resolution.warnings);
}

#[test]
fn an_any_entry_is_kept_for_a_new_target() {
    let mut case = Case::new(
        &[("a", "*")],
        vec![build(
            "a",
            &[],
            vec![
                version("1.0.0", "*", &["any"]),
                version("1.1.0", "*", &["any"]),
            ],
        )],
    );
    case.host = t(LINUX);
    case.targets = vec![t(LINUX), t(WIN)];
    case.previous = Some(lock_for(&[LINUX], &["any"]));
    assert_eq!(locked_version(&case, "a"), v("1.0.0"));
}

/// `entry` needing each `(id, requirement)`.
fn needs(entry: Value, dependencies: &[(&str, &str)]) -> Value {
    let dependencies: serde_json::Map<String, Value> = dependencies
        .iter()
        .map(|(id, r)| ((*id).to_owned(), json!(r)))
        .collect();
    with(entry, "dependencies", Value::Object(dependencies))
}

/// `sharevox` at `0.12.0`, needing `voicevox` within `requirement`.
fn sharevox(requirement: &str) -> Index {
    build(
        "sharevox",
        &[],
        vec![needs(
            version("0.12.0", "*", &all()),
            &[("voicevox", requirement)],
        )],
    )
}

fn voicevox(versions: &[&str]) -> Index {
    build(
        "voicevox",
        &[],
        versions.iter().map(|v| version(v, "*", &all())).collect(),
    )
}

fn plugin(id: &str, version: &str) -> Requirer {
    Requirer::Plugin {
        id: id.to_owned(),
        version: v(version),
    }
}

#[test]
fn a_dependency_is_locked_with_what_needs_it() {
    let case = Case::new(
        &[("sharevox", "*")],
        vec![sharevox("^0.12"), voicevox(&["0.12.0", "0.12.3", "0.13.0"])],
    );
    let resolution = case.run().unwrap();
    let lock = resolution.lock;
    assert_eq!(
        lock.plugins.keys().collect::<Vec<_>>(),
        vec!["sharevox", "voicevox"]
    );
    assert_eq!(
        lock.plugins["sharevox"].dependencies,
        deps(&[("voicevox", "^0.12")])
    );
    assert!(lock.plugins["voicevox"].dependencies.is_empty());
    assert_eq!(lock.plugins["voicevox"].version, v("0.12.3"));
    assert_eq!(lock.needed_by("voicevox"), vec!["sharevox"]);
    assert!(resolution.warnings.is_empty());
}

#[test]
fn an_unknown_index_is_asked_for() {
    let case = Case::new(&[("sharevox", "*")], vec![sharevox("^0.12")]);
    assert_eq!(
        case.run().unwrap_err(),
        ResolveError::IndexNeeded("voicevox".into())
    );
}

#[test]
fn the_newest_version_meeting_every_requirement_wins() {
    let case = Case::new(
        &[("sharevox", "*"), ("voicevox", "=0.12.0")],
        vec![sharevox("^0.12"), voicevox(&["0.12.0", "0.12.3"])],
    );
    assert_eq!(locked_version(&case, "voicevox"), v("0.12.0"));
}

#[test]
fn a_conflict_names_every_requirement() {
    let case = Case::new(
        &[("sharevox", "*"), ("voicevox", "=0.11.0")],
        vec![sharevox("^0.12.0"), voicevox(&["0.11.0", "0.12.0"])],
    );
    let error = case.run().unwrap_err();
    assert_eq!(
        error,
        ResolveError::Conflict {
            id: "voicevox".into(),
            requirements: vec![
                (Requirer::Project, req("=0.11.0")),
                (plugin("sharevox", "0.12.0"), req("^0.12.0")),
            ],
            reason: String::new(),
        }
    );
    assert_eq!(
        error.to_string(),
        "no version of voicevox meets every requirement: the project asks for =0.11.0, \
         sharevox 0.12.0 asks for ^0.12.0"
    );

    // A version that meets every requirement but was refused says why.
    let refused = Case::new(
        &[("sharevox", "*"), ("voicevox", "^0.12")],
        vec![
            sharevox("^0.12.0"),
            build(
                "voicevox",
                &[],
                vec![with(version("0.12.0", "*", &all()), "yanked", json!(true))],
            ),
        ],
    );
    assert_eq!(
        refused.run().unwrap_err().to_string(),
        "no version of voicevox meets every requirement: the project asks for ^0.12, \
         sharevox 0.12.0 asks for ^0.12.0: yanked"
    );
}

#[test]
fn backtracking_finds_an_older_dependent() {
    let case = Case::new(
        &[("a", "*"), ("b", "*")],
        vec![
            build(
                "a",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("c", "^1")])],
            ),
            build(
                "b",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("c", "^1")]),
                    // Tried first and given up: its deprecation is not told.
                    with(
                        needs(version("2.0.0", "*", &all()), &[("c", "^2")]),
                        "deprecated",
                        json!({ "message": "old" }),
                    ),
                ],
            ),
            build(
                "c",
                &[],
                vec![
                    version("1.0.0", "*", &all()),
                    version("1.1.0", "*", &all()),
                    version("2.0.0", "*", &all()),
                ],
            ),
        ],
    );
    let resolution = case.run().unwrap();
    let lock = resolution.lock;
    assert_eq!(lock.plugins["a"].version, v("1.0.0"));
    assert_eq!(lock.plugins["b"].version, v("1.0.0"));
    assert_eq!(lock.plugins["c"].version, v("1.1.0"));
    assert!(resolution.warnings.is_empty(), "{:?}", resolution.warnings);
}

fn locked_needing(version: &str, dependencies: &[(&str, &str)]) -> LockedPlugin {
    let mut entry = locked(version, "*");
    entry.dependencies = deps(dependencies);
    entry
}

#[test]
fn a_kept_version_moves_only_when_a_requirement_makes_it() {
    let previous = lock(
        "0.10.0",
        vec![
            (
                "sharevox",
                locked_needing("0.12.0", &[("voicevox", "^0.12.0")]),
            ),
            ("voicevox", locked("0.12.0", "*")),
        ],
    );
    let case_needing = |requirement: &str| {
        let mut case = Case::new(
            &[("sharevox", "*")],
            vec![
                build(
                    "sharevox",
                    &[],
                    vec![
                        needs(version("0.12.0", "*", &all()), &[("voicevox", "^0.12.0")]),
                        needs(version("0.13.0", "*", &all()), &[("voicevox", requirement)]),
                    ],
                ),
                voicevox(&["0.12.0", "0.12.1", "0.12.2", "0.13.0"]),
            ],
        );
        case.previous = Some(previous.clone());
        case.update = Update::Only(BTreeSet::from(["sharevox".to_owned()]));
        case
    };

    let moved = case_needing("^0.12.1").run().unwrap().lock;
    assert_eq!(moved.plugins["sharevox"].version, v("0.13.0"));
    assert_eq!(moved.plugins["voicevox"].version, v("0.12.2"));

    let kept = case_needing("^0.12.0").run().unwrap().lock;
    assert_eq!(kept.plugins["sharevox"].version, v("0.13.0"));
    assert_eq!(kept.plugins["voicevox"].version, v("0.12.0"));
}

fn folder(version: &str, dependencies: &[(&str, &str)]) -> LocalCandidate {
    LocalCandidate {
        path: "plugins/voicevox".into(),
        version: v(version),
        dependencies: deps(dependencies),
    }
}

#[test]
fn a_project_folder_takes_an_id_only_within_every_requirement() {
    let mut outside = Case::new(
        &[("sharevox", "*")],
        vec![sharevox("^0.12"), voicevox(&["0.12.1"])],
    );
    outside
        .local
        .insert("voicevox".into(), folder("0.11.0", &[]));
    let lock = outside.run().unwrap().lock;
    assert_eq!(lock.plugins["voicevox"].version, v("0.12.1"));
    assert!(lock.local.is_empty());

    // Within every requirement, the folder takes the id without an index,
    // and its own dependencies are followed.
    let mut inside = Case::new(
        &[("sharevox", "*")],
        vec![
            sharevox("^0.12"),
            build("core", &[], vec![version("1.2.0", "*", &all())]),
        ],
    );
    inside
        .local
        .insert("voicevox".into(), folder("0.12.5", &[("core", "^1")]));
    let lock = inside.run().unwrap().lock;
    assert!(!lock.plugins.contains_key("voicevox"));
    let local = &lock.local["voicevox"];
    assert_eq!(local.path, "plugins/voicevox");
    assert_eq!(local.version, v("0.12.5"));
    assert_eq!(local.dependencies, deps(&[("core", "^1")]));
    assert_eq!(lock.plugins["core"].version, v("1.2.0"));
    assert_eq!(lock.needed_by("core"), vec!["voicevox"]);
}

#[test]
fn a_media_dependency_is_refused() {
    let case = Case::new(
        &[("sharevox", "*")],
        vec![
            build(
                "sharevox",
                &[],
                vec![needs(version("0.12.0", "*", &all()), &[("codec", "^1")])],
            ),
            build("codec", &["media"], vec![version("1.0.0", "*", &all())]),
        ],
    );
    let error = case.run().unwrap_err();
    assert_eq!(
        error,
        ResolveError::MediaDependency {
            id: "codec".into(),
            needed_by: "sharevox 0.12.0".into(),
        }
    );
    assert_eq!(
        error.to_string(),
        "sharevox 0.12.0 depends on codec, which is a media plugin; a plugin cannot depend on one"
    );
}

#[test]
fn a_cycle_resolves() {
    let case = Case::new(
        &[("a", "*")],
        vec![
            build(
                "a",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("b", "^1")])],
            ),
            build(
                "b",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("a", "^1")])],
            ),
        ],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a"].version, v("1.0.0"));
    assert_eq!(lock.plugins["b"].version, v("1.0.0"));
}

#[test]
fn an_absent_dependency_names_what_needs_it() {
    let mut case = Case::new(&[("sharevox", "*")], vec![sharevox("^0.12")]);
    case.absent.insert("voicevox".into());
    let error = case.run().unwrap_err();
    assert_eq!(
        error,
        ResolveError::NotFound {
            id: "voicevox".into(),
            needed_by: vec![plugin("sharevox", "0.12.0")],
        }
    );
    assert_eq!(
        error.to_string(),
        "voicevox is neither in the registry nor in a plugin folder of the project \
         (needed by sharevox 0.12.0)"
    );
}

#[test]
fn targets_and_states_still_filter_candidates() {
    let mut case = Case::new(
        &[("sharevox", "*")],
        vec![
            sharevox("^0.12"),
            build(
                "voicevox",
                &[],
                vec![
                    version("0.12.0", "*", &all()),
                    with(version("0.12.1", "*", &all()), "yanked", json!(true)),
                    with(version("0.12.2", "*", &all()), "withdrawn", json!(true)),
                    version("0.12.3", "*", &all()),
                    version("0.12.4", ">=0.11.0", &all()),
                    version("0.12.5", "*", &[MAC, LINUX]),
                ],
            ),
        ],
    );
    case.advisories = Some(advisory("ADV-1", "voicevox", "=0.12.3"));
    let resolution = case.run().unwrap();
    assert_eq!(resolution.lock.plugins["voicevox"].version, v("0.12.0"));
    assert!(resolution.warnings.is_empty(), "{:?}", resolution.warnings);

    let host_only = Case::new(
        &[("sharevox", "*")],
        vec![
            sharevox("^0.12"),
            build("voicevox", &[], vec![version("0.12.0", "*", &[MAC, LINUX])]),
        ],
    );
    assert_eq!(
        host_only.run().unwrap().warnings,
        vec![ResolveWarning::MissingTargets {
            id: "voicevox".into(),
            version: v("0.12.0"),
            targets: vec![t(WIN)],
        }]
    );
}

#[test]
fn a_preferred_version_is_tried_first() {
    let mut case = Case::new(
        &[("sharevox", "*")],
        vec![sharevox("^0.12"), voicevox(&["0.12.0", "0.12.1", "0.12.2"])],
    );
    case.prefer.insert("voicevox".into(), v("0.12.1"));
    assert_eq!(locked_version(&case, "voicevox"), v("0.12.1"));
    // A preferred version outside a requirement is passed over.
    case.prefer.insert("voicevox".into(), v("0.11.0"));
    assert_eq!(locked_version(&case, "voicevox"), v("0.12.2"));
}

#[test]
fn a_constraint_alone_does_not_pull_an_id_in() {
    let mut case = Case::new(
        &[("acme.x", "*")],
        vec![build("acme.x", &[], vec![version("1.0.0", "*", &all())])],
    );
    case.constraints.insert(
        "voicevox".into(),
        vec![(plugin("sharevox", "0.12.0"), req("^0.12"))],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins.keys().collect::<Vec<_>>(), ["acme.x"]);
}

#[test]
fn a_constraint_holds_on_an_id_something_requires() {
    let mut case = Case::new(
        &[("sharevox", "*")],
        vec![
            sharevox(">=0.11"),
            voicevox(&["0.11.0", "0.12.0", "0.13.0"]),
        ],
    );
    case.constraints.insert(
        "voicevox".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^0.12"))],
    );
    assert_eq!(locked_version(&case, "voicevox"), v("0.12.0"));

    case.constraints.insert(
        "voicevox".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^0.10"))],
    );
    let error = case.run().unwrap_err();
    assert!(
        matches!(
            &error,
            ResolveError::Conflict { id, requirements, .. }
                if id == "voicevox"
                    && requirements.contains(&(plugin("acme.tool", "1.0.0"), req("^0.10")))
        ),
        "{error:?}"
    );
}

#[test]
fn a_constraint_from_a_chosen_id_gives_way_to_its_chosen_version() {
    // Installed sharevox needed voicevox ^0.11; the sharevox chosen now
    // needs ^0.12, and only that counts.
    let mut case = Case::new(
        &[("sharevox", "*")],
        vec![sharevox("^0.12"), voicevox(&["0.11.0", "0.12.0"])],
    );
    case.constraints.insert(
        "voicevox".into(),
        vec![(plugin("sharevox", "0.11.0"), req("^0.11"))],
    );
    assert_eq!(locked_version(&case, "voicevox"), v("0.12.0"));
}

/// `acme.x` needs `dep` ^2 and `plug` ^2; `plug` 1.0.0, installed beside
/// it, needed `dep` ^1, and 2.0.0 needs `dep` ^2. Resolves with that old
/// need as a constraint.
fn moving_requirer(
    dep: &str,
    plug: &str,
) -> Result<celesta_registry_client::Resolution, ResolveError> {
    let mut case = Case::new(
        &[("acme.x", "*")],
        vec![
            build(
                "acme.x",
                &[],
                vec![needs(
                    version("1.0.0", "*", &all()),
                    &[(dep, "^2"), (plug, "^2")],
                )],
            ),
            build(
                plug,
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[(dep, "^1")]),
                    needs(version("2.0.0", "*", &all()), &[(dep, "^2")]),
                ],
            ),
            build(
                dep,
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
        ],
    );
    case.constraints
        .insert(dep.into(), vec![(plugin(plug, "1.0.0"), req("^1"))]);
    case.run()
}

#[test]
fn a_constraint_gives_way_to_a_requirer_chosen_before_its_id() {
    let lock = moving_requirer("zz.dep", "b.plug").unwrap().lock;
    assert_eq!(lock.plugins["zz.dep"].version, v("2.0.0"));
    assert_eq!(lock.plugins["b.plug"].version, v("2.0.0"));
}

#[test]
fn a_constraint_gives_way_to_a_requirer_chosen_after_its_id() {
    let lock = moving_requirer("a.dep", "z.plug").unwrap().lock;
    assert_eq!(lock.plugins["a.dep"].version, v("2.0.0"));
    assert_eq!(lock.plugins["z.plug"].version, v("2.0.0"));
}

#[test]
fn the_step_bound_gives_too_complex() {
    // Every version of every `pN` needs a `z` no version of which the
    // project allows, so the search tries each combination of them.
    let mut list: Vec<Index> = (0..8)
        .map(|n| {
            build(
                &format!("p{n}"),
                &[],
                ["1.0.0", "1.1.0", "1.2.0", "1.3.0"]
                    .iter()
                    .map(|v| needs(version(v, "*", &all()), &[("z", "^2")]))
                    .collect(),
            )
        })
        .collect();
    list.push(build("z", &[], vec![version("1.0.0", "*", &all())]));
    let mut dependencies: Vec<(String, &str)> = (0..8).map(|n| (format!("p{n}"), "*")).collect();
    dependencies.push(("z".into(), "^1"));
    let dependencies: Vec<(&str, &str)> = dependencies
        .iter()
        .map(|(id, r)| (id.as_str(), *r))
        .collect();
    let case = Case::new(&dependencies, list);
    let error = resolve_with_bound(&case.input(), 100).unwrap_err();
    assert_eq!(error, ResolveError::TooComplex);
    assert_eq!(
        error.to_string(),
        "the plugins' requirements are too tangled to resolve within 10000 steps"
    );
}

/// `sharevox 0.12.0` needs any `voicevox` and `zeta ^1`, and `zeta 1.0.0`
/// needs `voicevox ^0.12`; a project folder has `voicevox 0.11.0`.
fn later_requirement(voicevox_index: Option<Index>) -> Case {
    let mut list = vec![
        build(
            "sharevox",
            &[],
            vec![needs(
                version("0.12.0", "*", &all()),
                &[("voicevox", "*"), ("zeta", "^1")],
            )],
        ),
        build(
            "zeta",
            &[],
            vec![needs(
                version("1.0.0", "*", &all()),
                &[("voicevox", "^0.12")],
            )],
        ),
    ];
    list.extend(voicevox_index);
    let mut case = Case::new(&[("sharevox", "*")], list);
    case.local.insert("voicevox".into(), folder("0.11.0", &[]));
    case
}

#[test]
fn a_folder_plugin_gives_way_to_a_later_requirement() {
    let lock = later_requirement(Some(voicevox(&["0.12.1"])))
        .run()
        .unwrap()
        .lock;
    assert_eq!(lock.plugins["voicevox"].version, v("0.12.1"));
    assert!(lock.local.is_empty());

    // The folder was tried first, so the index is asked for only now.
    assert_eq!(
        later_requirement(None).run().unwrap_err(),
        ResolveError::IndexNeeded("voicevox".into())
    );

    // Without the id in the registry, the folder was the only candidate.
    let mut absent = later_requirement(None);
    absent.absent.insert("voicevox".into());
    assert_eq!(
        absent.run().unwrap_err(),
        ResolveError::Conflict {
            id: "voicevox".into(),
            requirements: vec![
                (plugin("sharevox", "0.12.0"), req("*")),
                (plugin("zeta", "1.0.0"), req("^0.12")),
            ],
            reason: String::new(),
        }
    );
}

/// The project needs any `voicevox`; its folder has `voicevox 0.12.5`,
/// which needs `core ^2`, and the registry has `voicevox 0.12.1` and only
/// `core 1.2.0`.
fn folder_whose_dependency_fails() -> Case {
    let mut case = Case::new(
        &[("voicevox", "*")],
        vec![
            voicevox(&["0.12.1"]),
            build("core", &[], vec![version("1.2.0", "*", &all())]),
        ],
    );
    case.local
        .insert("voicevox".into(), folder("0.12.5", &[("core", "^2")]));
    case
}

#[test]
fn a_folder_plugin_within_every_requirement_is_not_replaced_when_its_dependency_fails() {
    let error = folder_whose_dependency_fails().run().unwrap_err();
    assert_eq!(
        error,
        ResolveError::Conflict {
            id: "core".into(),
            requirements: vec![(plugin("voicevox", "0.12.5"), req("^2"))],
            reason: String::new(),
        }
    );
    assert_eq!(
        error.to_string(),
        "no version of core meets every requirement: voicevox 0.12.5 asks for ^2"
    );

    // Once the dependency can be met, the folder takes the id.
    let mut met = folder_whose_dependency_fails();
    met.indexes.insert(
        "core".into(),
        build("core", &[], vec![version("2.0.0", "*", &all())]),
    );
    let lock = met.run().unwrap().lock;
    assert_eq!(lock.local["voicevox"].version, v("0.12.5"));
    assert!(!lock.plugins.contains_key("voicevox"));
    assert_eq!(lock.plugins["core"].version, v("2.0.0"));
}

#[test]
fn a_project_id_a_folder_has_asks_for_its_index() {
    let mut case = Case::new(&[("voicevox", "^0.12")], vec![]);
    case.local.insert("voicevox".into(), folder("0.11.0", &[]));
    assert_eq!(
        case.run().unwrap_err(),
        ResolveError::IndexNeeded("voicevox".into())
    );
}

#[test]
fn an_unmeetable_project_requirement_stops_at_once() {
    let versions = || {
        (0..7)
            .map(|minor| version(&format!("1.{minor}.0"), "*", &all()))
            .collect::<Vec<_>>()
    };
    let mut list: Vec<Index> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|id| build(id, &[], versions()))
        .collect();
    list.push(build("f", &[], vec![version("1.0.0", "*", &all())]));
    let case = Case::new(
        &[
            ("a", "*"),
            ("b", "*"),
            ("c", "*"),
            ("d", "*"),
            ("e", "*"),
            ("f", "^9"),
        ],
        list,
    );
    assert_eq!(
        case.run().unwrap_err(),
        ResolveError::NoVersion {
            id: "f".into(),
            requirement: req("^9"),
            reason: "no version matches".into(),
        }
    );
}

#[test]
fn a_dead_end_at_every_check_names_a_conflict() {
    let case = Case::new(
        &[("a", "*"), ("b", "*")],
        vec![
            build(
                "a",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("b", "^1")]),
                    needs(version("2.0.0", "*", &all()), &[("b", "^2")]),
                ],
            ),
            build(
                "b",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("a", "^2")]),
                    needs(version("2.0.0", "*", &all()), &[("a", "^1")]),
                ],
            ),
        ],
    );
    assert_eq!(
        case.run().unwrap_err(),
        ResolveError::Conflict {
            id: "a".into(),
            requirements: vec![
                (Requirer::Project, req("*")),
                (plugin("b", "2.0.0"), req("^1")),
            ],
            reason: String::new(),
        }
    );
}

#[test]
fn a_diamond_without_a_way_out_names_the_conflict() {
    let case = Case::new(
        &[("a", "*"), ("b", "*")],
        vec![
            build(
                "a",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("c", "^1")])],
            ),
            build(
                "b",
                &[],
                vec![needs(version("2.0.0", "*", &all()), &[("c", "^2")])],
            ),
            build(
                "c",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
        ],
    );
    let error = case.run().unwrap_err();
    assert_eq!(
        error,
        ResolveError::Conflict {
            id: "c".into(),
            requirements: vec![
                (plugin("a", "1.0.0"), req("^1")),
                (plugin("b", "2.0.0"), req("^2")),
            ],
            reason: String::new(),
        }
    );
    assert_eq!(
        error.to_string(),
        "no version of c meets every requirement: a 1.0.0 asks for ^1, b 2.0.0 asks for ^2"
    );
}

#[test]
fn a_named_update_moves_what_it_needs_whatever_the_id_order() {
    // The project needs any `acme.lib` and `acme.tool` ^1, both locked at
    // 1.0.0; `acme.tool` 1.1.0 needs `acme.lib` ^2. `acme.lib` sorts first,
    // but updating `acme.tool` chooses it before the kept `acme.lib`.
    let mut case = Case::new(
        &[("acme.lib", "*"), ("acme.tool", "^1")],
        vec![
            build(
                "acme.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
            build(
                "acme.tool",
                &[],
                vec![
                    version("1.0.0", "*", &all()),
                    needs(version("1.1.0", "*", &all()), &[("acme.lib", "^2")]),
                ],
            ),
        ],
    );
    case.previous = Some(lock(
        "0.10.0",
        vec![
            ("acme.lib", locked("1.0.0", "*")),
            ("acme.tool", locked("1.0.0", "*")),
        ],
    ));
    case.update = Update::Only(BTreeSet::from(["acme.tool".to_owned()]));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.tool"].version, v("1.1.0"));
    assert_eq!(lock.plugins["acme.lib"].version, v("2.0.0"));

    // Without the update, both stay.
    case.update = Update::Keep;
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.tool"].version, v("1.0.0"));
    assert_eq!(lock.plugins["acme.lib"].version, v("1.0.0"));
}

#[test]
fn a_named_update_of_a_dependency_goes_before_unrelated_kept_entries() {
    // `z.app` needs `m.tool`; updating `m.tool`, whose 1.1.0 needs `a.lib`
    // ^2, takes `z.app` (which leads to it) and then `m.tool` before `a.lib`.
    let mut case = Case::new(
        &[("a.lib", "*"), ("z.app", "*")],
        vec![
            build(
                "a.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
            build(
                "m.tool",
                &[],
                vec![
                    version("1.0.0", "*", &all()),
                    needs(version("1.1.0", "*", &all()), &[("a.lib", "^2")]),
                ],
            ),
            build(
                "z.app",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("m.tool", "^1")])],
            ),
        ],
    );
    case.previous = Some(lock(
        "0.10.0",
        vec![
            ("a.lib", locked("1.0.0", "*")),
            ("m.tool", locked("1.0.0", "*")),
            ("z.app", locked_needing("1.0.0", &[("m.tool", "^1")])),
        ],
    ));
    case.update = Update::Only(BTreeSet::from(["m.tool".to_owned()]));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["m.tool"].version, v("1.1.0"));
    assert_eq!(lock.plugins["a.lib"].version, v("2.0.0"));
    assert_eq!(lock.plugins["z.app"].version, v("1.0.0"));
}

#[test]
fn a_folder_plugin_whose_dependency_fails_leaves_the_registry_to_other_branches() {
    // `acme.tool` 2.0.0 takes any `acme.lib`, 1.0.0 needs ^2. The folder's
    // `acme.lib` 1.0.0 needs a `core` the registry lacks; the registry's
    // `acme.lib` 2.0.0 works. With `acme.tool` 2.0.0 the folder would take
    // the id and fail, but `acme.tool` 1.0.0 rules the folder out.
    let mut case = Case::new(
        &[("acme.tool", "*")],
        vec![
            build(
                "acme.tool",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("acme.lib", "^2")]),
                    needs(version("2.0.0", "*", &all()), &[("acme.lib", "*")]),
                ],
            ),
            build("acme.lib", &[], vec![version("2.0.0", "*", &all())]),
            build("core", &[], vec![version("1.0.0", "*", &all())]),
        ],
    );
    case.local.insert(
        "acme.lib".into(),
        LocalCandidate {
            path: "plugins/acme.lib".into(),
            version: v("1.0.0"),
            dependencies: deps(&[("core", "^9")]),
        },
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.tool"].version, v("1.0.0"));
    assert_eq!(lock.plugins["acme.lib"].version, v("2.0.0"));
    assert!(lock.local.is_empty());
}

#[test]
fn a_constraint_gives_way_to_a_requirer_reached_later_through_another_id() {
    // Installed `acme.tool` 1.0.0 needed `acme.lib` ^1. `acme.app` needs
    // `acme.lib` ^2 and `acme.wrapper`, which needs `acme.tool` ^2; `acme.lib`
    // is chosen before anything reaches `acme.tool`.
    let mut case = Case::new(
        &[("acme.app", "*")],
        vec![
            build(
                "acme.app",
                &[],
                vec![needs(
                    version("1.0.0", "*", &all()),
                    &[("acme.lib", "^2"), ("acme.wrapper", "*")],
                )],
            ),
            build(
                "acme.wrapper",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("acme.tool", "^2")])],
            ),
            build(
                "acme.tool",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("acme.lib", "^1")]),
                    needs(version("2.0.0", "*", &all()), &[("acme.lib", "^2")]),
                ],
            ),
            build(
                "acme.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
        ],
    );
    case.prefer.insert("acme.tool".into(), v("1.0.0"));
    case.prefer.insert("acme.lib".into(), v("1.0.0"));
    case.constraints.insert(
        "acme.lib".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^1"))],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.app"].version, v("1.0.0"));
    assert_eq!(lock.plugins["acme.wrapper"].version, v("1.0.0"));
    assert_eq!(lock.plugins["acme.tool"].version, v("2.0.0"));
    assert_eq!(lock.plugins["acme.lib"].version, v("2.0.0"));
}

#[test]
fn a_named_update_stays_within_what_a_kept_plugin_needing_it_asks() {
    // sharevox 1.0.0, locked, needs voicevox ^1; sharevox 1.1.0 needs ^2.
    // Updating voicevox keeps sharevox, so voicevox moves within ^1.
    let mut case = Case::new(
        &[("sharevox", "*"), ("voicevox", "*")],
        vec![
            build(
                "sharevox",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("voicevox", "^1")]),
                    needs(version("1.1.0", "*", &all()), &[("voicevox", "^2")]),
                ],
            ),
            voicevox(&["1.0.0", "1.5.0", "2.0.0"]),
        ],
    );
    case.previous = Some(lock(
        "0.10.0",
        vec![
            ("sharevox", locked_needing("1.0.0", &[("voicevox", "^1")])),
            ("voicevox", locked("1.0.0", "*")),
        ],
    ));
    case.update = Update::Only(BTreeSet::from(["voicevox".to_owned()]));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["sharevox"].version, v("1.0.0"));
    assert_eq!(lock.plugins["voicevox"].version, v("1.5.0"));
}

#[test]
fn a_version_within_the_constraints_is_tried_first() {
    // Installed `x` 1.0.0 needs `a.lib` ^1; the newest `a.lib` the project
    // allows breaks it, and trying every combination of the ids after it
    // before an older `a.lib` would exhaust the step bound.
    let ten = |id: &str| {
        build(
            id,
            &[],
            (0..10)
                .map(|minor| version(&format!("1.{minor}.0"), "*", &all()))
                .collect(),
        )
    };
    let mut case = Case::new(
        &[
            ("a.lib", ">=1.1"),
            ("b", "*"),
            ("c", "*"),
            ("d", "*"),
            ("e", "*"),
        ],
        vec![
            build(
                "a.lib",
                &[],
                vec![
                    version("1.0.0", "*", &all()),
                    version("1.1.0", "*", &all()),
                    version("2.0.0", "*", &all()),
                ],
            ),
            ten("b"),
            ten("c"),
            ten("d"),
            ten("e"),
        ],
    );
    case.constraints
        .insert("a.lib".into(), vec![(plugin("x", "1.0.0"), req("^1"))]);
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a.lib"].version, v("1.1.0"));
    assert_eq!(lock.plugins["e"].version, v("1.9.0"));
}

#[test]
fn a_constraint_met_first_is_the_conflict_told() {
    // `app` 2.0.0 needs `lib` ^2, which installed `x` 1.0.0 cannot use;
    // `app` 1.0.0 needs a plugin nobody has. The first is what is told.
    let mut case = Case::new(
        &[("app", "*")],
        vec![
            build(
                "app",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("gone", "^1")]),
                    needs(version("2.0.0", "*", &all()), &[("lib", "^2")]),
                ],
            ),
            build(
                "lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
        ],
    );
    case.absent.insert("gone".into());
    case.constraints
        .insert("lib".into(), vec![(plugin("x", "1.0.0"), req("^1"))]);
    assert_eq!(
        case.run().unwrap_err().to_string(),
        "no version of lib meets every requirement: app 2.0.0 asks for ^2, x 1.0.0 asks for ^1"
    );
}

#[test]
fn a_named_update_moves_a_plugin_in_a_cycle_with_it() {
    // `t` and `l` need each other. `t` 1.1.0 needs `l` ^2, and `l` 2.0.0
    // needs `t` ^1, which `t` 1.1.0 meets: updating `t` does not pin `l`
    // first, as `l` is one `t` itself needs.
    let mut case = Case::new(
        &[("l", "*"), ("t", "*")],
        vec![
            build(
                "t",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("l", "^1")]),
                    needs(version("1.1.0", "*", &all()), &[("l", "^2")]),
                ],
            ),
            build(
                "l",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("t", "^1")]),
                    needs(version("2.0.0", "*", &all()), &[("t", "^1")]),
                ],
            ),
        ],
    );
    case.previous = Some(lock(
        "0.10.0",
        vec![
            ("l", locked_needing("1.0.0", &[("t", "^1")])),
            ("t", locked_needing("1.0.0", &[("l", "^1")])),
        ],
    ));
    case.update = Update::Only(BTreeSet::from(["t".to_owned()]));
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["t"].version, v("1.1.0"));
    assert_eq!(lock.plugins["l"].version, v("2.0.0"));
}

/// Ten versions of `id`, 1.0.0 to 1.9.0, needing nothing.
fn ten_versions(id: &str) -> Index {
    build(
        id,
        &[],
        (0..10)
            .map(|minor| version(&format!("1.{minor}.0"), "*", &all()))
            .collect(),
    )
}

#[test]
fn a_constraint_whose_requirer_cannot_take_part_prunes_at_once() {
    // Installed `acme.tool` needs `a.lib` ^1. `acme.app` 2.0.0 needs
    // `a.lib` ^2 and four ids of ten versions each, none of which reaches
    // `acme.tool`; `acme.app` 1.0.0 works with `a.lib` ^1.
    let mut case = Case::new(
        &[("acme.app", "*")],
        vec![
            build(
                "acme.app",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("a.lib", "^1")]),
                    needs(
                        version("2.0.0", "*", &all()),
                        &[
                            ("a.lib", "^2"),
                            ("b", "*"),
                            ("c", "*"),
                            ("d", "*"),
                            ("e", "*"),
                        ],
                    ),
                ],
            ),
            build(
                "a.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
            ten_versions("b"),
            ten_versions("c"),
            ten_versions("d"),
            ten_versions("e"),
            build("acme.tool", &[], vec![version("1.0.0", "*", &all())]),
        ],
    );
    case.constraints.insert(
        "a.lib".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^1"))],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.app"].version, v("1.0.0"));
    assert_eq!(lock.plugins["a.lib"].version, v("1.0.0"));
}

#[test]
fn a_constraint_whose_requirer_a_later_dependency_reaches_does_not_prune() {
    // Installed `acme.tool` 1.0.0 needs `a.lib` ^1. `acme.app` needs
    // `a.lib` ^2 and `m.mid`, which needs `z.wrap`, which needs
    // `acme.tool` ^2: when `a.lib` is chosen, only the versions of ids not
    // required yet reach `acme.tool`.
    let case = || {
        let mut case = Case::new(
            &[("acme.app", "*")],
            vec![
                build(
                    "acme.app",
                    &[],
                    vec![needs(
                        version("1.0.0", "*", &all()),
                        &[("a.lib", "^2"), ("m.mid", "*")],
                    )],
                ),
                build(
                    "m.mid",
                    &[],
                    vec![needs(version("1.0.0", "*", &all()), &[("z.wrap", "*")])],
                ),
                build(
                    "z.wrap",
                    &[],
                    vec![needs(version("1.0.0", "*", &all()), &[("acme.tool", "^2")])],
                ),
                build(
                    "acme.tool",
                    &[],
                    vec![
                        needs(version("1.0.0", "*", &all()), &[("a.lib", "^1")]),
                        needs(version("2.0.0", "*", &all()), &[("a.lib", "^2")]),
                    ],
                ),
                build(
                    "a.lib",
                    &[],
                    vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
                ),
            ],
        );
        case.constraints.insert(
            "a.lib".into(),
            vec![(plugin("acme.tool", "1.0.0"), req("^1"))],
        );
        case
    };
    let lock = case().run().unwrap().lock;
    assert_eq!(lock.plugins["a.lib"].version, v("2.0.0"));
    assert_eq!(lock.plugins["acme.tool"].version, v("2.0.0"));

    // An index not fetched yet may reach anything, so it does not prune
    // either: the search goes on and asks for it.
    let mut unfetched = case();
    unfetched.indexes.remove("z.wrap");
    assert_eq!(
        unfetched.run().unwrap_err(),
        ResolveError::IndexNeeded("z.wrap".into())
    );
}

#[test]
fn a_version_the_branch_rules_out_does_not_keep_a_constraint_from_pruning() {
    // As above, but `acme.app` 2.0.0 also needs `z.late` ^1. `z.late`
    // 0.1.0 needs `x.old`, whose index is not fetched, yet ^1 rules that
    // version out, so it does not keep `acme.tool`'s constraint waiting.
    let mut case = Case::new(
        &[("acme.app", "*")],
        vec![
            build(
                "acme.app",
                &[],
                vec![
                    needs(version("1.0.0", "*", &all()), &[("a.lib", "^1")]),
                    needs(
                        version("2.0.0", "*", &all()),
                        &[
                            ("a.lib", "^2"),
                            ("b", "*"),
                            ("c", "*"),
                            ("d", "*"),
                            ("e", "*"),
                            ("z.late", "^1"),
                        ],
                    ),
                ],
            ),
            build(
                "a.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
            ten_versions("b"),
            ten_versions("c"),
            ten_versions("d"),
            ten_versions("e"),
            build(
                "z.late",
                &[],
                vec![
                    needs(version("0.1.0", "*", &all()), &[("x.old", "^1")]),
                    version("1.0.0", "*", &all()),
                ],
            ),
            build("acme.tool", &[], vec![version("1.0.0", "*", &all())]),
        ],
    );
    case.constraints.insert(
        "a.lib".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^1"))],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["acme.app"].version, v("1.0.0"));
    assert_eq!(lock.plugins["a.lib"].version, v("1.0.0"));
}

#[test]
fn a_folder_plugin_a_constraint_refuses_lets_the_registry_take_its_id() {
    // The project folder has `a.lib` 2.0.0, but installed `acme.tool`
    // needs `a.lib` ^1, so the registry's 1.0.0 is not passing it over.
    let mut case = Case::new(
        &[("acme.app", "*")],
        vec![
            build(
                "acme.app",
                &[],
                vec![needs(version("1.0.0", "*", &all()), &[("a.lib", "*")])],
            ),
            build(
                "a.lib",
                &[],
                vec![version("1.0.0", "*", &all()), version("2.0.0", "*", &all())],
            ),
            build("acme.tool", &[], vec![version("1.0.0", "*", &all())]),
        ],
    );
    case.local.insert(
        "a.lib".into(),
        LocalCandidate {
            path: "plugins/a.lib".into(),
            version: v("2.0.0"),
            dependencies: Default::default(),
        },
    );
    case.constraints.insert(
        "a.lib".into(),
        vec![(plugin("acme.tool", "1.0.0"), req("^1"))],
    );
    let lock = case.run().unwrap().lock;
    assert_eq!(lock.plugins["a.lib"].version, v("1.0.0"));
    assert!(lock.local.is_empty());
}
