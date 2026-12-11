use celesta_composition::Time;
use celesta_gpu_renderer::{GpuDriver, GpuRenderOptions, GpuRenderer, ReadbackFormat};
use celesta_react_bridge::{ReactBridge, runtime_paths};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let entry = PathBuf::from(args.next().expect("pass a React entry")).canonicalize()?;
    let count = args.next().expect("pass a frame count").parse::<i64>()?;
    let (node, default_cli) = runtime_paths();
    let cli = std::env::var_os("RECT_CLI").map_or(default_cli, PathBuf::from);
    let packed = std::env::var_os("RECT_PACKED").is_some();
    let mut bridge = ReactBridge::spawn(node, cli, &entry)?;
    let mut renderer = GpuRenderer::new(GpuRenderOptions {
        driver: GpuDriver::Vulkan,
        ..GpuRenderOptions::default()
    })?;
    renderer.set_readback_format(ReadbackFormat::Yuv420p)?;
    let adapter = renderer.adapter_info();
    eprintln!(
        "adapter: {} ({:?}, {:?})",
        adapter.name, adapter.backend, adapter.device_type
    );
    assert!(
        !renderer.is_software(),
        "expected a hardware Vulkan adapter"
    );
    let path = args.next();
    let raw: Option<Box<dyn Write>> = match path.as_deref() {
        Some("-") => Some(Box::new(std::io::stdout().lock())),
        Some(path) => Some(Box::new(std::fs::File::create(path)?)),
        None => None,
    };
    let mut raw = raw.map(BufWriter::new);
    let mut write_frame = |frame: celesta_gpu_renderer::GpuFrame| -> std::io::Result<()> {
        if let Some(raw) = &mut raw {
            raw.write_all(&frame.into_pixels())?;
        }
        Ok(())
    };
    let fps = bridge.metadata().frame_rate;
    let started = Instant::now();
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let (sender, frames) = std::sync::mpsc::sync_channel(0);
        scope.spawn(move || {
            let frame_time = |i| Time::frames(i, fps).expect("valid frame time");
            let submit = if packed {
                ReactBridge::submit_video_frame
            } else {
                ReactBridge::submit_frame
            };
            submit(&mut bridge, frame_time(0), None).expect("first frame submits");
            for i in 0..count {
                let receive = Instant::now();
                let frame = bridge.receive_frame().expect("frame arrives");
                let received = receive.elapsed();
                if i + 1 < count {
                    submit(&mut bridge, frame_time(i + 1), None).expect("next frame submits");
                }
                let decode = Instant::now();
                let scene = bridge.decode_frame(frame).expect("frame decodes").scene;
                eprintln!(
                    "PROFILE rust {:.3} {:.3}",
                    received.as_secs_f64() * 1e3,
                    decode.elapsed().as_secs_f64() * 1e3
                );
                if sender.send(scene).is_err() {
                    break;
                }
            }
        });
        for scene in frames {
            if let Some(frame) = renderer.submit(&scene)? {
                write_frame(frame)?;
            }
        }
        for frame in renderer.drain()? {
            write_frame(frame)?;
        }
        Ok(())
    })?;
    if let Some(raw) = &mut raw {
        raw.flush()?;
    }
    eprintln!(
        "pipeline wall {:.3}s for {count} frames",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
