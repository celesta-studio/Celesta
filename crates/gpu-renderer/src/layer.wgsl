// One instance per layer, drawn in painter's order. Consecutive layers that
// sample the same texture (every rect shares a placeholder) are one draw.
struct LayerInstance {
    @location(0) matrix: vec4<f32>,
    @location(1) translation_size: vec4<f32>,
    // anchor.xy, opacity, and the content kind: 0 samples `source_texture`,
    // 1 shades the rect described by `rect`/`fill`/`stroke`, 2 shades the
    // path whose first entry in `paths` is `rect.x`, painted with
    // `fill`/`stroke`, 3 samples `source_texture` multiplied by `fill`
    // (straight RGBA in 0-255).
    @location(2) anchor_opacity_kind: vec4<f32>,
    // canvas width, height; the blend mode index (see `blend`), and 1 when
    // `source_texture` holds premultiplied alpha (an isolated group's canvas)
    @location(3) canvas: vec4<f32>,
    // half width, half height, corner radius, stroke width (0 without one);
    // for a projective layer (a plane's canvas, `clip_sampling.y` 2), the
    // bottom row (g, h, i) of the map from its local units to its target,
    // whose top two rows are `matrix` and the translation, then unused.
    @location(4) rect: vec4<f32>,
    // Straight-alpha RGBA in 0-255 code values, or a gradient in `paints`
    // (see `paint_color`).
    // For a plane's canvas instead, the band of its target it draws:
    // `(u, v, e_far, e_near)`, see `outside_band`.
    @location(5) fill: vec4<f32>,
    @location(6) stroke: vec4<f32>,
    // The index of the innermost clip the layer is drawn through (-1 without
    // one); 1 to filter (the layer is scaled or rotated), 0 to copy texel
    // for texel, or 2 to average each pixel's footprint (a projective layer:
    // a plane's canvas); the mip level to filter at; texels per layer unit.
    @location(7) clip_sampling: vec4<f32>,
    // The scene position of the canvas's top-left pixel (a group's canvas
    // only covers the part of the scene its layers draw on); unused, unused.
    @location(8) origin: vec4<f32>,
};

// Read with `textureLoad` only: `texture_color` filters by hand.
@group(0) @binding(0)
var source_texture: texture_2d<f32>;

// A copy of the canvas `fs_blend` draws onto, in premultiplied alpha.
@group(1) @binding(0)
var backdrop_texture: texture_2d<f32>;

// Every clipped group of the frame, three vec4s each:
//   inverse matrix (a, b, c, d)
//   translation to the clip rectangle's frame, half width, half height
//   corner radius, local-to-canvas distance scale, parent clip (-1 for none), unused
// Mirrors `ClipEntry` in lib.rs.
@group(2) @binding(0)
var<storage, read> clips: array<vec4<f32>>;

// The gradients rects of the frame are painted with. Each starts with
//   kind (1 linear, 2 radial), stop count, unused, unused
//   linear: start.xy, end.xy; radial: center.xy, radius, unused
// then two vec4s per stop: (offset, unused...), premultiplied RGBA in 0-255.
// Mirrors `encode_paint` in lib.rs.
@group(2) @binding(1)
var<storage, read> paints: array<vec4<f32>>;

// The edges of every path of the frame. Each path starts with
//   inverse matrix (a, b, c, d) from its region's pixels to its own coordinates
//   inverse translation, tile columns, entries per tile drawn (one per
//     outline, then its bounds)
//   which entry of a tile is the fill's, the stroke's (-1 without one), the
//     index of the first tile's, unused
// then has, for each `PATH_TILE_COLUMNS`x`PATH_TILE_ROWS` tile drawn, an entry
// per outline
//   the tile's index in its region (row by row), index of the first of the
//   outline's edges there, edge count, backdrop winding
// and the part of the tile its quad covers, in pixels from the tile's
// top-left corner (left, top, right, bottom; see `TileBounds`); then its
// edges, (x0, y0, x1, y1) in its region's pixels. Mirrors
// `ShadedPath` and `bin_tiles` in lib.rs.
@group(2) @binding(2)
var<storage, read> paths: array<vec4<f32>>;

// The frame's instances themselves, nine vec4s each in `LayerInstance`'s
// order: the buffer the draws take their instances from, for a fragment
// shader to read an instance's values by `VertexOutput.instance` (see
// `fs_plain_rect`).
@group(2) @binding(3)
var<storage, read> instance_values: array<vec4<f32>>;

// Mirrors `PATH_TILE_COLUMNS` and `PATH_TILE_ROWS` in lib.rs.
const PATH_TILE_COLUMNS: i32 = 8;
const PATH_TILE_ROWS: i32 = 8;

// Mirrors `MAX_CLIP_DEPTH` in lib.rs.
const MAX_CLIP_DEPTH: i32 = 8;

