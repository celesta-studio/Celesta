use celesta_composition::{Easing, apply_easing};
use oxc_ast::ast::{ArrayExpression, CallExpression, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;
use serde::Deserialize as _;
use serde::de::value::{Error, StrDeserializer};

use crate::resolve::{Gather, Span, skip_trivia};
use crate::scope::Binding;
use crate::shape::{Shape, shape_of, span_of, string_of};
use crate::{Edit, EditTarget, EditValue, LiteralForm, LockReason, ResolveContext, apply};

/// Named curves accepted by React's `keyframes()` helper.
pub const KEYFRAME_EASINGS: &[&str] = &[
    "linear",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "ease-in-sine",
    "ease-out-sine",
    "ease-in-out-sine",
    "ease-in-quad",
    "ease-out-quad",
    "ease-in-out-quad",
    "ease-in-cubic",
    "ease-out-cubic",
    "ease-in-out-cubic",
    "ease-in-quart",
    "ease-out-quart",
    "ease-in-out-quart",
    "ease-in-quint",
    "ease-out-quint",
    "ease-in-out-quint",
    "ease-in-expo",
    "ease-out-expo",
    "ease-in-out-expo",
    "ease-in-circ",
    "ease-out-circ",
    "ease-in-out-circ",
    "ease-in-back",
    "ease-out-back",
    "ease-in-out-back",
    "ease-in-elastic",
    "ease-out-elastic",
    "ease-in-out-elastic",
    "ease-in-bounce",
    "ease-out-bounce",
    "ease-in-out-bounce",
    "whip",
];

/// A numeric key in the local clock of a React animation.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyframe {
    pub frame: f64,
    pub value: f64,
    pub easing: String,
}

/// A source-backed track, with its resolved local playhead if the clock is known.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeTrack {
    pub playhead: Option<f64>,
    pub value: f64,
    entries: Vec<Entry>,
}

/// A requested change to one track. Indices refer to its original source order.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeChange {
    Add,
    Update { index: usize, key: Keyframe },
    Delete { index: usize },
}

/// Why a keyframe change cannot be applied.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyframeError {
    #[error("Enter a finite frame and value")]
    NonFinite,
    #[error("Choose a named easing")]
    Easing,
    #[error("That frame already has a keyframe")]
    Occupied,
    #[error("An animation needs at least one keyframe")]
    LastKey,
    #[error("The animation’s local playhead is unknown")]
    UnknownClock,
    #[error("The source changed while editing")]
    SourceChanged,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    key: Keyframe,
    object: Span,
    first_property: u32,
    frame: Span,
    value: Span,
    easing: Option<Span>,
    easing_member: bool,
}

#[derive(Debug)]
pub(crate) struct Call {
    span: Span,
    frame: Option<String>,
    offset: f64,
    keys: Keys,
}

#[derive(Debug)]
enum Keys {
    Literal(Vec<Entry>),
    Binding(String),
}

fn number(expr: &Expression<'_>) -> Option<f64> {
    match shape_of(expr) {
        Shape::Number(_, n) if n.is_finite() => Some(n),
        _ => None,
    }
}

fn frame_hook(expr: &Expression<'_>) -> bool {
    matches!(expr.without_parentheses(), Expression::CallExpression(call)
        if call.arguments.is_empty() && !call.optional
            && matches!(call.callee.without_parentheses(), Expression::Identifier(id) if id.name == "useCurrentFrame"))
}

impl Call {
    pub(crate) fn has_literal_keys(&self) -> bool {
        matches!(self.keys, Keys::Literal(_))
    }

    pub(crate) fn read(call: &CallExpression<'_>) -> Option<Self> {
        if call.optional || call.arguments.len() != 2 {
            return None;
        }
        let input = call.arguments[0].as_expression()?.without_parentheses();
        let (input, offset) = match input {
            Expression::BinaryExpression(binary)
                if binary.operator == BinaryOperator::Subtraction =>
            {
                (binary.left.without_parentheses(), number(&binary.right)?)
            }
            _ => (input, 0.0),
        };
        let frame = match input {
            Expression::Identifier(id) => Some(id.name.to_string()),
            _ if frame_hook(input) => None,
            _ => return None,
        };
        let keys = match call.arguments[1].as_expression()?.without_parentheses() {
            Expression::ArrayExpression(array) => Keys::Literal(read_array(array)?),
            Expression::Identifier(id) => Keys::Binding(id.name.to_string()),
            _ => return None,
        };
        Some(Self {
            span: span_of(call.span),
            frame,
            offset,
            keys,
        })
    }

