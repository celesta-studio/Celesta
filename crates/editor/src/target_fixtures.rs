//! Edit targets built by hand for tests, without resolving a source file.

use crate::element_edit::{ElementTargets, PropKey, Target};
use celesta_source_edit::{EditTarget, EditValue, ElementRef, LiteralForm, Span};
use std::path::PathBuf;

pub(crate) fn literal(value: f64) -> EditTarget {
    EditTarget::Literal {
        span: Span { start: 0, end: 1 },
        value: EditValue::Number(value),
        form: LiteralForm::Number,
    }
}

pub(crate) fn missing() -> EditTarget {
    EditTarget::Missing {
        insert_at: 0,
        default: None,
    }
}

/// Targets with `rows` (name, target), written on one element.
pub(crate) fn targets(rows: Vec<(&str, EditTarget)>) -> ElementTargets {
    let file = PathBuf::from("/project/scene.tsx");
    ElementTargets {
        file: file.clone(),
        files: vec![file.clone()],
        element: ElementRef {
            start: 0,
            end_of_attributes: 0,
            children: None,
        },
        targets: rows
            .into_iter()
            .map(|(name, target)| {
                (
                    PropKey::Prop(name.to_owned()),
                    Target {
                        file: file.clone(),
                        path: name.to_owned(),
                        target,
                        call_site: None,
                        inputs: Vec::new(),
                    },
                )
            })
            .collect(),
        table: None,
        component: None,
        enclosing: None,
        defaults: Vec::new(),
        lift_lock: None,
        outside: Vec::new(),
        one: None,
    }
}
