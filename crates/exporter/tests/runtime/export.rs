//! React entries exported to video and subtitles.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use celesta_codec_test::{write_audio, write_rgba_video};
use celesta_composition::{Rational, Time};
use celesta_exporter::{
    CompanionProject, ExportCancellation, ExportError, ExportJob, ExportOptions, ExportProgress,
    ExportRange, ExportedFile, LoudnessTarget, ReactRuntimeOptions,
};
use celesta_gpu_renderer::GpuRenderError;
use celesta_project::Project;

use crate::common::{read, root, sine, skip_without_gpu, stored_video, tiny_project};

#[test]
fn react_video_workers_preserve_frames_and_warnings() {
    let runtime = ReactRuntimeOptions::new("node", crate::runtime());
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("workers.tsx");
    let pids = directory.path().join("pids.txt");
    let ready = directory.path().join("ready");
    let secondary = directory.path().join("secondary");
    let expected = directory.path().join("expected");
    std::fs::write(
        &entry,
        r##"
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { Composition, Rect, Text, useCurrentFrame } from '@celesta.studio/react';
export async function prepare() {
  appendFileSync({pids}, String(process.pid) + '\n');
  if (readFileSync({pids}, 'utf8').trim().split('\n').length !== 3) return;
  for (let attempt = 0; attempt < 500; attempt++) {
    if (existsSync({ready})) {
      writeFileSync({secondary}, '');
      return;
    }
    await new Promise(resolve => setTimeout(resolve, 20));
  }
  throw new Error('the primary worker did not render while the other worker was preparing');
}
function Scene() {
  const frame = useCurrentFrame();
  if (frame === 4) writeFileSync({ready}, '');
  if (frame === 8 && existsSync({expected})) {
    const pause = new Int32Array(new SharedArrayBuffer(4));
    for (let attempt = 0; !existsSync({secondary}); attempt++) {
      if (attempt === 500) throw new Error('the secondary worker did not prepare');
      Atomics.wait(pause, 0, 0, 20);
    }
  }
  return <>
    <Rect width={8} height={8} x={frame * 3} opacity={Math.random()}
      fill={frame % 2 === 0 || Date.now() >= 0 ? '#ff0000' : '#00ff00'} />
    <Text x={32} y={32} opacity={frame < 4 ? 0.5 : 1} color="#14161c">Held</Text>
  </>;
}
export default () => <Composition width={64} height={64} fps={4} durationInFrames={12}>
  <Scene />
</Composition>;
"##
        .replace("{pids}", &serde_json::to_string(&pids).unwrap())
        .replace("{ready}", &serde_json::to_string(&ready).unwrap())
        .replace("{secondary}", &serde_json::to_string(&secondary).unwrap())
        .replace("{expected}", &serde_json::to_string(&expected).unwrap()),
    )
    .unwrap();
    let export = |workers| {
        let output = directory.path().join(format!("workers-{workers}.mp4"));
        let mut hardware = false;
        let mut warnings = Vec::new();
        let mut quality = Vec::new();
        let result = crate::exporter(ExportOptions {
            range: Some(ExportRange::new(Time::new(1, 2), Time::new(9, 4))),
            react_workers: NonZeroUsize::new(workers),
            ..ExportOptions::default()
        })
        .export_react_entry_cancellable(
            &entry,
            &runtime,
            &output,
            &ExportCancellation::default(),
            |event| match event {
                ExportProgress::Graphics(info) => hardware = !info.software,
                ExportProgress::CodedWarning(warning) => warnings.push(warning.message),
                ExportProgress::Quality(issue) => {
                    quality.push(serde_json::to_value(issue).unwrap())
                }
                _ => {}
            },
        );
        match result {
            Ok(()) => Some((hardware, read(&output), warnings, quality)),
            Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) => {
                skip_without_gpu(&error);
                None
            }
            Err(error) => panic!("React export with {workers} workers failed: {error}"),
        }
    };
    let Some((hardware, serial, serial_warnings, serial_quality)) = export(1) else {
        return;
    };
    std::fs::remove_file(&ready).unwrap();
    if hardware {
        std::fs::write(expected, "").unwrap();
    }
    let (_, parallel, parallel_warnings, parallel_quality) =
        export(2).expect("the renderer was available");
    let runtimes = std::fs::read_to_string(pids).unwrap();
    assert_eq!(runtimes.lines().count(), if hardware { 3 } else { 2 });
    let frames = &stored_video(&serial).frames;
    assert_eq!(frames.len(), 7);
    assert!(frames.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(stored_video(&parallel).frames, *frames);
    assert_eq!(parallel_warnings, serial_warnings);
    assert_eq!(parallel_quality, serial_quality);
    let contrast = serial_quality
        .iter()
        .find(|issue| issue["code"] == "low_contrast_text")
        .expect("contrast finding on the held text");
    assert_eq!(contrast["frames"][0]["from"], 2);
    assert_eq!(contrast["frames"][0]["to"], 3);
    assert_eq!(contrast["frames"][1]["from"], 5);
    assert_eq!(contrast["frames"][1]["to"], 9);
    assert!(
        serial_warnings
            .iter()
            .any(|warning| warning.contains("Date.now()"))
    );
}

