//! `LayerContent::Instances`: each particle must shade exactly as the `Rect`
//! layer centred on it would.

use super::*;
use crate::pipeline::DrawContent;
use celesta_composition::{F32Column, InstanceShape, U8Column};

fn instances_layer(id: &str, content: LayerContent) -> Layer {
    Layer {
        id: id.to_owned(),
        transform: EvaluatedTransform::default(),
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        effects: Default::default(),
        content,
    }
}

/// `count` particles spread over a `size`-pixel square: per-particle widths,
/// a shared height, rotations from 0° to 350°, and translucent colours.
fn particles(shape: InstanceShape, count: usize, size: f32) -> LayerContent {
    let step = |i: usize| i as f32 / count as f32;
    LayerContent::Instances {
        count: count as u32,
        shape: Box::new(shape),
        width: None,
        height: Some(7.0),
        color: None,
        x: F32Column::from((0..count).map(|i| size * step(i) + 3.3).collect::<Vec<_>>()),
        y: F32Column::from(
            (0..count)
                .map(|i| size * ((i * 7 % count) as f32 / count as f32) + 2.1)
                .collect::<Vec<_>>(),
        ),
        widths: Some(F32Column::from(
            (0..count).map(|i| 3.0 + (i % 9) as f32).collect::<Vec<_>>(),
        )),
        heights: None,
        rotation: Some(F32Column::from(
            (0..count)
                .map(|i| (i % 36) as f32 * 10.0)
                .collect::<Vec<_>>(),
        )),
        colors: Some(U8Column::from(
            (0..count)
                .flat_map(|i| [(i * 40) as u8, (i * 90) as u8, (i * 13) as u8 ^ 0xff, 180])
                .collect::<Vec<_>>(),
        )),
    }
}

/// The `Rect` layers an `Instances` content stands for.
fn centred_rects(content: &LayerContent) -> Vec<Layer> {
    let LayerContent::Instances {
        count,
        shape,
        width,
        height,
        color,
        x,
        y,
        widths,
        heights,
        rotation,
        colors,
    } = content
    else {
        panic!("not an Instances content");
    };
    (0..*count as usize)
        .map(|i| {
            let width = widths
                .as_ref()
                .map_or_else(|| width.unwrap(), |w| f64::from(w[i]));
            let height = heights
                .as_ref()
                .map_or_else(|| height.unwrap(), |h| f64::from(h[i]));
            let color = colors.as_ref().map_or_else(
                || color.clone().unwrap_or_else(|| "#FFFFFFFF".to_owned()),
                |c| {
                    format!(
                        "#{:02x}{:02x}{:02x}{:02x}",
                        c[4 * i],
                        c[4 * i + 1],
                        c[4 * i + 2],
                        c[4 * i + 3]
                    )
                },
            );
            Layer {
                id: format!("particle-{i}"),
                transform: EvaluatedTransform {
                    position: Point {
                        x: f64::from(x[i]),
                        y: f64::from(y[i]),
                    },
                    rotation: rotation.as_ref().map_or(0.0, |r| f64::from(r[i])),
                    anchor: Point { x: 0.5, y: 0.5 },
                    ..EvaluatedTransform::default()
                },
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                effects: Default::default(),
                content: LayerContent::Rect {
                    width,
                    height,
                    fill: Some(Paint::Solid { color }),
                    stroke: None,
                    corner_radius: match shape.as_ref() {
                        InstanceShape::Rect { corner_radius } => *corner_radius,
                        _ => width.min(height) / 2.0,
                    },
                },
            }
        })
        .collect()
}

fn black_renderer() -> Option<TestRenderer> {
    renderer(GpuRenderOptions {
        background: Color::rgba(0, 0, 0, 255),
        ..GpuRenderOptions::default()
    })
}

/// Renders `layers` and `expected` into `size` scenes and requires the
/// same pixels.
fn assert_same_pixels(size: u32, layers: Vec<Layer>, expected: Vec<Layer>) {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let render = |renderer: &mut GpuRenderer, layers| {
        let mut scene = empty_scene(size, size);
        scene.layers = layers;
        renderer.render(&scene).unwrap().pixels().to_vec()
    };
    let actual = render(&mut renderer, layers);
    let expected = render(&mut renderer, expected);
    let differing = actual
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.as_chunks::<4>().0)
        .filter(|(a, e)| a != e)
        .count();
    assert_eq!(differing, 0, "{differing} pixels differ");
}

#[test]
fn instances_shade_like_centred_rects() {
    let content = particles(InstanceShape::Rect { corner_radius: 3.0 }, 50, 58.0);
    let rects = centred_rects(&content);
    assert_same_pixels(64, vec![instances_layer("rects", content)], rects);
}

#[test]
fn circle_instances_shade_like_round_rects() {
    let content = particles(InstanceShape::Circle, 50, 58.0);
    let rects = centred_rects(&content);
    assert_same_pixels(64, vec![instances_layer("circles", content)], rects);
}

#[test]
fn instances_follow_a_scaled_rotated_parent() {
    let content = particles(InstanceShape::Circle, 40, 30.0);
    let parent = || EvaluatedTransform {
        position: Point { x: 32.0, y: 30.0 },
        scale: Point { x: 1.5, y: 1.5 },
        rotation: 30.0,
        anchor: Point { x: 0.0, y: 0.0 },
        ..Default::default()
    };
    let rects = centred_rects(&content);
    assert_same_pixels(
        64,
        vec![group(parent(), vec![instances_layer("circles", content)])],
        vec![group(parent(), rects)],
    );
}

