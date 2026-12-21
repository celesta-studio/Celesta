use crate::control::{
    AudioLoudness, CodedWarning, CompositionInfo, ExportCancellation, ExportProgress,
};
use crate::encode::{ExportSession, ExportTiming, report_timing};
use crate::error::ExportError;
use crate::exporter::{Exporter, NO_AUDIO_TRACK_LOUDNESS, stage_beside, video_file};
use crate::loudness::finish_mix;
use crate::project::{ProjectLayers, build_audio_graph, folder_of, project_frame};
use crate::range::{resolve_window, shifted_audio_graph};
use crate::react::{CompanionProject, ReactRuntimeOptions, ReactVideoRequest};
use crate::render::{ensure_not_cancelled, validate_dimensions, validate_output};
use crate::subtitles;
use celesta_composition::Time;
use celesta_evaluator::Evaluator;
use celesta_media::{
    AudioBuffer, AudioDecoder, AudioMixError, MediaBackend, MediaError, MediaRegistry,
    mix_audio_graph_unclipped_cancellable, mix_audio_graph_unclipped_with_decoded_cancellable,
};
use celesta_plugin_host::PluginKillSwitch;
use celesta_project::Project;
use celesta_react_bridge::{
    NONDETERMINISTIC_RENDER, NondeterministicCalls, ReactAudioClipDescriptor, ReactBridge,
    ReactChapter, ReactCompositionMetadata, ReactSubtitleDescriptor, describe_rough,
    rough_chapters,
};
use celesta_remote::{StagedFile, is_remote_url};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Instant;

type DecodedAudio = HashMap<PathBuf, Result<AudioBuffer, MediaError>>;

pub(crate) struct AudioPrefetch {
    sample_rate: u32,
    kill: PluginKillSwitch,
    sender: Option<mpsc::Sender<PathBuf>>,
    worker: Option<JoinHandle<DecodedAudio>>,
    seen: HashSet<String>,
}

impl AudioPrefetch {
    pub(crate) fn start(
        media: Arc<MediaRegistry>,
        cancellation: &ExportCancellation,
        sample_rate: u32,
    ) -> Option<Self> {
        // In-process providers cannot be interrupted by the kill switch.
        if !media.has_decoders()
            || media
                .plugins()
                .iter()
                .any(|plugin| plugin.executable.is_none() && !plugin.media.decoders.is_empty())
        {
            return None;
        }
        let (sender, receiver) = mpsc::channel::<PathBuf>();
        let kill = cancellation.plugins().child();
        let worker_kill = kill.clone();
        let worker = thread::Builder::new()
            .name("react-audio-prefetch".into())
            .spawn(move || {
                let mut decoder =
                    MediaBackend::with_registry(media).with_kill_switch(worker_kill.clone());
                Self::decode(receiver, &mut decoder, sample_rate, &worker_kill)
            })
            .ok()?;
        Some(Self {
            sample_rate,
            kill,
            sender: Some(sender),
            worker: Some(worker),
            seen: HashSet::new(),
        })
    }

    pub(crate) fn offer(&mut self, asset_root: &Path, audio: &[ReactAudioClipDescriptor]) {
        let Some(sender) = &self.sender else { return };
        for clip in audio {
            // A remote fetch is not interruptible by the codec kill switch.
            // Leave remote and companion-only assets to the authoritative mix.
            if clip.muted || self.seen.contains(&clip.src) || is_remote_url(&clip.src) {
                continue;
            }
            self.seen.insert(clip.src.clone());
            let path = asset_root.join(&clip.src);
            if path.is_absolute() {
                let _ = sender.send(path);
            }
        }
    }

    fn decode(
        receiver: mpsc::Receiver<PathBuf>,
        decoder: &mut impl AudioDecoder,
        sample_rate: u32,
        kill: &PluginKillSwitch,
    ) -> DecodedAudio {
        let mut decoded = HashMap::new();
        for path in receiver {
            if kill.is_killed() {
                break;
            }
            decoded
                .entry(path)
                .or_insert_with_key(|path| decoder.decode_audio(path, sample_rate, 2));
        }
        decoded
    }

