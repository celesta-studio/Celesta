# Remotion migration Agent Skill (2026-12-06)

## Specification

Give coding agents a dedicated skill for porting an existing Remotion project
to Celesta. Start with one composition: inventory source APIs, metadata, and
assets; preserve frame-based motion; replace DOM and CSS with Celesta layers;
then inspect, compare the rendered result and audio, and export. Surface any
unsupported feature rather than guessing at an equivalent. Direct users to
Remotion's official licensing page without interpreting the terms.

## Implementation

- `skills/celesta-from-remotion/SKILL.md` contains the workflow and both mapping
  tables. It points to `skills/celesta` for setup, project data, verification,
  and export. Install both skills for the local reference links.
- The README documents installation, and both React composition guides link
  to the migration skill. The existing Celesta skill links to the companion.
- MCP exposes `read_docs(topic: "celesta-from-remotion")`. The crate bundles
  the same Markdown as the repository skill and omits YAML front matter from
  the response. The integration test checks discovery and retrieval.

## Checks

- Installed both skills from the local checkout with the skills CLI and
  verified the companion file links.
- `node scripts/bundle-crate-files.mjs` and
  `cargo package --locked -p celesta-mcp --allow-dirty --list`: the crate
  includes both skills, and the bundled migration skill matches its source.
- Website check, test, and build: no issues (115 warnings), 57 tests passed,
  and 66 pages built across both locales. The rendered pages were not
  visually checked.
- `cargo fmt -p celesta-mcp -- --check` passed. After supplying libclang and
  compiler headers in the local environment, `cargo test --locked -p celesta-mcp`
  passed all 65 unit tests and the migration-topic integration test. Four
  other integration tests could not find the test codec in the directory
  they searched, even after building `celesta-codec-test`.
- Strict Clippy was blocked by an unfulfilled `clippy::result_large_err`
  expectation in the unchanged `crates/mcp/src/inspect.rs`.