#[test]
fn instances_draw_through_a_group_clip() {
    let content = particles(InstanceShape::Rect { corner_radius: 0.0 }, 50, 58.0);
    let clip = Clip {
        x: 10.0,
        y: 12.0,
        width: 30.0,
        height: 25.0,
        corner_radius: 6.0,
    };
    let origin = || EvaluatedTransform {
        anchor: Point { x: 0.0, y: 0.0 },
        ..EvaluatedTransform::default()
    };
    let rects = centred_rects(&content);
    assert_same_pixels(
        64,
        vec![clipped_group(
            origin(),
            clip,
            vec![instances_layer("clipped", content)],
        )],
        vec![clipped_group(origin(), clip, rects)],
    );
}

#[test]
fn blended_instances_match_a_blended_group_off_the_edge() {
    // Pushed right so the last particles straddle the scene's edge.
    let mut content = particles(InstanceShape::Circle, 50, 58.0);
    if let LayerContent::Instances { x, .. } = &mut content {
        *x = F32Column::from(x.iter().map(|x| x + 20.0).collect::<Vec<_>>());
    }
    let backdrop = || solid_rect("backdrop", 32.0, 64.0, 64.0, "#336699");
    let rects = centred_rects(&content);
    let instances = Layer {
        blend_mode: BlendMode::Screen,
        ..instances_layer("screen", content)
    };
    assert_same_pixels(
        64,
        vec![backdrop(), instances],
        vec![backdrop(), blend_group(1.0, BlendMode::Screen, rects)],
    );
}

#[test]
fn instances_are_one_draw() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let mut scene = empty_scene(64, 64);
    scene.layers = vec![
        solid_rect("before", 2.0, 4.0, 4.0, "#ff0000"),
        instances_layer("many", particles(InstanceShape::Circle, 1_000, 58.0)),
        solid_rect("after", 2.0, 4.0, 4.0, "#00ff00"),
    ];
    let draws = renderer.prepare_draws(&scene).unwrap();
    let runs: Vec<_> = draws
        .steps
        .iter()
        .map(|step| match step {
            GpuStep::Draw(draw) => draw.instances.clone(),
            _ => unreachable!("a frame without blend modes only draws"),
        })
        .collect();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0], 0..1002);
}

/// The kind of content and the instances of each draw of `scene`.
fn draw_runs(
    renderer: &mut GpuRenderer,
    scene: &Scene,
) -> Vec<(DrawContent, std::ops::Range<u32>)> {
    renderer
        .prepare_draws(scene)
        .unwrap()
        .steps
        .iter()
        .map(|step| match step {
            GpuStep::Draw(draw) => (draw.content, draw.instances.clone()),
            _ => unreachable!("a frame without blend modes only draws"),
        })
        .collect()
}

/// A clip far larger than the scene, which covers every pixel of it fully:
/// its layers draw as they would without it, but through `fs_rect`, which
/// evaluates clips and strokes, rather than `fs_plain_rect`.
fn clipped_by_nothing(layers: Vec<Layer>) -> Layer {
    clipped_group(
        EvaluatedTransform {
            anchor: Point { x: 0.0, y: 0.0 },
            ..EvaluatedTransform::default()
        },
        Clip {
            x: -4096.0,
            y: -4096.0,
            width: 8192.0,
            height: 8192.0,
            corner_radius: 0.0,
        },
        layers,
    )
}

#[test]
fn plain_rects_shade_alike_through_either_rect_pipeline() {
    // Stretched unevenly and turned, as the overdraw benchmark's circles
    // are, with translucent colours and a layer opacity.
    let stretched = |layers| {
        group(
            EvaluatedTransform {
                position: Point { x: 3.0, y: 5.0 },
                scale: Point { x: 3.84, y: 2.16 },
                rotation: 7.0,
                anchor: Point { x: 0.0, y: 0.0 },
                ..Default::default()
            },
            layers,
        )
    };
    let instances_layer = |id: &str, content| Layer {
        opacity: 0.75,
        ..instances_layer(id, content)
    };
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    for shape in [
        InstanceShape::Circle,
        InstanceShape::Rect { corner_radius: 1.5 },
    ] {
        let content = || particles(shape.clone(), 300, 40.0);
        let mut render = |layers, content: DrawContent| {
            let mut scene = empty_scene(192, 192);
            scene.layers = layers;
            assert_eq!(draw_runs(&mut renderer, &scene), [(content, 0..300)]);
            renderer.render(&scene).unwrap().pixels().to_vec()
        };
        let plain = render(
            vec![stretched(vec![instances_layer("plain", content())])],
            DrawContent::PlainRect,
        );
        let clipped = render(
            vec![clipped_by_nothing(vec![stretched(vec![instances_layer(
                "clipped",
                content(),
            )])])],
            DrawContent::Rect,
        );
        // Both evaluate the same expressions, which a compiler that
        // reorders floating-point arithmetic can round a code apart.
        let worst = plain
            .iter()
            .zip(&clipped)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(worst <= Some(1), "channels differ by {worst:?}");
    }
}

/// More plain rects than the renderer's first instance buffer holds, which
/// a storage binding of `limit` bytes only partly covers when given.
fn many_plain_rects(limit: Option<u64>) -> Option<(Vec<DrawContent>, Vec<u8>)> {
    let mut renderer = black_renderer()?;
    if let Some(limit) = limit {
        renderer.instance_values_limit = limit;
    }
    let mut scene = empty_scene(192, 192);
    scene.layers = vec![Layer {
        opacity: 0.75,
        ..instances_layer("plain", particles(InstanceShape::Circle, 1500, 40.0))
    }];
    let runs = draw_runs(&mut renderer, &scene);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].1, 0..1500);
    let content = runs.into_iter().map(|(content, _)| content).collect();
    Some((content, renderer.render(&scene).unwrap().pixels().to_vec()))
}