// The values marked `flat` are an instance's own, equal at its four corners.
// On Apple GPUs the float ones are compiled without the mark, interpolated,
// which costs a fragment less and was observed to return the same bits
// there (see `reads_instance_values` in pipeline.rs).
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // size.xy, opacity, kind
    @location(1) @interpolate(flat) size_opacity_kind: vec4<f32>,
    @location(2) @interpolate(flat) rect: vec4<f32>,
    @location(3) @interpolate(flat) fill: vec4<f32>,
    @location(4) @interpolate(flat) stroke: vec4<f32>,
    // blend mode index, premultiplied source
    @location(5) @interpolate(flat) blend: vec2<f32>,
    // The scene position of the fragment and the innermost clip it is drawn through.
    @location(6) world: vec2<f32>,
    @location(7) @interpolate(flat) clip: f32,
    // filter, mip level, texels per layer unit (see `LayerInstance`)
    @location(8) @interpolate(flat) sampling: vec3<f32>,
    // A path's tile: the index of its first entry in `paths`.
    @location(9) @interpolate(flat) path_tile: u32,
    // A rect's inverse map, from scene pixels to its own units from its
    // top-left corner: the linear part (du/dx, dv/dx, du/dy, dv/dy), then
    // the translation and the most of a pixel the rect and the box inside
    // its stroke can cover (see `rect_coverage_cap`). A projective layer's
    // forward map instead: `matrix`, then the translation.
    @location(10) @interpolate(flat) inverse: vec4<f32>,
    @location(11) @interpolate(flat) inverse_translation_caps: vec4<f32>,
    // A projective layer's `projection`, completing its forward map.
    @location(12) @interpolate(flat) projection: vec4<f32>,
    // The instance's index in the frame: its values start at
    // `instance_values[instance * 9u]`.
    @location(13) @interpolate(flat) instance: u32,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
    layer: LayerInstance,
) -> VertexOutput {
    return layer_vertex(vertex_index, instance_index, layer);
}

// The depth of the instance at `index` of the frame's instances, for the
// draws that skip what opaque rects hide (see `vs_plain_rect_core`): later
// instances are nearer. Exact in a 32-bit float up to 2^24 instances.
fn instance_depth(index: u32) -> f32 {
    return f32(index + 1u) / 16777216.0;
}

// `vs_main` at its instance's depth, for the quads of a run of plain rects
// whose cores `vs_plain_rect_core` drew first: with a depth test of
// `Greater`, a fragment under a later instance's core, or in its own, is
// not shaded.
@vertex
fn vs_plain_rect_occluded(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
    layer: LayerInstance,
) -> VertexOutput {
    var output = layer_vertex(vertex_index, instance_index, layer);
    output.position.z = instance_depth(instance_index) * output.position.w;
    return output;
}

// cos and sin of 22.5 degrees, rounded down: the corners of an octagon
// inside a circle of radius 1.
const CORE_COS: f32 = 0.9238;
const CORE_SIN: f32 = 0.3826;

// The core of a plain rect: a polygon inside the pixels its fill covers
// whole, where `fs_plain_rect` returns the fill with an alpha of exactly 1
// when the fill is flat and opaque and the layer's opacity is 1. Blending
// such a fragment source-over replaces what is under it exactly, so nothing
// drawn before it shows there. A run of rects draws every core first, last
// instance first, with depth writes (`instance_depth`) and a depth test of
// `Greater`, then its quads in painter's order with `vs_plain_rect_occluded`:
// each pixel gets its topmost core, then the fragments drawn after that
// core, which is what drawing every quad in order leaves there.
//
// Drawn without a vertex buffer, 18 vertices (a fan of six triangles over
// an octagon) per instance: `instance_index` is the run's last instance,
// and vertex `v` belongs to the instance `v / 18` before it. A rect that
// is not opaque, or too small to have a core, gets a polygon without area.
//
// Coverage is exactly 1 where `rect_distance` is at most -0.5 and the cap
// is 1. Along a straight edge that is half a pixel's footprint inside the
// edge; in a corner, at most half of `footprint.x + footprint.y` inside the
// arc. The core keeps twice that from every edge: the rect's box and its
// corner radius both shrink by `footprint.x + footprint.y`.
@vertex
fn vs_plain_rect_core(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) last_instance: u32,
) -> VertexOutput {
    let instance_index = last_instance - vertex_index / 18u;
    let first = instance_index * 9u;
    let layer = LayerInstance(
        instance_values[first],
        instance_values[first + 1u],
        instance_values[first + 2u],
        instance_values[first + 3u],
        instance_values[first + 4u],
        instance_values[first + 5u],
        instance_values[first + 6u],
        instance_values[first + 7u],
        instance_values[first + 8u],
    );
    let size = layer.translation_size.zw;
    let anchor = layer.anchor_opacity_kind.xy;
    // As `layer_vertex` finds a rect's inverse map.
    let m = layer.matrix;
    let inverse = vec4<f32>(m.w, -m.y, -m.z, m.x) / (m.x * m.w - m.y * m.z);
    let offset = -layer.translation_size.xy;
    let translation = vec2<f32>(
        inverse.x * offset.x + inverse.z * offset.y,
        inverse.y * offset.x + inverse.w * offset.y,
    ) + anchor * size;
    let half_size = layer.rect.xy;
    let inverse_translation_caps = vec4<f32>(
        translation,
        rect_coverage_cap(half_size, inverse),
        rect_coverage_cap(half_size, inverse),
    );
    let footprint = rect_footprint(inverse);
    let inset = footprint.x + footprint.y;
    let radius = max(layer.rect.z - inset, 0.0);
    // `inset + radius`, without rounding: a circle's is its half size, and
    // a sum rounded up would leave it no core.
    let inner = half_size - vec2<f32>(max(layer.rect.z, inset));
    let opaque = layer.anchor_opacity_kind.z == 1.0
        && layer.anchor_opacity_kind.w == 1.0
        && layer.fill.w == 255.0
        && layer.rect.w == 0.0
        && layer.clip_sampling.x < 0.0
        && inner.x >= 0.0
        && inner.y >= 0.0;
    // The octagon's corners, counterclockwise from the one just above the
    // positive x axis; triangle `t` of the fan is corners 0, t + 1, t + 2.
    let vertex = vertex_index % 18u;
    let corner = select(vertex / 3u + vertex % 3u, 0u, vertex % 3u == 0u);
    let sign = vec2<f32>(
        select(1.0, -1.0, corner >= 2u && corner <= 5u),
        select(1.0, -1.0, corner >= 4u),
    );
    // Corners 0, 3, 4 and 7 are the ones nearer the x axis.
    let wide = corner % 4u == 0u || corner % 4u == 3u;
    let reach = select(vec2<f32>(CORE_SIN, CORE_COS), vec2<f32>(CORE_COS, CORE_SIN), wide);
    // From the rect's centre, in its own units.
    let point = select(vec2<f32>(0.0), sign * (inner + radius * reach), opaque);
    let local = point + (vec2<f32>(0.5) - anchor) * size;
    let hom = vec2<f32>(
        m.x * local.x + m.z * local.y + layer.translation_size.x,
        m.y * local.x + m.w * local.y + layer.translation_size.y,
    );
    let canvas_position = hom - layer.origin.xy;
    let clip = vec2<f32>(
        canvas_position.x / layer.canvas.x * 2.0 - 1.0,
        1.0 - canvas_position.y / layer.canvas.y * 2.0,
    );
    return VertexOutput(
        vec4<f32>(clip, instance_depth(instance_index), 1.0),
        vec2<f32>(0.0),
        vec4<f32>(size, layer.anchor_opacity_kind.zw),
        layer.rect,
        layer.fill,
        layer.stroke,
        layer.canvas.zw,
        hom,
        layer.clip_sampling.x,
        layer.clip_sampling.yzw,
        0u,
        inverse,
        inverse_translation_caps,
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        instance_index,
    );
}

