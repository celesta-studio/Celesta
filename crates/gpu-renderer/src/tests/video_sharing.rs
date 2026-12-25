//! A render asks for, and uploads, each video frame once however many
//! `<MotionBlur>` samples or `<Trail>` copies draw it, and what may differ
//! stays apart. Every case is also drawn with an id of its own for each
//! layer, which shares nothing, and must be the same pixels.

use super::*;
use celesta_media::{DecodedColor, DecodedPixelFormat};
use std::sync::Arc;

type Requests = Arc<Mutex<Vec<(String, PathBuf, f64)>>>;

/// Seconds the decoder's videos last; later times show the last frame.
const END: f64 = 3.0;
/// The time whose first request fails.
const BROKEN: f64 = 2.5;

/// Logs each request and serves a pattern of its path and time.
struct LoggingDecoder {
    requests: Requests,
    format: DecodedPixelFormat,
    failed: bool,
}

impl VideoFrameDecoder for LoggingDecoder {
    fn decode_frame(&mut self, _: &Path, _: f64) -> Result<VideoFrame, MediaError> {
        unreachable!("the renderer names the layer")
    }

    fn decode_frame_for(
        &mut self,
        id: &str,
        path: &Path,
        time: f64,
    ) -> Result<VideoFrame, MediaError> {
        let request = (id.to_owned(), path.to_owned(), time);
        self.requests.lock().unwrap().push(request);
        if time == BROKEN && !std::mem::replace(&mut self.failed, true) {
            return Err(MediaError::Codec("broken frame".to_owned()));
        }
        let mut pixels = patterned_frame(time.min(END));
        if path.ends_with("other.mp4") {
            pixels.reverse();
            pixels
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|pixel| pixel[3] = 255);
        }
        // Any bytes are a picture, so a YUV frame takes the first of them.
        pixels.truncate(self.format.frame_bytes(37, 21)?);
        let color = (self.format != DecodedPixelFormat::Rgba8).then(DecodedColor::default);
        VideoFrame::new(37, 21, self.format, color, pixels)
    }

    fn video_duration(&mut self, _: &Path) -> Result<Option<f64>, MediaError> {
        Ok(Some(END))
    }
}

fn logging_renderer(format: DecodedPixelFormat) -> Option<(TestRenderer, Requests)> {
    let requests = Requests::default();
    let decoder = LoggingDecoder {
        requests: Arc::clone(&requests),
        format,
        failed: false,
    };
    let renderer = renderer(GpuRenderOptions::default())?.with_video_decoder(decoder);
    Some((renderer, requests))
}

fn group(id: &str, layers: Vec<Layer>, motion_blur: bool, opacity: f64) -> Layer {
    Layer {
        id: id.to_owned(),
        opacity,
        content: LayerContent::Group {
            layers,
            clip: None,
            mask: None,
            motion_blur,
        },
        ..corner_rect("", 0.0, 0.0, 0.0, 0.0, "#000000FF")
    }
}

/// `layers` as the samples of a `<MotionBlur>`.
fn blurred(layers: Vec<Layer>) -> Vec<Layer> {
    let samples = layers
        .into_iter()
        .map(|layer| group("sample", vec![layer], false, 1.0))
        .collect();
    vec![group("blur", samples, true, 1.0)]
}

/// `layers` as the fading copies of a `<Trail>`, the last its children.
fn trail(mut layers: Vec<Layer>) -> Vec<Layer> {
    let live = layers.pop().unwrap();
    let copies = layers.into_iter().enumerate();
    let mut trail: Vec<_> = copies
        .map(|(index, layer)| group("copy", vec![layer], false, 0.1 * (index + 1) as f64))
        .collect();
    trail.push(live);
    trail
}

fn edit_videos(layers: &mut [Layer], edit: &mut impl FnMut(&mut Layer)) {
    for layer in layers {
        match &mut layer.content {
            LayerContent::Group { layers, .. } => edit_videos(layers, edit),
            _ => edit(layer),
        }
    }
}

fn from_other_file(mut layer: Layer) -> Layer {
    let LayerContent::Video { asset, .. } = &mut layer.content else {
        unreachable!()
    };
    asset.location = AssetLocation::File {
        path: "other.mp4".to_owned(),
    };
    layer
}

fn looping(mut layer: Layer) -> Layer {
    let LayerContent::Video { timing, .. } = &mut layer.content else {
        unreachable!()
    };
    timing.r#loop = true;
    layer
}

fn turned(mut layer: Layer, angle: f64) -> Layer {
    layer.transform.rotation_y = angle;
    layer.transform.perspective = Some(600.0);
    layer
}

