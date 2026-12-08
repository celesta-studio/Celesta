//! Inspector controls and recorded source writes for numeric React keyframes.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use celesta_react_bridge::{
    ElementKind, LayerSourceReport, OccurrenceIndex, PrimitivePropertyTable, SourcePos,
    TimingWindow,
};
use celesta_source_edit::{
    EditTarget, EditValue, ElementRef, KEYFRAME_EASINGS, Keyframe, KeyframeChange, KeyframeTrack,
    LockReason, ResolveContext, resolve,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Context, Window, div};

use crate::edit_history::Texts;
use crate::element_edit::{
    CommitError, ElementTargets, PropKey, Resolved, Target, apply_checked, inner_target,
    keyframe_timeline_frame, resolve_targets,
};
use crate::inspector::InspectorRow;
use crate::occurrences::OccurrenceState;
use crate::scope::{Scope, ScopeState};
use crate::view::EditorView;

#[derive(Clone, Debug, PartialEq)]
struct TrackEdit {
    layer: String,
    scope: Option<Scope>,
    file: PathBuf,
    element: ElementRef,
    path: String,
    positive_size: bool,
    context: ResolveContext,
    track: KeyframeTrack,
    passed: Option<PassedTrack>,
}

#[derive(Clone, Debug, PartialEq)]
struct PassedTrack {
    key: PropKey,
    element_file: PathBuf,
    report: LayerSourceReport,
    table: Option<PrimitivePropertyTable>,
    target: Target,
    call_name: String,
}

pub(crate) fn animated_track(target: &EditTarget) -> Option<&KeyframeTrack> {
    match inner_target(target) {
        EditTarget::Locked(LockReason::Animated(track)) => Some(track),
        _ => None,
    }
}

fn owns_instance(index: &OccurrenceIndex, report: &LayerSourceReport, site: &SourcePos) -> bool {
    let Some((_, selected)) = index.instance_for(report) else {
        return false;
    };
    let Some(at) = selected.chain.iter().position(|source| source == site) else {
        return false;
    };
    // Counting the selected layer alone misses copies that render a different layer.
    let Some(root) = report
        .chain
        .iter()
        .take_while(|source| SourcePos::from(*source) != *site)
        .filter(|source| source.kind == ElementKind::Primitive)
        .map(SourcePos::from)
        .last()
    else {
        return false;
    };
    let through = &selected.chain[at..];
    index.elements.iter().any(|element| {
        element.element == root
            && element
                .instances
                .iter()
                .any(|instance| instance.chain.ends_with(through))
    }) && index.elements.iter().all(|element| {
        element.instances.iter().all(|instance| {
            instance
                .chain
                .iter()
                .position(|source| source == site)
                .is_none_or(|at| {
                    &instance.chain[at..] == through
                        && instance.chain[..at].contains(&root)
                        && (element.element != root || instance.max_per_frame == 1)
                })
        })
    })
}

fn keyframe_jump_clock(playhead: Option<f64>, windows: &[TimingWindow]) -> Option<f64> {
    playhead.filter(|_| !windows.iter().any(|window| window.remapped))
}

impl TrackEdit {
    fn from_target(
        layer: String,
        scope: Option<Scope>,
        targets: &ElementTargets,
        report: LayerSourceReport,
        key: &PropKey,
    ) -> Option<Self> {
        let target = targets.entry(key)?;
        let track = animated_track(&target.target)?;
        let positive_size = matches!(target.path.as_str(), "width" | "height")
            && report
                .chain
                .first()
                .is_some_and(|source| matches!(source.name.as_str(), "Image" | "Video"));
        let context = ResolveContext {
            primitive: true,
            component_props: false,
            candidate_frames: if report.candidate_frames.is_empty() {
                vec![report.local_frame]
            } else {
                report.candidate_frames.clone()
            },
            received: Some(EditValue::Number(track.value)),
            render_count: report.render_count,
        };
        let passed = if matches!(target.target, EditTarget::PassThrough { .. }) {
            let component = targets.component.as_ref()?;
            if target.call_site.as_ref() != Some(&component.call_site) {
                return None;
            }
            Some(PassedTrack {
                key: key.clone(),
                element_file: targets.file.clone(),
                report,
                table: targets.table.clone(),
                target: target.clone(),
                call_name: component.name.clone(),
            })
        } else {
            None
        };
        Some(Self {
            layer,
            scope,
            file: target.file.clone(),
            element: targets.element,
            path: target.path.clone(),
            positive_size,
            context,
            track: track.clone(),
            passed,
        })
    }

