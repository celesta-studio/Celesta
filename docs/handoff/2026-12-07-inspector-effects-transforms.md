# Edit layer effects and advanced transforms in the inspector

The Properties tab adds two sections for the core primitives and closed shapes
that already have property tables. **Effects** edits Gaussian blur (0–64 px)
and blend mode. **Advanced Transform** edits origin offsets, skew, 3D
rotation, perspective, and backface visibility. A perspective of 0 means no
perspective. Elements without a table keep their existing rows.

`packages/react/src/layer-properties.ts` defines the shared sections. The
runtime uses the same bounds and enum options as the property tables. The rows
use the existing numeric and select controls and scoped TSX write-back; they
do not change canvas handles, source resolution, or keyframe editing.

Validation: the React and shapes property-table Vitest suites cover the row
definitions, and the editor/source-edit Rust suites cover the unchanged write
path. In the editor, select a layer over a colored backdrop, change Blur
and Blend mode, and check the preview and the written props on the same layer.
