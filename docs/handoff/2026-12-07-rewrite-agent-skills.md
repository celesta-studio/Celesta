# Rewrite Agent Skills to current best practices (2026-12-07)

## Specification

Rewrite Celesta's distributed Agent Skills (`skills/celesta` and `skills/celesta-from-remotion`) to follow the open Agent Skills specification (`agentskills.io`) and progressive-disclosure authoring best practices while aligning all instructions, CLI subcommands, and API tables with the current codebase.

## Implementation

- **Portable YAML frontmatter:** Updated both `skills/celesta/SKILL.md` and `skills/celesta-from-remotion/SKILL.md` to use concise third-person `description` fields with explicit trigger conditions, plus `license` (`MIT OR Apache-2.0`) and `compatibility` metadata.
- **Lean `SKILL.md` entrypoints and 1-level progressive disclosure:**
  - Reduced `skills/celesta/SKILL.md` from 314 lines to 164 lines, removing GUI-only end-user prose (such as paused-preview drag-and-drop instructions) and historical notes while keeping strict runtime invariants, the verification-first workflow, package/plugin catalogs, and a 1-level conditional reference table.
  - Rewrote `skills/celesta-from-remotion/SKILL.md` (89 lines) without fragile cross-skill `../celesta/...` links, adding missing Remotion mappings (`@celesta.studio/math` `random`, `<Series>`, `<FreezeFrame>`, `<Loop>`, `@remotion/transitions`, `@remotion/media-utils`, `@remotion/lottie`, `@remotion/captions`, explicit transform pivots, and `<Video>` audio behavior).
- **Modular, self-contained `references/` (9,740 → 2,900 total Markdown lines across both skills):**
  - Split oversized multi-topic references (`react-core.md` 1,366L, `dialogue.md` 1,394L, `text.md` 1,040L, `animation.md` 916L, `export.md` 860L, `plugins.md` 661L) by introducing focused topic files: `media.md`, `shapes.md`, `components.md`, `scenes.md`, `speech-plugins.md`, and `vrm.md` (26 reference files total, 30–270 lines each).
  - Added `## Contents` tables to every reference file exceeding 100 lines and removed repo-escaping relative links (`../../../packages/...`, `docs/handoff/...`).
- **Codebase accuracy fixes:**
  - Unified CLI coverage (`celesta init`, `celesta templates`, `celesta export`, `celesta info`, `celesta doctor`, `celesta plugin`), replacing stale `Celesta --init` references and listing all 13 MCP tools in `setup.md`.
  - Documented multiple `<Composition id="…">` roots (`--composition`), 3D/skew/origin layer & JSON transforms (`originX`/`Y`, `skewX`/`Y`, `rotationX`/`Y`, `perspective`, `backfaceVisibility`), `trimPath`, audio-only `--loudness` support, `VrmHumanBone` names, and `COEIROINK_DEFAULT_URL`.
  - Removed false or outdated claims (`setup.md` claiming the app never edits source, `score.md` claiming `score` is unreleased, `code.md` claiming `@celesta.studio/web` rejects `@celesta-plugin/code`, `dialogue.md` claiming `aivis-speech` is bundled rather than a plugin, and `project-json.md` referencing a nonexistent JSON `loop` field).
- **MCP and README sync:** Registered all 26 reference topics in `crates/mcp/src/docs.rs`, updated `crates/mcp/src/instructions.md` and `packages/voicevox/README.md`, and refreshed `crates/mcp/bundled/` via `scripts/bundle-crate-files.mjs`.

## Checks

- Custom validator (`validate-skills.mjs`): verified frontmatter keys/lengths, directory-name matching, `<500`-line `SKILL.md` limit, `## Contents` presence on all files `>100` lines, absence of parent-traversal `..` links, and resolution of every internal file and `#anchor` link across all 28 skill Markdown files.
- `node scripts/bundle-crate-files.mjs` and `cargo package --locked -p celesta-mcp --allow-dirty --list`: confirmed both skills and all 26 reference files are bundled in `celesta-mcp`.
- `cargo fmt -p celesta-mcp -- --check`: passed.
- `cargo build -p celesta-codec-test` followed by `cargo test -p celesta-mcp --locked`: passed all 65 unit tests (including `every_reference_is_a_topic` and `overview_has_no_front_matter`) and all 13 integration tests (including `read_docs_lists_and_reads`).
- `cargo clippy -p celesta-mcp --all-targets -- -D warnings`: no warnings in modified files; blocked only by the pre-existing unfulfilled `clippy::result_large_err` expectation in unchanged `crates/mcp/src/inspect.rs:279`.
