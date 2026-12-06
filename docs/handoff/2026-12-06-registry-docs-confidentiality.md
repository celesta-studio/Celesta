# Registry docs: client-side wording only (2026-12-06)

Celesta is public. The registry at `https://registry.celesta.studio` is described here only as a client or
publisher sees it: the public URL, the files and API it serves, and what publishing refuses. How the
registry is built, stored, or deployed is not described in this repository.

## Specification

- No plan, handoff note, spec, README, or code comment names the repository the registry is developed in,
  or describes its hosting, its storage, or how it receives the schemas and fixtures.
- Where a passage said how the registry obtains or implements the format, it now says what the registry
  serves and that the served files conform to `crates/registry-format/schema/` and `fixtures/`. The
  README's "Sync contract" section is now "Conformance contract", with the same four requirements.
- Where a passage said the registry's side of a change was still to do, it now says the registry must
  serve the new field or adopt the new schema, and no more.
- The plans' rule for future work changed from a rule about naming a repository to "describe the
  registry only as a client sees it".

## Implementation

Wording only; no behaviour changes.

| Files | Change |
| --- | --- |
| `crates/registry-format/README.md`, `HANDOFF.md` | The sync paragraph became the conformance contract. |
| `crates/registry-format/src/{signing,tree}.rs`, `tests/schema.rs` | Three comments no longer say how the registry implements the format. |
| `docs/handoff/2026-11-14-plugin-registry-design.md` | Build options, served-files paragraph, the repositories section (now "What this repository holds"), settled decisions, and checks. |
| `docs/handoff/2026-11-14-{registry-format,registry-client,celesta-command}.md`, `2026-11-15-plugin-license.md` | "Not run" lines, the sync contract, and the pin-move follow-ups. |
| `docs/superpowers/plans/2026-11-14-{registry-format,registry-client,celesta-command}.md` | Roadmap, architecture, interfaces, constraints, and the note step. |
| `docs/superpowers/specs/2026-11-15-plugin-license-design.md` | Header, data-flow list, and rollout. |

## Checks

- A search of the whole repository (`HANDOFF.md`, `docs/`, `crates/`, `scripts/`, `.github/`, `skills/`,
  `packages/website/content/`) for the hosting stack, its storage and database, the sync and pin mechanism,
  and any pointer to where the registry is developed finds nothing that describes the service's internals.
- What remains on purpose: the public URL, the files and API the registry serves, and what publishing
  refuses. The website's own deployment (`packages/website`, `.github/workflows/package.yml`) is Celesta's
  and unchanged.
- `cargo fmt --all -- --check` for the three comment edits.

## Not covered

- Git history still holds the old wording in the commits that introduced it. Removing it would need a
  history rewrite, which this change does not do.
- `docs/superpowers/plans/2026-11-29-plugin-mesh-blend-offscreen.md` has a generic line about private
  repositories that does not mention the registry; it is left as written.