#[test]
fn exports_a_silent_react_entry_to_webm() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Rect } from '@celesta.studio/react';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Rect width={32} height={32} fill="#ff0000" />
  </Composition>;
}
"##,
    )
    .unwrap();
    let output = directory.path().join("film.webm");
    let (mut written, mut warnings) = (Vec::new(), Vec::new());
    // Without sound, a loudness target has nothing to adjust.
    match crate::exporter(ExportOptions {
        loudness: Some(LoudnessTarget::STREAMING),
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &ExportCancellation::default(),
        |event| match event {
            ExportProgress::Wrote(file) => written.push(file),
            ExportProgress::Warning(warning) => warnings.push(warning),
            _ => {}
        },
    ) {
        Ok(()) => {}
        Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) => {
            skip_without_gpu(&error);
            return;
        }
        Err(error) => panic!("React WebM export failed: {error}"),
    }

    let media = read(&output);
    assert_eq!(media.extension.as_deref(), Some("webm"));
    assert!(media.audio.is_none());
    assert!(
        matches!(
            written[..],
            [ExportedFile::Video {
                audio: None,
                loudness: None,
                ..
            }]
        ),
        "{written:?}"
    );
    assert!(
        warnings.len() == 1 && warnings[0].contains("no sound"),
        "{warnings:?}"
    );
}

/// A React entry of two 64x64 frames at 2 fps with no sound, written to
/// `film.tsx` in a new directory under `packages/cli`.
fn silent_react_entry() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Rect } from '@celesta.studio/react';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Rect width={32} height={32} fill="#ff0000" />
  </Composition>;
}
"##,
    )
    .unwrap();
    (directory, entry, runtime_path)
}

/// Without a mix there is no pre-roll to send, so a looping React entry
/// with no sound gets a video-only file.
#[test]
fn a_silent_react_entry_with_loop_has_no_audio_track() {
    let (directory, entry, runtime_path) = silent_react_entry();
    let output = directory.path().join("film.mp4");
    let mut written = Vec::new();
    match crate::exporter(ExportOptions {
        looping: true,
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &ExportCancellation::default(),
        |event| {
            if let ExportProgress::Wrote(file) = event {
                written.push(file);
            }
        },
    ) {
        Ok(()) => {}
        Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) => {
            skip_without_gpu(&error);
            return;
        }
        Err(error) => panic!("React export failed: {error}"),
    }
    assert!(
        matches!(written[..], [ExportedFile::Video { audio: None, .. }]),
        "{written:?}"
    );
    assert!(read(&output).audio.is_none());
}

