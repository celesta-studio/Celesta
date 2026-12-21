use crate::DEFAULT_REACT_AUDIO_SAMPLE_RATE;
use crate::control::{ExportCancellation, ExportProgress, GraphicsInfo};
use crate::encode::{ExportSession, TIMING_VARIABLE, readback_for};
use crate::error::ExportError;
use crate::exporter::{Exporter, stage_beside};
use crate::project::{ProjectLayers, project_fonts, project_frame};
use crate::quality::{self, SceneFindings, SceneLint};
use crate::range::ExportWindow;
use crate::react::ReactVideoRequest;
use crate::react_entry::AudioPrefetch;
use celesta_composition::{Rational, Time, TimeError};
use celesta_evaluator::Evaluator;
use celesta_gpu_renderer::{Color, GpuRenderOptions, GpuRenderer, NoticeLevel};
use celesta_media::{MediaBackend, VideoEncoderOpened};
use celesta_project::Project;
use celesta_react_bridge::{
    FrameEvaluation, NondeterministicCalls, ReactBridge, ReactBridgeError, RuntimeStop,
};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::sync::{Condvar, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

impl Exporter {
    /// Renders `window`'s frames of `project` with `renderer` and encodes
    /// each through `session`, calling `after_frame` once each frame is
    /// submitted (the project's mix is polled there). If the mix fails, stop
    /// without draining the renderer; the caller reports the audio error.
    #[expect(
        clippy::too_many_arguments,
        reason = "the render loop takes the window, renderer, session, cancellation, progress, and audio callbacks as independent inputs"
    )]
    pub(crate) fn render_video(
        &self,
        project: &Project,
        window: ExportWindow,
        renderer: &mut GpuRenderer,
        session: &mut ExportSession,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
        audio_failed: impl Fn() -> bool,
        after_frame: &mut dyn FnMut(&mut ExportSession) -> Result<(), ExportError>,
    ) -> Result<(), ExportError> {
        let ExportWindow {
            start_frame,
            frames: frame_count,
            ..
        } = window;
        let frame_rate = project.settings.frame_rate;
        session
            .set_first_frame(u64::try_from(start_frame).map_err(|_| ExportError::TimelineTooLong)?);
        let mut reported_warnings = ReportedWarnings::default();
        let evaluator = Evaluator::new(project).map_err(ExportError::Evaluation)?;
        let first = u64::try_from(start_frame).map_err(|_| ExportError::TimelineTooLong)?;
        quality::report(
            quality::within(quality::short_items(project), (first, first + frame_count)),
            progress,
        );
        let mut lint = SceneLint::for_export(frame_rate, !renderer.is_software());
        for frame_index in 0..frame_count {
            ensure_not_cancelled(cancellation)?;
            if audio_failed() {
                return Ok(());
            }
            progress(ExportProgress::Rendering {
                frame: frame_index + 1,
                total: frame_count,
            });
            let frame_index = i64::try_from(frame_index)
                .ok()
                .and_then(|offset: i64| offset.checked_add(start_frame))
                .ok_or(ExportError::TimelineTooLong)?;
            let at_frame = |error: ExportError| error.at_frame(frame_index as u64);
            let time = Time::frames(frame_index, frame_rate)
                .map_err(ExportError::Time)
                .map_err(at_frame)?;
            let scene = evaluator
                .scene_at(time)
                .map_err(ExportError::Evaluation)
                .map_err(at_frame)?;
            lint.observe(frame_index as u64, &scene);
            // `submit` keeps a few frames in flight on the GPU rather than
            // blocking on this frame's readback immediately, so the wait
            // (when there is one) overlaps with evaluating and encoding
            // other frames instead of stalling every frame. A failure is
            // this frame's: preparing its scene is what fails.
            if let Some(frame) = renderer
                .submit(&scene)
                .map_err(ExportError::Render)
                .map_err(at_frame)?
            {
                session.encode_frame(frame)?;
            }
            report_render_warnings(renderer, &mut reported_warnings, progress);
            after_frame(session)?;
        }
        if !audio_failed() {
            for frame in renderer.drain().map_err(ExportError::Render)? {
                session.encode_frame(frame)?;
            }
            quality::report(lint.finish(), progress);
        }
        Ok(())
    }

    /// Renders a React entry's frames with `renderer` and encodes each
    /// through `session`.
    pub(crate) fn render_react_video(
        &self,
        request: ReactVideoRequest<'_>,
        session: &mut ExportSession,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
    ) -> Result<(NondeterministicCalls, Duration), ExportError> {
        let ReactVideoRequest {
            bridge,
            spawn_worker,
            metadata,
            start_frame,
            frame_count,
            project,
            asset_root,
            output_path,
            staged,
            audio: react_audio,
            audio_prefetch,
            subtitles: react_subtitles,
        } = request;
        session.set_first_frame(start_frame);

        let project_evaluator = project
            .map(|(project, _)| Evaluator::new(project))
            .transpose()
            .map_err(ExportError::Evaluation)?;
        let project_fonts = project_evaluator
            .as_ref()
            .zip(project)
            .map(|(evaluator, (_, root))| project_fonts(evaluator, root))
            .transpose()
            .map_err(ExportError::Evaluation)?
            .unwrap_or_default();

        // Asks Node for a frame, after evaluating the project layers its
        // entry embeds. Each worker owns its bridge's protocol and caches.
        let max_workers = self
            .options
            .react_workers
            .map_or_else(
                || {
                    default_react_workers(
                        thread::available_parallelism().map_or(1, |cpus| cpus.get()),
                    )
                },
                |count| count.get(),
            )
            .min(usize::try_from(frame_count).unwrap_or(usize::MAX))
            .max(1);
        let submit = |bridge: &mut ReactBridge, offset: u64, hardware| -> Result<(), ExportError> {
            let frame_index =
                i64::try_from(start_frame + offset).map_err(|_| ExportError::TimelineTooLong)?;
            let at_frame = |error: ExportError| error.at_frame(start_frame + offset);
            let time = Time::frames(frame_index, metadata.frame_rate)
                .map_err(ExportError::Time)
                .map_err(at_frame)?;
            let project_frame = project_evaluator
                .as_ref()
                .zip(project)
                .map(|(evaluator, (project, root))| project_frame(evaluator, project, root, time))
                .transpose()
                .map_err(ExportError::Evaluation)
                .map_err(at_frame)?;
            let project_frame = project_frame.as_ref().map(ProjectLayers::as_frame);
            let submit_frame = if hardware {
                ReactBridge::submit_video_frame
            } else {
                ReactBridge::submit_frame
            };
            submit_frame(bridge, time, project_frame)
                .map_err(ExportError::React)
                .map_err(at_frame)
        };

        let frames = FrameWindow::default();
        let runtime = cancellation.runtime();
        thread::scope(|scope| {
            let shutdown = WorkerShutdown {
                frames: &frames,
                runtime: &runtime,
            };
            let (sender, receiver) = mpsc::channel::<WorkerMessage>();
            let start_worker = |primary: Option<ReactBridge>, hardware| {
                let sender = WorkerSender(sender.clone());
                let frames = &frames;
                let runtime = &runtime;
                let submit = &submit;
                thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let bridge = primary.map_or_else(spawn_worker, Ok).and_then(|bridge| {
                            let actual = bridge.metadata();
                            if (
                                actual.width,
                                actual.height,
                                actual.frame_rate,
                                actual.duration_in_frames,
                            ) != (
                                metadata.width,
                                metadata.height,
                                metadata.frame_rate,
                                metadata.duration_in_frames,
                            ) || actual.composition_id != metadata.composition_id
                                || actual.chapters != metadata.chapters
                            {
                                return Err(ExportError::React(ReactBridgeError::EntryFailed(
                                    "React workers loaded different composition metadata".into(),
                                )));
                            }
                            Ok(bridge)
                        });
                        match bridge {
                            Ok(bridge) => evaluate_react_frames(
                                bridge,
                                frames,
                                start_frame,
                                hardware,
                                |bridge, offset| submit(bridge, offset, hardware),
                                &sender.0,
                            ),
                            Err(error) => {
                                if !runtime.is_stopped() {
                                    let _ = sender.0.send(WorkerMessage::Failed(error));
                                }
                                NondeterministicCalls::default()
                            }
                        }
                    })
                    .map_err(|source| ExportError::Io {
                        operation: "start a React frame worker",
                        source,
                    })
            };
            let mut handles = Vec::new();
            let mut workers = 1;
            let result = (|| {
                let mut started = Ok(());
                let mut renderer = self.export_renderer_with_adapter(
                    asset_root,
                    metadata.frame_rate,
                    cancellation,
                    progress,
                    |software| {
                        if !software && self.options.react_workers.is_some() {
                            started = (1..max_workers).try_for_each(|_| {
                                handles.push(start_worker(None, true)?);
                                Ok(())
                            });
                            workers = max_workers;
                        }
                    },
                )?;
                started?;
                let hardware = !renderer.is_software();
                let file = staged.insert(stage_beside(output_path)?);
                open_video_output(
                    session,
                    &mut renderer,
                    metadata.width,
                    metadata.height,
                    metadata.frame_rate,
                    file.path(),
                )?;
                let open_warnings = session.take_video_open_warnings();
                if !open_warnings.is_empty() {
                    progress(ExportProgress::Output(session.output_plan()));
                }
                for warning in open_warnings {
                    progress(ExportProgress::Warning(warning));
                }
                let render_started = Instant::now();
                let timing = std::env::var_os(TIMING_VARIABLE).is_some_and(|value| value == "1");
                handles.push(start_worker(Some(bridge), hardware)?);
                if hardware && session.encodes_audio() {
                    let sample_rate = project
                        .map_or(DEFAULT_REACT_AUDIO_SAMPLE_RATE, |(project, _)| {
                            project.settings.sample_rate
                        });
                    *audio_prefetch = AudioPrefetch::start(self.media(), cancellation, sample_rate);
                }
                let mut reported_warnings = ReportedWarnings::default();
                let mut lint = SceneLint::for_export(metadata.frame_rate, hardware);
                let mut pending = BTreeMap::new();
                let mut demand = ReactDemand::default();
                let mut sample_started = Instant::now();
                frames.advance(0, workers, frame_count);
                for offset in 0..frame_count {
                    ensure_not_cancelled(cancellation)?;
                    progress(ExportProgress::Rendering {
                        frame: offset + 1,
                        total: frame_count,
                    });
                    let waiting = Instant::now();
                    let evaluation = loop {
                        if let Some(evaluation) = pending.remove(&offset) {
                            break evaluation;
                        }
                        match receiver.recv().expect("the scoped workers have a sender") {
                            WorkerMessage::Frame(index, evaluation) if index == offset => {
                                break evaluation;
                            }
                            WorkerMessage::Frame(index, evaluation) => {
                                pending.insert(index, evaluation);
                            }
                            WorkerMessage::Failed(error) => return Err(error),
                            // Joining the scope resumes the worker panic.
                            WorkerMessage::Panicked => return Ok(None),
                        }
                    };
                    let waited = waiting.elapsed();
                    let (evaluation, findings) = evaluation?;
                    let FrameEvaluation {
                        mut scene,
                        audio,
                        subtitles,
                        ..
                    } = evaluation;
                    if let Some(prefetch) = audio_prefetch {
                        prefetch.offer(asset_root, &audio);
                    }
                    react_audio.extend(audio);
                    react_subtitles.extend(subtitles);
                    scene.fonts.extend(project_fonts.iter().cloned());
                    if let Some(findings) = findings {
                        lint.record_frame(start_frame + offset, findings);
                    } else {
                        lint.observe(start_frame + offset, &scene);
                    }
                    if let Some(frame) = renderer
                        .submit(&scene)
                        .map_err(ExportError::Render)
                        .map_err(|error| error.at_frame(start_frame + offset))?
                    {
                        session.encode_frame(frame)?;
                    }
                    report_render_warnings(&renderer, &mut reported_warnings, progress);
                    if hardware
                        && self.options.react_workers.is_none()
                        && workers < max_workers
                        && offset != 0
                        && demand.add(waited, sample_started.elapsed())
                        && frame_count - offset > max_workers as u64
                    {
                        if timing {
                            eprintln!(
                                "celesta: timing: React workers scaling from {workers} to {max_workers} after frame offset {offset}"
                            );
                        }
                        for _ in workers..max_workers {
                            handles.push(start_worker(None, true)?);
                        }
                        workers = max_workers;
                    }
                    sample_started = Instant::now();
                    frames.advance(offset + 1, workers, frame_count);
                }
                for frame in renderer.drain().map_err(ExportError::Render)? {
                    session.encode_frame(frame)?;
                }
                if timing {
                    eprintln!("celesta: timing: React workers used: {workers}");
                }
                Ok(Some((lint.finish(), render_started.elapsed())))
            })();
            drop(shutdown);
            let finished = result?;
            let mut calls = NondeterministicCalls::default();
            for handle in handles {
                calls.merge(match handle.join() {
                    Ok(calls) => calls,
                    Err(panic) => std::panic::resume_unwind(panic),
                });
            }
            for message in receiver.try_iter() {
                if let WorkerMessage::Failed(error) = message {
                    return Err(error);
                }
            }
            let (lint, elapsed) = finished.expect("the scope re-raised the worker panic");
            quality::report(lint, progress);
            Ok((calls, elapsed))
        })
    }
}

