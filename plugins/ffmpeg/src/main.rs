//! Serves this FFmpeg build or runs its explicit validation commands.
use celesta_codec_ffmpeg::{FfmpegCodec, run_plugin};
use celesta_codec_ffmpeg::{PLUGIN_ID, printed_manifest};

fn main() -> std::process::ExitCode {
    // SVT-AV1 logs its configuration to stderr on every open, outside
    // FFmpeg's log level; keep its errors only, unless asked otherwise.
    if std::env::var_os("SVT_LOG").is_none() {
        // SAFETY: no other thread exists yet to read the environment.
        unsafe { std::env::set_var("SVT_LOG", "1") };
    }
    run_plugin(
        FfmpegCodec::new(),
        PLUGIN_ID,
        env!("CARGO_PKG_VERSION"),
        &printed_manifest(),
    )
}