fn layer_vertex(
    vertex_index: u32,
    instance_index: u32,
    layer: LayerInstance,
) -> VertexOutput {
    let coordinates = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    let size = layer.translation_size.zw;
    let sampling = layer.clip_sampling.yzw;
    // The bottom row of the forward map: (0, 0, 1) for an affine layer.
    let projection = select(vec3<f32>(0.0, 0.0, 1.0), layer.rect.xyz, sampling.x == 2.0);
    let corner = coordinates[vertex_index % 6u];
    var uv: vec2<f32>;
    var path_tile = 0u;
    var inverse = vec4<f32>(0.0);
    var inverse_translation_caps = vec4<f32>(0.0);
    let anchor = layer.anchor_opacity_kind.xy;
    var local: vec2<f32>;
    if layer.anchor_opacity_kind.w == 1.0 {
        // A rect is shaded wherever it lands, so its quad reaches one pixel
        // past every edge for the anti-aliasing there.
        let m = layer.matrix;
        inverse = vec4<f32>(m.w, -m.y, -m.z, m.x) / (m.x * m.w - m.y * m.z);
        let margin = vec2<f32>(length(inverse.xz), length(inverse.yw));
        local = (corner - anchor) * size + (corner * 2.0 - 1.0) * margin;
        let offset = -layer.translation_size.xy;
        let translation = vec2<f32>(
            inverse.x * offset.x + inverse.z * offset.y,
            inverse.y * offset.x + inverse.w * offset.y,
        ) + anchor * size;
        // Constant across the rect, so found once here.
        let half_size = layer.rect.xy;
        let inner_half_size = max(half_size - vec2<f32>(layer.rect.w), vec2<f32>(0.0));
        inverse_translation_caps = vec4<f32>(
            translation,
            rect_coverage_cap(half_size, inverse),
            rect_coverage_cap(inner_half_size, inverse),
        );
    } else if layer.anchor_opacity_kind.w == 2.0 {
        // A path draws a quad over the bounds of each tile it lists,
        // skipping the tiles and the parts of them nothing covers. It is
        // never filtered.
        let base = u32(layer.rect.x);
        let header = paths[base + 1u];
        path_tile = u32(paths[base + 2u].z) + vertex_index / 6u * u32(header.w);
        let tile = u32(paths[path_tile].x);
        let bounds = paths[path_tile + u32(header.w) - 1u];
        let columns = u32(header.z);
        let extent = vec2<f32>(f32(PATH_TILE_COLUMNS), f32(PATH_TILE_ROWS));
        let origin = vec2<f32>(f32(tile % columns), f32(tile / columns)) * extent;
        let low = origin + bounds.xy;
        let high = max(min(origin + bounds.zw, size), low);
        uv = (low + corner * (high - low)) / size;
    } else {
        // A filtered layer's edge texels blend with the transparent texels
        // around it, so its quad grows by one texel on every side to draw
        // that anti-aliased edge.
        let texels = size * sampling.z;
        let margin = select(vec2<f32>(0.0), 1.0 / texels, sampling.x == 1.0);
        uv = corner * (1.0 + 2.0 * margin) - margin;
    }
    if layer.anchor_opacity_kind.w != 1.0 {
        local = (uv - anchor) * size;
    }
    // Homogeneous: `hom.z` is 1 for an affine layer. Written as clip-space
    // `(x·w, y·w, 0, w)`, a projective layer's texture coordinates are
    // interpolated with perspective correction, and the part of it behind
    // the viewer (`w < 0`) is clipped away.
    let hom = vec3<f32>(
        layer.matrix.x * local.x + layer.matrix.z * local.y + layer.translation_size.x,
        layer.matrix.y * local.x + layer.matrix.w * local.y + layer.translation_size.y,
        dot(projection.xy, local) + projection.z,
    );
    let world = hom.xy / hom.z;
    let canvas_position = hom.xy - layer.origin.xy * hom.z;
    let clip = vec2<f32>(
        canvas_position.x / layer.canvas.x * 2.0 - hom.z,
        hom.z - canvas_position.y / layer.canvas.y * 2.0,
    );
    if sampling.x == 2.0 {
        // The fragments place themselves through the forward map, as their
        // interpolated `world` is not linear across a projection.
        inverse = layer.matrix;
        inverse_translation_caps = vec4<f32>(layer.translation_size.xy, 0.0, 0.0);
    }
    return VertexOutput(
        vec4<f32>(clip, 0.0, hom.z),
        uv,
        vec4<f32>(size, layer.anchor_opacity_kind.zw),
        layer.rect,
        layer.fill,
        layer.stroke,
        layer.canvas.zw,
        world,
        layer.clip_sampling.x,
        sampling,
        path_tile,
        inverse,
        inverse_translation_caps,
        vec4<f32>(projection, 0.0),
        instance_index,
    );
}