    fn finish(mut self, sample_rate: u32) -> DecodedAudio {
        if self.sample_rate != sample_rate {
            return HashMap::new();
        }
        self.sender.take();
        self.worker
            .take()
            .and_then(|worker| worker.join().ok())
            .unwrap_or_default()
    }
}

impl Drop for AudioPrefetch {
    fn drop(&mut self) {
        self.kill.kill();
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Exporter {
    /// Exports a React composition entry to a video with
    /// `ExportOptions::output`'s components. When the composition (and any
    /// companion project) declares no audio, the video has no audio track.
    pub fn export_react_entry_cancellable(
        &self,
        entry: impl AsRef<Path>,
        react_runtime: &ReactRuntimeOptions,
        output_path: impl AsRef<Path>,
        cancellation: &ExportCancellation,
        progress: impl FnMut(ExportProgress),
    ) -> Result<(), ExportError> {
        self.export_react_entry_impl(
            entry,
            react_runtime,
            None,
            output_path,
            cancellation,
            progress,
        )
    }

    /// Same as [`Self::export_react_entry_cancellable`], but also evaluates a companion
    /// project once per frame and gives the entry's `<ProjectTimeline />`
    /// the resulting layers. `companion.project_asset_root` resolves the
    /// project's own relative asset paths and may differ from the entry's
    /// directory. Its `audio` items evaluate to no layer and play only in
    /// the mixdown.
    pub fn export_react_entry_with_project_cancellable(
        &self,
        entry: impl AsRef<Path>,
        react_runtime: &ReactRuntimeOptions,
        companion: CompanionProject<'_>,
        output_path: impl AsRef<Path>,
        cancellation: &ExportCancellation,
        progress: impl FnMut(ExportProgress),
    ) -> Result<(), ExportError> {
        self.export_react_entry_impl(
            entry,
            react_runtime,
            Some((companion.project, companion.project_asset_root)),
            output_path,
            cancellation,
            progress,
        )
    }

    pub(crate) fn export_react_entry_impl(
        &self,
        entry: impl AsRef<Path>,
        react_runtime: &ReactRuntimeOptions,
        project: Option<(&Project, &Path)>,
        output_path: impl AsRef<Path>,
        cancellation: &ExportCancellation,
        mut progress: impl FnMut(ExportProgress),
    ) -> Result<(), ExportError> {
        let entry = entry.as_ref();
        let output_path = output_path.as_ref();
        ensure_not_cancelled(cancellation)?;
        validate_output(output_path, self.options.overwrite)?;
        let mut session = ExportSession::start(self.media(), cancellation);
        let mut staged = None;
        let encoded = match self.encode_react_entry(
            entry,
            react_runtime,
            project,
            output_path,
            &mut session,
            &mut staged,
            cancellation,
            &mut progress,
        ) {
            Ok(encoded) => encoded,
            Err(error) => {
                // The staged output goes after the muxer stopped writing it.
                session.abort();
                return Err(cancellation.settle(error));
            }
        };
        progress(ExportProgress::Muxing);
        let tracks = session
            .finish()
            .map_err(|error| cancellation.settle(error))?;
        report_timing(&encoded.timing.with(tracks.timing));
        let subtitles = if self.options.subtitles.is_empty() {
            subtitles::StagedSubtitles::default()
        } else {
            let window = subtitles::Window::new(encoded.window_start, encoded.duration)?;
            self.stage_subtitles(&subtitles::react_cues(&encoded.subtitles, window))?
        };
        let staged = staged.expect("an encoded export has its staged output");
        let files = self.publish_video(staged, output_path, tracks.files.clone(), cancellation)?;
        progress(ExportProgress::Wrote(video_file(
            output_path,
            encoded.start_frame,
            encoded.frame_count,
            tracks,
            files,
            encoded.loudness,
        )));
        subtitles.publish(self.options.overwrite, &mut progress)
    }

    /// Chooses the components once the entry says its frame size, renders
    /// and encodes the entry into a file staged beside `output_path` (left
    /// in `staged`), then mixes and encodes the audio its frames declared,
    /// or decides it has none.
    #[expect(
        clippy::too_many_arguments,
        reason = "the entry, runtime, companion project, output, session, staged file, cancellation, and progress are independent state of one React export"
    )]
    fn encode_react_entry(
        &self,
        entry: &Path,
        react_runtime: &ReactRuntimeOptions,
        project: Option<(&Project, &Path)>,
        output_path: &Path,
        session: &mut ExportSession,
        staged: &mut Option<StagedFile>,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
    ) -> Result<EncodedReactEntry, ExportError> {
        subtitles::check_outputs(&self.options.subtitles, self.options.overwrite)?;

        // Absolutize the asset roots up front: `absolutize_layers` and
        // `build_audio_graph` rewrite relative asset paths into absolute ones
        // by joining them with these roots, and a relative root (an entry
        // path passed relative to the current directory) would produce a
        // still-relative "absolute" path that the audio mixer then joins
        // again.
        let asset_root = folder_of(entry);
        let asset_root = &fs::canonicalize(asset_root).unwrap_or_else(|_| asset_root.to_owned());
        let project = canonical_project(project);

        let cancellation = &cancellation.with_runtime_group();
        let project_refs = project
            .as_ref()
            .map(|(project, root)| (*project, root.as_path()));
        let spawn_worker = || react_runtime.spawn(entry, project_refs, self, cancellation);
        let mut bridge = spawn_worker()?;
        let metadata = bridge.metadata().clone();
        report_composition(&metadata, progress);
        // The video encoder's ring is sized for the entry's frames.
        let (plan, warnings) = session.resolve(
            &self.options.output,
            &self.options.presets,
            output_path,
            (metadata.width, metadata.height),
        )?;
        for warning in warnings {
            progress(ExportProgress::Warning(warning));
        }
        progress(ExportProgress::Output(plan));
        if !session.encodes_video() {
            return self.encode_react_audio(
                &mut bridge,
                &metadata,
                asset_root,
                project
                    .as_ref()
                    .map(|(project, root)| (*project, root.as_path())),
                output_path,
                session,
                staged,
                cancellation,
                progress,
            );
        }
        validate_dimensions(metadata.width, metadata.height)?;
        if metadata.duration_in_frames == 0 {
            return Err(ExportError::EmptyTimeline);
        }

        let (start_frame, frame_count, window_start) = self.react_window(&metadata)?;
        check_rough_scenes(
            &metadata.chapters,
            start_frame,
            frame_count,
            self.options.final_cut,
            progress,
        )?;
        for warning in session.output_warnings(
            metadata.width,
            metadata.height,
            metadata.frame_rate,
            frame_count,
        ) {
            progress(ExportProgress::Warning(warning));
        }
        report_short_chapters(
            &metadata,
            Some((start_frame, start_frame + frame_count)),
            progress,
        );

        // Every frame's response reports the `<Audio>` clips its tree
        // declares (see ReactAudioClipDescriptor), which accumulate into the
        // export's AudioGraph after the render; until then every video
        // packet waits for the muxer. An empty result (no `<Audio>`
        // anywhere it renders, no companion project audio) has no audio
        // track. The video decoder is attached unconditionally: the React
        // entry's own <Video> elements need decoding just as much as a
        // companion project's Video content does, and the React entry's
        // asset_root stays the renderer's single asset_root either way (see
        // absolutize_layers/absolutize_fonts for how a project's own,
        // differently-rooted assets still resolve).
        let mut react_audio = Vec::new();
        let mut audio_prefetch = None;
        let mut react_subtitles = Vec::new();
        let (calls, render) = self.render_react_video(
            ReactVideoRequest {
                bridge,
                spawn_worker: &spawn_worker,
                metadata: &metadata,
                start_frame,
                frame_count,
                project: project_refs,
                asset_root,
                output_path,
                staged,
                audio: &mut react_audio,
                audio_prefetch: &mut audio_prefetch,
                subtitles: &mut react_subtitles,
            },
            session,
            cancellation,
            progress,
        )?;
        report_nondeterministic_calls(&calls, progress);
        let mut timing = ExportTiming {
            render,
            frames: session.frames_sent(),
            ..ExportTiming::default()
        };
        ensure_not_cancelled(cancellation)?;

        let duration = Time::frames(
            i64::try_from(frame_count).map_err(|_| ExportError::TimelineTooLong)?,
            metadata.frame_rate,
        )
        .map_err(ExportError::Time)?;
        let graph = build_audio_graph(&react_audio, asset_root, project_refs)?;
        let mut loudness = None;
        if graph.clips.is_empty() || !session.encodes_audio() {
            if self.options.loudness.is_some() {
                progress(ExportProgress::Warning(if graph.clips.is_empty() {
                    "the composition has no sound, so there is no loudness to bring to the target"
                        .to_owned()
                } else {
                    NO_AUDIO_TRACK_LOUDNESS.to_owned()
                }));
            }
            session.no_audio()?;
        } else {
            progress(ExportProgress::MixingAudio);
            let mix_started = Instant::now();
            let graph = shifted_audio_graph(&graph, window_start).map_err(ExportError::Time)?;
            let mut audio_decoder =
                MediaBackend::with_registry(self.media()).with_kill_switch(cancellation.plugins());
            let audio_error = |error| match error {
                AudioMixError::Cancelled => ExportError::Cancelled,
                error => cancellation.settle(ExportError::Audio(error)),
            };
            let cancelled = || cancellation.is_cancelled();
            let mut mix = if let Some(prefetch) = audio_prefetch {
                mix_audio_graph_unclipped_with_decoded_cancellable(
                    &graph,
                    asset_root,
                    duration,
                    &mut audio_decoder,
                    prefetch.finish(graph.sample_rate),
                    cancelled,
                )
            } else {
                mix_audio_graph_unclipped_cancellable(
                    &graph,
                    asset_root,
                    duration,
                    &mut audio_decoder,
                    cancelled,
                )
            }
            .map_err(audio_error)?;
            let (measured, warnings) = finish_mix(&mut mix, self.options.loudness.as_ref(), || {
                cancellation.is_cancelled()
            })
            .map_err(audio_error)?;
            loudness = Some(measured);
            timing.mix = Some(mix_started.elapsed());
            timing.mix_done_at_frame = Some(session.frames_sent());
            for warning in warnings {
                progress(ExportProgress::Warning(warning));
            }
            ensure_not_cancelled(cancellation)?;
            session.encode_audio(&mix, self.options.looping)?;
        }
        ensure_not_cancelled(cancellation)?;
        Ok(EncodedReactEntry {
            start_frame,
            frame_count,
            window_start,
            duration,
            loudness,
            subtitles: react_subtitles,
            timing,
        })
    }