    pub(crate) fn resolve(
        &self,
        gather: &Gather<'_>,
        text: &str,
        ctx: &ResolveContext,
        checked: bool,
    ) -> EditTarget {
        let unsupported = || gather.lock_expression(text, self.span);
        if !checked || !gather.react_import("keyframes") || !gather.react_import("useCurrentFrame")
        {
            return unsupported();
        }
        if self.frame.as_ref().is_some_and(|name| {
            gather.scopes.declared_more_than_once(name)
                || !matches!(
                    gather.scopes.lookup(name),
                    Some(Binding::Const(Shape::Call(callee))) if callee == "useCurrentFrame"
                )
        }) {
            return unsupported();
        }
        let entries = match &self.keys {
            Keys::Literal(entries) => entries,
            Keys::Binding(name) => {
                if gather.scopes.declared_more_than_once(name) {
                    return unsupported();
                }
                let Some(Binding::Const(Shape::KeyframeArray(_, entries))) =
                    gather.scopes.lookup(name)
                else {
                    return unsupported();
                };
                let uses = gather.scopes.uses(name);
                if uses > 1 {
                    return EditTarget::Locked(LockReason::SharedBinding {
                        name: name.clone(),
                        uses,
                    });
                }
                entries
            }
        };
        if entries.iter().any(|entry| entry.easing_member) && !gather.react_import("Easings") {
            return unsupported();
        }
        let Some(value) = ctx
            .received
            .as_ref()
            .and_then(EditValue::as_number)
            .filter(|v| v.is_finite())
        else {
            return EditTarget::Locked(LockReason::OverriddenByParent);
        };
        let mut candidates = ctx
            .candidate_frames
            .iter()
            .map(|frame| frame - self.offset)
            .filter(|frame| frame.is_finite())
            .filter(|&frame| {
                sample(entries, frame)
                    .is_none_or(|sample| (sample - value).abs() <= crate::resolve::TOLERANCE)
            });
        let Some(first) = candidates.next() else {
            return EditTarget::Locked(if ctx.candidate_frames.is_empty() {
                LockReason::FrameUncertain
            } else {
                LockReason::OverriddenByParent
            });
        };
        EditTarget::Locked(LockReason::Animated(KeyframeTrack {
            playhead: candidates.all(|frame| frame == first).then_some(first),
            value,
            entries: entries.clone(),
        }))
    }
}

pub(crate) fn read_array(array: &ArrayExpression<'_>) -> Option<Vec<Entry>> {
    let entries = array.elements.iter().map(|item| {
        let Expression::ObjectExpression(object) = item.as_expression()?.without_parentheses() else {
            return None;
        };
        let (mut frame, mut value, mut easing) = (None, None, None);
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
            if property.computed || property.shorthand {
                return None;
            }
            let span = span_of(property.value.span());
            let name = property.key.static_name()?;
            match () {
                _ if name == "frame" && frame.is_none() => frame = Some((span, number(&property.value)?)),
                _ if name == "value" && value.is_none() => value = Some((span, number(&property.value)?)),
                _ if name == "easing" && easing.is_none() => {
                    let (name, member) = match property.value.without_parentheses() {
                        Expression::StringLiteral(string) => (string_of(string)?.0, false),
                        Expression::StaticMemberExpression(member)
                            if matches!(member.object.without_parentheses(), Expression::Identifier(id) if id.name == "Easings") =>
                        {
                            let name = member.property.name.chars().flat_map(|c| {
                                [c.is_ascii_uppercase().then_some('-'), Some(c.to_ascii_lowercase())].into_iter().flatten()
                            }).collect();
                            (name, true)
                        }
                        _ => return None,
                    };
                    if !KEYFRAME_EASINGS.contains(&name.as_str()) {
                        return None;
                    }
                    easing = Some((span, name, member));
                }
                _ => return None,
            }
        }
        let (frame_span, frame) = frame?;
        let (value_span, value) = value?;
        let (easing_span, easing, easing_member) = easing.map_or_else(
            || (None, "linear".to_owned(), false), |(span, name, member)| (Some(span), name, member));
        Some(Entry {
            key: Keyframe { frame, value, easing },
            object: span_of(item.span()),
            first_property: object.properties.first()?.span().start,
            frame: frame_span,
            value: value_span,
            easing: easing_span,
            easing_member,
        })
    }).collect::<Option<Vec<_>>>()?;
    (!entries.is_empty()
        && entries
            .windows(2)
            .all(|pair| pair[0].key.frame <= pair[1].key.frame)
        && entries
            .windows(3)
            .all(|triple| triple[0].key.frame != triple[2].key.frame))
    .then_some(entries)
}