// Inigo Quilez's rounded-box signed distance, as in `celesta-renderer`.
fn rounded_box(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// `celesta_renderer::sample_stops`: the stops from `paints[first]` at `t`,
// interpolated premultiplied, as straight-alpha RGBA in 0-255 code values.
// Unlike the CPU renderer's, they are not rounded to whole codes: the canvas
// keeps finer values (see `canvas_format`), and a gentle gradient rounded
// here would band however the frame is quantized.
fn sample_stops(first: u32, count: u32, t: f32) -> vec4<f32> {
    if count == 0u {
        return vec4<f32>(0.0);
    }
    let last = first + 2u * (count - 1u);
    var value = paints[first + 1u];
    if t <= paints[first].x {
        // `value` is the first stop's color.
    } else if t >= paints[last].x {
        value = paints[last + 1u];
    } else {
        // The first stop past `t`; the one before it is at or below `t`.
        var next = first + 2u;
        while paints[next].x <= t {
            next += 2u;
        }
        let from_offset = paints[next - 2u].x;
        let span = paints[next].x - from_offset;
        var f = 1.0;
        if span > 0.0 {
            f = (t - from_offset) / span;
        }
        let from_color = paints[next - 1u];
        value = from_color + (paints[next + 1u] - from_color) * f;
    }
    let alpha = value.a;
    if alpha <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(
        clamp(value.rgb * 255.0 / alpha, vec3<f32>(0.0), vec3<f32>(255.0)),
        clamp(alpha, 0.0, 255.0),
    );
}

// `ResolvedPaint::color_at`: a rect's fill or stroke at `point` in its local
// pixels, straight-alpha RGBA in 0-255 code values.
fn paint_color(paint: vec4<f32>, point: vec2<f32>) -> vec4<f32> {
    if paint.w >= 0.0 {
        return paint;
    }
    let base = u32(paint.x);
    let header = paints[base];
    let geometry = paints[base + 1u];
    var t = 0.0;
    if header.x == 1.0 {
        let direction = geometry.zw - geometry.xy;
        let length_squared = dot(direction, direction);
        if length_squared > 0.0 {
            t = dot(point - geometry.xy, direction) / length_squared;
        }
    } else if geometry.z > 0.0 {
        t = distance(point, geometry.xy) / geometry.z;
    }
    return sample_stops(base + 2u, u32(header.y), t);
}

// `celesta_renderer`'s `RectDistance`: the rounded-box distance for a box
// drawn through the map whose inverse is `inverse`, in units of a pixel's
// width across the edge (`|n.x| + |n.y|` for its normal `n`), so
// `0.5 - distance` ramps across an edge as a pixel-sized box filter does and
// a thin strip draws the same wherever its edges fall: the local distance
// over the L1 length of its gradient in canvas pixels.
fn rect_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32, inverse: vec4<f32>) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(radius);
    if q.x > 0.0 && q.y > 0.0 {
        let length_q = length(q);
        // Signed by the quadrant: a shear stretches opposite corners apart.
        let direction = select(q, -q, p < vec2<f32>(0.0)) / length_q;
        let gradient = vec2<f32>(
            direction.x * inverse.x + direction.y * inverse.y,
            direction.x * inverse.z + direction.y * inverse.w,
        );
        return (length_q - radius) / (abs(gradient.x) + abs(gradient.y));
    }
    let footprint = rect_footprint(inverse);
    return max((q.x - radius) / footprint.x, (q.y - radius) / footprint.y);
}

// The local units across a pixel's width across a vertical and a horizontal
// edge: the L1 lengths of the local x and y gradients.
fn rect_footprint(inverse: vec4<f32>) -> vec2<f32> {
    return vec2<f32>(abs(inverse.x) + abs(inverse.z), abs(inverse.y) + abs(inverse.w));
}

// `RectDistance::coverage_cap`: the most of a pixel a box of `half_size` can
// cover, so a box thinner than a pixel (or empty) is not drawn heavier than
// it is. A box filter gives a pixel inside the ramps of a pair of parallel
// edges their distance apart in `rect_distance`'s units, each at most 1;
// inside both pairs', the product.
fn rect_coverage_cap(half_size: vec2<f32>, inverse: vec4<f32>) -> f32 {
    let fractions = clamp(2.0 * half_size / rect_footprint(inverse), vec2<f32>(0.0), vec2<f32>(1.0));
    return fractions.x * fractions.y;
}

// `coverage` in whole 1/255 steps, as the CPU renderer rounds a rect's
// alpha. The scene position a fragment works from is interpolated, so a
// pixel a rect or clip covers fully can come out a hair short of it, which
// the readback's dither (`dither.wgsl`) would then round down a code.
fn coverage_steps(coverage: f32) -> f32 {
    return floor(coverage * 255.0 + 0.5) / 255.0;
}