#[test]
fn plain_rects_read_an_instance_buffer_that_grew() {
    // Past the first buffer's 1024 instances, the frame's instances move to
    // a new buffer, which `instance_values` has to follow: the same pixels
    // as through `fs_rect`, which only reads varyings.
    let Some((content, plain)) = many_plain_rects(None) else {
        return;
    };
    assert_eq!(content, [DrawContent::PlainRect]);
    let mut renderer = black_renderer().unwrap();
    let mut scene = empty_scene(192, 192);
    scene.layers = vec![clipped_by_nothing(vec![Layer {
        opacity: 0.75,
        ..instances_layer("clipped", particles(InstanceShape::Circle, 1500, 40.0))
    }])];
    assert_eq!(
        draw_runs(&mut renderer, &scene),
        [(DrawContent::Rect, 0..1500)]
    );
    let clipped = renderer.render(&scene).unwrap().pixels().to_vec();
    let worst = plain
        .iter()
        .zip(&clipped)
        .map(|(a, b)| a.abs_diff(*b))
        .max();
    assert!(worst <= Some(1), "channels differ by {worst:?}");
}

#[test]
fn plain_rects_past_the_storage_binding_draw_the_same_pixels() {
    // A device binds less of the instance buffer as storage than the buffer
    // can hold. A draw that reaches past the binding reads varyings, on the
    // adapters whose `fs_plain_rect` would read the buffer.
    let Some((_, bound)) = many_plain_rects(None) else {
        return;
    };
    let (content, past) = many_plain_rects(Some(100 * crate::draw::LAYER_INSTANCE_SIZE)).unwrap();
    let reads = crate::pipeline::reads_instance_values(black_renderer().unwrap().adapter_info());
    assert_eq!(
        content,
        [if reads {
            DrawContent::PlainRectVaryings
        } else {
            DrawContent::PlainRect
        }]
    );
    assert!(past == bound, "the two entry points draw different pixels");
}

#[test]
fn rects_of_both_kinds_share_a_draw_unless_a_run_is_long() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let stroked = |id: &str| {
        let mut layer = solid_rect(id, 2.0, 4.0, 4.0, "#0000ff");
        if let LayerContent::Rect { stroke, .. } = &mut layer.content {
            *stroke = Some(Stroke {
                paint: Paint::Solid {
                    color: "#ffffff".to_owned(),
                },
                width: 1.0,
            });
        }
        layer
    };
    let mut scene = empty_scene(64, 64);
    // A few plain rects around a stroked one are one draw, as before.
    scene.layers = vec![
        solid_rect("a", 2.0, 4.0, 4.0, "#ff0000"),
        stroked("b"),
        solid_rect("c", 2.0, 4.0, 4.0, "#00ff00"),
    ];
    assert_eq!(
        draw_runs(&mut renderer, &scene),
        [(DrawContent::Rect, 0..3)]
    );
    // A long run of plain rects keeps the pipeline that only shades those.
    scene.layers = vec![
        stroked("before"),
        instances_layer("many", particles(InstanceShape::Circle, 1_000, 58.0)),
        stroked("after"),
        solid_rect("last", 2.0, 4.0, 4.0, "#00ff00"),
    ];
    assert_eq!(
        draw_runs(&mut renderer, &scene),
        [
            (DrawContent::Rect, 0..1),
            (DrawContent::PlainRect, 1..1001),
            (DrawContent::Rect, 1001..1003),
        ]
    );
}

#[test]
fn a_lone_rect_without_stroke_or_clip_is_a_plain_rect() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let mut scene = empty_scene(16, 16);
    scene.layers = vec![solid_rect("rect", 4.0, 8.0, 8.0, "#ff0000")];
    assert_eq!(
        draw_runs(&mut renderer, &scene),
        [(DrawContent::PlainRect, 0..1)]
    );
}

#[test]
fn a_one_tile_path_stays_out_of_a_rect_draw() {
    // A path that fits in one tile is one quad on the placeholder texture,
    // as a rect is: only their kinds keep them in separate draws.
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let rect = || solid_rect("rect", 4.0, 8.0, 8.0, "#ff0000");
    let path = || {
        path_layer(
            "path",
            polyline(&[(9.0, 9.0), (14.0, 9.0), (14.0, 14.0), (9.0, 14.0)], true),
            Some(solid("#00ff00")),
            None,
        )
    };
    let mut scene = empty_scene(16, 16);
    for (layers, kinds) in [
        (
            vec![rect(), path()],
            [DrawContent::PlainRect, DrawContent::Path],
        ),
        (
            vec![path(), rect()],
            [DrawContent::Path, DrawContent::PlainRect],
        ),
    ] {
        scene.layers = layers;
        assert_eq!(
            draw_runs(&mut renderer, &scene),
            [(kinds[0], 0..1), (kinds[1], 1..2)]
        );
        let frame = renderer.render(&scene).unwrap();
        assert_eq!(pixel_at(&frame, 2, 2), [255, 0, 0, 255]);
        assert_eq!(pixel_at(&frame, 11, 11), [0, 255, 0, 255]);
        assert_eq!(pixel_at(&frame, 11, 2), [0, 0, 0, 255]);
    }
}

