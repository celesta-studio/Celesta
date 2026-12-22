# Pruning HANDOFF.md (2026-12-22)

`HANDOFF.md` had grown to 660 lines (55 KB) since the trims in `83fff386` and
`41fb3fc1`. It now holds the map of the code, the constraints that are easy to
break, and working commands. The headings "Development setup", "Examples and
validation", and "Working conventions" stay, since other files refer to them.

## Claims that were wrong

- Every readout, the preview included, is dithered: the macOS native preview is
  not (`crates/gpu-renderer/src/native_preview.rs`).
- HDR is tone mapped in `celesta-media`, so the renderers see SDR frames only:
  the media plugin maps RGBA frames, and the GPU renderer maps P010 frames.
- The entry renders a single root `<Composition>`: it may render several.
- H.264 alone needs even dimensions: every video export does.
- `bump-version.mts` leaves every `packages/*/package.json` to be set by hand:
  it leaves only the private ones.
- The repository has no `.gitattributes`: it has one, for registry fixtures.
- `mr-boxington` is macOS-only: `mise.lock` pins it for Linux and Windows too.
- The Media Foundation plugin has muxers and ProRes, and the standard FFmpeg
  plugin has no H.264 encoder anywhere: it has two on Linux.
- `celesta` has only `plugin` and `skills`; `scripts/plugins` holds helpers
  that are now in `packages/plugin-build/src`.
- Text cache keys include `fonts_revision()`: they do not, and the GPU renderer
  drops its cached text when the revision changes.
- `cargo fmt --manifest-path plugins/Cargo.toml --all` checks the plugins: it
  also checks the root crates they depend on, so CI does not use it.

## Where the removed content is

| Removed | Stated in |
| --- | --- |
| FFmpeg setup for each platform, `--distribution` | The source-build guide, `packaging/*/README.md` |
| The Windows FFmpeg packages | `.github/actions/setup-ffmpeg`, `packaging/windows/README.md` |
| Contents of the system media plugins and their packaging | `plugins/*/plugin.json` and `src/lib.rs`, `packaging/*/README.md` |
| Export flags, presets, still options, loudness | The user guide's export pages |
| Type, function, and file lists in the workspace map | The crates |
| Turborepo inputs, ts-rs settings | `turbo.json`, `.cargo/config.toml` |
| Easing and spring formulas, batching, caches, plane bands | The code and the notes of 2026-10-16 |
| `CELESTA_EXPORT_TIMING` | Moved to `docs/performance/benchmarking.md` |
| Adding a runtime test target | `2026-11-11-test-groups.md` |
| What makes CI test a plugin | `scripts/plugins/inputs.mts` |
| npm publishing, the `@celesta.studio` rename, the VRM move | `2026-12-14-npm-packages.md`, `2026-11-04-celesta-studio-scope.md`, `2026-12-19-vrm-own-repository.md` |
| Programs and staged plugins from before the `media` role | Nowhere: they concern checkouts from early November |

## Checks

- Relative links and code paths in the changed files resolve, and so do the
  anchors other files use into `HANDOFF.md`.
- `pnpm --dir packages/website test`, CI's check for a documentation-only
  change: 57 passed.
- Of the commands in `HANDOFF.md`, `pnpm run lint`, both `cargo fmt` checks,
  `check-actions-lock.mts`, and `affected.mts` were run and passed. The build,
  test, and Clippy commands were compared with `ci.yml`, not run.