#[test]
fn writes_a_react_entrys_subtitles_shifted_to_the_exported_range() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        directory.path().join("captions.srt"),
        "\u{feff}1\r\n00:00:00,000 --> 00:00:01,000\r\nBefore\r\n\r\n\
         2\r\n00:00:01,000 --> 00:00:02,000\r\nAcross <i>start</i>\r\n\r\n\
         3\r\n00:00:02,000 --> 00:00:02,500\r\nInside\r\n\r\n\
         4\r\n00:00:02,500 --> 00:00:04,000\r\nAcross end\r\n",
    )
    .unwrap();
    std::fs::write(
        &entry,
        r##"
import { Composition, Rect, Sequence, Subtitles, parseSubtitles } from '@celesta.studio/react';
import captions from './captions.srt';
const cues = parseSubtitles(captions, { fps: 10 });
export default function Root() {
  return <Composition width={64} height={64} fps={10} durationInFrames={40}>
    <Rect width={32} height={32} fill="#ff0000" />
    <Sequence from={5}><Subtitles cues={cues} /></Sequence>
  </Composition>;
}
"##,
    )
    .unwrap();
    let output = directory.path().join("film.mp4");
    let subtitles = directory.path().join("film.vtt");
    let mut written = Vec::new();
    match crate::exporter(ExportOptions {
        range: Some(ExportRange::new(Time::new(2, 1), Time::new(7, 2))),
        subtitles: vec![subtitles.clone()],
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &ExportCancellation::default(),
        |event| {
            if let ExportProgress::Wrote(file) = event {
                written.push(file);
            }
        },
    ) {
        Ok(()) => {}
        Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) => {
            skip_without_gpu(&error);
            return;
        }
        Err(error) => panic!("React subtitle export failed: {error}"),
    }

    // The sequence shifts the cues by 0.5 s; the range starts the file at
    // 2 s and ends it at 3.5 s, so "Before" is never shown and the cues on
    // either edge are cut.
    assert_eq!(
        std::fs::read_to_string(&subtitles).unwrap(),
        "WEBVTT\n\n\
         00:00:00.000 --> 00:00:00.500\nAcross start\n\n\
         00:00:00.500 --> 00:00:01.000\nInside\n\n\
         00:00:01.000 --> 00:00:01.500\nAcross end\n"
    );
    assert!(
        matches!(
            &written[..],
            [
                ExportedFile::Video { frames: 15, .. },
                ExportedFile::Subtitles { cues: 3, .. }
            ]
        ),
        "{written:?}"
    );
}

#[test]
fn an_existing_language_subtitle_blocks_video_publication() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r#"
import { Composition, Subtitles } from '@celesta.studio/react';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Subtitles lang="en" cues={[{ from: 0, durationInFrames: 2, text: "Hello" }]} />
  </Composition>;
}
"#,
    )
    .unwrap();
    let output = directory.path().join("film.mp4");
    let existing = directory.path().join("film.en.srt");
    std::fs::write(&existing, "keep").unwrap();
    let result = crate::exporter(ExportOptions {
        subtitles: vec![
            directory.path().join("other.{lang}.srt"),
            directory.path().join("film.{lang}.srt"),
        ],
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &ExportCancellation::default(),
        |_| {},
    );
    if let Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) = &result {
        skip_without_gpu(error);
        return;
    }
    assert!(
        matches!(&result, Err(ExportError::OutputExists(path)) if path == &existing),
        "{result:?}"
    );
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "keep");
    assert!(!output.exists());
    assert!(!directory.path().join("other.en.srt").exists());
    assert!(crate::common::staging_in(directory.path()).is_empty());
}