#[test]
fn clipped_image_instances_match_the_cpu_renderer() {
    // Textures have an entry point of their own, which applies the clip
    // itself.
    let Some(renderer) = renderer(GpuRenderOptions {
        background: Color::rgba(10, 20, 30, 255),
        ..GpuRenderOptions::default()
    }) else {
        return;
    };
    let mut renderer = renderer.with_asset_root(env!("CARGO_MANIFEST_DIR"));
    let count = 20;
    let mut scene = empty_scene(48, 48);
    scene.layers = vec![clipped_group(
        EvaluatedTransform {
            anchor: Point { x: 0.0, y: 0.0 },
            ..EvaluatedTransform::default()
        },
        Clip {
            x: 6.0,
            y: 8.0,
            width: 34.0,
            height: 30.0,
            corner_radius: 9.0,
        },
        vec![instances_layer(
            "checkers",
            image_particles(
                "tests/assets/checker.ppm",
                (0..count).map(|i| (2 + 2 * i) as f32).collect(),
                (0..count).map(|i| (3 + (i * 7) % 40) as f32).collect(),
                (0..count)
                    .flat_map(|i| [255, (i * 40) as u8, (i * 90) as u8, 128 + i as u8])
                    .collect(),
                None,
                None,
            ),
        )],
    )];
    assert_eq!(
        draw_runs(&mut renderer, &scene),
        [(DrawContent::Texture, 0..count as u32)]
    );
    let frame = renderer.render(&scene).unwrap();
    let expected = celesta_renderer::CpuRenderer::new(celesta_renderer::RenderOptions {
        background: celesta_renderer::Color::rgba(10, 20, 30, 255),
    })
    .with_asset_root(env!("CARGO_MANIFEST_DIR"))
    .render(&scene)
    .unwrap();
    assert!(max_channel_difference(&frame, &expected) <= 1);
    // The clip cuts particles: its corner is the background.
    assert_eq!(pixel_at(&frame, 6, 8), [10, 20, 30, 255]);
}

#[test]
fn empty_and_non_finite_instances_draw_nothing() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let empty = LayerContent::Instances {
        count: 0,
        shape: Box::new(InstanceShape::Circle),
        width: Some(4.0),
        height: Some(4.0),
        color: None,
        x: F32Column::from(Vec::new()),
        y: F32Column::from(Vec::new()),
        widths: None,
        heights: None,
        rotation: None,
        colors: None,
    };
    let mut scene = empty_scene(16, 16);
    scene.layers = vec![instances_layer("empty", empty)];
    assert!(renderer.prepare_draws(&scene).unwrap().steps.is_empty());

    let three = |middle_x: f32| LayerContent::Instances {
        count: 3,
        shape: Box::new(InstanceShape::Rect { corner_radius: 0.0 }),
        width: Some(4.0),
        height: Some(4.0),
        color: Some("#ffffff".to_owned()),
        x: F32Column::from(vec![3.0, middle_x, 13.0]),
        y: F32Column::from(vec![8.0, 8.0, 8.0]),
        widths: None,
        heights: None,
        rotation: None,
        colors: None,
    };
    let mut both = empty_scene(16, 16);
    both.layers = vec![instances_layer("nan", three(f32::NAN))];
    let frame = renderer.render(&both).unwrap();
    assert_eq!(pixel_at(&frame, 3, 8), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 8, 8), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&frame, 13, 8), [255, 255, 255, 255]);
}

fn image_particles(
    path: &str,
    x: Vec<f32>,
    y: Vec<f32>,
    colors: Vec<u8>,
    size: Option<f32>,
    rotation: Option<f32>,
) -> LayerContent {
    let count = x.len();
    LayerContent::Instances {
        count: count as u32,
        shape: Box::new(InstanceShape::Image {
            asset: ResolvedAsset {
                id: path.to_owned(),
                location: AssetLocation::File {
                    path: path.to_owned(),
                },
            },
        }),
        width: size.map(f64::from),
        height: size.map(f64::from),
        color: None,
        x: F32Column::from(x),
        y: F32Column::from(y),
        widths: None,
        heights: None,
        rotation: rotation.map(|degrees| F32Column::from(vec![degrees; count])),
        colors: Some(U8Column::from(colors)),
    }
}

/// A 4x4 opaque white image under `id`, decoded without reading a file.
fn white_sprite(renderer: &mut GpuRenderer, id: &str) {
    renderer.image_sources.insert_raster(
        id,
        image::RgbaImage::from_raw(4, 4, [255; 4].repeat(16)).unwrap(),
    );
}

#[test]
fn image_instances_multiply_their_colour() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    white_sprite(&mut renderer, "spark");
    let mut scene = empty_scene(16, 16);
    scene.layers = vec![instances_layer(
        "sparks",
        image_particles(
            "spark",
            vec![4.0, 12.0],
            vec![8.0, 8.0],
            vec![255, 0, 0, 255, 0, 0, 255, 128],
            None,
            None,
        ),
    )];
    let frame = renderer.render(&scene).unwrap();
    assert_eq!(pixel_at(&frame, 2, 6), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&frame, 5, 9), [255, 0, 0, 255]);
    let blue = pixel_at(&frame, 12, 8);
    assert!(
        blue[..2] == [0, 0] && blue[2].abs_diff(128) <= 1,
        "{blue:?}"
    );
    assert_eq!(pixel_at(&frame, 8, 8), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&frame, 6, 8), [0, 0, 0, 255]);
}