    /// [`Self::encode_react_entry`] for an audio-only output: no frame is
    /// rendered. The `<Audio>` and subtitles the entry declares come from
    /// [`sweep_react_frames`], which evaluates the range's frames as a video
    /// export does (the companion project's layers included), and the audio
    /// is mixed with the companion project's over the export's span.
    #[expect(
        clippy::too_many_arguments,
        reason = "the bridge, metadata, asset root, companion project, output, session, staged file, cancellation, and progress are independent state of one React audio export"
    )]
    fn encode_react_audio(
        &self,
        bridge: &mut ReactBridge,
        metadata: &ReactCompositionMetadata,
        asset_root: &Path,
        project: Option<(&Project, &Path)>,
        output_path: &Path,
        session: &mut ExportSession,
        staged: &mut Option<StagedFile>,
        cancellation: &ExportCancellation,
        progress: &mut impl FnMut(ExportProgress),
    ) -> Result<EncodedReactEntry, ExportError> {
        if metadata.duration_in_frames == 0 {
            return Err(ExportError::EmptyTimeline);
        }
        let (start_frame, frame_count, window_start) = self.react_window(metadata)?;
        check_rough_scenes(
            &metadata.chapters,
            start_frame,
            frame_count,
            self.options.final_cut,
            progress,
        )?;
        report_short_chapters(
            metadata,
            Some((start_frame, start_frame + frame_count)),
            progress,
        );
        let (react_audio, subtitles) = sweep_react_frames(
            bridge,
            metadata,
            start_frame,
            frame_count,
            project,
            cancellation,
            progress,
        )?;
        report_nondeterminism(bridge, progress);
        ensure_not_cancelled(cancellation)?;
        let duration = Time::frames(
            i64::try_from(frame_count).map_err(|_| ExportError::TimelineTooLong)?,
            metadata.frame_rate,
        )
        .map_err(ExportError::Time)?;
        let graph = build_audio_graph(&react_audio, asset_root, project)?;
        let graph = shifted_audio_graph(&graph, window_start).map_err(ExportError::Time)?;
        let file = staged.insert(stage_beside(output_path)?);
        session.open_audio_output(file.path())?;
        let (loudness, timing) = self.encode_audio_output(
            &graph,
            asset_root,
            duration,
            session,
            cancellation,
            progress,
        )?;
        Ok(EncodedReactEntry {
            start_frame,
            frame_count,
            window_start,
            duration,
            loudness: Some(loudness),
            subtitles,
            timing,
        })
    }

    /// Writes only a React entry's subtitle files (`ExportOptions::subtitles`),
    /// as a video export of the same range would: every frame of the range
    /// is evaluated, but none is rendered or encoded, so it takes a fraction
    /// of the export's time. `companion` supplies project properties as in a
    /// video export. Rendering progress counts the evaluated frames.
    pub fn export_react_subtitles(
        &self,
        entry: impl AsRef<Path>,
        react_runtime: &ReactRuntimeOptions,
        companion: Option<CompanionProject<'_>>,
        cancellation: &ExportCancellation,
        mut progress: impl FnMut(ExportProgress),
    ) -> Result<(), ExportError> {
        if self.options.subtitles.is_empty() {
            return Err(ExportError::NoOutput);
        }
        ensure_not_cancelled(cancellation)?;
        subtitles::check_outputs(&self.options.subtitles, self.options.overwrite)?;
        let project = canonical_project(
            companion.map(|companion| (companion.project, companion.project_asset_root)),
        );
        let mut bridge = react_runtime.spawn(
            entry.as_ref(),
            project
                .as_ref()
                .map(|(project, root)| (*project, root.as_path())),
            self,
            cancellation,
        )?;
        let metadata = bridge.metadata().clone();
        report_composition(&metadata, &mut progress);
        if metadata.duration_in_frames == 0 {
            return Err(ExportError::EmptyTimeline);
        }
        let (start_frame, frame_count, window_start) = self.react_window(&metadata)?;

        let reports = collect_react_subtitles(
            &mut bridge,
            &metadata,
            start_frame,
            frame_count,
            cancellation,
            &mut progress,
        )?;
        report_nondeterminism(&bridge, &mut progress);
        ensure_not_cancelled(cancellation)?;

        let duration = Time::frames(
            i64::try_from(frame_count).map_err(|_| ExportError::TimelineTooLong)?,
            metadata.frame_rate,
        )
        .map_err(ExportError::Time)?;
        let window = subtitles::Window::new(window_start, duration)?;
        self.write_subtitles(&subtitles::react_cues(&reports, window), &mut progress)
    }

    /// Reports a React entry's compositions and the selected one's size and
    /// length, as an export does before it renders, without evaluating a
    /// frame. `companion` supplies project properties as in a video export.
    pub fn describe_react_entry(
        &self,
        entry: impl AsRef<Path>,
        react_runtime: &ReactRuntimeOptions,
        companion: Option<CompanionProject<'_>>,
        mut progress: impl FnMut(ExportProgress),
    ) -> Result<(), ExportError> {
        let project = canonical_project(
            companion.map(|companion| (companion.project, companion.project_asset_root)),
        );
        let bridge = react_runtime.spawn(
            entry.as_ref(),
            project
                .as_ref()
                .map(|(project, root)| (*project, root.as_path())),
            self,
            // Nothing cancels a description.
            &ExportCancellation::default(),
        )?;
        report_composition(bridge.metadata(), &mut progress);
        report_short_chapters(bridge.metadata(), None, &mut progress);
        Ok(())
    }

    /// The first frame, the number of frames, and the start time of the
    /// span of the entry an export covers.
    fn react_window(
        &self,
        metadata: &ReactCompositionMetadata,
    ) -> Result<(u64, u64, Time), ExportError> {
        match self.options.range {
            None => Ok((0, metadata.duration_in_frames, Time::ZERO)),
            Some(range) => {
                let full = Time::frames(
                    i64::try_from(metadata.duration_in_frames)
                        .map_err(|_| ExportError::TimelineTooLong)?,
                    metadata.frame_rate,
                )
                .map_err(ExportError::Time)?;
                let window = resolve_window(&range, full, metadata.frame_rate)?;
                let start_frame =
                    u64::try_from(window.start_frame).map_err(|_| ExportError::TimelineTooLong)?;
                Ok((start_frame, window.frames, window.start))
            }
        }
    }
}