#[test]
fn writes_only_a_react_entrys_subtitles_per_language_and_format() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Sequence, Subtitles } from '@celesta.studio/react';
const ja = [{ from: 0, durationInFrames: 10, text: 'こんにちは' }, { from: 20, durationInFrames: 10, text: '世界' }];
const en = [{ from: 0, durationInFrames: 10, text: 'Hello' }, { from: 20, durationInFrames: 10, text: 'World' }];
export default function Root() {
  return <Composition width={64} height={64} fps={10} durationInFrames={30} lang="ja">
    <Subtitles cues={ja} />
    <Sequence from={5}><Subtitles lang="en" cues={en} /></Sequence>
  </Composition>;
}
"##,
    )
    .unwrap();
    let per_language =
        |extension: &str| directory.path().join(format!("film.{{lang}}.{extension}"));
    let mut written = Vec::new();
    let mut rendered = Vec::new();
    let job = ExportJob {
        source: entry.clone(),
        react: true,
        composition_id: None,
        companion: None,
        props_file: None,
        props: None,
        output: None,
        stills: None,
        check: false,
        options: ExportOptions {
            subtitles: vec![per_language("srt"), per_language("vtt")],
            ..ExportOptions::default()
        },
        media: None,
    };
    let runtime = ReactRuntimeOptions::new("node", &runtime_path);
    crate::exporter(job.options.clone())
        .export_react_subtitles(
            &entry,
            &runtime,
            None,
            &ExportCancellation::default(),
            |event| match event {
                ExportProgress::Wrote(file) => written.push(file),
                ExportProgress::Rendering { frame, total } => rendered.push((frame, total)),
                _ => {}
            },
        )
        .unwrap();

    // No video, one file per language and format; the English cues are
    // shifted by their sequence and cut to the composition.
    assert!(!directory.path().join("film.mp4").exists());
    assert_eq!(
        std::fs::read_to_string(directory.path().join("film.ja.srt")).unwrap(),
        "1\n00:00:00,000 --> 00:00:01,000\nこんにちは\n\n\
         2\n00:00:02,000 --> 00:00:03,000\n世界\n"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("film.en.vtt")).unwrap(),
        "WEBVTT\n\n\
         00:00:00.500 --> 00:00:01.500\nHello\n\n\
         00:00:02.500 --> 00:00:03.000\nWorld\n"
    );
    let mut files: Vec<_> = written
        .iter()
        .map(|file| match file {
            ExportedFile::Subtitles {
                path, cues, lang, ..
            } => (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                *cues,
                lang.clone(),
            ),
            other => panic!("only subtitles should be written, not {other:?}"),
        })
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            ("film.en.srt".into(), 2, Some("en".into())),
            ("film.en.vtt".into(), 2, Some("en".into())),
            ("film.ja.srt".into(), 2, Some("ja".into())),
            ("film.ja.vtt".into(), 2, Some("ja".into())),
        ]
    );
    assert_eq!(rendered.last(), Some(&(30, 30)));

    // A path without {lang} cannot take both languages, and writes nothing.
    let mixed = directory.path().join("mixed.srt");
    let error = crate::exporter(ExportOptions {
        subtitles: vec![directory.path().join("other.{lang}.srt"), mixed.clone()],
        ..ExportOptions::default()
    })
    .export_react_subtitles(
        &entry,
        &runtime,
        None,
        &ExportCancellation::default(),
        |_| {},
    )
    .unwrap_err();
    assert!(
        matches!(&error, ExportError::MixedSubtitleLanguages { languages, .. } if languages == &["en", "ja"]),
        "{error}"
    );
    assert!(!mixed.exists());
    assert!(!directory.path().join("other.ja.srt").exists());

    // The job runs the same export when it has no output.
    std::fs::remove_file(directory.path().join("film.ja.srt")).unwrap();
    let mut job = job;
    job.options.subtitles = vec![per_language("srt")];
    job.options.overwrite = true;
    job.run(&ExportCancellation::default(), &mut |_| {})
        .unwrap();
    assert!(directory.path().join("film.ja.srt").exists());
}