#[test]
fn image_instances_match_the_cpu_renderer() {
    let Some(renderer) = renderer(GpuRenderOptions {
        background: Color::rgba(10, 20, 30, 255),
        ..GpuRenderOptions::default()
    }) else {
        return;
    };
    let mut renderer = renderer.with_asset_root(env!("CARGO_MANIFEST_DIR"));
    let count = 20;
    let mut scene = empty_scene(48, 48);
    scene.layers = vec![instances_layer(
        "checkers",
        image_particles(
            "tests/assets/checker.ppm",
            (0..count).map(|i| (2 + 2 * i) as f32).collect(),
            (0..count).map(|i| (3 + (i * 7) % 40) as f32).collect(),
            (0..count)
                .flat_map(|i| [255, (i * 40) as u8, (i * 90) as u8, 128 + i as u8])
                .collect(),
            None,
            None,
        ),
    )];
    let frame = renderer.render(&scene).unwrap();
    let expected = celesta_renderer::CpuRenderer::new(celesta_renderer::RenderOptions {
        background: celesta_renderer::Color::rgba(10, 20, 30, 255),
    })
    .with_asset_root(env!("CARGO_MANIFEST_DIR"))
    .render(&scene)
    .unwrap();
    assert!(max_channel_difference(&frame, &expected) <= 1);
}

#[test]
fn image_instances_scale_and_rotate() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    white_sprite(&mut renderer, "spark");
    let mut scene = empty_scene(16, 16);
    scene.layers = vec![instances_layer(
        "turned",
        image_particles(
            "spark",
            vec![8.0],
            vec![8.0],
            vec![255; 4],
            Some(8.0),
            Some(90.0),
        ),
    )];
    let frame = renderer.render(&scene).unwrap();
    // Magnified and turned, the sprite is filtered: its edge pixels are
    // anti-aliased, its inside is solid, and it reaches no further.
    for (x, y) in [(5, 5), (10, 10), (5, 10), (10, 5), (8, 8)] {
        assert_eq!(pixel_at(&frame, x, y), [255, 255, 255, 255], "({x}, {y})");
    }
    for (x, y) in [(2, 8), (13, 8), (8, 2), (8, 13)] {
        assert_eq!(pixel_at(&frame, x, y), [0, 0, 0, 255], "({x}, {y})");
    }
    // Exactly as an `Image` layer of the particle's size draws it.
    let mut image = empty_scene(16, 16);
    image.layers = vec![Layer {
        transform: EvaluatedTransform {
            position: Point { x: 8.0, y: 8.0 },
            rotation: 90.0,
            anchor: Point { x: 0.5, y: 0.5 },
            ..EvaluatedTransform::default()
        },
        content: LayerContent::Image {
            asset: ResolvedAsset {
                id: "spark".to_owned(),
                location: AssetLocation::File {
                    path: "spark".to_owned(),
                },
            },
            width: Some(8.0),
            height: Some(8.0),
            fit: None,
            animation: None,
        },
        ..instances_layer(
            "image",
            LayerContent::Group {
                layers: Vec::new(),
                clip: None,
                mask: None,
                motion_blur: false,
            },
        )
    }];
    let expected = renderer.render(&image).unwrap();
    assert_eq!(frame.pixels(), expected.pixels());
}

/// The sprite textures the renderer holds, as (width, height, mip levels).
fn image_textures(renderer: &GpuRenderer) -> Vec<(u32, u32, u32)> {
    renderer
        .textures
        .iter()
        .filter(|(key, _)| key.starts_with("image\0"))
        .map(|(_, cached)| {
            let texture = &cached.texture;
            (
                texture.width,
                texture.height,
                texture._texture.mip_level_count(),
            )
        })
        .collect()
}

fn svg_sprite(svg: &str, width: Option<f32>) -> (tempfile::TempDir, LayerContent) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sprite.svg");
    std::fs::write(&path, svg).unwrap();
    let mut content = image_particles(
        path.to_str().unwrap(),
        vec![10.0, 30.0],
        vec![40.0, 40.0],
        vec![255; 8],
        None,
        None,
    );
    if let LayerContent::Instances { width: shared, .. } = &mut content {
        *shared = width.map(f64::from);
    }
    (dir, content)
}

const TALL_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="40"><rect width="10" height="40" fill="white"/></svg>"#;

#[test]
fn an_svg_sprite_rasterizes_once_for_its_largest_particle() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    // Twice (eight times) as wide as the SVG, so as much taller too:
    // rasterized at that scale on both axes, once, and reused by the next
    // frame.
    for (width, size) in [(20.0, (20, 80)), (80.0, (80, 320))] {
        let (_dir, content) = svg_sprite(TALL_SVG, Some(width));
        let mut scene = empty_scene(64, 128);
        scene.layers = vec![instances_layer("tall", content)];
        renderer.textures.clear();
        for _ in 0..2 {
            renderer.render(&scene).unwrap();
            let textures = image_textures(&renderer);
            assert_eq!(textures.len(), 1, "{textures:?}");
            assert_eq!((textures[0].0, textures[0].1), size, "{textures:?}");
        }
    }
}

#[test]
fn an_svg_sprite_has_mipmaps_for_smaller_particles() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let (_dir, content) = svg_sprite(TALL_SVG, None);
    let mut scene = empty_scene(64, 128);
    scene.layers = vec![instances_layer("tall", content)];
    renderer.render(&scene).unwrap();
    let textures = image_textures(&renderer);
    assert!(
        textures.iter().all(|&(_, _, levels)| levels > 1),
        "{textures:?}"
    );
}