/// What rendering a React entry gave, for its report and subtitles.
struct EncodedReactEntry {
    start_frame: u64,
    frame_count: u64,
    window_start: Time,
    duration: Time,
    loudness: Option<AudioLoudness>,
    subtitles: Vec<ReactSubtitleDescriptor>,
    timing: ExportTiming,
}

/// The subtitles `frame_count` frames from `start_frame` show, evaluated
/// without building their scenes ([`ReactBridge::collect_subtitles`]), a
/// second of frames per request: few enough round trips to cost nothing,
/// often enough to report progress (as rendering) and notice cancellation.
fn collect_react_subtitles(
    bridge: &mut ReactBridge,
    metadata: &ReactCompositionMetadata,
    start_frame: u64,
    frame_count: u64,
    cancellation: &ExportCancellation,
    progress: &mut impl FnMut(ExportProgress),
) -> Result<Vec<ReactSubtitleDescriptor>, ExportError> {
    let chunk = metadata
        .frame_rate
        .numerator
        .div_ceil(metadata.frame_rate.denominator.max(1))
        .max(1);
    let mut reports = Vec::new();
    let mut done = 0;
    while done < frame_count {
        ensure_not_cancelled(cancellation)?;
        let frames = u64::from(chunk).min(frame_count - done);
        reports.extend(
            bridge
                .collect_subtitles(start_frame + done, frames)
                .map_err(|error| cancellation.settle(ExportError::React(error)))?,
        );
        done += frames;
        progress(ExportProgress::Rendering {
            frame: done,
            total: frame_count,
        });
    }
    Ok(reports)
}

