//! What a media plugin's process is asked for when a `<MotionBlur>` or a
//! `<Trail>` draws a video: what the video on its own asks for.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

use celesta_codec_test::{TestCodecPlugin, write_rgba_video};
use celesta_composition::{EvaluatedTransform, Point, Rational, Scene, Time};
use celesta_gpu_renderer::{GpuRenderError, GpuRenderOptions, GpuRenderer};
use celesta_media::{MediaBackend, MediaProcess, MediaRegistry, RegisteredPlugin};
use serde_json::{Value, json};

use crate::common::skip_without_gpu;

const FPS: u32 = 24;
const VIDEO_FRAMES: i32 = 6;
const RENDERS: i32 = 10;

/// Each rendered frame's.
type Pixels = Vec<Vec<u8>>;
type Wrap = fn(Value) -> Value;

fn in_place() -> EvaluatedTransform {
    EvaluatedTransform {
        anchor: Point { x: 0.0, y: 0.0 },
        ..EvaluatedTransform::default()
    }
}

fn group(id: &str, motion_blur: bool, layers: Value) -> Value {
    json!({ "id": id, "transform": in_place(), "content": { "type": "group", "layers": layers, "motionBlur": motion_blur } })
}

/// Renders `RENDERS` frames of the video, looping or not, as `wrap` puts it
/// in the scene, with decode-ahead on. Returns each frame's pixels, and the
/// video frames the process was asked for, in order.
fn render(directory: &Path, looping: bool, wrap: Wrap) -> Option<(Pixels, Vec<i32>)> {
    let codec = TestCodecPlugin::new();
    let program = directory.join("codec.sh");
    let log = directory.join("requests");
    let script = format!(
        "#!/bin/sh\ntee '{}' | exec '{}' \"$@\"\n",
        log.display(),
        codec.folder().join("celesta-codec-test").display()
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let folder = directory.to_owned();
    let plugin = RegisteredPlugin {
        factory: Arc::new(move |kill, _| {
            let mut process = MediaProcess::start(&program, &folder, kill)?;
            process.set_decode_prefetch(true);
            Ok(Box::new(process))
        }),
        ..celesta_codec_test::registered()
    };
    let backend = MediaBackend::with_registry(Arc::new(MediaRegistry::new(vec![plugin])))
        .with_sequential_video(Rational::new(FPS, 1));
    let mut renderer = match GpuRenderer::new(GpuRenderOptions::default()) {
        Ok(renderer) => renderer
            .with_asset_root(directory)
            .with_video_decoder(backend),
        Err(error @ GpuRenderError::RequestAdapter(_)) => {
            skip_without_gpu(&error);
            return None;
        }
        Err(error) => panic!("{error}"),
    };
    let pixels = (0..RENDERS)
        .map(|index| {
            let video = json!({
                "id": "clip",
                "transform": in_place(),
                "content": {
                    "type": "video",
                    "asset": { "id": "clip", "location": { "type": "file", "path": "clip.ctst" } },
                    "timing": {
                        "localTime": Time::ZERO,
                        "sourceStart": Time::ZERO,
                        "sourceTimeSeconds": f64::from(index) / f64::from(FPS),
                        "playbackRate": 1.0,
                        "loop": looping,
                    },
                },
            });
            let scene: Scene = serde_json::from_value(json!({
                "width": 8,
                "height": 8,
                "frameRate": Rational::new(FPS, 1),
                "time": Time::new(index.into(), FPS),
                "layers": [wrap(video)],
            }))
            .unwrap();
            renderer.render(&scene).unwrap().pixels().to_vec()
        })
        .collect();
    drop(renderer);
    Some((pixels, decode_requests(&std::fs::read(log).unwrap())))
}

/// The frames of the `decodeVideo` requests in `bytes`: messages of a header
/// and a payload, each after its length.
fn decode_requests(mut bytes: &[u8]) -> Vec<i32> {
    let mut part = || {
        let (length, rest) = bytes.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        bytes = rest;
        Some(part)
    };
    let mut frames = Vec::new();
    while let Some(header) = part() {
        let header: Value = serde_json::from_slice(header).unwrap();
        if header["type"] == "decodeVideo" {
            frames.push((header["time"].as_f64().unwrap() * f64::from(FPS)).round() as i32);
        }
        part();
    }
    frames
}

#[test]
fn a_blurred_or_trailed_video_is_decoded_ahead_as_on_its_own() {
    let wraps: [(&str, Wrap); 3] = [
        ("alone", |video| video),
        ("motion blur", |video| {
            group(
                "blur",
                true,
                vec![group("sample", false, json!([video])); 8].into(),
            )
        }),
        ("trail", |video| {
            let mut layers = vec![group("copy", false, json!([video])); 4];
            layers.push(video);
            group("trail", false, layers.into())
        }),
    ];
    let solid = |index: i32| [40 * index as u8, 0, 200, 255].repeat(8 * 8);
    for looping in [false, true] {
        let shown = |index: i32| {
            if looping {
                index % VIDEO_FRAMES
            } else {
                index.min(VIDEO_FRAMES - 1)
            }
        };
        let mut alone = None;
        for (case, wrap) in wraps {
            let directory = tempfile::tempdir().unwrap();
            let frames: Vec<_> = (0..VIDEO_FRAMES).map(solid).collect();
            let video = directory.path().join("clip.ctst");
            write_rgba_video(&video, 8, 8, Rational::new(FPS, 1), &frames).unwrap();
            let Some((pixels, mut asked)) = render(directory.path(), looping, wrap) else {
                return;
            };
            for (index, pixels) in (0..).zip(&pixels) {
                // Averaging samples may round a channel by one.
                let near = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 1;
                let same = pixels.iter().zip(&solid(shown(index))).all(near);
                assert!(same, "{case}, frame {index}: another picture");
            }
            // The last requests may not have reached the log.
            asked.truncate(RENDERS as usize - 1);
            if !looping {
                // Each frame once, though the later ones were asked for
                // ahead, and the video ended before them.
                assert_eq!(asked, (0..RENDERS - 1).collect::<Vec<_>>(), "{case}");
            }
            assert_eq!(asked, *alone.get_or_insert_with(|| asked.clone()), "{case}");
        }
    }
}
