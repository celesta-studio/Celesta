# Edit animated image timing in the inspector

The Image inspector's Source section writes `startFrom`, `playbackRate`, and
`loop` to TSX. It shares the numeric controls with Video: offset in seconds
(default 0) and a unitless playback rate (default 1, step 0.01). Image loops by
default; Video does not. The controls affect animated GIF, APNG, and WebP
playback, not still images or images in a Static subtree.

The property table in `packages/react/src/components.ts` uses the existing
source resolution and write-back flow; rendering and decoding are unchanged.
Validate with the property-table Vitest suite in `pnpm run test:runtime`, the
editor and source-edit Cargo tests, and a Weston check at the same playhead
position before and after editing the offset and playback rate.