/// Renders `layers`, which must ask for `requests` frames and upload
/// `uploads`, and be the pixels they are when nothing is shared.
fn check(
    (renderer, log): &mut (TestRenderer, Requests),
    case: &str,
    layers: Vec<Layer>,
    (requests, uploads): (usize, usize),
) {
    let mut scene = empty_scene(80, 24);
    scene.layers = layers;
    log.lock().unwrap().clear();
    renderer.video_uploads.uploads.clear();
    let shared = renderer.render(&scene).unwrap();
    let asked = log.lock().unwrap().len();
    let shared_uploads = std::mem::take(&mut renderer.video_uploads.uploads);
    let counts = (asked, shared_uploads.len());
    assert_eq!(counts, (requests, uploads), "{case}: requests, uploads");

    let mut videos = 0;
    edit_videos(&mut scene.layers, &mut |layer| {
        layer.id = format!("{}-{videos}", layer.id);
        videos += 1;
    });
    let apart = renderer.render(&scene).unwrap();
    let apart_uploads = &renderer.video_uploads.uploads;
    assert_eq!(apart_uploads.len(), videos, "{case}: uploads apart");
    assert!(shared.pixels() == apart.pixels(), "{case}: other pixels");
    assert!(
        shared
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[..3] != [0; 3]),
        "{case}: nothing drawn"
    );
    let bytes = |uploads: &[usize]| uploads.iter().sum::<usize>();
    println!(
        "{case}: requests {videos} -> {asked}, uploads {videos} -> {uploads}, bytes {} -> {}",
        bytes(apart_uploads),
        bytes(&shared_uploads)
    );
}

#[test]
fn samples_and_copies_of_one_video_frame_ask_and_upload_once() {
    for format in [DecodedPixelFormat::Rgba8, DecodedPixelFormat::Nv12] {
        let Some(mut renderer) = logging_renderer(format) else {
            return;
        };
        let moving = |count: usize| -> Vec<_> {
            let step = |index| video_at("clip", 3.0 * index as f64, 1.0, 1.0);
            (0..count).map(step).collect()
        };
        let looped = (0..8).map(|_| looping(video_at("clip", 0.0, END + 1.0, 1.0)));
        let planes =
            (0..8).map(|index| turned(video_at("clip", 9.0, 1.0, 1.0), 5.0 * index as f64));
        let cases = [
            ("motion blur", blurred(moving(8))),
            ("trail", trail(moving(5))),
            (
                "past the end",
                blurred(vec![video_at("clip", 0.0, END + 1.0, 1.0); 8]),
            ),
            ("looped", blurred(looped.collect())),
            (
                "mipmaps",
                blurred(vec![video_at("clip", 0.0, 1.0, 0.25); 8]),
            ),
            ("planes", blurred(planes.collect())),
        ];
        for (case, layers) in cases {
            check(
                &mut renderer,
                &format!("{case}, {format:?}"),
                layers,
                (1, 1),
            );
        }
    }
}

#[test]
fn what_differs_is_not_shared() {
    for format in [DecodedPixelFormat::Rgba8, DecodedPixelFormat::Nv12] {
        let Some(mut renderer) = logging_renderer(format) else {
            return;
        };
        let at = |time| video_at("clip", 0.0, time, 1.0);
        let later = |index| at(1.0 + f64::from(index) / 24.0);
        let cases = [
            ("sample times", blurred((0..8).map(later).collect()), (8, 8)),
            ("copy times", trail((0..5).map(later).collect()), (5, 5)),
            // The same picture, but only the decoder knows that.
            (
                "times past the end",
                blurred(vec![at(END + 1.0), at(END + 2.0)]),
                (2, 2),
            ),
            (
                "layers of one file",
                vec![at(1.0), video_at("other", 40.0, 1.0, 1.0)],
                (2, 2),
            ),
            (
                "files",
                blurred(vec![at(1.0), from_other_file(at(1.0))]),
                (2, 2),
            ),
            (
                // One frame, but a texture with mipmaps and one without.
                "mipmaps",
                blurred(vec![at(1.0), video_at("clip", 0.0, 1.0, 0.25), at(1.0)]),
                (1, 2),
            ),
        ];
        for (case, layers, counts) in cases {
            check(
                &mut renderer,
                &format!("{case}, {format:?}"),
                layers,
                counts,
            );
        }
    }
}

#[test]
fn a_shared_frame_goes_with_its_render() {
    let Some((mut renderer, requests)) = logging_renderer(DecodedPixelFormat::Rgba8) else {
        return;
    };
    let mut scene = empty_scene(80, 24);
    scene.layers = blurred(vec![video_at("clip", 0.0, 1.0, 1.0); 8]);
    for _ in 0..3 {
        renderer.render(&scene).unwrap();
        assert!(renderer.video_frames.is_empty());
    }
    assert_eq!(requests.lock().unwrap().len(), 3);
    assert_eq!(renderer.video_uploads.uploads.len(), 3);
    // One texture and one staging buffer, reused by each render.
    assert_eq!(renderer.video_uploads.kept(), (1, 1));
}

#[test]
fn a_failed_frame_fails_its_render_only() {
    let Some((mut renderer, requests)) = logging_renderer(DecodedPixelFormat::Rgba8) else {
        return;
    };
    let mut scene = empty_scene(80, 24);
    // The first sample's frame is there; the others' is not.
    scene.layers = blurred(vec![
        video_at("clip", 0.0, 1.0, 1.0),
        video_at("clip", 0.0, BROKEN, 1.0),
        video_at("clip", 0.0, BROKEN, 1.0),
    ]);
    let error = renderer.render(&scene).unwrap_err();
    assert!(error.to_string().contains("broken frame"), "{error}");
    assert_eq!(requests.lock().unwrap().len(), 2);
    assert!(renderer.video_frames.is_empty());
    // Asked again, and not taken from what the failed render had.
    let mut renderer = (renderer, requests);
    check(&mut renderer, "after a failure", scene.layers, (2, 2));
}
