use crate::color::{Transfer, conversion, video_color};
use crate::ffmpeg_error;
use crate::sequential::{ffmpeg_path, seconds_to_us};
use celesta_media::{
    DecodedColor, DecodedMatrix, DecodedPixelFormat, DecodedPrimaries, DecodedRange,
    DecodedTransfer, MediaError, VideoColor, VideoFrame,
};
use ez_ffmpeg::core::context::output::VSyncMethod;
use ez_ffmpeg::core::scheduler::ffmpeg_scheduler::{FfmpegScheduler, Running};
use ez_ffmpeg::filter::frame_filter::{FrameFilter, FrameFilterError, RequestFrameMode};
use ez_ffmpeg::filter::frame_filter_context::FrameFilterContext;
use ez_ffmpeg::filter::frame_pipeline_builder::FramePipelineBuilder;
use ez_ffmpeg::util::ffmpeg_utils::frame_is_eof_marker;
use ez_ffmpeg::{AVMediaType, FfmpegContext, Frame, Input, Output};
use ffmpeg_sys_next::{
    AVChromaLocation, AVColorRange, AVColorSpace, AVFrame, AVPacketSideDataType, AVPixelFormat,
    av_dict_get, av_packet_side_data_get, avformat_close_input, avformat_find_stream_info,
    avformat_open_input,
};
use std::ffi::{CStr, CString};
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

pub(crate) fn supports_source(path: &Path, index: u32, require_p010: bool) -> bool {
    let Ok(path) = CString::new(ffmpeg_path(path)) else {
        return false;
    };
    let mut context = std::ptr::null_mut();
    // SAFETY: FFmpeg owns the opened context until close_input. Stream and
    // side-data bounds are checked before reading pointers owned by it.
    unsafe {
        if avformat_open_input(
            &mut context,
            path.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) < 0
        {
            return false;
        }
        let supported = if avformat_find_stream_info(context, std::ptr::null_mut()) < 0
            || index >= (*context).nb_streams
        {
            false
        } else {
            let stream = &**(*context).streams.add(index as usize);
            let alpha = av_dict_get(stream.metadata, c"alpha_mode".as_ptr(), std::ptr::null(), 0);
            let codec = &*stream.codecpar;
            let side = av_packet_side_data_get(
                codec.coded_side_data,
                codec.nb_coded_side_data,
                AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX,
            );
            let upright = side.is_null()
                || ((*side).size >= 36
                    && !(*side).data.is_null()
                    && [65536i32, 0, 0, 0, 65536, 0, 0, 0, 1073741824]
                        .into_iter()
                        .enumerate()
                        .all(|(index, value)| {
                            std::ptr::read_unaligned((*side).data.add(index * 4).cast::<i32>())
                                == value
                        }));
            upright
                && (!require_p010
                    || [
                        AVPixelFormat::AV_PIX_FMT_P010LE,
                        AVPixelFormat::AV_PIX_FMT_YUV420P10LE,
                    ]
                    .into_iter()
                    .any(|format| codec.format == format as i32))
                && (alpha.is_null() || CStr::from_ptr((*alpha).value).to_bytes() == b"0")
        };
        avformat_close_input(&mut context);
        supported
    }
}

pub(crate) struct NativeFrame {
    pub(crate) pts_us: Option<i64>,
    pub(crate) frame: Option<VideoFrame>,
}

pub(crate) struct NativeFrames {
    rx: Option<Receiver<NativeFrame>>,
    scheduler: Option<FfmpegScheduler<Running>>,
}

impl NativeFrames {
    pub(crate) fn spawn(
        path: &Path,
        stream: u32,
        start: f64,
        max_frames: Option<u64>,
        accepted: &[DecodedPixelFormat],
        stream_color: VideoColor,
    ) -> Result<Self, MediaError> {
        let (tx, rx) = sync_channel(1);
        let sink = FramePipelineBuilder::new(AVMediaType::AVMEDIA_TYPE_VIDEO)
            .filter(
                "celesta_native_yuv",
                Box::new(NativeSink {
                    tx,
                    accepted: accepted.to_vec(),
                    stream_color,
                    remaining: max_frames,
                }),
            )
            .set_stream_index(0)
            .build();
        let mut output = Output::from("-")
            .set_format("null")
            .set_vsync_method(VSyncMethod::VsyncPassthrough)
            .add_stream_map("[native]")
            .add_frame_pipeline(sink);
        if let Some(max) = max_frames.and_then(|n| i64::try_from(n).ok()) {
            output = output.set_max_video_frames(Some(max));
        }
        let context = FfmpegContext::builder()
            .input(Input::from(ffmpeg_path(path)).set_start_time_us(seconds_to_us(start)))
            .filter_desc(format!("[0:{stream}]null[native]"))
            .output(output)
            .build()
            .map_err(ffmpeg_error)?;
        let scheduler = FfmpegScheduler::new(context)
            .start()
            .map_err(ffmpeg_error)?;
        Ok(Self {
            rx: Some(rx),
            scheduler: Some(scheduler),
        })
    }