#[test]
fn one_sprite_dimension_keeps_the_images_aspect_ratio() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    renderer.image_sources.insert_raster(
        "wide",
        image::RgbaImage::from_raw(4, 2, [255; 4].repeat(8)).unwrap(),
    );
    let mut content = image_particles("wide", vec![8.0], vec![8.0], vec![255; 4], None, None);
    if let LayerContent::Instances { width, .. } = &mut content {
        *width = Some(8.0);
    }
    let mut scene = empty_scene(16, 16);
    scene.layers = vec![instances_layer("wide", content)];
    let frame = renderer.render(&scene).unwrap();
    // 8 wide, so 4 tall (rows 6 to 9), magnified and so filtered: solid
    // inside, anti-aliased at its edges, nothing beyond.
    assert_eq!(pixel_at(&frame, 8, 7), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 8, 8), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 8, 3), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&frame, 8, 12), [0, 0, 0, 255]);
    // Exactly as `<Image width={8}>` draws it.
    let mut image = empty_scene(16, 16);
    image.layers = vec![Layer {
        transform: EvaluatedTransform {
            position: Point { x: 8.0, y: 8.0 },
            anchor: Point { x: 0.5, y: 0.5 },
            ..EvaluatedTransform::default()
        },
        content: LayerContent::Image {
            asset: ResolvedAsset {
                id: "wide".to_owned(),
                location: AssetLocation::File {
                    path: "wide".to_owned(),
                },
            },
            width: Some(8.0),
            height: None,
            fit: None,
            animation: None,
        },
        ..instances_layer(
            "image",
            LayerContent::Group {
                layers: Vec::new(),
                clip: None,
                mask: None,
                motion_blur: false,
            },
        )
    }];
    assert_eq!(frame.pixels(), renderer.render(&image).unwrap().pixels());
}

/// A frame pushes one `PreparedItem` per layer and copies it at least once
/// more; 100,000 layers make its size show in a frame's time.
#[test]
fn prepared_items_stay_small() {
    let size = std::mem::size_of::<PreparedItem>();
    assert!(size <= 160, "PreparedItem is {size} bytes");
}

#[test]
fn gpu_refuses_a_static_ref() {
    let Some(mut renderer) = black_renderer() else {
        return;
    };
    let mut scene = empty_scene(4, 4);
    scene.layers = vec![instances_layer("s", LayerContent::StaticRef { key: 3 })];
    let error = renderer.prepare_draws(&scene).err().unwrap();
    assert!(
        matches!(&error, GpuRenderError::UnsupportedContent { layer, content: "static reference" } if layer == "s"),
        "{error}"
    );
}

#[test]
fn records_one_hit_region_around_every_particle() {
    let Some(mut renderer) = renderer(GpuRenderOptions::default()) else {
        return;
    };
    renderer.set_record_hit_regions(true);
    let mut scene = empty_scene(100, 60);
    scene.layers = vec![instances_layer(
        "particles",
        LayerContent::Instances {
            count: 2,
            shape: Box::new(InstanceShape::Rect { corner_radius: 0.0 }),
            width: Some(10.0),
            height: Some(4.0),
            color: None,
            x: F32Column::from(vec![20.0, 70.0]),
            y: F32Column::from(vec![10.0, 40.0]),
            widths: None,
            heights: None,
            rotation: None,
            colors: None,
        },
    )];
    renderer.render(&scene).unwrap();
    let regions = renderer.hit_regions();
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].layer_id, "particles");
    // Particles are centred on their positions.
    assert_corners(
        &regions[0],
        [(15.0, 8.0), (75.0, 8.0), (75.0, 42.0), (15.0, 42.0)],
    );
}

/// `count` particles piled over a `size`-pixel square, most of them opaque
/// and big enough to hide what is under them: sides from 3 to 40 pixels,
/// every seventh translucent, and one that is not a number.
fn pile(shape: InstanceShape, count: usize, size: f32) -> LayerContent {
    let spread = |i: usize, step: usize| size * ((i * step % count) as f32 / count as f32);
    LayerContent::Instances {
        count: count as u32,
        shape: Box::new(shape),
        width: None,
        height: None,
        color: None,
        x: F32Column::from(
            (0..count)
                .map(|i| {
                    if i == 5 {
                        f32::NAN
                    } else {
                        spread(i, 37) + 0.3
                    }
                })
                .collect::<Vec<_>>(),
        ),
        y: F32Column::from((0..count).map(|i| spread(i, 101) + 0.7).collect::<Vec<_>>()),
        widths: Some(F32Column::from(
            (0..count)
                .map(|i| 3.0 + (i % 38) as f32)
                .collect::<Vec<_>>(),
        )),
        heights: Some(F32Column::from(
            (0..count)
                .map(|i| 3.5 + (i * 5 % 37) as f32)
                .collect::<Vec<_>>(),
        )),
        rotation: Some(F32Column::from(
            (0..count)
                .map(|i| (i % 24) as f32 * 15.0)
                .collect::<Vec<_>>(),
        )),
        colors: Some(U8Column::from(
            (0..count)
                .flat_map(|i| {
                    let alpha = if i % 7 == 0 { 150 } else { 255 };
                    [(i * 40) as u8, (i * 90) as u8, (i * 13) as u8 ^ 0xff, alpha]
                })
                .collect::<Vec<_>>(),
        )),
    }
}

/// How many runs of rects `scene` draws through a depth buffer.
fn occluded_runs(renderer: &mut GpuRenderer, scene: &Scene) -> usize {
    let draws = renderer.prepare_draws(scene).unwrap();
    draws
        .steps
        .iter()
        .filter(|step| matches!(step, GpuStep::Draw(draw) if draw.occluded))
        .count()
}

/// Whether `scene` has a run of rects drawn through a depth buffer.
fn has_occluded_run(renderer: &mut GpuRenderer, scene: &Scene) -> bool {
    occluded_runs(renderer, scene) > 0
}