struct FrameWindow {
    offsets: Mutex<Option<Range<u64>>>,
    available: Condvar,
}

impl Default for FrameWindow {
    fn default() -> Self {
        Self {
            offsets: Mutex::new(Some(0..0)),
            available: Condvar::new(),
        }
    }
}

impl FrameWindow {
    // Bound all outstanding work (including results waiting to be reordered)
    // to two frames per worker: one being decoded and one in flight in Node.
    fn advance(&self, consumed: u64, workers: usize, count: u64) {
        let mut offsets = self.offsets.lock().expect("frame window");
        offsets.as_mut().expect("open frame window").end = consumed
            .saturating_add((workers as u64).saturating_mul(2))
            .min(count);
        self.available.notify_all();
    }

    fn take(&self, wait: bool) -> Option<u64> {
        let mut offsets = self.offsets.lock().expect("frame window");
        if wait {
            offsets = self
                .available
                .wait_while(offsets, |offsets| {
                    offsets.as_ref().is_some_and(Range::is_empty)
                })
                .expect("frame window");
        }
        offsets.as_mut()?.next()
    }

    fn close(&self) {
        *self.offsets.lock().expect("frame window") = None;
        self.available.notify_all();
    }
}

struct WorkerShutdown<'a> {
    frames: &'a FrameWindow,
    runtime: &'a RuntimeStop,
}