// The rect under the pixel, straight alpha, as
// `celesta_renderer::rasterize_rect_transformed` shades it at the pixel's
// centre.
fn rect_color(input: VertexOutput) -> vec4<f32> {
    // From the scene position rather than `@builtin(position)`, which is in
    // the target's pixels: a preview draws the scene through a fitted
    // viewport.
    let pixel = input.world;
    let point = vec2<f32>(
        input.inverse.x * pixel.x + input.inverse.z * pixel.y,
        input.inverse.y * pixel.x + input.inverse.w * pixel.y,
    ) + input.inverse_translation_caps.xy;
    let half_size = input.rect.xy;
    let radius = input.rect.z;
    let stroke_width = input.rect.w;
    let p = point - half_size;
    let outer = coverage_steps(clamp(
        0.5 - rect_distance(p, half_size, radius, input.inverse),
        0.0,
        input.inverse_translation_caps.z,
    ));
    var color = paint_color(input.fill, point);
    if stroke_width > 0.0 {
        let stroke = paint_color(input.stroke, point);
        let inner = coverage_steps(clamp(
            0.5 - rect_distance(
                p,
                max(half_size - vec2<f32>(stroke_width), vec2<f32>(0.0)),
                max(radius - stroke_width, 0.0),
                input.inverse,
            ),
            0.0,
            input.inverse_translation_caps.w,
        ));
        // Of the part of the pixel the rect covers, the fill's share; the
        // rest is stroke.
        var fill_share = 0.0;
        if outer > 0.0 {
            fill_share = min(inner / outer, 1.0);
        }
        // Mixed premultiplied, so a transparent fill does not pull the
        // stroke's color toward black. Not rounded to whole codes as the CPU
        // renderer's is, like `sample_stops`.
        let stroke_weight = stroke.a * (1.0 - fill_share);
        let fill_weight = color.a * fill_share;
        let alpha = stroke_weight + fill_weight;
        if alpha > 0.0 {
            color = vec4<f32>(
                (stroke.rgb * stroke_weight + color.rgb * fill_weight) / alpha,
                alpha,
            );
        } else {
            color = vec4<f32>(0.0);
        }
    }
    return vec4<f32>(color.rgb, color.a * outer) / 255.0;
}

// `rect_color` for a rect without a stroke: the same expressions, without
// the stroke's. `rect` and `fill` are the instance's (`LayerInstance`).
fn plain_rect_color(input: VertexOutput, rect: vec4<f32>, fill: vec4<f32>) -> vec4<f32> {
    let pixel = input.world;
    let point = vec2<f32>(
        input.inverse.x * pixel.x + input.inverse.z * pixel.y,
        input.inverse.y * pixel.x + input.inverse.w * pixel.y,
    ) + input.inverse_translation_caps.xy;
    let half_size = rect.xy;
    let radius = rect.z;
    let p = point - half_size;
    let outer = coverage_steps(clamp(
        0.5 - rect_distance(p, half_size, radius, input.inverse),
        0.0,
        input.inverse_translation_caps.z,
    ));
    let color = paint_color(fill, point);
    return vec4<f32>(color.rgb, color.a * outer) / 255.0;
}

// Scanlines sampled per pixel row, as `tiny_skia`'s anti-aliasing does.
const PATH_SUBSCANLINES: i32 = 4;

// The length of [`left`, `left` + 1) that the nonzero fill of the edges
// `paths[first..first + count]` covers on the scanline at `y`, starting from
// `backdrop`, the winding left of the tile: crossing by crossing, nearest
// first. The first pass also sums the edges left of the pixel; each further
// pass finds the next crossing inside it, so most pixels take one pass and
// nothing needs storage: no local array, which DX12's shader compilers
// handle poorly in loops. Edges crossing at the same x count together, so
// coincident opposite contours cancel.
fn scanline_coverage(first: u32, count: u32, y: f32, left: f32, backdrop: i32) -> f32 {
    let right = left + 1.0;
    var winding = backdrop;
    var at = left;
    var covered = 0.0;
    var first_pass = true;
    loop {
        var next = right;
        var change = 0;
        for (var index = first; index < first + count; index++) {
            let edge = paths[index];
            // Half open, so an edge's shared end counts once.
            if (y < edge.y) == (y < edge.w) {
                continue;
            }
            let x = edge.x + (y - edge.y) * (edge.z - edge.x) / (edge.w - edge.y);
            let direction = select(-1, 1, edge.w > edge.y);
            if first_pass && x <= left {
                winding += direction;
                continue;
            }
            if x <= at || x >= right {
                continue;
            }
            if x < next {
                next = x;
                change = direction;
            } else if x == next {
                change += direction;
            }
        }
        first_pass = false;
        if winding != 0 {
            covered += next - at;
        }
        if next >= right {
            break;
        }
        winding += change;
        at = next;
    }
    return covered;
}

// How much of the pixel whose top-left corner is `pixel` the nonzero fill of
// the outline whose entry for the tile there is `tile` covers: the length of
// `PATH_SUBSCANLINES` horizontal scanlines through it, each measured
// exactly, averaged. `tiny_skia` samples the same scanlines, but rounds
// where they cross edges to quarter pixels.
fn nonzero_coverage(tile: vec4<f32>, pixel: vec2<f32>) -> f32 {
    let first = u32(tile.y);
    let count = u32(tile.z);
    let backdrop = i32(tile.w);
    if count == 0u {
        return select(0.0, 1.0, backdrop != 0);
    }
    var coverage = 0.0;
    for (var line = 0; line < PATH_SUBSCANLINES; line++) {
        let y = pixel.y + (f32(line) + 0.5) / f32(PATH_SUBSCANLINES);
        coverage += scanline_coverage(first, count, y, pixel.x, backdrop);
    }
    return coverage / f32(PATH_SUBSCANLINES);
}

