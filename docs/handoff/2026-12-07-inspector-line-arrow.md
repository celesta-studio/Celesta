# Edit line and arrow geometry in the inspector

The Properties tab for `Line` and `Arrow` keeps their existing transform
controls and adds the authored endpoints (in local pixels) and stroke color
and width. The Arrowhead section edits head length, width, and placement.
Omitting the head dimensions still lets the renderer derive them from stroke
width. Dash arrays and path commands are not inspector fields.

The tables live in `packages/shapes/src/index.ts`. A rendered Path generated
by either shape reports the authored primitive and scalar props through the
existing layer-source protocol, so the editor can use its normal TSX write-back.

Validate with the property-table and CLI layer-source Vitest suites in
`pnpm run test:runtime`, the editor and source-edit Cargo suites, and a Weston
preview of an Arrow before and after editing an endpoint and head dimension.
