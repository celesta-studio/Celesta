# Remove `examples/versus`, keep the fframes grid

## Specification

The cross-engine benchmark scripts moved to
[celesta-studio/benchmarking](https://github.com/celesta-studio/benchmarking).
`examples/versus` (the Versus film, the NEBULA benchmark scene and its
Remotion and fframes ports, `run.mjs`/`loop.mjs` and recorded results) is
removed. Only the fframes vs-remotion grid port stays, as
`examples/fframes-grid`.

## Implementation

- `examples/versus/bench/celesta/fframes-grid/` → `examples/fframes-grid/`
  (`grid.tsx`, `LICENSE`, `README.md`, `.gitignore`). The README's relative
  links and `crates/exporter/examples/fframes-grid-bench.rs`'s scene path
  follow the move. Like `examples/supernova`, it has no `package.json`.
- Bebas Neue and IBM Plex Mono, still used by `examples/spectra` and
  `examples/supernova`, moved to `examples/assets/fonts/`, their OFL texts to
  `examples/assets/licenses/`. The films, READMEs, the website's
  `showcaseAssetDirectories` and `perf.yml`'s paths point there.
- `celesta-bench` loses the `nebula` workload (its scene was
  `examples/versus/bench/celesta/nebula.tsx`). `scripts/bench.py` keeps
  `nebula` in its fallback for older revisions, and its comparison already
  measures a workload the head removed on the base only.
  `docs/performance/benchmarking.md` uses `supernova` and
  `examples/spectra/film.tsx` in its examples instead. Other
  `docs/performance/` notes and `docs/handoff/` are records and keep their
  NEBULA measurements and paths.
- The website's Versus showcase entry (catalog, `pages/showcase/versus.*`,
  both copy files, README) is removed. The getting-started page's
  repository-example commands use `examples/spectra` (en and ja).
- CI: the rustfmt step for the fframes benchmark workspace is gone, and
  `.oxlintrc.json` no longer ignores `examples/versus/bench/**`. Renovate's
  fframes and Remotion groups had no remaining dependencies and are removed.
  `pnpm-lock.yaml` drops the `examples/versus` importer.

## Checks

- `cargo fmt --all --check`
- `cargo check -p celesta-bench -p celesta-exporter --example fframes-grid-bench`
- `pnpm exec oxlint examples/fframes-grid examples/spectra examples/supernova`
- `pnpm --dir packages/website exec vitest run tests/content.test.ts tests/copy.test.ts`