impl Drop for WorkerShutdown<'_> {
    fn drop(&mut self) {
        self.frames.close();
        self.runtime.stop();
    }
}

type ReactFrame = (FrameEvaluation, Option<SceneFindings>);

enum WorkerMessage {
    Frame(u64, Result<ReactFrame, ExportError>),
    Failed(ExportError),
    Panicked,
}

struct WorkerSender(mpsc::Sender<WorkerMessage>);

impl Drop for WorkerSender {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = self.0.send(WorkerMessage::Panicked);
        }
    }
}

fn default_react_workers(cpus: usize) -> usize {
    cpus.saturating_sub(2).clamp(1, 6)
}

#[derive(Default)]
struct ReactDemand {
    frames: usize,
    starved_frames: usize,
    waiting: Duration,
}

impl ReactDemand {
    fn add(&mut self, waited: Duration, elapsed: Duration) -> bool {
        self.frames += 1;
        self.starved_frames += usize::from(waited > elapsed / 4);
        self.waiting += waited;
        if self.frames < 4 {
            return false;
        }
        let starved = self.starved_frames >= 3 && self.waiting >= Duration::from_millis(100);
        *self = Self::default();
        starved
    }
}

#[cfg(test)]
mod react_worker_tests {
    use super::{Duration, FrameWindow, ReactDemand, default_react_workers};