/// Evaluates the `frame_count` frames from `start_frame` as a video export's
/// render loop does, handing the entry the companion project's layers for
/// each, and returns every `<Audio>` and subtitle report they make. Only the
/// range's frames are evaluated, so a sound declared only outside it is not
/// heard, and `<ProjectTimeline />` gets the layers it needs. Nothing is
/// rendered, and no image is read ([`ReactBridge::evaluate_sound_at`]), so
/// a remote `<Image>` is not downloaded. Rendering progress counts the
/// evaluated frames.
fn sweep_react_frames(
    bridge: &mut ReactBridge,
    metadata: &ReactCompositionMetadata,
    start_frame: u64,
    frame_count: u64,
    project: Option<(&Project, &Path)>,
    cancellation: &ExportCancellation,
    progress: &mut impl FnMut(ExportProgress),
) -> Result<(Vec<ReactAudioClipDescriptor>, Vec<ReactSubtitleDescriptor>), ExportError> {
    let evaluator = project
        .map(|(project, _)| Evaluator::new(project))
        .transpose()
        .map_err(ExportError::Evaluation)?;
    let chunk = u64::from(
        metadata
            .frame_rate
            .numerator
            .div_ceil(metadata.frame_rate.denominator.max(1))
            .max(1),
    );
    let mut audio = Vec::new();
    let mut subtitles = Vec::new();
    for offset in 0..frame_count {
        ensure_not_cancelled(cancellation)?;
        let frame = start_frame + offset;
        let at_frame = |error: ExportError| error.at_frame(frame);
        let index = i64::try_from(frame).map_err(|_| ExportError::TimelineTooLong)?;
        let time = Time::frames(index, metadata.frame_rate)
            .map_err(ExportError::Time)
            .map_err(at_frame)?;
        let layers = evaluator
            .as_ref()
            .zip(project)
            .map(|(evaluator, (project, root))| project_frame(evaluator, project, root, time))
            .transpose()
            .map_err(ExportError::Evaluation)
            .map_err(at_frame)?;
        let evaluation = bridge
            .evaluate_sound_at(time, layers.as_ref().map(ProjectLayers::as_frame))
            .map_err(ExportError::React)
            .map_err(at_frame)?;
        audio.extend(evaluation.audio);
        subtitles.extend(evaluation.subtitles);
        let done = offset + 1;
        if done % chunk == 0 || done == frame_count {
            progress(ExportProgress::Rendering {
                frame: done,
                total: frame_count,
            });
        }
    }
    Ok((audio, subtitles))
}

