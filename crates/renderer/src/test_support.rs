//! Helpers shared by the tests that draw solid rects into a 40x40 scene.

use crate::renderer::CpuRenderer;
use crate::types::RgbaFrame;
use celesta_composition::{
    BlendMode, EvaluatedTransform, Layer, LayerContent, Paint, Point, Rational, Scene, Time,
};

fn scene(layers: Vec<Layer>) -> Scene {
    Scene {
        width: 40,
        height: 40,
        frame_rate: Rational::new(30, 1),
        time: Time::ZERO,
        fonts: Vec::new(),
        layers,
        shaders: Vec::new(),
    }
}

/// A rect with its top-left corner at `(x, y)` in its parent.
pub(crate) fn rect(x: f64, y: f64, width: f64, height: f64, color: &str) -> Layer {
    Layer {
        id: format!("rect-{x}-{y}"),
        transform: EvaluatedTransform {
            position: Point { x, y },
            anchor: Point { x: 0.0, y: 0.0 },
            ..EvaluatedTransform::default()
        },
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        effects: Default::default(),
        content: LayerContent::Rect {
            width,
            height,
            fill: Some(Paint::Solid {
                color: color.to_owned(),
            }),
            stroke: None,
            corner_radius: 0.0,
        },
    }
}

pub(crate) fn render(layers: Vec<Layer>) -> RgbaFrame {
    CpuRenderer::default().render(&scene(layers)).unwrap()
}

pub(crate) fn pixel(frame: &RgbaFrame, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * frame.width() + x) * 4) as usize;
    frame.pixels()[offset..offset + 4].try_into().unwrap()
}

pub(crate) fn assert_close(actual: [u8; 4], expected: [u8; 4]) {
    let close = actual.iter().zip(expected).all(|(a, e)| a.abs_diff(e) <= 1);
    assert!(close, "{actual:?} is not within 1 of {expected:?}");
}