    #[test]
    fn default_pool_leaves_cpus_for_rendering_and_caps_workers() {
        assert_eq!(
            (1..=8).map(default_react_workers).collect::<Vec<_>>(),
            [1, 1, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(default_react_workers(32), 6);
    }

    #[test]
    fn frame_jobs_are_limited_by_consumption_not_by_which_worker_is_ready() {
        let frames = FrameWindow::default();
        frames.advance(0, 2, 5);
        for offset in 0..4 {
            assert_eq!(frames.take(false), Some(offset));
        }
        assert_eq!(frames.take(false), None);
        frames.advance(1, 2, 5);
        assert_eq!(frames.take(false), Some(4));
        frames.close();
        assert_eq!(frames.take(true), None);
    }

    #[test]
    fn scale_only_when_waiting_for_react_dominates_rendering() {
        let mut demand = ReactDemand::default();
        let elapsed = Duration::from_millis(100);
        for _ in 0..4 {
            assert!(!demand.add(Duration::from_millis(20), elapsed));
        }
        for _ in 0..3 {
            assert!(!demand.add(Duration::from_millis(75), elapsed));
        }
        assert!(demand.add(Duration::from_millis(75), elapsed));
    }

    #[test]
    fn sustained_wait_below_half_the_interval_triggers_scaling() {
        let mut demand = ReactDemand::default();
        let waited = Duration::from_millis(45);
        let elapsed = Duration::from_millis(100);
        for _ in 0..3 {
            assert!(!demand.add(waited, elapsed));
        }
        assert!(demand.add(waited, elapsed));
    }

    #[test]
    fn one_cold_frame_does_not_trigger_scaling() {
        let mut demand = ReactDemand::default();
        for _ in 0..3 {
            assert!(!demand.add(Duration::from_millis(1), Duration::from_millis(5)));
        }
        assert!(!demand.add(Duration::from_millis(500), Duration::from_millis(505)));
    }
}

fn evaluate_react_frames(
    mut bridge: ReactBridge,
    frames: &FrameWindow,
    start_frame: u64,
    hardware: bool,
    submit: impl Fn(&mut ReactBridge, u64) -> Result<(), ExportError>,
    sender: &mpsc::Sender<WorkerMessage>,
) -> NondeterministicCalls {
    let mut next = None;
    while let Some((offset, submitted)) = next.take().or_else(|| {
        frames
            .take(true)
            .map(|offset| (offset, submit(&mut bridge, offset)))
    }) {
        let at_frame =
            |error: ReactBridgeError| ExportError::React(error).at_frame(start_frame + offset);
        let evaluation = submitted.and_then(|()| {
            let frame = bridge.receive_frame().map_err(at_frame)?;
            // Node evaluates this worker's next frame while Rust decodes and
            // lints the current one. A failed submission belongs to that next frame.
            next = frames
                .take(false)
                .map(|offset| (offset, submit(&mut bridge, offset)));
            let evaluation = bridge.decode_frame(frame).map_err(at_frame)?;
            let findings = hardware.then(|| SceneFindings::for_gpu_export(&evaluation.scene));
            Ok((evaluation, findings))
        });
        let failed = evaluation.is_err();
        if sender
            .send(WorkerMessage::Frame(offset, evaluation))
            .is_err()
            || failed
        {
            break;
        }
    }
    bridge.nondeterministic_calls().clone()
}

/// Fails when `output` exists and is not to be replaced.
pub(crate) fn validate_output(output: &Path, overwrite: bool) -> Result<(), ExportError> {
    if !overwrite && output.exists() {
        return Err(ExportError::OutputExists(output.to_owned()));
    }
    Ok(())
}

impl Exporter {
    /// The renderer an export draws its frames with, at the options' render
    /// quality, on their driver, with their plugins, whose processes (and
    /// its video decoder's) `cancellation` kills. It clears to the default
    /// opaque background and reads back RGBA8 until [`open_video_output`]
    /// (or, for stills, [`configure_renderer`]) sets what the encoder takes.
    pub(crate) fn export_renderer(
        &self,
        asset_root: &Path,
        frame_rate: Rational,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
    ) -> Result<GpuRenderer, ExportError> {
        self.export_renderer_with_adapter(asset_root, frame_rate, cancellation, progress, |_| {})
    }

    fn export_renderer_with_adapter(
        &self,
        asset_root: &Path,
        frame_rate: Rational,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
        selected: impl FnOnce(bool),
    ) -> Result<GpuRenderer, ExportError> {
        let driver = self.options.driver;
        let renderer = GpuRenderer::new_with_adapter(
            GpuRenderOptions {
                driver,
                ..GpuRenderOptions::default()
            },
            selected,
        )
        .map_err(ExportError::Render)?
        .with_render_quality(self.options.render_quality)
        .with_asset_root(asset_root)
        .with_video_decoder(
            MediaBackend::with_registry(self.media())
                .with_accepted_pixel_formats(&[
                    celesta_media::DecodedPixelFormat::P010,
                    celesta_media::DecodedPixelFormat::Nv12,
                    celesta_media::DecodedPixelFormat::Yuv420p,
                    celesta_media::DecodedPixelFormat::Rgba8,
                ])
                .with_sequential_video(frame_rate)
                .with_kill_switch(cancellation.plugins()),
        )
        // Plugin content comes from the plugins' own processes.
        .with_content_provider(
            self.plugins()
                .host()
                .with_kill_switch(cancellation.plugins()),
        );
        let info = renderer.adapter_info();
        progress(ExportProgress::Graphics(GraphicsInfo {
            backend: info.backend.to_str(),
            adapter: info.name.clone(),
            software: renderer.is_software(),
        }));
        Ok(renderer)
    }
}

/// Opens `session`'s video encoder for `width`x`height` frames at
/// `frame_rate`, offering what `renderer` can read back, and sets the
/// renderer to the encoder's answer: its input format, and a transparent
/// background when the encoder keeps alpha, else the default opaque one.
/// The muxer writes `staged`.
pub(crate) fn open_video_output(
    session: &mut ExportSession,
    renderer: &mut GpuRenderer,
    width: u32,
    height: u32,
    frame_rate: Rational,
    staged: &Path,
) -> Result<(), ExportError> {
    let offered = ExportSession::offered_formats(renderer);
    let opened = session.open_video(width, height, frame_rate, &offered, staged)?;
    configure_renderer(renderer, &opened)
}

/// Sets `renderer` to the encoder's answer `opened`: the readback for its
/// input format ([`readback_for`]), and a transparent background when it
/// keeps alpha, else the default opaque one.
pub(crate) fn configure_renderer(
    renderer: &mut GpuRenderer,
    opened: &VideoEncoderOpened,
) -> Result<(), ExportError> {
    renderer
        .set_readback_format(readback_for(opened)?)
        .map_err(ExportError::Render)?;
    renderer.set_background(if opened.alpha {
        Color::TRANSPARENT
    } else {
        GpuRenderOptions::default().background
    });
    Ok(())
}

/// The render warnings an export has already reported, so a warning that
/// holds on every frame is reported once.
#[derive(Default)]
pub(crate) struct ReportedWarnings {
    /// Families (or font stacks) and weights with no face.
    pub(crate) fallbacks: HashSet<(Vec<String>, u16)>,
    /// Characters that a family (or font stack) and weight has no glyph for.
    pub(crate) missing_glyphs: HashSet<(Vec<String>, u16, char)>,
    /// Plugins and what they said about the models they opened.
    pub(crate) plugin_notices: HashSet<(String, String)>,
}

/// Reports each font family and weight the frame `renderer` last submitted
/// draws with a fallback font, each character it draws with a fallback font
/// because its family has no glyph for it, and each notice a plugin gave
/// for a model the frame draws (a warning, or a note for an info notice),
/// unless an earlier frame already did.
pub(crate) fn report_render_warnings(
    renderer: &GpuRenderer,
    reported: &mut ReportedWarnings,
    progress: &mut impl FnMut(ExportProgress),
) {
    for fallback in renderer.font_fallbacks() {
        if reported
            .fallbacks
            .insert((fallback.families.clone(), fallback.weight))
        {
            progress(ExportProgress::Warning(fallback.to_string()));
        }
    }
    for missing in renderer.missing_glyphs() {
        // Only the characters no earlier warning named: text that changes
        // over time (subtitles) still reports each character once.
        let characters = missing
            .characters
            .iter()
            .copied()
            .filter(|&character| {
                reported.missing_glyphs.insert((
                    missing.families.clone(),
                    missing.weight,
                    character,
                ))
            })
            .collect::<Vec<_>>();
        if !characters.is_empty() {
            let mut missing = missing.clone();
            missing.characters = characters;
            progress(ExportProgress::Warning(missing.to_string()));
        }
    }
    for notice in renderer.plugin_notices() {
        if reported
            .plugin_notices
            .insert((notice.plugin.clone(), notice.message.clone()))
        {
            // An info notice's text is labelled `note: ` already.
            progress(match notice.level {
                NoticeLevel::Info => ExportProgress::Note(notice.to_string()),
                NoticeLevel::Warning => ExportProgress::Warning(notice.to_string()),
            });
        }
    }
}

pub(crate) fn ensure_not_cancelled(cancellation: &ExportCancellation) -> Result<(), ExportError> {
    if cancellation.is_cancelled() {
        return Err(ExportError::Cancelled);
    }
    Ok(())
}

pub(crate) fn validate_dimensions(width: u32, height: u32) -> Result<(), ExportError> {
    if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err(ExportError::UnsupportedDimensions { width, height });
    }
    Ok(())
}

/// Largest frame index whose start time is `<= time` (i.e. `time` snapped
/// down to a frame boundary). Negative times snap to frame 0.
pub(crate) fn frame_floor(time: Time, frame_rate: Rational) -> Result<i64, ExportError> {
    if !time.is_valid() {
        return Err(ExportError::Time(TimeError::ZeroTimescale));
    }
    if !frame_rate.is_valid() {
        return Err(ExportError::Time(TimeError::InvalidFrameRate));
    }
    let numerator = i128::from(time.value.max(0)) * i128::from(frame_rate.numerator);
    let denominator = i128::from(time.timescale) * i128::from(frame_rate.denominator);
    i64::try_from(numerator / denominator).map_err(|_| ExportError::TimelineTooLong)
}

pub(crate) fn frame_count(duration: Time, frame_rate: Rational) -> Result<u64, ExportError> {
    if !duration.is_valid() {
        return Err(ExportError::Time(TimeError::ZeroTimescale));
    }
    if !frame_rate.is_valid() {
        return Err(ExportError::Time(TimeError::InvalidFrameRate));
    }
    let numerator = i128::from(duration.value.max(0)) * i128::from(frame_rate.numerator);
    let denominator = i128::from(duration.timescale) * i128::from(frame_rate.denominator);
    let frames = numerator
        .checked_add(denominator - 1)
        .map(|value| value / denominator)
        .and_then(|value| u64::try_from(value).ok())
        .ok_or(ExportError::TimelineTooLong)?;
    Ok(frames)
}