/// Renders `scene` with and without the depth buffer that skips what its
/// opaque particles hide, and requires the same bytes.
fn assert_occlusion_keeps_pixels(renderer: &mut GpuRenderer, scene: &Scene) {
    assert!(renderer.occlusion, "the adapter draws occluded runs");
    assert!(
        has_occluded_run(renderer, scene),
        "the scene has a run to skip hidden pixels of"
    );
    let skipping = renderer.render(scene).unwrap().pixels().to_vec();
    renderer.occlusion = false;
    assert!(!has_occluded_run(renderer, scene));
    let painted = renderer.render(scene).unwrap().pixels().to_vec();
    renderer.occlusion = true;
    let differing = skipping
        .as_chunks::<4>()
        .0
        .iter()
        .zip(painted.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "{differing} pixels differ");
}

/// A renderer that draws occluded runs; `None` where there is no GPU or
/// the adapter does not draw them.
fn occluding_renderer() -> Option<TestRenderer> {
    let renderer = black_renderer()?;
    if !renderer.occlusion {
        eprintln!("skipping occlusion test: the adapter draws no occluded runs");
        return None;
    }
    Some(renderer)
}

/// A pile between a backdrop and a translucent layer over it.
fn pile_scene(shape: InstanceShape, parent: EvaluatedTransform) -> Scene {
    let mut scene = empty_scene(128, 128);
    scene.layers = vec![
        solid_rect("backdrop", 40.0, 70.0, 128.0, "#336699"),
        group(
            parent,
            vec![instances_layer("pile", pile(shape, 3_000, 120.0))],
        ),
        solid_rect("veil", 90.0, 50.0, 100.0, "#ffcc0080"),
    ];
    scene
}

fn top_left() -> EvaluatedTransform {
    EvaluatedTransform {
        anchor: Point { x: 0.0, y: 0.0 },
        ..EvaluatedTransform::default()
    }
}

#[test]
fn occluded_particles_draw_the_pixels_of_painters_order() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    for shape in [
        InstanceShape::Circle,
        InstanceShape::Rect { corner_radius: 0.0 },
        InstanceShape::Rect { corner_radius: 5.0 },
    ] {
        assert_occlusion_keeps_pixels(&mut renderer, &pile_scene(shape, top_left()));
    }
}

#[test]
fn occluded_particles_follow_a_stretched_turned_flipped_parent() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    for (scale, rotation) in [
        (Point { x: 1.7, y: 0.6 }, 0.0),
        (Point { x: 0.8, y: 1.3 }, 33.0),
        (Point { x: -1.2, y: 0.9 }, 200.0),
    ] {
        let parent = EvaluatedTransform {
            position: Point { x: 64.0, y: 64.0 },
            scale,
            rotation,
            anchor: Point { x: 0.0, y: 0.0 },
            ..EvaluatedTransform::default()
        };
        // Turned particles under a stretched parent are sheared.
        let mut scene = pile_scene(InstanceShape::Circle, parent);
        if let LayerContent::Group { layers, .. } = &mut scene.layers[1].content
            && let LayerContent::Instances { x, y, .. } = &mut layers[0].content
        {
            *x = F32Column::from(x.iter().map(|x| x - 60.0).collect::<Vec<_>>());
            *y = F32Column::from(y.iter().map(|y| y - 60.0).collect::<Vec<_>>());
        }
        assert_occlusion_keeps_pixels(&mut renderer, &scene);
    }
}

#[test]
fn occluded_particles_draw_onto_a_groups_canvas() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    // A blended layer composites the frame through canvases, and a faded
    // group draws its pile onto a canvas of its own, away from the scene's
    // corner.
    let mut scene = empty_scene(160, 160);
    let mut faded = blend_group(
        0.6,
        BlendMode::Normal,
        vec![instances_layer(
            "pile",
            pile(InstanceShape::Circle, 3_000, 90.0),
        )],
    );
    faded.transform.position = Point { x: 50.0, y: 40.0 };
    scene.layers = vec![
        solid_rect("backdrop", 80.0, 160.0, 160.0, "#224466"),
        instances_layer("root pile", pile(InstanceShape::Circle, 3_000, 150.0)),
        faded,
        blend_rect("screen", 20.0, 30.0, 90.0, "#80402080", BlendMode::Screen),
    ];
    // The root pile and the group's.
    assert_eq!(occluded_runs(&mut renderer, &scene), 2);
    assert_occlusion_keeps_pixels(&mut renderer, &scene);
}

/// The cores are drawn, and cover most of what the run does: without them
/// the frame would keep its pixels and only lose the time they save.
#[test]
fn the_cores_of_an_occluded_run_cover_most_of_it() {
    struct CoresOnly;
    impl Drop for CoresOnly {
        fn drop(&mut self) {
            crate::occlusion::CORES_ONLY.set(false);
        }
    }
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    let mut scene = empty_scene(128, 128);
    scene.layers = vec![instances_layer(
        "pile",
        pile(InstanceShape::Circle, 3_000, 120.0),
    )];
    assert!(has_occluded_run(&mut renderer, &scene));
    let drawn = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3] != [0, 0, 0])
            .count()
    };
    let whole = drawn(renderer.render(&scene).unwrap().pixels());
    let cores = {
        let _cores_only = CoresOnly;
        crate::occlusion::CORES_ONLY.set(true);
        drawn(renderer.render(&scene).unwrap().pixels())
    };
    assert!(whole > 128 * 128 / 2, "the pile covers {whole} pixels");
    assert!(
        cores * 10 >= whole * 8 && cores <= whole,
        "the cores cover {cores} of the run's {whole} pixels"
    );
}