/// Writes plugin `hang` into `directory`: a component, `<Hang>`, whose layer
/// is the plugin's content, and a program that answers `hello` and `open`,
/// then never answers `frame`. The program writes its process id to `pid`
/// once it has answered.
#[cfg(unix)]
fn write_hanging_plugin(directory: &Path) {
    use celesta_plugin::protocol::{Message, encode_opened, write_message};
    use celesta_plugin::{MeshModel, ModelId, Opened};
    use std::os::unix::fs::PermissionsExt;

    std::fs::create_dir_all(directory.join("bin")).unwrap();
    std::fs::write(
        directory.join(celesta_plugin_host::MANIFEST),
        serde_json::json!({
            "id": "hang",
            "version": "1.0.0",
            "protocol": 1,
            "celesta": concat!("=", env!("CARGO_PKG_VERSION")),
            "module": "index.ts",
            "executable": { celesta_plugin_host::platform().0: "bin/p" },
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        directory.join("index.ts"),
        r#"
import * as React from 'react';
import { registerHostElement } from '@celesta.studio/react/internal';

const ELEMENT = 'celesta-plugin-hang';
export function Hang(): React.ReactElement {
  return React.createElement(ELEMENT, {});
}
registerHostElement(ELEMENT, {
  content: () => ({ type: 'plugin', plugin: 'hang', assets: {}, time: 0 }),
});
"#,
    )
    .unwrap();
    let mut answers = Vec::new();
    let hello = serde_json::json!({
        "type": "hello", "protocol": 1, "plugin": "hang",
        "version": "1.0.0", "roles": ["content"],
    });
    write_message(&mut answers, &Message::new(hello)).unwrap();
    let opened = Opened {
        model: ModelId(1),
        content: MeshModel {
            canvas: [2.0, 2.0],
            ..MeshModel::default()
        }
        .into(),
        notices: Vec::new(),
    };
    write_message(&mut answers, &encode_opened(&opened)).unwrap();
    std::fs::write(directory.join("answers"), answers).unwrap();
    let program = directory.join("bin/p");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\ncat answers\necho $$ > '{}'\nexec sleep 60\n",
            directory.join("pid").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Cancel kills the plugins an export runs: a frame waiting on a plugin that
/// never answers returns at once, long before the frame's deadline, and the
/// export ends as cancelled with the plugin's process gone.
#[cfg(unix)]
#[test]
fn cancel_ends_a_frame_waiting_on_a_plugin_that_hangs() {
    use std::time::{Duration, Instant};

    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let plugin = directory.path().join("plugins/hang");
    write_hanging_plugin(&plugin);
    let (plugins, errors) = celesta_plugin_host::discover(&[directory.path().join("plugins")]);
    assert!(errors.is_empty(), "{errors:?}");
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r#"
import { Composition } from '@celesta.studio/react';
import { Hang } from '@celesta-plugin/hang';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Hang />
  </Composition>;
}
"#,
    )
    .unwrap();

    let cancellation = ExportCancellation::default();
    let pid = plugin.join("pid");
    let canceller = {
        let cancellation = cancellation.clone();
        let pid = pid.clone();
        std::thread::spawn(move || {
            // Once the plugin answered `open`, the frame waits on it.
            crate::common::wait_for_file(&pid, Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(300));
            cancellation.cancel();
        })
    };
    let output = directory.path().join("film.mp4");
    let begun = Instant::now();
    let result = crate::exporter(ExportOptions {
        plugins: Some(celesta_plugin_host::InstalledPlugins {
            plugins,
            ..Default::default()
        }),
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &cancellation,
        |_| {},
    );
    if let Err(ExportError::Render(GpuRenderError::RequestAdapter(error))) = &result {
        skip_without_gpu(error);
        cancellation.cancel();
        canceller.join().unwrap();
        return;
    }
    canceller.join().unwrap();
    assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
    assert!(
        begun.elapsed() < Duration::from_secs(25),
        "the frame returned before its 30 s deadline"
    );
    assert!(!output.exists());
    let pid = std::fs::read_to_string(&pid).unwrap();
    let running = std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .status()
        .unwrap()
        .success();
    assert!(!running, "the plugin's process was stopped");
}

/// Writes plugin `probe` into `directory`: a component, `<Probe>`, whose
/// layer is the plugin's content with asset `image` at `./probe.png`, and a
/// program that answers `hello`, `open`, and two `frame`s with an empty mesh
/// model, and copies every request it is sent to `requests`.
#[cfg(unix)]
fn write_probe_plugin(directory: &Path) {
    use celesta_plugin::protocol::{Message, encode_content_frame, encode_opened, write_message};
    use celesta_plugin::{MeshFrame, MeshModel, ModelId, Opened};
    use std::os::unix::fs::PermissionsExt;

    std::fs::create_dir_all(directory.join("bin")).unwrap();
    std::fs::write(
        directory.join(celesta_plugin_host::MANIFEST),
        serde_json::json!({
            "id": "probe",
            "version": "1.0.0",
            "protocol": 1,
            "celesta": concat!("=", env!("CARGO_PKG_VERSION")),
            "module": "index.ts",
            "executable": { celesta_plugin_host::platform().0: "bin/p" },
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        directory.join("index.ts"),
        r#"
import * as React from 'react';
import { PluginLayer } from '@celesta.studio/react';

export function Probe(): React.ReactElement {
  return React.createElement(PluginLayer, { plugin: 'probe', assets: { image: './probe.png' } });
}
"#,
    )
    .unwrap();
    let mut answers = Vec::new();
    let hello = serde_json::json!({
        "type": "hello", "protocol": 1, "plugin": "probe",
        "version": "1.0.0", "roles": ["content"],
    });
    write_message(&mut answers, &Message::new(hello)).unwrap();
    let opened = Opened {
        model: ModelId(1),
        content: MeshModel {
            canvas: [2.0, 2.0],
            ..MeshModel::default()
        }
        .into(),
        notices: Vec::new(),
    };
    write_message(&mut answers, &encode_opened(&opened)).unwrap();
    for _ in 0..2 {
        let frame = MeshFrame::default().into();
        write_message(&mut answers, &encode_content_frame(&frame)).unwrap();
    }
    std::fs::write(directory.join("answers"), answers).unwrap();
    let program = directory.join("bin/p");
    std::fs::write(&program, "#!/bin/sh\ncat answers\nexec cat > requests\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// An entry given as a bare file name, from its own folder, still sends a
/// content plugin its assets as absolute paths: the plugin runs in its own
/// folder, where the entry's relative path names nothing.
#[cfg(unix)]
#[test]
fn a_bare_entry_name_sends_a_plugin_absolute_asset_paths() {
    use celesta_codec_test::{PLUGIN_PATH_ENV, TestCodecPlugin, isolated_home_env};
    use celesta_plugin::protocol::read_message;
    use std::process::Command;

    crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let plugin = directory.path().join("plugins/probe");
    write_probe_plugin(&plugin);
    std::fs::write(directory.path().join("probe.png"), b"").unwrap();
    std::fs::write(
        directory.path().join("film.tsx"),
        r#"
import { Composition } from '@celesta.studio/react';
import { Probe } from '@celesta-plugin/probe';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={2}>
    <Probe />
  </Composition>;
}
"#,
    )
    .unwrap();

    let codec = TestCodecPlugin::new();
    let home = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_celesta-exporter"))
        .current_dir(directory.path())
        .env_remove(PLUGIN_PATH_ENV)
        .envs(isolated_home_env(home.path()))
        .arg("--plugin-dir")
        .arg(codec.folder())
        .arg("--plugin-dir")
        .arg(directory.path().join("plugins"))
        .arg("--react")
        .arg("film.tsx")
        .arg("film.mp4")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    if !result.status.success() && stderr.contains("adapter") {
        skip_without_gpu(&stderr);
        return;
    }
    assert!(result.status.success(), "{stderr}");

    // The requests reach the file a little after their answers were read.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let opens = loop {
        let requests = std::fs::read(plugin.join("requests")).unwrap_or_default();
        let mut reader = requests.as_slice();
        let mut opens = Vec::new();
        while let Ok(Some(message)) = read_message(&mut reader) {
            if message.kind() == "open" {
                opens.push(message.header["assets"]["image"].clone());
            }
        }
        if !opens.is_empty() || std::time::Instant::now() > deadline {
            break opens;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let [image] = &opens[..] else {
        panic!("one open: {opens:?}");
    };
    let image = Path::new(image.as_str().expect("a path"));
    assert!(image.is_absolute(), "{}", image.display());
    assert_eq!(
        std::fs::canonicalize(image).unwrap(),
        std::fs::canonicalize(directory.path().join("probe.png")).unwrap()
    );
}

/// A React entry playing a `<Video>` and an `<Audio>` exported by the
/// `celesta-exporter` program with the test codec's program as its media
/// plugin writes the same file whether its frames go through the program's
/// ring of shared slots or through the pipe, and the timing line says which
/// they went through.
#[test]
fn an_export_through_the_programs_ring_is_byte_identical_to_the_pipe() {
    use celesta_codec_test::{PLUGIN_PATH_ENV, TestCodecPlugin, isolated_home_env};
    use celesta_media::SHARED_MEMORY_VARIABLE;
    use std::process::Command;

    crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    let colors: [[u8; 4]; 4] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
    ];
    let frames: Vec<Vec<u8>> = colors.iter().map(|color| color.repeat(64 * 64)).collect();
    write_rgba_video(
        &directory.path().join("clip.ctc"),
        64,
        64,
        Rational::new(2, 1),
        &frames,
    )
    .unwrap();
    write_audio(
        &directory.path().join("tone.ctc"),
        48_000,
        1,
        &sine(440.0, 48_000, 2.0),
    )
    .unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Video, Audio } from '@celesta.studio/react';
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={4}>
    <Video src="./clip.ctc" width={64} height={64} />
    <Audio src="./tone.ctc" />
  </Composition>;
}
"##,
    )
    .unwrap();

    let plugin = TestCodecPlugin::new();
    let home = tempfile::tempdir().unwrap();
    let export = |shared: &str| {
        let output = directory.path().join(format!("film-{shared}.mp4"));
        let result = Command::new(env!("CARGO_BIN_EXE_celesta-exporter"))
            .env_remove(PLUGIN_PATH_ENV)
            .envs(isolated_home_env(home.path()))
            .env(SHARED_MEMORY_VARIABLE, shared)
            .env("CELESTA_EXPORT_TIMING", "1")
            .arg("--plugin-dir")
            .arg(plugin.folder())
            .arg("--react")
            .arg(&entry)
            .arg(&output)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
        (result.status.success(), stderr, output)
    };
    let (ok, stderr, through_ring) = export("1");
    if !ok && stderr.contains("adapter") {
        skip_without_gpu(&stderr);
        return;
    }
    assert!(ok, "through the ring: {stderr}");
    if cfg!(any(unix, windows)) {
        assert!(stderr.contains("; frames ring 3 deep"), "{stderr}");
    }
    let (ok, stderr, through_pipe) = export("0");
    assert!(ok, "through the pipe: {stderr}");
    assert!(stderr.contains("; frames pipe 3 deep"), "{stderr}");

    let media = read(&through_ring);
    assert_eq!(stored_video(&media).frames.len(), 4);
    assert!(media.audio.is_some(), "the export has the tone");
    assert!(
        std::fs::read(&through_ring).unwrap() == std::fs::read(&through_pipe).unwrap(),
        "the files differ"
    );
}

/// An audio-only file of a React entry holds the entry's sound over the
/// range, and its subtitles are written beside it. It needs no GPU.
#[test]
fn exports_a_react_entrys_sound_alone() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    write_audio(
        &directory.path().join("tone.ctc"),
        48_000,
        1,
        &sine(440.0, 48_000, 2.0),
    )
    .unwrap();
    std::fs::write(
        directory.path().join("captions.srt"),
        "1\n00:00:00,000 --> 00:00:02,000\nHello\n",
    )
    .unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Rect, Audio, Subtitles, parseSubtitles } from '@celesta.studio/react';
import captions from './captions.srt';
const cues = parseSubtitles(captions, { fps: 2 });
export default function Root() {
  return <Composition width={64} height={64} fps={2} durationInFrames={4}>
    <Rect width={32} height={32} fill="#ff0000" />
    <Audio src="./tone.ctc" />
    <Subtitles cues={cues} />
  </Composition>;
}
"##,
    )
    .unwrap();
    let output = directory.path().join("film.ctsa");
    let subtitles = directory.path().join("film.vtt");
    let mut events = Vec::new();
    crate::exporter(ExportOptions {
        range: Some(ExportRange::new(Time::new(1, 2), Time::new(3, 2))),
        subtitles: vec![subtitles.clone()],
        ..ExportOptions::default()
    })
    .export_react_entry_cancellable(
        &entry,
        &ReactRuntimeOptions::new("node", runtime_path),
        &output,
        &ExportCancellation::default(),
        |event| events.push(event),
    )
    .unwrap_or_else(|error| panic!("React audio-only export failed: {error}"));

    let written: Vec<&ExportedFile> = events
        .iter()
        .filter_map(|event| match event {
            ExportProgress::Wrote(file) => Some(file),
            _ => None,
        })
        .collect();
    assert!(
        matches!(
            written[..],
            [
                ExportedFile::Video {
                    video: None,
                    audio: Some(_),
                    loudness: Some(_),
                    ..
                },
                ExportedFile::Subtitles { cues: 1, .. }
            ]
        ),
        "{written:?}"
    );
    let media = read(&output);
    assert!(media.video.is_none());
    let audio = media.audio.as_ref().expect("the file has the tone");
    // One second of the range, stereo at the entry's 48 kHz.
    assert_eq!(audio.samples.len(), 48_000 * 2);
    let peak = audio
        .samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    assert!(peak > 0.05, "peak {peak}");
    assert_eq!(
        std::fs::read_to_string(&subtitles).unwrap(),
        "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nHello\n"
    );
}

