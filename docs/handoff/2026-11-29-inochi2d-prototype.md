# Inochi2D plugin prototype (2026-11-29)

A prototype content plugin that draws Inochi2D puppets (`.inp`, `.inx`) as
2D meshes, posed by Inox2D (the Rust implementation of Inochi2D). It began
here as `plugins/inochi2d` and drove the mesh features of
`2026-11-29-plugin-mesh-blend-offscreen.md` (blends that read the backdrop,
offscreen groups, clear texture edges, ordered mask and dodge sources with
thresholds).

It now lives in
[celesta-studio/celesta-plugin-inochi2d](https://github.com/celesta-studio/celesta-plugin-inochi2d),
moved with its history, and builds on its own against Celesta's crates.
Its `docs/prototype.md` carries what this note held: why Inox2D, how the
plugin draws, what it still lacks, and how it was checked, including
against the Inochi2D 0.8.7 runtime.

Inox2D lacked what Inochi2D puppets commonly use (opacity and tint
bindings, MeshGroups, Cubic bindings, 0.8.7's physics), so the plugin builds
on a fork, [celesta-studio/inox2d](https://github.com/celesta-studio/inox2d)
(branch `celesta`), which merges three open upstream pull requests and adds
the rest.

Nothing of the plugin remains in this repository: not in the plugins
workspace, the pnpm workspace, or `scripts/plugins`' tests.
