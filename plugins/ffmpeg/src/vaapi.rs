use crate::ffi::{CodecContext, Frame, av_error};
use celesta_media::MediaError;
use ffmpeg_sys_next::{
    AVBufferRef, AVFrame, AVHWDeviceType, AVHWFramesContext, AVPixelFormat, av_buffer_unref,
    av_frame_copy_props, av_hwdevice_ctx_create, av_hwframe_ctx_alloc, av_hwframe_ctx_init,
    av_hwframe_get_buffer, av_hwframe_transfer_data,
};
use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, null, null_mut};

struct Buffer(NonNull<AVBufferRef>);

impl Buffer {
    fn into_raw(self) -> *mut AVBufferRef {
        let raw = self.0.as_ptr();
        std::mem::forget(self);
        raw
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: this is the owned, non-null reference wrapped by Buffer.
        unsafe { av_buffer_unref(&mut self.0.as_ptr()) };
    }
}

fn open_device(path: Option<&CStr>) -> Result<Buffer, MediaError> {
    let mut device = null_mut();
    // SAFETY: FFmpeg writes an owned device reference on success; the
    // optional path is valid for the duration of the call.
    let result = unsafe {
        av_hwdevice_ctx_create(
            &mut device,
            AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
            path.map_or(null(), CStr::as_ptr),
            null_mut(),
            0,
        )
    };
    if result < 0 {
        return Err(av_error(result, "open a VA-API render device"));
    }
    Ok(Buffer(
        NonNull::new(device).expect("successful VA-API device allocation"),
    ))
}

fn render_nodes(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = directory.read_dir() else {
        return Vec::new();
    };
    let mut nodes: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.strip_prefix("renderD")
                    .is_some_and(|minor| minor.parse::<u32>().is_ok())
            })
        })
        .map(|entry| entry.path())
        .collect();
    nodes.sort_unstable();
    nodes
}

pub(super) fn try_devices<T>(
    directory: &Path,
    mut attempt: impl FnMut(Option<&CStr>) -> Result<T, MediaError>,
) -> Result<T, MediaError> {
    attempt(None).or_else(|default_error| {
        render_nodes(directory)
            .into_iter()
            .filter_map(|path| CString::new(path.as_os_str().as_bytes()).ok())
            .find_map(|path| attempt(Some(&path)).ok())
            .ok_or(default_error)
    })
}

pub(super) fn configure(context: &CodecContext, path: Option<&CStr>) -> Result<(), MediaError> {
    let device = open_device(path)?;
    // SAFETY: the caller has configured a fresh encoder. The pool retains
    // a reference to the device and the encoder takes ownership of the pool.
    unsafe {
        let frames = Buffer(
            NonNull::new(av_hwframe_ctx_alloc(device.0.as_ptr()))
                .ok_or_else(|| MediaError::Codec("allocate the VA-API frame pool".into()))?,
        );
        let raw = context.as_ptr();
        let pool = &mut *(*frames.0.as_ptr()).data.cast::<AVHWFramesContext>();
        pool.format = AVPixelFormat::AV_PIX_FMT_VAAPI;
        pool.sw_format = (*raw).pix_fmt;
        pool.width = (*raw).width;
        pool.height = (*raw).height;
        let result = av_hwframe_ctx_init(frames.0.as_ptr());
        if result < 0 {
            return Err(av_error(result, "initialize the VA-API frame pool"));
        }
        (*raw).pix_fmt = pool.format;
        (*raw).hw_frames_ctx = frames.into_raw();
    }
    Ok(())
}

/// # Safety
/// `source` must point to a valid software frame matching the VA-API pool.
pub(super) unsafe fn upload(
    context: &CodecContext,
    source: *const AVFrame,
) -> Result<Frame, MediaError> {
    let frame = Frame::empty()?;
    let raw = frame.as_ptr();
    // SAFETY: the caller supplies a live frame; the encoder owns the
    // initialized pool and `frame` owns the new surface reference.
    unsafe {
        let result = av_hwframe_get_buffer((*context.as_ptr()).hw_frames_ctx, raw, 0);
        if result < 0 {
            return Err(av_error(result, "allocate a VA-API surface"));
        }
        let result = av_hwframe_transfer_data(raw, source, 0);
        if result < 0 {
            return Err(av_error(result, "upload a VA-API frame"));
        }
        let result = av_frame_copy_props(raw, source);
        if result < 0 {
            return Err(av_error(result, "copy a VA-API frame's properties"));
        }
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drm_scan_finds_render_nodes_only_in_stable_order() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        for name in ["renderD129", "card0", "renderD128", "renderD-invalid"] {
            std::fs::File::create(path.join(name)).unwrap();
        }
        assert_eq!(
            render_nodes(path),
            [path.join("renderD128"), path.join("renderD129")]
        );
        let mut tried = Vec::new();
        let opened = try_devices(path, |device| {
            tried.push(device.map(|device| device.to_owned()));
            if device.is_some_and(|device| device.to_bytes().ends_with(b"renderD129")) {
                Ok(())
            } else {
                Err(MediaError::Codec("H.264 unsupported".into()))
            }
        });
        assert!(opened.is_ok());
        assert_eq!(
            tried,
            [
                None,
                Some(CString::new(path.join("renderD128").as_os_str().as_bytes()).unwrap()),
                Some(CString::new(path.join("renderD129").as_os_str().as_bytes()).unwrap())
            ]
        );
    }
}