    fn validate_value(&self, value: f64) -> Result<(), String> {
        if self.positive_size && value <= 0.0 {
            return Err(format!(
                "{} must be positive",
                crate::element_rows::row_label(&self.path)
            ));
        }
        Ok(())
    }

    fn write(&self, texts: &Texts, change: KeyframeChange) -> Result<String, String> {
        if let KeyframeChange::Update { key, .. } = &change {
            self.validate_value(key.value)?;
        }
        let stale = || CommitError::SourceChanged.to_string();
        let text = texts.get(&self.file).ok_or_else(stale)?;
        if let Some(passed) = &self.passed {
            let fresh = resolve_targets(
                |path| texts.get(path).cloned().ok_or_else(stale),
                &passed.report,
                passed.table.as_ref(),
            )
            .map_err(|_| stale())?;
            if fresh.element != self.element
                || fresh.entry(&passed.key) != Some(&passed.target)
                || fresh.component.as_ref().map(|call| &call.name) != Some(&passed.call_name)
            {
                return Err(stale());
            }
        } else {
            let fresh = resolve(text, &self.element, &self.path, &self.context);
            if animated_track(&fresh) != Some(&self.track) {
                return Err(stale());
            }
        }
        let edits = self
            .track
            .edits(text, change)
            .map_err(|error| error.to_string())?;
        apply_checked(&self.file, text, &edits).map_err(|error| error.to_string())
    }
}

impl EditorView {
    fn keyframe_edit(&self, key: &PropKey) -> Result<TrackEdit, String> {
        let waiting = || "Wait for the source to finish loading".to_owned();
        if self.playing {
            return Err("Pause playback to edit keyframes".to_owned());
        }
        if self.edit_history.is_busy() {
            return Err("Saving…".to_owned());
        }
        let layer = self.selected_layer.clone().ok_or_else(waiting)?;
        let (unscoped, report) = self.targets_under(None).ok_or_else(waiting)?;
        if let Some(target) = unscoped.entry(key)
            && matches!(target.target, EditTarget::PassThrough { .. })
            && animated_track(&target.target).is_some()
        {
            let site = target.call_site.as_ref().ok_or_else(waiting)?;
            let Some((_, OccurrenceState::Ready(index))) = self
                .occurrences
                .as_ref()
                .filter(|(generation, _)| *generation == self.react_reload_generation)
            else {
                return Err("Wait for the scene scan to confirm this call is used once".to_owned());
            };
            if !owns_instance(index, &report, site) {
                return Err("This component call may affect more than one instance".to_owned());
            }
            return TrackEdit::from_target(layer, None, unscoped, report, key).ok_or_else(waiting);
        }
        let context = self.scope_context().ok_or_else(waiting)?;
        let scope = match &context.state {
            ScopeState::NotShared => None,
            ScopeState::Unknown { note } => return Err(note.clone()),
            ScopeState::Options(_)
                if self.effective_scope(&context.state) == Some(Scope::Shared) =>
            {
                Some(Scope::Shared)
            }
            ScopeState::Options(_) => {
                return Err("Choose Shared value to edit these keyframes".to_owned());
            }
        };
        let (targets, report) = self.targets_under(scope).ok_or_else(waiting)?;
        TrackEdit::from_target(layer, scope, targets, report, key)
            .ok_or_else(|| "These keyframes are not editable here".to_owned())
    }

