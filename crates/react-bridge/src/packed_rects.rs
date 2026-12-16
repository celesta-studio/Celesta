use celesta_composition::{EvaluatedTransform, Layer, LayerContent, Paint, Point};
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Deserialize)]
pub(crate) struct RectRun(
    Vec<usize>,
    usize,
    #[serde(deserialize_with = "rect_layers")] Vec<Layer>,
);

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

fn rect_layers<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Layer>, D::Error> {
    struct RectLayers;

    impl<'de> Visitor<'de> for RectLayers {
        type Value = Vec<Layer>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a sequence")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<Self::Value, A::Error> {
            let mut layers = Vec::new();
            while let Some(rect) = rows.next_element::<Rect>()? {
                layers.push(Layer::from(rect));
            }
            Ok(layers)
        }
    }

    deserializer.deserialize_seq(RectLayers)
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
    for (path, mut runs) in groups.into_iter().rev() {
        let mut group = &mut *layers;
        for index in path {
            match group.get_mut(index).map(|layer| &mut layer.content) {
                Some(LayerContent::Group { layers, .. }) => group = layers,
                _ => return Err("invalid packed rect group path"),
            }
        }
        if group.is_empty() && runs.len() == 1 && runs[0].0 == 0 {
            *group = std::mem::take(&mut runs[0].1);
            continue;
        }
        let mut retained = std::mem::take(group).into_iter();
        group.reserve(retained.len() + runs.iter().map(|(_, rects)| rects.len()).sum::<usize>());
        for (start, rects) in runs {
            if start < group.len() || start - group.len() > retained.len() {
                return Err("invalid packed rect run offset");
            }
            group.extend(retained.by_ref().take(start - group.len()));
            group.extend(rects);
        }
        group.extend(retained);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_a_whole_group_and_inserts_runs_around_retained_layers() {
        let mut layers = serde_json::from_str(
            r#"[{"id":"group","transform":{},"content":{"type":"group","layers":[]}}]"#,
        )
        .unwrap();
        let runs = serde_json::from_str(
            r##"[[[],0,[["before",1,2,3,4,5,"#ffffff"]]],[[0],0,[["child",6,7,8,9,1,"#abcdef"]]],[[],2,[["after",0,0,1,2,0,"#000000"]]]]"##,
        )
        .unwrap();
        unpack_rects(&mut layers, runs).unwrap();
        assert_eq!(
            layers
                .iter()
                .map(|layer| layer.id.as_str())
                .collect::<Vec<_>>(),
            ["before", "group", "after"]
        );
        let LayerContent::Group {
            layers: children, ..
        } = &layers[1].content
        else {
            panic!("expected the retained group");
        };
        assert_eq!(children[0].id, "child");
        assert_eq!(children[0].transform.position, Point { x: 6.0, y: 7.0 });
        assert_eq!(
            children[0].content,
            LayerContent::Rect {
                width: 8.0,
                height: 9.0,
                corner_radius: 1.0,
                fill: Some(Paint::Solid {
                    color: "#abcdef".to_owned()
                }),
                stroke: None,
            }
        );
    }

    #[test]
    fn rejects_invalid_rows_paths_and_offsets() {
        assert!(serde_json::from_str::<RectRun>(r#"[[],0,[["short",0,0]]]"#).is_err());
        for (input, error) in [
            (r#"[[[0],0,[]]]"#, "invalid packed rect group path"),
            (r#"[[[],1,[]]]"#, "invalid packed rect run offset"),
        ] {
            let runs = serde_json::from_str(input).unwrap();
            assert_eq!(unpack_rects(&mut Vec::new(), runs), Err(error));
        }
        let mut empty = Vec::new();
        unpack_rects(&mut empty, serde_json::from_str("[[[],0,[]]]").unwrap()).unwrap();
        assert!(empty.is_empty());
    }
}
