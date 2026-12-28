# Share the ElementTargets builders between editor tests

The test modules of `timeline_drag.rs` and `transform_drag.rs` each had the
same `literal`, `missing` and `targets`. They now use one copy in
`crates/editor/src/target_fixtures.rs`, a test-only module like `scratch.rs`.
No test changed what it builds or asserts.

The other tests that write out every field of `ElementTargets`
(`layer_panel.rs`, `tests.rs`, `tests/scope_commit.rs`) keep their own
literals: their values differ. A new field still has to be added there.

Checks: `cargo fmt --all -- --check`, `cargo clippy -p celesta-editor
--all-targets --locked -- -D warnings`, and `cargo nextest run -p
celesta-editor --locked`.