    fn write_keyframes(
        &mut self,
        key: &PropKey,
        edit: &TrackEdit,
        change: KeyframeChange,
        cx: &mut Context<Self>,
    ) {
        let layer = self.selected_layer.clone();
        let current = self.keyframe_edit(key);
        if current.as_ref() != Ok(edit) {
            let error = current
                .err()
                .unwrap_or_else(|| CommitError::SourceChanged.to_string());
            self.element_edit.set_error(layer.as_deref(), Some(error));
            cx.notify();
            return;
        }
        let edit = edit.clone();
        self.element_edit.set_error(layer.as_deref(), None);
        let mut paths = vec![edit.file.clone()];
        if let Some(passed) = &edit.passed
            && passed.element_file != edit.file
        {
            paths.push(passed.element_file.clone());
        }
        self.record_own_writes(
            paths,
            move |texts| {
                let written = edit.write(texts, change)?;
                Ok(vec![(edit.file, written)])
            },
            move |this, result, _| this.element_edit.set_error(layer.as_deref(), result.err()),
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn keyframe_rows(
        &self,
        key: &PropKey,
        id: &str,
        label: String,
        track: &KeyframeTrack,
        resolved: &Resolved,
        current: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editable = self.keyframe_edit(key);
        let blocked = editable.as_ref().err().map(String::as_str);
        let add_blocked = blocked.or_else(|| match track.playhead {
            None => Some("Can’t tell which frame this animation reads"),
            Some(frame) if track.keys().any(|key| key.frame == frame) => {
                Some("There is already a keyframe at the playhead")
            }
            _ => None,
        });
        let add = Button::new(format!("keyframe-add-{id}"))
            .label("Add at playhead")
            .ghost()
            .small()
            .disabled(add_blocked.is_some())
            .on_click({
                let key = key.clone();
                cx.listener(move |this, _, _, cx| {
                    if let Ok(edit) = this.keyframe_edit(&key) {
                        this.write_keyframes(&key, &edit, KeyframeChange::Add, cx);
                    }
                })
            });
        let note = |text: &str| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text.to_owned())
        };
        let count = track.keys().len();
        let summary = if count == 1 {
            "1 keyframe".to_owned()
        } else {
            format!("{count} keyframes")
        };
        let mut header = InspectorRow::new(format!("keyframes-{id}"), label.clone()).value(
            h_flex()
                .flex_wrap()
                .gap_1()
                .child(note(&summary))
                .child(add),
        );
        if let Some(message) = add_blocked {
            header = header.sub_line(note(message));
        } else if editable.as_ref().is_ok_and(|edit| edit.passed.is_some()) {
            header = header.sub_line(note("Writes this component call only"));
        }
        let jump_clock = current
            .then(|| keyframe_jump_clock(track.playhead, &resolved.report.windows))
            .flatten();
        let mut previous = None;
        let rows = track
            .keys()
            .enumerate()
            .map(|(index, frame)| {
                let cut = usize::from(previous.replace(frame.frame) == Some(frame.frame));
                let key_id = format!("{id}-{}-{cut}", frame.frame);
                let timeline = jump_clock
                    .map(|at| keyframe_timeline_frame(frame.frame, resolved.timeline_frame, at));
                let frame_text = format!("Frame {}", frame.frame);
                let edit = Button::new(format!("keyframe-edit-{key_id}"))
                    .label("Edit")
                    .accessibility_label(format!("Edit {label} keyframe at frame {}", frame.frame))
                    .ghost()
                    .small()
                    .disabled(blocked.is_some())
                    .on_click({
                        let property = key.clone();
                        let label = label.clone();
                        cx.listener(move |this, _, window, cx| {
                            this.open_keyframe_dialog(&property, &label, index, window, cx)
                        })
                    });
                let mut values = h_flex()
                    .flex_wrap()
                    .gap_1()
                    .child(note(&format!("{} · {}", frame.value, frame.easing)))
                    .child(edit);
                if let Some(timeline) = timeline {
                    values = values.child(
                        Button::new(format!("keyframe-jump-{key_id}"))
                            .label("Go to")
                            .accessibility_label(format!("Go to timeline frame {timeline}"))
                            .tooltip(format!("Go to timeline frame {timeline}"))
                            .ghost()
                            .small()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.go_to_frame(timeline, cx)),
                            ),
                    );
                }
                InspectorRow::new(format!("keyframe-{key_id}"), frame_text)
                    .indented(true)
                    .value(values)
            })
            .collect::<Vec<_>>();
        v_flex().child(header).children(rows).into_any_element()
    }

    fn open_keyframe_dialog(
        &mut self,
        property: &PropKey,
        label: &str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(edit) = self.keyframe_edit(property) else {
            return;
        };
        let Some(key) = edit.track.keys().nth(index) else {
            return;
        };
        let field = |value: f64, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                input.set_value(value.to_string(), window, cx);
                input
            })
        };
        let frame = field(key.frame, window, cx);
        let value = field(key.value, window, cx);
        let selected = KEYFRAME_EASINGS.iter().position(|name| *name == key.easing);
        let options: Vec<String> = KEYFRAME_EASINGS
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let easing =
            cx.new(|cx| SelectState::new(options, selected.map(IndexPath::new), window, cx));
        let title = format!("Edit {label} keyframe");
        let property = property.clone();
        let view = cx.entity().downgrade();
        let error = Rc::new(RefCell::new(None::<String>));
        let can_delete = edit.track.keys().len() > 1;
        window.open_dialog(cx, move |dialog, _, cx| {
            let form =
                v_flex()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_1()
                            .child("Local frame")
                            .child(Input::new(&frame).aria_label("Local frame")),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child("Value")
                            .child(Input::new(&value).aria_label("Value")),
                    )
                    .child(v_flex().gap_1().child("Easing into this keyframe").child(
                        Select::new(&easing).accessibility_label("Easing into this keyframe"),
                    ))
                    .children(error.borrow().as_ref().map(|message| {
                        div()
                            .text_sm()
                            .text_color(cx.theme().danger)
                            .child(message.clone())
                    }));
            let update = {
                let (frame, value, easing) = (frame.clone(), value.clone(), easing.clone());
                let (edit, property, view, error) =
                    (edit.clone(), property.clone(), view.clone(), error.clone());
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let key = frame
                        .read(cx)
                        .value()
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .zip(value.read(cx).value().trim().parse::<f64>().ok())
                        .filter(|(frame, value)| frame.is_finite() && value.is_finite())
                        .zip(easing.read(cx).selected_value().cloned());
                    let Some(((frame, value), easing)) = key else {
                        *error.borrow_mut() =
                            Some("Enter a finite frame and value, and choose an easing".to_owned());
                        window.refresh();
                        return false;
                    };
                    if let Err(message) = edit.validate_value(value) {
                        *error.borrow_mut() = Some(message);
                        window.refresh();
                        return false;
                    }
                    if edit
                        .track
                        .keys()
                        .nth(index)
                        .is_some_and(|key| key.frame != frame)
                        && edit.track.keys().any(|key| key.frame == frame)
                    {
                        *error.borrow_mut() = Some("That frame already has a keyframe".to_owned());
                        window.refresh();
                        return false;
                    }
                    let change = KeyframeChange::Update {
                        index,
                        key: Keyframe {
                            frame,
                            value,
                            easing,
                        },
                    };
                    view.update(cx, |this, cx| {
                        this.write_keyframes(&property, &edit, change, cx)
                    })
                    .ok();
                    true
                }
            };
            let delete = {
                let (edit, property, view) = (edit.clone(), property.clone(), view.clone());
                Button::new("keyframe-delete")
                    .label("Delete keyframe")
                    .danger()
                    .disabled(!can_delete)
                    .when(!can_delete, |button| {
                        button.tooltip("An animation needs at least one keyframe")
                    })
                    .on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| {
                            this.write_keyframes(
                                &property,
                                &edit,
                                KeyframeChange::Delete { index },
                                cx,
                            );
                        })
                        .ok();
                        window.close_dialog(cx);
                    })
            };
            dialog
                .title(title.clone())
                .child(form)
                .footer(
                    DialogFooter::new()
                        .child(delete)
                        .child(
                            DialogClose::new()
                                .child(Button::new("keyframe-cancel").label("Cancel").outline()),
                        )
                        .child(
                            DialogAction::new()
                                .child(Button::new("keyframe-save").label("Save").primary()),
                        ),
                )
                .on_ok(update)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use celesta_react_bridge::{
        ElementOccurrences, InstanceOccurrences, LayerSource, ReceivedProps,
    };
    use celesta_source_edit::element_at;

    const CARD: &str = "export const Card = ({ left }) => <Rect x={left} />;";
    const SCENE: &str = r#"import { Card } from "./card";