fn sample(entries: &[Entry], frame: f64) -> Option<f64> {
    let next = entries.partition_point(|entry| entry.key.frame <= frame);
    if next == 0 {
        return entries.first().map(|entry| entry.key.value);
    }
    let from = &entries[next - 1].key;
    let Some(to) = entries.get(next).map(|entry| &entry.key) else {
        return Some(from.value);
    };
    if frame == from.frame || from.value == to.value {
        Some(from.value)
    } else {
        let easing = Easing::deserialize(StrDeserializer::<Error>::new(&to.easing)).ok()?;
        let progress = (frame - from.frame) / (to.frame - from.frame);
        let eased = apply_easing(progress, easing);
        Some(if eased == 0.0 {
            from.value
        } else {
            from.value + (to.value - from.value) * eased
        })
    }
}

impl KeyframeTrack {
    /// Keys in the order written, including both sides of an existing cut.
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &Keyframe> {
        self.entries.iter().map(|entry| &entry.key)
    }

    /// Plans byte edits against the same text used to resolve the track.
    ///
    /// # Errors
    /// Rejects invalid numbers, unknown easings, collisions, and removing the final key.
    pub fn edits(&self, text: &str, change: KeyframeChange) -> Result<Vec<Edit>, KeyframeError> {
        match change {
            KeyframeChange::Add => {
                let frame = self.playhead.ok_or(KeyframeError::UnknownClock)?;
                if !frame.is_finite() || !self.value.is_finite() {
                    return Err(KeyframeError::NonFinite);
                }
                if self.keys().any(|key| key.frame == frame) {
                    return Err(KeyframeError::Occupied);
                }
                let key = format!("{{ frame: {frame}, value: {} }}", self.value);
                let next = self
                    .entries
                    .partition_point(|entry| entry.key.frame < frame);
                let anchor = self
                    .entries
                    .get(next)
                    .or_else(|| self.entries.last())
                    .ok_or(KeyframeError::SourceChanged)?
                    .object;
                let start = text
                    .get(..anchor.start as usize)
                    .ok_or(KeyframeError::SourceChanged)?;
                let line = start.rsplit('\n').next().unwrap_or_default();
                let sep = if !start.is_empty() && line.trim().is_empty() {
                    format!("\n{line}")
                } else {
                    " ".to_owned()
                };
                if next < self.entries.len() {
                    Ok(vec![splice(
                        anchor.start,
                        anchor.start,
                        format!("{key},{sep}"),
                    )])
                } else {
                    Ok(vec![splice(anchor.end, anchor.end, format!(",{sep}{key}"))])
                }
            }
            KeyframeChange::Delete { index } => {
                let entry = self
                    .entries
                    .get(index)
                    .ok_or(KeyframeError::SourceChanged)?;
                if self.entries.len() == 1 {
                    return Err(KeyframeError::LastKey);
                }
                let comma = |at: u32| {
                    let at = skip_trivia(text, at as usize);
                    text.as_bytes()
                        .get(at)
                        .is_some_and(|byte| *byte == b',')
                        .then_some(at as u32)
                };
                let following = comma(entry.object.end);
                if let Some(line) = keyframe_lines(text, entry.object, following) {
                    return Ok(vec![Edit::Remove {
                        start: line.start,
                        end: line.end,
                    }]);
                }
                let separator = following
                    .or_else(|| {
                        index
                            .checked_sub(1)
                            .and_then(|i| comma(self.entries[i].object.end))
                    })
                    .ok_or(KeyframeError::SourceChanged)?;
                Ok(vec![
                    Edit::Remove {
                        start: entry.object.start,
                        end: entry.object.end,
                    },
                    Edit::Remove {
                        start: separator,
                        end: separator + 1,
                    },
                ])
            }
            KeyframeChange::Update { index, key } => self.update(text, index, key),
        }
    }