/// An audio-only file evaluates only the range's frames, as a video export
/// does: a sound declared only on frames past the range is not heard in it,
/// even though its clip, once declared, plays from the start.
#[test]
fn a_react_entrys_sound_alone_leaves_out_what_the_range_never_declares() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    write_audio(
        &directory.path().join("tone.ctc"),
        48_000,
        1,
        &sine(440.0, 48_000, 1.0),
    )
    .unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Audio, useCurrentFrame } from '@celesta.studio/react';
export default function Root() {
  const frame = useCurrentFrame();
  return <Composition width={64} height={64} fps={4} durationInFrames={4}>
    {frame >= 2 && <Audio src="./tone.ctc" />}
  </Composition>;
}
"##,
    )
    .unwrap();
    let export = |range: ExportRange, name: &str| {
        let output = directory.path().join(name);
        let mut warnings = Vec::new();
        crate::exporter(ExportOptions {
            range: Some(range),
            ..ExportOptions::default()
        })
        .export_react_entry_cancellable(
            &entry,
            &ReactRuntimeOptions::new("node", runtime_path.clone()),
            &output,
            &ExportCancellation::default(),
            |event| {
                if let ExportProgress::Warning(warning) = event {
                    warnings.push(warning);
                }
            },
        )
        .unwrap_or_else(|error| panic!("React audio-only export failed: {error}"));
        let media = read(&output);
        let peak = media
            .audio
            .as_ref()
            .expect("an audio-only file has its audio track")
            .samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        (peak, warnings)
    };

    // Frames 0 and 1 never declare the tone: the file is silent.
    let (peak, warnings) = export(ExportRange::new(Time::ZERO, Time::new(1, 2)), "early.ctsa");
    assert_eq!(peak, 0.0);
    assert!(
        warnings.iter().any(|warning| warning.contains("no sound")),
        "{warnings:?}"
    );
    // Frames 2 and 3 do.
    let (peak, _) = export(
        ExportRange::new(Time::new(1, 2), Time::new(1, 1)),
        "late.ctsa",
    );
    assert!(peak > 0.05, "peak {peak}");
}