// The texel `celesta_renderer::rasterize_path` would have produced at
// `coordinate` of the path's region, straight alpha: the stroke over the
// fill, each covering what the nonzero fill of its outline covers.
fn path_texel(input: VertexOutput, coordinate: vec2<i32>) -> vec4<f32> {
    let base = u32(input.rect.x);
    let matrix = paths[base];
    let translation = paths[base + 1u].xy;
    let outlines = paths[base + 2u];
    let pixel = vec2<f32>(coordinate);
    let center = pixel + vec2<f32>(0.5);
    let local = vec2<f32>(
        matrix.x * center.x + matrix.z * center.y + translation.x,
        matrix.y * center.x + matrix.w * center.y + translation.y,
    );
    var color = vec4<f32>(0.0);
    if outlines.y >= 0.0 {
        let stroke = nonzero_coverage(paths[input.path_tile + u32(outlines.y)], pixel);
        if stroke > 0.0 {
            let paint = paint_color(input.stroke, local) / 255.0;
            color = vec4<f32>(paint.rgb, 1.0) * paint.a * stroke;
        }
    }
    if outlines.x >= 0.0 && color.a < 1.0 {
        let fill = nonzero_coverage(paths[input.path_tile + u32(outlines.x)], pixel);
        if fill > 0.0 {
            let paint = paint_color(input.fill, local) / 255.0;
            color += vec4<f32>(paint.rgb, 1.0) * paint.a * fill * (1.0 - color.a);
        }
    }
    if color.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(color.rgb / color.a, color.a);
}

// How much of the pixel at canvas position `world` is inside every clip in
// the chain starting at `index`, anti-aliased over the edge like `rect_color`.
fn clip_coverage(world: vec2<f32>, index: f32) -> f32 {
    var coverage = 1.0;
    var current = index;
    for (var depth = 0; depth < MAX_CLIP_DEPTH; depth++) {
        if current < 0.0 {
            break;
        }
        let base = u32(current) * 3u;
        let matrix = clips[base];
        let placement = clips[base + 1u];
        let shape = clips[base + 2u];
        let local = vec2<f32>(
            matrix.x * world.x + matrix.z * world.y + placement.x,
            matrix.y * world.x + matrix.w * world.y + placement.y,
        );
        let distance = rounded_box(local, placement.zw, shape.x);
        coverage = coverage * coverage_steps(clamp(0.5 - distance * shape.y, 0.0, 1.0));
        current = shape.z;
    }
    return coverage;
}

// The size in texels of the layer's content at mip `level`.
fn texel_size(input: VertexOutput, level: i32) -> vec2<i32> {
    if input.size_opacity_kind.w == 2.0 {
        // Paths are shaded at their rasterized size and have no mips.
        return vec2<i32>(round(input.size_opacity_kind.xy));
    }
    return vec2<i32>(textureDimensions(source_texture, level));
}

// The straight-alpha texel at `coordinate`, which must lie inside the layer.
fn texel(input: VertexOutput, coordinate: vec2<i32>, level: i32) -> vec4<f32> {
    let color = textureLoad(source_texture, coordinate, level);
    if input.blend.y == 1.0 && color.a > 0.0 {
        return vec4<f32>(color.rgb / color.a, color.a);
    }
    return color;
}

// The premultiplied texel at `coordinate`, transparent outside the layer.
fn premultiplied_texel(
    input: VertexOutput,
    coordinate: vec2<i32>,
    size: vec2<i32>,
    level: i32,
) -> vec4<f32> {
    if any(coordinate < vec2<i32>(0)) || any(coordinate >= size) {
        return vec4<f32>(0.0);
    }
    let color = texel(input, coordinate, level);
    return vec4<f32>(color.rgb * color.a, color.a);
}

// Bilinear interpolation of mip `level` at `uv`, premultiplied.
fn bilinear(input: VertexOutput, uv: vec2<f32>, level: i32) -> vec4<f32> {
    let size = texel_size(input, level);
    let position = uv * vec2<f32>(size) - vec2<f32>(0.5);
    let corner = floor(position);
    let weight = position - corner;
    let first = vec2<i32>(corner);
    let top = mix(
        premultiplied_texel(input, first, size, level),
        premultiplied_texel(input, first + vec2<i32>(1, 0), size, level),
        weight.x,
    );
    let bottom = mix(
        premultiplied_texel(input, first + vec2<i32>(0, 1), size, level),
        premultiplied_texel(input, first + vec2<i32>(1, 1), size, level),
        weight.x,
    );
    return mix(top, bottom, weight.y);
}

// A texture layer's non-premultiplied color under `input.uv`: an image, a
// text or video texture, an image particle, or a canvas drawn flat.
fn texture_color(input: VertexOutput) -> vec4<f32> {
    if input.sampling.x == 0.0 {
        // Texels land one to one on pixels: copy the one under the pixel.
        let size = texel_size(input, 0);
        let coordinate = min(vec2<i32>(floor(input.uv * vec2<f32>(size))), size - vec2<i32>(1));
        return texel(input, coordinate, 0);
    }
    // Trilinear: blend the two mip levels around the level of detail.
    var levels = 1;
    if input.size_opacity_kind.w == 0.0 || input.size_opacity_kind.w == 3.0 {
        levels = i32(textureNumLevels(source_texture));
    }
    let level = clamp(input.sampling.y, 0.0, f32(levels - 1));
    let lower = i32(floor(level));
    var color = bilinear(input, input.uv, lower);
    let between = level - f32(lower);
    if between > 0.0 {
        color = mix(color, bilinear(input, input.uv, lower + 1), between);
    }
    if color.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(color.rgb / color.a, color.a);
}

