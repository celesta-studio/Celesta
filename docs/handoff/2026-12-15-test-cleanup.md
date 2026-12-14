# Rust and Vitest cleanup (2026-12-15)

## Scope

Remove duplicate checks and strengthen tests that could pass with missing
output. Keep checks that look alike but exercise separate implementations
(such as the OS media plugins and the GPU renderer and VRM render queues).
No changes to shipped code, rendering, CI filters, or test timeouts.

## Changes

- The editor's Enter and Escape focus tests now cover the complete initial
  Tab transition. The add-element retry test checks the state left by the
  missing answer. The existing request predicate test covers the literal inputs.
- Include the doctor report when the test plugin fails to log its launch,
  so a missing log does not hide the component error.
- GPU tests share byte comparisons, NV12 plane conversion, and run-length
  measurement. Comparisons check lengths before zipping. Each white label
  must actually draw on black, since an opaque background alone contains 255
  in the alpha channel. Keep the pixel tolerances. Check YUV frame counts and
  sizes, normalized audio length, and the bridge example's label and run counts.
- React tests group JSX source and property table checks and compare full
  scenes after seeking. Component tests share rendering, layer assertions,
  and the title and lower-third text fixtures. Verify actual frame times,
  muted clips, silent sample counts, page counts, grid spacing, and alignment.
- Keep the seven successful Celesta range cases and nine invalid inputs in
  the range suite. The manifest suite still uses the re-export. The plugin
  CLI fixtures include the actual pre-release in the lower bound, exercise
  incompatible locks even at minor zero, and use a distinct override.
  Plugin scripts check both staged package directories and reuse the parsed
  manifests for the SPDX checks.
- The website route mock type-checks the ASSETS binding independently of
  any extra keys Wrangler infers from a developer's .env file.

## Validation on macOS

- Built the runtime and ran all 29 packages with TypeScript and Vitest.
  2,352 tests passed across 215 files. One Linux-only archive test skipped.
  Three exporter cases timed out during the Rust build. All 26 passed on
  their own with the same timeout. The website suite passed with local
  settings, and the Worker type check and both locale tests also passed
  in a temporary copy without a .env file.
- In temporary copies, setting plugin-build to 1.0.0-beta.1 reproduced two
  failures before the fix. All 32 CLI cases passed afterwards. The four
  version checks also passed at 1.0.0 and 0.12.4-rc.2+build.5. Forcing
  inspect.mjs results to contain zero frames passed the previous check and
  failed the revised check.
- The first Rust workspace run failed 24 process-related cases across
  CLI doctor, MCP integration, and plugin-host. Some child processes
  missed their 5 or 30 second deadlines. All three suites passed when
  rerun separately with normal parallelism (8, 13, and 300 cases).
  A full rerun of
  `CELESTA_REQUIRE_GPU=1 cargo test --workspace --features runtime-tests --locked --no-fail-fast`
  passed 4,077 tests with no failures. The fixture writer and the YUV
  benchmark remain ignored.
- `cargo clippy --workspace --all-targets --features runtime-tests --locked -- -D warnings`,
  `cargo fmt --all -- --check`, and `git diff --check` passed.
  `pnpm run lint` passed with existing warnings outside the changed files.