/// The companion project with its asset root made absolute (see
/// `export_react_entry_impl`).
pub(crate) fn canonical_project<'a>(
    project: Option<(&'a Project, &Path)>,
) -> Option<(&'a Project, PathBuf)> {
    project.map(|(project, project_asset_root)| {
        let project_asset_root =
            fs::canonicalize(project_asset_root).unwrap_or_else(|_| project_asset_root.to_owned());
        (project, project_asset_root)
    })
}

/// Warns about the clock and random APIs (`Math.random()`, `Date.now()`, …)
/// the entry called while its frames were rendered; see
/// [`celesta_react_bridge::NondeterministicCalls`].
pub(crate) fn report_nondeterminism(
    bridge: &ReactBridge,
    progress: &mut impl FnMut(ExportProgress),
) {
    report_nondeterministic_calls(bridge.nondeterministic_calls(), progress);
}

fn report_nondeterministic_calls(
    calls: &NondeterministicCalls,
    progress: &mut impl FnMut(ExportProgress),
) {
    // The text starts with the code too, as before; `codedWarnings` lists
    // it beside `rough_scenes`.
    if let Some(warning) = calls.warning() {
        progress(ExportProgress::CodedWarning(CodedWarning {
            code: NONDETERMINISTIC_RENDER,
            message: warning,
        }));
    }
}