/// An audio-only file of an entry with a companion project hands each frame
/// the project's layers, as a video export does, so `<ProjectTimeline />`
/// evaluates and the entry's sound is written.
#[test]
fn a_react_entrys_sound_alone_evaluates_its_project_timeline() {
    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    write_audio(
        &directory.path().join("tone.ctc"),
        48_000,
        1,
        &sine(440.0, 48_000, 1.0),
    )
    .unwrap();
    let entry = directory.path().join("film.tsx");
    std::fs::write(
        &entry,
        r##"
import { Composition, Audio } from '@celesta.studio/react';
import { ProjectTimeline } from '@celesta.studio/project';
export default function Root() {
  return <Composition width={3} height={3} fps={4} durationInFrames={4}>
    <ProjectTimeline />
    <Audio src="./tone.ctc" />
  </Composition>;
}
"##,
    )
    .unwrap();
    let project = Project::load(tiny_project(directory.path())).unwrap();
    let output = directory.path().join("film.ctsa");
    crate::exporter(ExportOptions::default())
        .export_react_entry_with_project_cancellable(
            &entry,
            &ReactRuntimeOptions::new("node", runtime_path),
            CompanionProject {
                project: &project,
                project_asset_root: directory.path(),
            },
            &output,
            &ExportCancellation::default(),
            |_| {},
        )
        .unwrap_or_else(|error| panic!("React audio-only export with a project failed: {error}"));
    let media = read(&output);
    assert!(media.video.is_none());
    let peak = media
        .audio
        .as_ref()
        .expect("the file has the tone")
        .samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    assert!(peak > 0.05, "peak {peak}");
}