    pub(crate) fn next(&mut self) -> Option<Result<NativeFrame, MediaError>> {
        if let Ok(frame) = self.rx.as_ref()?.recv() {
            return Some(Ok(frame));
        }
        self.rx = None;
        self.scheduler
            .take()?
            .wait()
            .err()
            .map(|error| Err(ffmpeg_error(error)))
    }
}

impl Drop for NativeFrames {
    fn drop(&mut self) {
        self.rx = None;
        if let Some(scheduler) = self.scheduler.take() {
            scheduler.abort();
        }
    }
}

struct NativeSink {
    tx: SyncSender<NativeFrame>,
    accepted: Vec<DecodedPixelFormat>,
    stream_color: VideoColor,
    remaining: Option<u64>,
}

impl FrameFilter for NativeSink {
    fn media_type(&self) -> AVMediaType {
        AVMediaType::AVMEDIA_TYPE_VIDEO
    }
    fn request_frame_mode(&self) -> RequestFrameMode {
        RequestFrameMode::Never
    }
    fn filter_frame(
        &mut self,
        frame: Frame,
        _ctx: &mut FrameFilterContext,
    ) -> Result<Option<Frame>, FrameFilterError> {
        if frame_is_eof_marker(&frame) || self.remaining == Some(0) {
            return Ok(Some(frame));
        }
        // SAFETY: the EOF marker was excluded and the owning frame stays alive.
        let source = unsafe { &*frame.as_ptr() };
        let native = NativeFrame {
            pts_us: crate::converted::pts_us(source),
            frame: pack(source, &self.accepted, &self.stream_color)?,
        };
        if self.tx.send(native).is_ok()
            && let Some(remaining) = &mut self.remaining
        {
            *remaining -= 1;
        }
        Ok(Some(frame))
    }
}

fn pack(
    frame: &AVFrame,
    accepted: &[DecodedPixelFormat],
    stream_color: &VideoColor,
) -> Result<Option<VideoFrame>, FrameFilterError> {
    if frame.width <= 0 || frame.height <= 0 || frame.width % 2 != 0 || frame.height % 2 != 0 {
        return Ok(None);
    }
    let format = if frame.format == AVPixelFormat::AV_PIX_FMT_YUV420P as i32
        || frame.format == AVPixelFormat::AV_PIX_FMT_YUVJ420P as i32
    {
        DecodedPixelFormat::Yuv420p
    } else if frame.format == AVPixelFormat::AV_PIX_FMT_NV12 as i32 {
        DecodedPixelFormat::Nv12
    } else if frame.format == AVPixelFormat::AV_PIX_FMT_P010LE as i32
        || frame.format == AVPixelFormat::AV_PIX_FMT_YUV420P10LE as i32
    {
        DecodedPixelFormat::P010
    } else {
        return Ok(None);
    };
    let mut color = video_color(
        frame.color_primaries as i32,
        frame.color_trc as i32,
        frame.colorspace as i32,
    );
    color.primaries = color.primaries.or_else(|| stream_color.primaries.clone());
    color.transfer = color.transfer.or_else(|| stream_color.transfer.clone());
    color.matrix = color.matrix.or_else(|| stream_color.matrix.clone());
    let conversion = conversion(&color);
    if !accepted.contains(&format) || (format != DecodedPixelFormat::P010 && conversion.is_some()) {
        return Ok(None);
    }
    let matrix = match color.matrix.as_deref() {
        Some("bt709") => DecodedMatrix::Bt709,
        Some("bt470bg" | "smpte170m") => DecodedMatrix::Bt601,
        None if frame.colorspace == AVColorSpace::AVCOL_SPC_UNSPECIFIED => DecodedMatrix::Bt601,
        Some("bt2020nc") if format == DecodedPixelFormat::P010 => DecodedMatrix::Bt2020,
        _ => return Ok(None),
    };
    if !matches!(
        frame.chroma_location,
        AVChromaLocation::AVCHROMA_LOC_LEFT | AVChromaLocation::AVCHROMA_LOC_UNSPECIFIED
    ) {
        return Ok(None);
    }
    let range = match frame.color_range {
        AVColorRange::AVCOL_RANGE_JPEG => DecodedRange::Full,
        AVColorRange::AVCOL_RANGE_MPEG | AVColorRange::AVCOL_RANGE_UNSPECIFIED => {
            if frame.format == AVPixelFormat::AV_PIX_FMT_YUVJ420P as i32 {
                DecodedRange::Full
            } else {
                DecodedRange::Limited
            }
        }
        _ => return Ok(None),
    };
    let (width, height) = (frame.width as u32, frame.height as u32);
    let mut pixels = Vec::with_capacity(
        format
            .frame_bytes(width, height)
            .map_err(|e| e.to_string())?,
    );
    let (w, h) = (width as usize, height as usize);
    if frame.format == AVPixelFormat::AV_PIX_FMT_YUV420P10LE as i32 {
        let word = |sample: &[u8; 2]| (u16::from_le_bytes(*sample) << 6).to_le_bytes();
        for line in plane_rows(frame, 0, w * 2, h)? {
            pixels.extend(line.as_chunks::<2>().0.iter().flat_map(word));
        }
        for (u, v) in plane_rows(frame, 1, w, h / 2)?.zip(plane_rows(frame, 2, w, h / 2)?) {
            for (u, v) in u.as_chunks::<2>().0.iter().zip(v.as_chunks::<2>().0) {
                pixels.extend_from_slice(&word(u));
                pixels.extend_from_slice(&word(v));
            }
        }
    } else {
        let planes: &[(usize, usize, usize)] = match format {
            DecodedPixelFormat::P010 => &[(0, w * 2, h), (1, w * 2, h / 2)],
            DecodedPixelFormat::Nv12 => &[(0, w, h), (1, w, h / 2)],
            _ => &[(0, w, h), (1, w / 2, h / 2), (2, w / 2, h / 2)],
        };
        for &(plane, row, rows) in planes {
            for line in plane_rows(frame, plane, row, rows)? {
                pixels.extend_from_slice(line);
            }
        }
    }
    let mut color = DecodedColor {
        matrix,
        range,
        ..Default::default()
    };
    if let Some(conversion) = conversion {
        color.primaries = if conversion.bt2020 {
            DecodedPrimaries::Bt2020
        } else {
            DecodedPrimaries::Bt709
        };
        color.transfer = match conversion.transfer {
            Transfer::Srgb => DecodedTransfer::Srgb,
            Transfer::Pq => DecodedTransfer::Pq,
            Transfer::Hlg => DecodedTransfer::Hlg,
        };
        if matches!(color.transfer, DecodedTransfer::Pq | DecodedTransfer::Hlg) {
            // SAFETY: the owning FFmpeg frame outlives this call.
            color.peak_luminance = Some(unsafe { crate::converted::peak_luminance(frame) });
        }
    }
    VideoFrame::new(width, height, format, Some(color), pixels)
        .map(Some)
        .map_err(|error| error.to_string().into())
}