/// The stable code of the warning about rough scenes in an export's span,
/// and of the error `--final` gives for them.
pub const ROUGH_SCENES: &str = "rough_scenes";

/// Warns, with the [`ROUGH_SCENES`] code, about the rough chapters in the
/// frames `[start, start + count)`, or, for a final export, refuses them.
/// Their placeholder cards would be in the video.
pub(crate) fn check_rough_scenes(
    chapters: &[ReactChapter],
    start: u64,
    count: u64,
    final_cut: bool,
    progress: &mut impl FnMut(ExportProgress),
) -> Result<(), ExportError> {
    let rough = rough_chapters(chapters, start, count);
    if rough.is_empty() {
        return Ok(());
    }
    let message = describe_rough(&rough);
    if final_cut {
        return Err(ExportError::RoughScenes(message));
    }
    progress(ExportProgress::CodedWarning(CodedWarning {
        code: ROUGH_SCENES,
        message,
    }));
    Ok(())
}

/// Reports the entry's compositions and the selected one's size and length,
/// and the legacy imports it uses.
pub(crate) fn report_composition(
    metadata: &ReactCompositionMetadata,
    progress: &mut impl FnMut(ExportProgress),
) {
    progress(ExportProgress::ReactCompositions {
        selected: metadata.composition_id.clone(),
        compositions: metadata.compositions.clone(),
    });
    progress(ExportProgress::Composition(CompositionInfo {
        width: metadata.width,
        height: metadata.height,
        frame_rate: metadata.frame_rate,
        frames: metadata.duration_in_frames,
    }));
    for legacy in &metadata.legacy_imports {
        progress(ExportProgress::Warning(legacy.to_string()));
    }
}

