use celesta_composition::{EvaluatedTransform, Layer, LayerContent, Paint, Point};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(crate) struct RectRun(Vec<usize>, usize, Vec<Rect>);

#[derive(Deserialize)]
struct Rect(String, f64, f64, f64, f64, f64, String);

impl From<Rect> for Layer {
    fn from(Rect(id, x, y, width, height, corner_radius, color): Rect) -> Self {
        Self {
            id,
            transform: EvaluatedTransform {
                position: Point { x, y },
                ..EvaluatedTransform::default()
            },
            opacity: 1.0,
            blend_mode: Default::default(),
            effects: Default::default(),
            content: LayerContent::Rect {
                width,
                height,
                corner_radius,
                fill: Some(Paint::Solid { color }),
                stroke: None,
            },
        }
    }
}

pub(crate) fn unpack_rects(
    layers: &mut Vec<Layer>,
    runs: Vec<RectRun>,
) -> Result<(), &'static str> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for RectRun(path, start, rects) in runs {
        groups.entry(path).or_default().push((start, rects));
    }
    // Each path indexes the retained tree, so reinsert descendants first.
    for (path, runs) in groups.into_iter().rev() {
        let mut group = &mut *layers;
        for index in path {
            match group.get_mut(index).map(|layer| &mut layer.content) {
                Some(LayerContent::Group { layers, .. }) => group = layers,
                _ => return Err("invalid packed rect group path"),
            }
        }
        let mut retained = std::mem::take(group).into_iter();
        group.reserve(retained.len() + runs.iter().map(|(_, rects)| rects.len()).sum::<usize>());
        for (start, rects) in runs {
            if start < group.len() || start - group.len() > retained.len() {
                return Err("invalid packed rect run offset");
            }
            group.extend(retained.by_ref().take(start - group.len()));
            group.extend(rects.into_iter().map(Layer::from));
        }
        group.extend(retained);
    }
    Ok(())
}