fn plane_rows(
    frame: &AVFrame,
    plane: usize,
    row: usize,
    rows: usize,
) -> Result<impl Iterator<Item = &[u8]>, FrameFilterError> {
    let data = frame.data[plane];
    let stride = frame.linesize[plane];
    if data.is_null() || (stride.unsigned_abs() as usize) < row {
        return Err("native frame has no usable pixel plane".into());
    }
    Ok((0..rows).map(move |y| {
        // SAFETY: FFmpeg owns this plane for the lifetime of the frame.
        // Signed stride handles bottom-up rows.
        unsafe { std::slice::from_raw_parts(data.offset(y as isize * stride as isize), row) }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffmpeg_sys_next::{AVColorPrimaries, AVColorTransferCharacteristic};

    #[test]
    fn packs_planar_and_semiplanar_10_bit_rows_identically() {
        let expected = [64_u16, 940, 300, 700, 512, 900];
        for (format, planes) in [
            (
                AVPixelFormat::AV_PIX_FMT_YUV420P10LE,
                &[&expected[..4], &expected[4..5], &expected[5..]][..],
            ),
            (
                AVPixelFormat::AV_PIX_FMT_P010LE,
                &[&expected[..4], &expected[4..]][..],
            ),
        ] {
            let owned = crate::ffi::Frame::video(format, 2, 2).unwrap();
            // SAFETY: the frame owns allocated buffers for two luma rows
            // and one chroma row at the selected layout.
            let frame = unsafe {
                let frame = &mut *owned.as_ptr();
                frame.colorspace = AVColorSpace::AVCOL_SPC_BT2020_NCL;
                frame.color_primaries = AVColorPrimaries::AVCOL_PRI_BT2020;
                frame.color_trc = AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084;
                for (plane, samples) in planes.iter().enumerate() {
                    let row_samples = if plane == 0 { 2 } else { samples.len() };
                    for (i, &code) in samples.iter().enumerate() {
                        let bytes = if format == AVPixelFormat::AV_PIX_FMT_P010LE {
                            code << 6
                        } else {
                            code
                        }
                        .to_le_bytes();
                        let offset =
                            i / row_samples * frame.linesize[plane] as usize + i % row_samples * 2;
                        std::ptr::copy_nonoverlapping(
                            bytes.as_ptr(),
                            frame.data[plane].add(offset),
                            2,
                        );
                    }
                }
                frame
            };
            let stream_color = VideoColor::default();
            assert!(
                pack(frame, &[DecodedPixelFormat::Nv12], &stream_color)
                    .unwrap()
                    .is_none()
            );
            let packed = pack(frame, &[DecodedPixelFormat::P010], &stream_color)
                .unwrap()
                .unwrap();
            assert_eq!(
                *packed.pixels,
                expected.map(|code| (code << 6).to_le_bytes()).concat()
            );
            assert_eq!(
                packed.color,
                Some(DecodedColor {
                    matrix: DecodedMatrix::Bt2020,
                    primaries: DecodedPrimaries::Bt2020,
                    transfer: DecodedTransfer::Pq,
                    peak_luminance: Some(1000),
                    ..Default::default()
                })
            );
            frame.linesize[1] = 1;
            assert!(pack(frame, &[DecodedPixelFormat::P010], &stream_color).is_err());
        }
    }
}