// The path's non-premultiplied color under `input.uv`. Paths are already
// outlined in canvas pixels and never filtered. Their coverage loops stay
// out of `texel`, which is inlined for every tap of the image filter by
// DX12's FXC compiler.
fn path_color(input: VertexOutput) -> vec4<f32> {
    let size = texel_size(input, 0);
    let coordinate = min(vec2<i32>(floor(input.uv * vec2<f32>(size))), size - vec2<i32>(1));
    return path_texel(input, coordinate);
}

// The layer's non-premultiplied color under `input.uv`, whatever its kind.
// Only `flat_source_color` calls it, for `fs_blend`, which draws every
// kind: a source-over draw of one kind runs that kind's entry point, and
// the projective entry points (`fs_plane` and `fs_blend_plane`) only draw
// canvases, through `source_color`'s footprint branch.
fn layer_color(input: VertexOutput) -> vec4<f32> {
    if input.size_opacity_kind.w == 2.0 {
        return path_color(input);
    }
    // Rects are shaded per pixel and never filtered.
    if input.size_opacity_kind.w == 1.0 {
        return rect_color(input);
    }
    return texture_color(input);
}

// Mirrors `NEAR_W` in plane.rs: the least `w` a projective layer is drawn at.
const NEAR_W: f32 = 0.0625;

// Whether the fragment is part of a projective layer behind its near clip:
// behind the viewer, or so close it would be magnified past 16 times. A
// plane's canvas holds the box of what is in front, which can reach past it.
fn behind_near_clip(input: VertexOutput) -> bool {
    let local = input.uv * input.size_opacity_kind.xy;
    return input.sampling.x == 2.0
        && dot(input.projection.xy, local) + input.projection.z < NEAR_W;
}

// Whether the fragment is outside the band of its target a plane's canvas
// draws: `1/w` is `s + e` at the pixel's centre for `s = u·x + v·y`, and a
// band draws where `s + e_far > 0` and `s + e_near <= 0`. Computed from the
// exact pixel position and values the bands meeting at a boundary share,
// so each pixel passes for exactly one band. Every other canvas draws its
// whole quad: `(0, 0, 1, -1)` always passes.
fn outside_band(input: VertexOutput) -> bool {
    let s = dot(input.fill.xy, input.position.xy);
    return input.sampling.x == 2.0 && !(s + input.fill.z > 0.0 && s + input.fill.w <= 0.0);
}

// Where a projective layer's `uv` lands in its target: through its forward
// map, from its quad units (a plane's canvas is anchored at its top-left).
fn projected_world(input: VertexOutput, uv: vec2<f32>) -> vec2<f32> {
    let local = uv * input.size_opacity_kind.xy;
    let m = input.inverse;
    let hom = vec3<f32>(
        m.x * local.x + m.z * local.y + input.inverse_translation_caps.x,
        m.y * local.x + m.w * local.y + input.inverse_translation_caps.y,
        dot(input.projection.xy, local) + input.projection.z,
    );
    return hom.xy / hom.z;
}

// How many taps across `d` (a pixel's step in texture coordinates) the
// footprint filter takes: one per texel crossed, 1 to 8.
fn footprint_taps(d: vec2<f32>, texels: vec2<f32>) -> i32 {
    let crossed = ceil(length(d * texels));
    // Also 1 for a derivative that is not finite.
    if !(crossed > 1.0) {
        return 1;
    }
    return i32(min(crossed, 8.0));
}

// A projective layer's non-premultiplied color: the average of a grid of
// bilinear taps over the pixel's footprint in its texture, the
// parallelogram `uv ± (dx, dy) / 2`. It has no mips, and a projection
// shrinks it unevenly and more along one direction than the other, so each
// pixel averages about one tap per texel it covers, up to 8 by 8. Kept out of
// `texel`, which DX12's FXC compiler inlines for every tap.
fn footprint_color(input: VertexOutput, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let texels = vec2<f32>(texel_size(input, 0));
    let columns = footprint_taps(dx, texels);
    let rows = footprint_taps(dy, texels);
    var sum = vec4<f32>(0.0);
    for (var row = 0; row < rows; row++) {
        let v = (f32(row) + 0.5) / f32(rows) - 0.5;
        for (var column = 0; column < columns; column++) {
            let u = (f32(column) + 0.5) / f32(columns) - 0.5;
            sum += bilinear(input, input.uv + u * dx + v * dy, 0);
        }
    }
    let color = sum / f32(columns * rows);
    if color.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(color.rgb / color.a, color.a);
}

// The layer's non-premultiplied color, with its opacity applied to alpha;
// `dx` and `dy` are the screen derivatives of `input.uv`.
fn source_color(input: VertexOutput, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if input.sampling.x == 2.0 {
        var color = footprint_color(input, dx, dy);
        if input.size_opacity_kind.w == 3.0 {
            // An image particle: its texels times the particle's colour.
            color *= input.fill / 255.0;
        }
        return clipped(input, color, projected_world(input, input.uv));
    }
    return flat_source_color(input);
}

// A float canvas keeps what a fragment writes outside 0-1, where an 8-bit
// one clamps it; the canvases of `canvas_format` are clamped here instead.
fn saturate(color: vec4<f32>) -> vec4<f32> {
    return clamp(color, vec4<f32>(0.0), vec4<f32>(1.0));
}

