# Share the CPU renderer's mask and motion blur test helpers

`mask_tests.rs` and `motion_blur_tests.rs` in `crates/renderer/src` each had
their own identical `scene`, `rect`, `render`, `pixel`, and `assert_close`.
They now use one copy in `test_support.rs`, a `#[cfg(test)]` module. The tests
and the renderer do not change.

- `scene` stays private to `test_support.rs`: only `render` calls it.
- Helpers only one file uses (`masked`, `blurred`, and so on) stay there.
- `tests.rs` keeps its own helpers, as its scenes differ in size and values.

Checks: `cargo nextest run -p celesta-renderer`,
`cargo clippy -p celesta-renderer --all-targets -- -D warnings`, and
`cargo fmt --all -- --check`.
