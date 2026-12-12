use celesta_composition::{Rational, Time};
use celesta_exporter::{
    AudioChoice, EncoderChoice, ExportCancellation, ExportOptions, ExportProgress, ExportRange,
    ExportedFile, Exporter, GpuDriver, OutputChoice, ReactRuntimeOptions, SettingInput,
};
use serde_json::Value;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const FPS: i64 = 30;
const WARMUP: i64 = 3;
const FRAMES: i64 = 300;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let (Some(encoder), Some(dir), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: fframes-grid-bench <nvenc|x264> <out-dir>".into());
    };
    let (component, options): (_, &[(&str, &str)]) = match encoder.as_str() {
        "nvenc" => (
            "ffmpeg/h264_nvenc",
            &[("bitrate", "8000000"), ("keyframeInterval", "30")],
        ),
        "x264" => (
            "ffmpeg-x264/libx264",
            &[
                ("rateControl", "vbr"),
                ("bitrate", "8000000"),
                ("keyframeInterval", "30"),
                ("preset", "medium"),
            ],
        ),
        _ => return Err("encoder must be nvenc or x264".into()),
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir)?;
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/versus/bench/celesta/fframes-grid/grid.tsx")
        .canonicalize()?;
    if !scene.with_file_name("DMSans-Regular.ttf").is_file() {
        return Err(
            "copy DMSans-Regular.ttf from fframes' render-bench/vs-remotion/media beside grid.tsx"
                .into(),
        );
    }
    let runtime = ReactRuntimeOptions::for_entry(&scene, None, None)?;
    let plugins = celesta_plugin_host::InstalledPlugins::find_reporting(&[], &[]);
    celesta_exporter::use_media(&plugins);
    let choice = OutputChoice {
        muxer: Some("ffmpeg/mp4".parse()?),
        video: EncoderChoice {
            component: Some(component.parse()?),
            options: options
                .iter()
                .map(|(key, value)| ((*key).into(), SettingInput::Text((*value).into())))
                .collect(),
        },
        audio: AudioChoice::None,
        ..OutputChoice::default()
    };
    let rate = Rational::new(FPS as u32, 1);
    let render = |path: &Path, first, count| -> Result<Duration, Box<dyn std::error::Error>> {
        let exporter = Exporter::new(ExportOptions {
            overwrite: true,
            range: Some(ExportRange::new(
                Time::frames(first, rate)?,
                Time::frames(first + count, rate)?,
            )),
            output: choice.clone(),
            plugins: Some(plugins.clone()),
            driver: GpuDriver::Vulkan,
            ..ExportOptions::default()
        });
        let mut start = None;
        let mut measured = None;
        let mut gpu = None;
        exporter.export_react_entry_cancellable(
            &scene,
            &runtime,
            path,
            &ExportCancellation::default(),
            |progress| match progress {
                ExportProgress::Composition(_) => start = Some(Instant::now()),
                ExportProgress::Graphics(info) => gpu = Some(info),
                ExportProgress::Warning(warning) => eprintln!("warning: {warning}"),
                ExportProgress::Wrote(ExportedFile::Video {
                    video: Some(video), ..
                }) => {
                    assert_eq!(video.component.to_string(), component);
                    measured = start.map(|start| start.elapsed());
                }
                _ => {}
            },
        )?;
        let gpu = gpu.ok_or("the renderer did not report its adapter")?;
        if gpu.software {
            return Err(format!("not a hardware renderer: {gpu}").into());
        }
        eprintln!("{gpu}");
        measured.ok_or_else(|| "no completed video export".into())
    };

    let warmup = dir.join(format!("{encoder}-warmup.mp4"));
    render(&warmup, 0, WARMUP)?;
    std::fs::remove_file(warmup)?;
    let file = dir.join(format!("{encoder}.mp4"));
    let elapsed = render(&file, WARMUP, FRAMES)?;
    let probe = Command::new("ffprobe")
        .args([
            "-v", "error", "-count_frames", "-show_entries",
            "stream=codec_name,width,height,pix_fmt,color_range,avg_frame_rate,nb_read_frames,duration:format=size",
            "-of", "json",
        ])
        .arg(file)
        .output()?;
    if !probe.status.success() {
        return Err(String::from_utf8_lossy(&probe.stderr).into_owned().into());
    }
    let probe: Value = serde_json::from_slice(&probe.stdout)?;
    let stream = &probe["streams"][0];
    if probe["streams"]
        .as_array()
        .is_none_or(|streams| streams.len() != 1)
        || stream["codec_name"] != "h264"
        || stream["width"] != 3840
        || stream["height"] != 2160
        || !matches!(stream["pix_fmt"].as_str(), Some("yuv420p" | "yuvj420p"))
        || stream["avg_frame_rate"] != "30/1"
        || stream["nb_read_frames"]
            .as_str()
            .and_then(|s| s.parse().ok())
            != Some(FRAMES)
        || stream["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .is_none_or(|seconds| (seconds - FRAMES as f64 / FPS as f64).abs() > 0.001)
    {
        return Err(format!("incorrect MP4 output: {probe}").into());
    }
    println!(
        "{}",
        serde_json::json!({
            "encoder": component,
            "seconds": elapsed.as_secs_f64(),
            "export_fps": FRAMES as f64 / elapsed.as_secs_f64(),
            "probe": probe,
        })
    );
    Ok(())
}