    fn update(&self, text: &str, index: usize, key: Keyframe) -> Result<Vec<Edit>, KeyframeError> {
        let entry = self
            .entries
            .get(index)
            .ok_or(KeyframeError::SourceChanged)?;
        if !key.frame.is_finite() || !key.value.is_finite() {
            return Err(KeyframeError::NonFinite);
        }
        if !KEYFRAME_EASINGS.contains(&key.easing.as_str()) {
            return Err(KeyframeError::Easing);
        }
        let mut edits = Vec::new();
        for (new, previous, span) in [
            (key.frame, entry.key.frame, entry.frame),
            (key.value, entry.key.value, entry.value),
        ] {
            if new != previous {
                edits.push(splice(span.start, span.end, new.to_string()));
            }
        }
        if key.easing != entry.key.easing {
            let value = EditValue::String(key.easing.clone());
            if let Some(span) = entry.easing {
                let quote = text
                    .as_bytes()
                    .get(span.start as usize)
                    .copied()
                    .filter(|byte| *byte == b'\'')
                    .map_or('"', char::from);
                edits.push(Edit::Replace {
                    start: span.start,
                    end: span.end,
                    value,
                    form: LiteralForm::ContainerQuoted(quote),
                });
            } else {
                // Insert at the first property, also valid when the object already has a trailing comma.
                let at = entry.first_property;
                edits.push(splice(
                    at,
                    at,
                    format!("easing: {}, ", crate::expression(&value)),
                ));
            }
        }
        if key.frame == entry.key.frame {
            return Ok(edits);
        }
        if self.keys().any(|other| other.frame == key.frame) {
            return Err(KeyframeError::Occupied);
        }
        let dest = self
            .entries
            .partition_point(|other| other.key.frame < key.frame)
            - usize::from(entry.key.frame < key.frame);
        if dest == index {
            return Ok(edits);
        }
        let edited = apply(text, &edits).map_err(|_| KeyframeError::SourceChanged)?;
        let delta = edited.len() as isize - text.len() as isize;
        let new_end = entry
            .object
            .end
            .checked_add_signed(i32::try_from(delta).map_err(|_| KeyframeError::SourceChanged)?)
            .ok_or(KeyframeError::SourceChanged)?;
        let written = read_span(&edited, entry.object.start, new_end)?;
        (index.min(dest)..=index.max(dest))
            .map(|slot| {
                let span = self.entries[slot].object;
                let from = if slot == dest {
                    written
                } else {
                    let original =
                        self.entries[if index < dest { slot + 1 } else { slot - 1 }].object;
                    read_span(text, original.start, original.end)?
                };
                Ok(splice(span.start, span.end, from.to_owned()))
            })
            .collect()
    }
}

fn read_span(text: &str, start: u32, end: u32) -> Result<&str, KeyframeError> {
    text.get(start as usize..end as usize)
        .ok_or(KeyframeError::SourceChanged)
}

fn keyframe_lines(text: &str, object: Span, comma: Option<u32>) -> Option<Span> {
    let before = text.get(..object.start as usize)?;
    let after = text.get(object.end as usize..)?;
    let indent = before.rsplit('\n').next()?;
    let newline = after.find('\n')?;
    let separator = if comma.is_some() { "," } else { "" };
    if !indent.trim().is_empty() || after[..newline].trim() != separator {
        return None;
    }
    Some(Span {
        start: object.start - u32::try_from(indent.len()).ok()?,
        end: object.end + u32::try_from(newline + 1).ok()?,
    })
}

fn splice(start: u32, end: u32, text: String) -> Edit {
    Edit::Splice { start, end, text }
}
