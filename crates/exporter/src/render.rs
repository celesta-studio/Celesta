use crate::control::{ExportCancellation, ExportProgress, GraphicsInfo};
use crate::encode::{ExportSession, readback_for};
use crate::error::ExportError;
use crate::exporter::Exporter;
use crate::project::{ProjectLayers, project_fonts, project_frame};
use crate::quality::{self, SceneLint};
use crate::range::ExportWindow;
use crate::react::ReactVideoRequest;
use celesta_composition::{Rational, Time, TimeError};
use celesta_evaluator::Evaluator;
use celesta_gpu_renderer::{Color, GpuRenderOptions, GpuRenderer, NoticeLevel};
use celesta_media::{MediaBackend, VideoEncoderOpened};
use celesta_project::Project;
use celesta_react_bridge::{FrameEvaluation, NondeterministicCalls, ReactBridge, ReactBridgeError};
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc;
use std::thread;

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
        renderer: &mut GpuRenderer,
        session: &mut ExportSession,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
    ) -> Result<NondeterministicCalls, ExportError> {
        let ReactVideoRequest {
            bridge,
            spawn_worker,
            metadata,
            start_frame,
            frame_count,
            project,
            audio: react_audio,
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
        let hardware = !renderer.is_software();
        let workers = if hardware {
            self.options.react_workers.map_or_else(
                || (thread::available_parallelism().map_or(1, |cpus| cpus.get()) / 2).clamp(1, 4),
                |count| count.get(),
            )
        } else {
            1
        }
        .min(usize::try_from(frame_count).unwrap_or(usize::MAX))
        .max(1);
        let submit = |bridge: &mut ReactBridge, offset: u64| -> Result<(), ExportError> {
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

        let mut reported_warnings = ReportedWarnings::default();
        let mut lint = SceneLint::for_export(metadata.frame_rate, hardware);
        let calls = thread::scope(|scope| {
            // Assign frames round-robin and read the same sequence back. Each
            // channel is a rendezvous, so a fast worker cannot accumulate a
            // queue of decoded scenes while the renderer or another worker lags.
            let mut primary = Some(bridge);
            let mut receivers = Vec::new();
            let mut handles = Vec::new();
            for worker in 0..workers {
                let (sender, receiver) = mpsc::sync_channel(0);
                receivers.push(receiver);
                let primary = primary.take();
                let submit = &submit;
                let handle = thread::Builder::new().spawn_scoped(scope, move || {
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
                            (worker as u64..frame_count).step_by(workers),
                            start_frame,
                            submit,
                            sender,
                        ),
                        Err(error) => {
                            let _ = sender.send(Err(error));
                            NondeterministicCalls::default()
                        }
                    }
                });
                match handle {
                    Ok(handle) => handles.push(handle),
                    Err(source) => {
                        cancellation.runtime().stop();
                        return Err(ExportError::Io {
                            operation: "start a React frame worker",
                            source,
                        });
                    }
                }
            }
            let result = (|| {
                for (offset, frames) in (0..frame_count).zip(receivers.iter().cycle()) {
                    ensure_not_cancelled(cancellation)?;
                    progress(ExportProgress::Rendering {
                        frame: offset + 1,
                        total: frame_count,
                    });
                    // Only a panic disconnects early; the scope re-raises it.
                    let Ok(evaluation) = frames.recv() else {
                        break;
                    };
                    let FrameEvaluation {
                        mut scene,
                        audio,
                        subtitles,
                        ..
                    } = evaluation?;
                    react_audio.extend(audio);
                    react_subtitles.extend(subtitles);
                    scene.fonts.extend(project_fonts.iter().cloned());
                    lint.observe(start_frame + offset, &scene);
                    if let Some(frame) = renderer
                        .submit(&scene)
                        .map_err(ExportError::Render)
                        .map_err(|error| error.at_frame(start_frame + offset))?
                    {
                        session.encode_frame(frame)?;
                    }
                    report_render_warnings(renderer, &mut reported_warnings, progress);
                }
                for frame in renderer.drain().map_err(ExportError::Render)? {
                    session.encode_frame(frame)?;
                }
                Ok(())
            })();
            if result.is_err() {
                cancellation.runtime().stop();
            }
            drop(receivers);
            result?;
            let mut calls = NondeterministicCalls::default();
            for handle in handles {
                calls.merge(match handle.join() {
                    Ok(calls) => calls,
                    Err(panic) => std::panic::resume_unwind(panic),
                });
            }
            Ok::<_, ExportError>(calls)
        })?;
        quality::report(lint.finish(), progress);
        Ok(calls)
    }
}

fn evaluate_react_frames(
    mut bridge: ReactBridge,
    mut offsets: impl Iterator<Item = u64>,
    start_frame: u64,
    submit: impl Fn(&mut ReactBridge, u64) -> Result<(), ExportError>,
    sender: mpsc::SyncSender<Result<FrameEvaluation, ExportError>>,
) -> NondeterministicCalls {
    let mut next = offsets
        .next()
        .map(|offset| (offset, submit(&mut bridge, offset)));
    while let Some((offset, submitted)) = next.take() {
        let at_frame =
            |error: ReactBridgeError| ExportError::React(error).at_frame(start_frame + offset);
        let evaluation = submitted.and_then(|()| {
            let frame = bridge.receive_frame().map_err(at_frame)?;
            // Node evaluates this worker's next frame while Rust decodes
            // the current response. A failed submission belongs to that next frame.
            next = offsets
                .next()
                .map(|offset| (offset, submit(&mut bridge, offset)));
            bridge.decode_frame(frame).map_err(at_frame)
        });
        let failed = evaluation.is_err();
        if sender.send(evaluation).is_err() || failed {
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
        let driver = self.options.driver;
        let renderer = GpuRenderer::new(GpuRenderOptions {
            driver,
            ..GpuRenderOptions::default()
        })
        .map_err(ExportError::Render)?
        .with_render_quality(self.options.render_quality)
        .with_asset_root(asset_root)
        .with_video_decoder(
            MediaBackend::with_registry(self.media())
                .with_accepted_pixel_formats(&[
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
