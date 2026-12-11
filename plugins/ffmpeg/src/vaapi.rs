use crate::ffi::{CodecContext, Frame, av_error};
use celesta_media::MediaError;
use ffmpeg_sys_next::{
    AVBufferRef, AVFrame, AVHWDeviceType, AVHWFramesContext, AVPixelFormat, av_buffer_unref,
    av_frame_copy_props, av_hwdevice_ctx_create, av_hwframe_ctx_alloc, av_hwframe_ctx_init,
    av_hwframe_get_buffer, av_hwframe_transfer_data,
};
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

pub(super) fn configure(context: &CodecContext) -> Result<(), MediaError> {
    // SAFETY: the caller has configured a fresh encoder. FFmpeg creates an
    // owned device reference and a pool taking its own reference to the
    // device; the encoder context takes ownership of the initialized pool.
    unsafe {
        let mut device = null_mut();
        let result = av_hwdevice_ctx_create(
            &mut device,
            AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
            null(),
            null_mut(),
            0,
        );
        if result < 0 {
            return Err(av_error(result, "open a VA-API render device"));
        }
        let device = Buffer(NonNull::new(device).expect("successful VA-API device allocation"));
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