import { keyframes, useCurrentFrame } from "@celesta.studio/react";
export const Scene = () => <>
  <Card left={keyframes(useCurrentFrame(), [{ frame: 0, value: 9 }])} />
  <Card left={keyframes(useCurrentFrame(), [{ frame: 0, value: 3 }, { frame: 8, value: 11 }])} />
</>;"#;

    fn card_report() -> LayerSourceReport {
        LayerSourceReport {
            chain: vec![
                LayerSource {
                    name: "Rect".to_owned(),
                    file: "card.tsx".into(),
                    line: 1,
                    column: u32::try_from(CARD.find('<').unwrap() + 1).unwrap(),
                    kind: ElementKind::Primitive,
                    layer_id: Some("rect".to_owned()),
                },
                LayerSource {
                    name: "Card".to_owned(),
                    file: "scene.tsx".into(),
                    line: 5,
                    column: 3,
                    kind: ElementKind::Component,
                    layer_id: Some("rect".to_owned()),
                },
            ],
            local_frame: 4.0,
            candidate_frames: vec![4.0],
            props: ReceivedProps {
                x: Some(7.0),
                ..ReceivedProps::default()
            },
            render_count: 2,
            windows: Vec::new(),
            span: None,
        }
    }

    #[test]
    fn a_passed_track_writes_only_the_selected_call_and_rechecks_the_forwarding() {
        let report = card_report();
        let call = report.chain[1].file.clone();
        let mut texts = Texts::from([
            (report.chain[0].file.clone(), CARD.to_owned()),
            (call.clone(), SCENE.to_owned()),
        ]);
        let targets = resolve_targets(|path| Ok(texts[path].clone()), &report, None).unwrap();
        let key = PropKey::Prop("x".to_owned());
        let edit = TrackEdit::from_target("rect".to_owned(), None, &targets, report, &key).unwrap();
        assert_eq!(edit.file, call);
        assert_eq!(edit.track.playhead, Some(4.0));
        assert_eq!(
            edit.write(&texts, KeyframeChange::Add).unwrap(),
            SCENE.replace("value: 3 },", "value: 3 }, { frame: 4, value: 7 },")
        );
        assert_eq!(
            edit.write(
                &texts,
                KeyframeChange::Update {
                    index: 1,
                    key: Keyframe {
                        frame: 7.0,
                        value: 12.0,
                        easing: "ease-in".to_owned(),
                    },
                },
            )
            .unwrap(),
            SCENE.replace(
                "frame: 8, value: 11",
                "easing: \"ease-in\", frame: 7, value: 12"
            )
        );
        assert_eq!(
            edit.write(&texts, KeyframeChange::Delete { index: 1 })
                .unwrap(),
            SCENE.replace(", { frame: 8, value: 11 }", " ")
        );
        texts.insert(call.clone(), SCENE.replace("value: 3", "value: 4"));
        assert_eq!(
            edit.write(&texts, KeyframeChange::Add),
            Err(CommitError::SourceChanged.to_string())
        );
        texts.insert(call.clone(), SCENE.replace("<Card left", "<Tile left"));
        assert_eq!(
            edit.write(&texts, KeyframeChange::Add),
            Err(CommitError::SourceChanged.to_string())
        );
        texts.insert(call, SCENE.to_owned());
        texts.insert("card.tsx".into(), CARD.replace("x={left}", "x={7}"));
        assert_eq!(
            edit.write(&texts, KeyframeChange::Add),
            Err(CommitError::SourceChanged.to_string())
        );
    }

    #[test]
    fn another_call_is_independent_but_reusing_the_selected_call_is_not() {
        let report = card_report();
        let chain = report.chain.iter().map(SourcePos::from).collect::<Vec<_>>();
        let (element, site) = (chain[0].clone(), chain[1].clone());
        let mut sibling = site.clone();
        sibling.line -= 1;
        let selected = InstanceOccurrences {
            chain,
            ranges: vec![(0, 20)],
            max_per_frame: 1,
            wrappers: Vec::new(),
        };
        let mut index = OccurrenceIndex {
            elements: vec![ElementOccurrences {
                element: element.clone(),
                instances: vec![
                    selected.clone(),
                    InstanceOccurrences {
                        chain: vec![element, sibling.clone()],
                        ..selected.clone()
                    },
                ],
            }],
        };
        assert!(owns_instance(&index, &report, &site));
        index.elements[0].instances[0].max_per_frame = 2;
        assert!(!owns_instance(&index, &report, &site));
        index.elements[0].instances[0].max_per_frame = 1;
        let mut shared = selected.clone();
        shared.chain.push(sibling);
        index.elements[0].instances.push(shared);
        assert!(!owns_instance(&index, &report, &site));
        index.elements[0].instances.pop();
        let mut other_root = selected.chain[0].clone();
        other_root.line += 1;
        index.elements.push(ElementOccurrences {
            element: other_root.clone(),
            instances: vec![InstanceOccurrences {
                chain: vec![other_root, site.clone()],
                ..selected
            }],
        });
        assert!(!owns_instance(&index, &report, &site));
    }

    #[test]
    fn keyframe_jumps_require_an_unremapped_clock() {
        let window = TimingWindow {
            kind: "Sequence".to_owned(),
            from: 20.0,
            to: 60.0,
            source: None,
            remapped: false,
        };
        assert_eq!(
            keyframe_jump_clock(Some(8.0), std::slice::from_ref(&window)),
            Some(8.0)
        );
        let freeze = TimingWindow {
            kind: "FreezeFrame".to_owned(),
            remapped: true,
            ..window
        };
        assert_eq!(keyframe_jump_clock(Some(8.0), &[freeze]), None);
    }

    #[test]
    fn an_inspector_keyframe_edit_writes_only_to_the_current_track() {
        let text = r#"import { keyframes, useCurrentFrame } from "@celesta.studio/react";
const Scene = () => <Rect x={keyframes(useCurrentFrame(), [{ frame: 0, value: 3 }])} />;"#;
        let element = element_at(text, 2, 21).unwrap();
        let context = ResolveContext {
            primitive: true,
            component_props: false,
            candidate_frames: vec![12.0],
            received: Some(EditValue::Number(3.0)),
            render_count: 1,
        };
        let EditTarget::Locked(LockReason::Animated(track)) =
            resolve(text, &element, "x", &context)
        else {
            panic!("expected the layer's numeric track")
        };
        let edit = TrackEdit {
            layer: "rect".to_owned(),
            scope: None,
            file: "scene.tsx".into(),
            element,
            path: "x".to_owned(),
            positive_size: false,
            context,
            track,
            passed: None,
        };
        let texts = Texts::from([(edit.file.clone(), text.to_owned())]);
        assert_eq!(
            edit.write(&texts, KeyframeChange::Add).unwrap(),
            text.replace("value: 3 }]", "value: 3 }, { frame: 12, value: 3 }]")
        );
        let externally_edited = text.replace("frame: 0", "frame: 1");
        assert_eq!(
            edit.write(
                &Texts::from([(edit.file.clone(), externally_edited)]),
                KeyframeChange::Add
            ),
            Err(CommitError::SourceChanged.to_string())
        );
    }

    #[test]
    fn media_size_keyframes_reject_nonpositive_values() {
        let text = r#"import { keyframes, useCurrentFrame } from "@celesta.studio/react";
const Scene = () => <Video width={keyframes(useCurrentFrame(), [{ frame: 0, value: 3 }])} />;"#;
        let element = element_at(text, 2, 21).unwrap();
        let context = ResolveContext {
            primitive: true,
            component_props: false,
            candidate_frames: vec![0.0],
            received: Some(EditValue::Number(3.0)),
            render_count: 1,
        };
        let EditTarget::Locked(LockReason::Animated(track)) =
            resolve(text, &element, "width", &context)
        else {
            panic!("expected a width track");
        };
        let edit = TrackEdit {
            layer: "video".to_owned(),
            scope: None,
            file: "scene.tsx".into(),
            element,
            path: "width".to_owned(),
            positive_size: true,
            context,
            track,
            passed: None,
        };
        let texts = Texts::from([(edit.file.clone(), text.to_owned())]);
        let update = |value| KeyframeChange::Update {
            index: 0,
            key: Keyframe {
                frame: 0.0,
                value,
                easing: "linear".to_owned(),
            },
        };
        assert_eq!(
            edit.write(&texts, update(0.0)),
            Err("Width must be positive".to_owned())
        );
        assert!(edit.write(&texts, update(1.0)).is_ok());
    }
}