/// An audio-only file reads no image: a remote `<Image>` the composition
/// shows is not downloaded, since the mix does not draw it.
#[test]
fn a_react_entrys_sound_alone_downloads_no_image() {
    use std::io::{Read, Write};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        }
    });

    let runtime_path = crate::runtime();
    let directory = tempfile::tempdir_in(root().join("packages/cli")).unwrap();
    write_audio(
        &directory.path().join("tone.ctc"),
        48_000,
        1,
        &sine(440.0, 48_000, 1.0),
    )
    .unwrap();
    let entry = directory.path().join("film.tsx");
    let image = format!(
        "http://127.0.0.1:{port}/{}.png",
        directory.path().file_name().unwrap().to_string_lossy()
    );
    std::fs::write(
        &entry,
        format!(
            r##"
import {{ Composition, Audio, Image }} from '@celesta.studio/react';
export default function Root() {{
  return <Composition width={{3}} height={{3}} fps={{4}} durationInFrames={{4}}>
    <Image src="{image}" width={{3}} height={{3}} />
    <Audio src="./tone.ctc" />
  </Composition>;
}}
"##
        ),
    )
    .unwrap();
    let output = directory.path().join("film.ctsa");
    crate::exporter(ExportOptions::default())
        .export_react_entry_cancellable(
            &entry,
            &ReactRuntimeOptions::new("node", runtime_path),
            &output,
            &ExportCancellation::default(),
            |_| {},
        )
        .unwrap_or_else(|error| panic!("React audio-only export failed: {error}"));
    assert!(read(&output).audio.is_some());
    assert_eq!(
        requests.load(Ordering::SeqCst),
        0,
        "the image was requested"
    );
}