/// Two runs on one canvas share its depth buffer, each in a pass of its
/// own, with translucent draws under, between and over them.
#[test]
fn two_occluded_runs_draw_around_translucent_layers() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    let mut scene = empty_scene(128, 128);
    scene.layers = vec![
        solid_rect("under", 40.0, 70.0, 128.0, "#33669980"),
        instances_layer("lower", pile(InstanceShape::Circle, 3_000, 60.0)),
        solid_rect("between", 60.0, 60.0, 110.0, "#ff000080"),
        instances_layer(
            "upper",
            pile(InstanceShape::Rect { corner_radius: 3.0 }, 3_000, 40.0),
        ),
        solid_rect("over", 90.0, 50.0, 100.0, "#ffcc0080"),
    ];
    assert_eq!(occluded_runs(&mut renderer, &scene), 2);
    assert_occlusion_keeps_pixels(&mut renderer, &scene);
    // Each layer is in the frame: without it the pixels differ.
    let whole = renderer.render(&scene).unwrap().pixels().to_vec();
    for dropped in 0..scene.layers.len() {
        let mut partial = scene.clone();
        partial.layers.remove(dropped);
        assert!(
            renderer.render(&partial).unwrap().pixels() != whole,
            "layer {dropped} changes nothing"
        );
    }
}

#[test]
fn few_or_small_or_translucent_particles_draw_without_a_depth_buffer() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    let scene = |content| {
        let mut scene = empty_scene(128, 128);
        scene.layers = vec![instances_layer("particles", content)];
        scene
    };
    // Too few to be worth a second pass.
    let few = pile(InstanceShape::Circle, 1_000, 120.0);
    assert!(!has_occluded_run(&mut renderer, &scene(few)));
    // Clipped: the quads of a run are shaded without their clips.
    let mut clipped = empty_scene(128, 128);
    clipped.layers = vec![clipped_by_nothing(vec![instances_layer(
        "clipped",
        pile(InstanceShape::Circle, 3_000, 120.0),
    )])];
    assert!(!has_occluded_run(&mut renderer, &clipped));
    // Too small to have cores.
    let mut small = pile(InstanceShape::Circle, 3_000, 120.0);
    if let LayerContent::Instances {
        widths, heights, ..
    } = &mut small
    {
        *widths = None;
        *heights = None;
    }
    if let LayerContent::Instances { width, height, .. } = &mut small {
        *width = Some(4.0);
        *height = Some(4.0);
    }
    assert!(!has_occluded_run(&mut renderer, &scene(small)));
    // Hiding nothing: every particle is translucent.
    let mut translucent = pile(InstanceShape::Circle, 3_000, 120.0);
    if let LayerContent::Instances { colors, .. } = &mut translucent {
        *colors = None;
    }
    if let LayerContent::Instances { color, .. } = &mut translucent {
        *color = Some("#ffffff80".to_owned());
    }
    assert!(!has_occluded_run(&mut renderer, &scene(translucent)));
    // And a layer that fades its particles hides nothing either.
    let faded = Layer {
        opacity: 0.5,
        ..instances_layer("faded", pile(InstanceShape::Circle, 3_000, 120.0))
    };
    let mut fading = empty_scene(128, 128);
    fading.layers = vec![faded];
    assert!(!has_occluded_run(&mut renderer, &fading));
}

/// The cores read their instances through the storage binding, so a run
/// that reaches past what it binds draws in painter's order.
#[test]
fn particles_past_the_storage_binding_draw_without_a_depth_buffer() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    let mut scene = empty_scene(128, 128);
    scene.layers = vec![instances_layer(
        "pile",
        pile(InstanceShape::Circle, 3_000, 120.0),
    )];
    let bound = renderer.render(&scene).unwrap().pixels().to_vec();
    assert!(has_occluded_run(&mut renderer, &scene));
    renderer.instance_values_limit = 2_000 * crate::draw::LAYER_INSTANCE_SIZE;
    assert!(!has_occluded_run(&mut renderer, &scene));
    assert_eq!(renderer.render(&scene).unwrap().pixels(), bound);
}

/// `scene` fitted into a `width` by `height` target, as a preview draws it.
fn render_fitted(renderer: &mut GpuRenderer, scene: &Scene, width: u32, height: u32) -> Vec<u8> {
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Celesta occlusion test target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let target = GpuRenderTarget {
        view: &view,
        format: wgpu::TextureFormat::Rgba8Unorm,
        width,
        height,
    };
    renderer.render_to_target(scene, target).unwrap();
    let layout = ReadbackLayout::new(width, height).unwrap();
    let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Celesta occlusion test readback"),
        size: layout.buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    renderer.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    renderer
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let mapped = buffer.slice(..).get_mapped_range().unwrap();
    layout.unpad(&mapped, width, height).unwrap().to_vec()
}

#[test]
fn occluded_particles_draw_through_a_fitted_preview_viewport() {
    let Some(mut renderer) = occluding_renderer() else {
        return;
    };
    // A 128x128 scene letterboxed into targets it is shrunk and enlarged
    // to fit: a target pixel is not a scene pixel in either.
    let scene = pile_scene(InstanceShape::Circle, top_left());
    let mut bare = scene.clone();
    bare.layers.remove(1);
    for (width, height) in [(96, 64), (300, 200)] {
        assert!(has_occluded_run(&mut renderer, &scene));
        let skipping = render_fitted(&mut renderer, &scene, width, height);
        renderer.occlusion = false;
        let painted = render_fitted(&mut renderer, &scene, width, height);
        renderer.occlusion = true;
        assert!(skipping == painted, "a {width}x{height} target differs");
        // The pile is drawn: the scene without it has other pixels.
        assert!(skipping != render_fitted(&mut renderer, &bare, width, height));
    }
}