/// Reports the entry's scenes (outermost chapters) shorter than a second
/// that touch composition frames `span`, or all of them without one.
pub(crate) fn report_short_chapters(
    metadata: &ReactCompositionMetadata,
    span: Option<(u64, u64)>,
    progress: &mut impl FnMut(ExportProgress),
) {
    let short = crate::quality::short_chapters(&metadata.chapters, metadata.frame_rate);
    crate::quality::report(
        match span {
            Some(span) => crate::quality::within(short, span),
            None => short,
        },
        progress,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use celesta_react_bridge::ChapterStatus;

    #[test]
    fn prefetch_resolves_unique_local_unmuted_paths_and_defers_decode_errors() {
        struct Decoder(usize);
        impl AudioDecoder for Decoder {
            fn decode_audio(
                &mut self,
                path: &Path,
                sample_rate: u32,
                channels: u16,
            ) -> Result<AudioBuffer, MediaError> {
                self.0 += 1;
                assert_eq!((sample_rate, channels), (44_100, 2));
                match path {
                    p if p == Path::new("/entry/voice.wav") => Ok(AudioBuffer {
                        sample_rate,
                        channels,
                        samples: vec![0.25, -0.25],
                    }),
                    p if p == Path::new("/other/missing.wav") => {
                        Err(MediaError::NotFound(path.to_owned()))
                    }
                    _ => panic!("unexpected path {path:?}"),
                }
            }
        }
        let clip = |src: &str, muted| -> ReactAudioClipDescriptor {
            serde_json::from_value(serde_json::json!({
                "src": src, "sourceStart": 0.0, "playbackRate": 1.0,
                "volume": 1.0, "muted": muted, "start": 0.0, "duration": 1.0,
            }))
            .unwrap()
        };
        let (sender, receiver) = mpsc::channel();
        let kill = PluginKillSwitch::new();
        let prefetch = AudioPrefetch {
            sender: Some(sender),
            kill: kill.clone(),
            sample_rate: 44_100,
            worker: None,
            seen: HashSet::new(),
        };
        let mut prefetch = prefetch;
        prefetch.offer(
            Path::new("/entry"),
            &[
                clip("voice.wav", true),
                clip("voice.wav", false),
                clip("voice.wav", false),
                clip("./voice.wav", false),
                clip("/other/missing.wav", false),
                clip("https://example.com/voice.wav", false),
            ],
        );
        prefetch.sender.take();
        let mut decoder = Decoder(0);
        let decoded = AudioPrefetch::decode(receiver, &mut decoder, 44_100, &kill);
        assert_eq!(decoder.0, 2);
        assert_eq!(
            decoded[Path::new("/entry/voice.wav")]
                .as_ref()
                .unwrap()
                .samples,
            [0.25, -0.25]
        );
        assert!(matches!(
            decoded[Path::new("/other/missing.wav")],
            Err(MediaError::NotFound(_))
        ));
    }

    #[test]
    fn abandoned_prefetch_does_not_decode_pending_paths_or_stop_the_export() {
        let parent = PluginKillSwitch::new();
        let kill = parent.child();
        let (sender, receiver) = mpsc::channel();
        sender.send(PathBuf::from("must-not-decode.wav")).unwrap();
        kill.kill();
        assert!(
            AudioPrefetch::decode(receiver, &mut MediaBackend::new(), 48_000, &kill).is_empty()
        );
        assert!(!parent.is_killed());
        let child = parent.child();
        parent.kill();
        assert!(child.is_killed());
    }

    fn chapters() -> Vec<ReactChapter> {
        vec![
            ReactChapter::new("open", "Cold open", 0, 60),
            ReactChapter {
                status: ChapterStatus::Rough,
                ..ReactChapter::new("card", "The card", 60, 30)
            },
        ]
    }

    #[test]
    fn rough_scenes_in_the_span_warn_with_their_code() {
        let mut events = Vec::new();
        check_rough_scenes(&chapters(), 0, 90, false, &mut |event| events.push(event)).unwrap();
        assert_eq!(
            events,
            [ExportProgress::CodedWarning(CodedWarning {
                code: "rough_scenes",
                message: "1 scene is still rough and draws a placeholder card: The card [60, 90)"
                    .to_owned(),
            })]
        );
        // A span that leaves the rough scene out says nothing.
        events.clear();
        check_rough_scenes(&chapters(), 0, 60, false, &mut |event| events.push(event)).unwrap();
        assert!(events.is_empty());
    }

    #[test]
    fn a_final_export_refuses_rough_scenes() {
        let mut events = Vec::new();
        let error = check_rough_scenes(&chapters(), 30, 60, true, &mut |event| events.push(event))
            .unwrap_err();
        assert!(matches!(error, ExportError::RoughScenes(_)), "{error}");
        assert!(events.is_empty());
        assert!(check_rough_scenes(&chapters(), 0, 60, true, &mut |_| {}).is_ok());
    }
}