// `color`, a layer's non-premultiplied color, with the layer's opacity and
// its clips' coverage at `world` applied to alpha.
fn clipped(input: VertexOutput, color: vec4<f32>, world: vec2<f32>) -> vec4<f32> {
    let coverage = clip_coverage(world, input.clip);
    return vec4<f32>(color.rgb, color.a * input.size_opacity_kind.z * coverage);
}

// A layer drawn flat (not a projective one): its non-premultiplied color,
// with its opacity applied to alpha. It needs no derivatives.
fn flat_source_color(input: VertexOutput) -> vec4<f32> {
    var color = layer_color(input);
    if input.size_opacity_kind.w == 3.0 {
        color *= input.fill / 255.0;
    }
    return clipped(input, color, input.world);
}

// One fragment entry point per kind of content a draw holds (`DrawContent`
// in pipeline.rs), so a draw only pays for what its kind needs. A fragment
// pays for every per-instance (`flat`) value its entry point reads, more
// than for the arithmetic: on an Apple M4, a fragment of the one entry
// point that drew every kind, and could discard, cost about twice
// `fs_plain_rect`'s. Each
// computes what `source_color` does for its kind, from the same
// expressions. A compiler that reorders floating-point arithmetic (Metal's)
// can still round them differently from one entry point to the next, so a
// few pixels of a frame can differ by one code between two of them (see
// docs/performance/instances-overdraw.md).

// Kinds 0 and 3, drawn flat: textures, image particles, and canvases.
@fragment
fn fs_texture(input: VertexOutput) -> @location(0) vec4<f32> {
    var color = texture_color(input);
    if input.size_opacity_kind.w == 3.0 {
        color *= input.fill / 255.0;
    }
    return saturate(clipped(input, color, input.world));
}

// Kind 1: rects, with any paint, stroke, and clip.
@fragment
fn fs_rect(input: VertexOutput) -> @location(0) vec4<f32> {
    return saturate(clipped(input, rect_color(input), input.world));
}

// Kind 1 without a stroke or a clip: what most rects and every unclipped
// shaded particle are. Where `INSTANCE_VALUES_FROM_BUFFER` is set (see
// `layer_shader_source` in pipeline.rs, which declares it), the values the
// vertex shader only passes on are read from the instance buffer instead:
// the same bits, for less than as many varyings cost a fragment there.
// `instance_values` only binds as much of the buffer as a storage binding
// can; the instances past that draw with `fs_plain_rect_varyings`.
@fragment
fn fs_plain_rect(input: VertexOutput) -> @location(0) vec4<f32> {
    var rect = input.rect;
    var fill = input.fill;
    var opacity = input.size_opacity_kind.z;
    if INSTANCE_VALUES_FROM_BUFFER {
        let first = input.instance * 9u;
        rect = instance_values[first + 4u];
        fill = instance_values[first + 5u];
        opacity = instance_values[first + 2u].z;
    }
    let color = plain_rect_color(input, rect, fill);
    return saturate(vec4<f32>(color.rgb, color.a * opacity));
}

// `fs_plain_rect` from the varyings on every adapter.
@fragment
fn fs_plain_rect_varyings(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = plain_rect_color(input, input.rect, input.fill);
    return saturate(vec4<f32>(color.rgb, color.a * input.size_opacity_kind.z));
}

// Kind 2: paths.
@fragment
fn fs_path(input: VertexOutput) -> @location(0) vec4<f32> {
    return saturate(clipped(input, path_color(input), input.world));
}

// A projective layer (a plane's canvas), the only one whose quad holds
// fragments that are not drawn. Derivatives need uniform control flow, so
// it takes them first.
@fragment
fn fs_plane(input: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(input.uv);
    let dy = dpdy(input.uv);
    if behind_near_clip(input) || outside_band(input) {
        discard;
    }
    return saturate(source_color(input, dx, dy));
}

// `blend` and its helpers are in `blend.wgsl`, compiled in front of this.

// `source`, a layer's color from `source_color`, blended with the backdrop
// under this fragment, as `celesta_renderer`'s `blend_with_mode` does,
// keeping the canvas premultiplied.
fn blended(input: VertexOutput, source: vec4<f32>) -> vec4<f32> {
    let backdrop = textureLoad(backdrop_texture, vec2<i32>(floor(input.position.xy)), 0);
    var backdrop_color = vec3<f32>(0.0);
    if backdrop.a > 0.0 {
        backdrop_color = backdrop.rgb / backdrop.a;
    }
    let mode = u32(input.blend.x + 0.5);
    let mixed = (1.0 - backdrop.a) * source.rgb
        + backdrop.a * blend(mode, backdrop_color, source.rgb);
    return saturate(vec4<f32>(
        source.a * mixed + backdrop.rgb * (1.0 - source.a),
        source.a + backdrop.a * (1.0 - source.a),
    ));
}

// Blends a layer drawn flat, of any kind, with the backdrop and replaces
// the canvas pixel with the result.
@fragment
fn fs_blend(input: VertexOutput) -> @location(0) vec4<f32> {
    return blended(input, flat_source_color(input));
}

// `fs_blend` for a projective layer.
@fragment
fn fs_blend_plane(input: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(input.uv);
    let dy = dpdy(input.uv);
    // Discarded rather than drawn transparent: this pass replaces the
    // pixel with the backdrop, which is only copied where the layer lands.
    if behind_near_clip(input) || outside_band(input) {
        discard;
    }
    return blended(input, source_color(input, dx, dy));
}
