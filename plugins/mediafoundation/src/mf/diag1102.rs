//! Temporary diagnostics for #1102 (investigation branch only, never merged):
//! which HEVC decoder the source reader loads, and the NV12 output type's
//! color attributes at each step of `select_nv12`.
#![allow(
    clippy::all,
    clippy::pedantic,
    unsafe_op_in_unsafe_fn,
    missing_docs,
    unused_must_use,
    dead_code
)]

use std::path::Path;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{GUID, HSTRING, Interface, PWSTR};

const KEYS: &[(GUID, &str)] = &[
    (MF_MT_MAJOR_TYPE, "MF_MT_MAJOR_TYPE"),
    (MF_MT_SUBTYPE, "MF_MT_SUBTYPE"),
    (MF_MT_FRAME_SIZE, "MF_MT_FRAME_SIZE"),
    (MF_MT_FRAME_RATE, "MF_MT_FRAME_RATE"),
    (MF_MT_FRAME_RATE_RANGE_MAX, "MF_MT_FRAME_RATE_RANGE_MAX"),
    (MF_MT_PIXEL_ASPECT_RATIO, "MF_MT_PIXEL_ASPECT_RATIO"),
    (MF_MT_INTERLACE_MODE, "MF_MT_INTERLACE_MODE"),
    (MF_MT_YUV_MATRIX, "MF_MT_YUV_MATRIX"),
    (MF_MT_VIDEO_NOMINAL_RANGE, "MF_MT_VIDEO_NOMINAL_RANGE"),
    (MF_MT_VIDEO_CHROMA_SITING, "MF_MT_VIDEO_CHROMA_SITING"),
    (MF_MT_TRANSFER_FUNCTION, "MF_MT_TRANSFER_FUNCTION"),
    (MF_MT_VIDEO_PRIMARIES, "MF_MT_VIDEO_PRIMARIES"),
    (MF_MT_VIDEO_LIGHTING, "MF_MT_VIDEO_LIGHTING"),
    (MF_MT_DEFAULT_STRIDE, "MF_MT_DEFAULT_STRIDE"),
    (
        MF_MT_MINIMUM_DISPLAY_APERTURE,
        "MF_MT_MINIMUM_DISPLAY_APERTURE",
    ),
    (MF_MT_GEOMETRIC_APERTURE, "MF_MT_GEOMETRIC_APERTURE"),
    (MF_MT_PAN_SCAN_APERTURE, "MF_MT_PAN_SCAN_APERTURE"),
    (MF_MT_MPEG_SEQUENCE_HEADER, "MF_MT_MPEG_SEQUENCE_HEADER"),
    (MF_MT_MPEG2_PROFILE, "MF_MT_MPEG2_PROFILE"),
    (MF_MT_MPEG2_LEVEL, "MF_MT_MPEG2_LEVEL"),
    (MF_MT_VIDEO_PROFILE, "MF_MT_VIDEO_PROFILE"),
    (MF_MT_VIDEO_LEVEL, "MF_MT_VIDEO_LEVEL"),
    (MF_MT_AVG_BITRATE, "MF_MT_AVG_BITRATE"),
    (MF_MT_FIXED_SIZE_SAMPLES, "MF_MT_FIXED_SIZE_SAMPLES"),
    (
        MF_MT_ALL_SAMPLES_INDEPENDENT,
        "MF_MT_ALL_SAMPLES_INDEPENDENT",
    ),
    (MF_MT_SAMPLE_SIZE, "MF_MT_SAMPLE_SIZE"),
    (MF_MT_VIDEO_ROTATION, "MF_MT_VIDEO_ROTATION"),
    (MF_MT_ALPHA_MODE, "MF_MT_ALPHA_MODE"),
    (MF_MT_ORIGINAL_4CC, "MF_MT_ORIGINAL_4CC"),
    (MF_MT_COMPRESSED, "MF_MT_COMPRESSED"),
    (
        MF_MT_DECODER_USE_MAX_RESOLUTION,
        "MF_MT_DECODER_USE_MAX_RESOLUTION",
    ),
    (MF_MT_DECODER_MAX_DPB_COUNT, "MF_MT_DECODER_MAX_DPB_COUNT"),
    (MF_MT_MAX_LUMINANCE_LEVEL, "MF_MT_MAX_LUMINANCE_LEVEL"),
    (MF_MT_D3D_RESOURCE_VERSION, "MF_MT_D3D_RESOURCE_VERSION"),
    (MFT_FRIENDLY_NAME_Attribute, "MFT_FRIENDLY_NAME_Attribute"),
    (
        MFT_TRANSFORM_CLSID_Attribute,
        "MFT_TRANSFORM_CLSID_Attribute",
    ),
    (MF_TRANSFORM_FLAGS_Attribute, "MF_TRANSFORM_FLAGS_Attribute"),
    (MF_TRANSFORM_ASYNC, "MF_TRANSFORM_ASYNC"),
    (MF_SA_D3D11_AWARE, "MF_SA_D3D11_AWARE"),
    (MF_SA_D3D_AWARE, "MF_SA_D3D_AWARE"),
    (
        MFT_ENUM_HARDWARE_URL_Attribute,
        "MFT_ENUM_HARDWARE_URL_Attribute",
    ),
    (
        MFT_ENUM_HARDWARE_VENDOR_ID_Attribute,
        "MFT_ENUM_HARDWARE_VENDOR_ID_Attribute",
    ),
    (MFT_CODEC_MERIT_Attribute, "MFT_CODEC_MERIT_Attribute"),
    (MFT_INPUT_TYPES_Attributes, "MFT_INPUT_TYPES_Attributes"),
    (MFT_OUTPUT_TYPES_Attributes, "MFT_OUTPUT_TYPES_Attributes"),
    (MFSampleExtension_CleanPoint, "MFSampleExtension_CleanPoint"),
];

const CATEGORIES: &[(GUID, &str)] = &[
    (MFT_CATEGORY_VIDEO_DECODER, "VIDEO_DECODER"),
    (MFT_CATEGORY_VIDEO_PROCESSOR, "VIDEO_PROCESSOR"),
    (MFT_CATEGORY_VIDEO_EFFECT, "VIDEO_EFFECT"),
];

fn key_name(key: &GUID) -> String {
    KEYS.iter()
        .chain(CATEGORIES)
        .find(|(g, _)| g == key)
        .map_or_else(|| format!("{key:?}"), |(_, n)| (*n).to_owned())
}

fn subtype_name(g: &GUID) -> String {
    if *g == MFMediaType_Video {
        return "Video".into();
    }
    if *g == MFVideoFormat_RGB32 {
        return "RGB32".into();
    }
    if *g == MFVideoFormat_ARGB32 {
        return "ARGB32".into();
    }
    let tail = (
        0x0000u16,
        0x0010u16,
        [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
    );
    if (g.data2, g.data3, g.data4) == tail {
        let b = g.data1.to_le_bytes();
        if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
            return format!("'{}'", String::from_utf8_lossy(&b));
        }
    }
    format!("{g:?}")
}

unsafe fn string_attr(a: &IMFAttributes, key: &GUID) -> Option<String> {
    let mut value = PWSTR::null();
    let mut length = 0;
    a.GetAllocatedString(key, &mut value, &mut length).ok()?;
    let text = value.to_string().ok();
    CoTaskMemFree(Some(value.0.cast_const().cast()));
    text
}

unsafe fn blob_attr(a: &IMFAttributes, key: &GUID) -> Option<Vec<u8>> {
    let mut bytes = vec![0; a.GetBlobSize(key).ok()? as usize];
    a.GetBlob(key, &mut bytes, None).ok()?;
    Some(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Every attribute of `a`, one per line.
pub unsafe fn dump(label: &str, a: &IMFAttributes) {
    let count = a.GetCount().unwrap_or(0);
    println!("    [{label}] {count} attributes");
    for index in 0..count {
        let mut key = GUID::zeroed();
        if a.GetItemByIndex(index, &mut key, None).is_err() {
            continue;
        }
        let name = key_name(&key);
        let value = match a.GetItemType(&key) {
            Ok(t) if t == MF_ATTRIBUTE_UINT32 => {
                let v = a.GetUINT32(&key).unwrap_or(0);
                format!("u32 {v} (0x{v:x})")
            }
            Ok(t) if t == MF_ATTRIBUTE_UINT64 => {
                let v = a.GetUINT64(&key).unwrap_or(0);
                format!("u64 {v} = ({}, {})", v >> 32, v as u32)
            }
            Ok(t) if t == MF_ATTRIBUTE_DOUBLE => format!("f64 {}", a.GetDouble(&key).unwrap_or(0.)),
            Ok(t) if t == MF_ATTRIBUTE_GUID => {
                let g = a.GetGUID(&key).unwrap_or_default();
                format!("guid {} {g:?}", subtype_name(&g))
            }
            Ok(t) if t == MF_ATTRIBUTE_STRING => {
                format!("str {:?}", string_attr(a, &key).unwrap_or_default())
            }
            Ok(t) if t == MF_ATTRIBUTE_BLOB => {
                let b = blob_attr(a, &key).unwrap_or_default();
                if key == MF_MT_MINIMUM_DISPLAY_APERTURE
                    || key == MF_MT_GEOMETRIC_APERTURE
                    || key == MF_MT_PAN_SCAN_APERTURE
                {
                    if b.len() == std::mem::size_of::<MFVideoArea>() {
                        let area = b.as_ptr().cast::<MFVideoArea>().read_unaligned();
                        format!(
                            "area x={}+{}/65536 y={}+{}/65536 {}x{}",
                            area.OffsetX.value,
                            area.OffsetX.fract,
                            area.OffsetY.value,
                            area.OffsetY.fract,
                            area.Area.cx,
                            area.Area.cy
                        )
                    } else {
                        format!("blob {} bytes", b.len())
                    }
                } else {
                    format!("blob {} bytes {}", b.len(), hex(&b[..b.len().min(48)]))
                }
            }
            Ok(t) if t == MF_ATTRIBUTE_IUNKNOWN => "IUnknown".into(),
            Ok(t) => format!("type {}", t.0),
            Err(e) => format!("type? {e}"),
        };
        println!("      {name} = {value}");
    }
}

fn opt(v: Option<u32>) -> String {
    v.map_or_else(|| "-".into(), |v| v.to_string())
}

/// The five color attributes, subtype, and size of `t` on one line.
pub unsafe fn color_line(label: &str, t: &IMFMediaType) {
    let u = |k: &GUID| t.GetUINT32(k).ok();
    let size = t
        .GetUINT64(&MF_MT_FRAME_SIZE)
        .ok()
        .map(|v| (v >> 32, v as u32));
    println!(
        "  COLOR {label}: subtype={} size={size:?} matrix={} range={} chroma={} transfer={} primaries={} stride={} count={}",
        t.GetGUID(&MF_MT_SUBTYPE)
            .map(|g| subtype_name(&g))
            .unwrap_or_default(),
        opt(u(&MF_MT_YUV_MATRIX)),
        opt(u(&MF_MT_VIDEO_NOMINAL_RANGE)),
        opt(u(&MF_MT_VIDEO_CHROMA_SITING)),
        opt(u(&MF_MT_TRANSFER_FUNCTION)),
        opt(u(&MF_MT_VIDEO_PRIMARIES)),
        u(&MF_MT_DEFAULT_STRIDE).map_or_else(|| "-".into(), |v| (v as i32).to_string()),
        t.GetCount().unwrap_or(0),
    );
}

fn media_type_attrs(t: &IMFMediaType) -> IMFAttributes {
    t.cast().expect("IMFMediaType is IMFAttributes")
}

/// Starts COM and Media Foundation for this thread; never shut down (test only).
pub fn start() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    }
}

/// The video decoders `MFTEnumEx` lists for H.264 and HEVC, with every flag.
pub fn enumerate() {
    start();
    for (name, subtype) in [("HEVC", MFVideoFormat_HEVC), ("H264", MFVideoFormat_H264)] {
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: subtype,
        };
        for (flags_name, flags) in [
            ("ALL", MFT_ENUM_FLAG_ALL),
            (
                "SYNC|ASYNC|HARDWARE|LOCAL|SORTANDFILTER",
                MFT_ENUM_FLAG(
                    MFT_ENUM_FLAG_SYNCMFT.0
                        | MFT_ENUM_FLAG_ASYNCMFT.0
                        | MFT_ENUM_FLAG_HARDWARE.0
                        | MFT_ENUM_FLAG_LOCALMFT.0
                        | MFT_ENUM_FLAG_SORTANDFILTER.0,
                ),
            ),
            (
                "SYNC|SORTANDFILTER (default)",
                MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0),
            ),
        ] {
            let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut count = 0u32;
            let result = unsafe {
                MFTEnumEx(
                    MFT_CATEGORY_VIDEO_DECODER,
                    flags,
                    Some(&input),
                    None,
                    &mut activates,
                    &mut count,
                )
            };
            println!("ENUM {name} decoders, flags {flags_name}: {result:?} count={count}");
            if activates.is_null() {
                continue;
            }
            unsafe {
                for (index, activate) in std::slice::from_raw_parts_mut(activates, count as usize)
                    .iter_mut()
                    .enumerate()
                {
                    let Some(activate) = activate.take() else {
                        continue;
                    };
                    let a: IMFAttributes = activate.cast().unwrap();
                    let friendly = string_attr(&a, &MFT_FRIENDLY_NAME_Attribute);
                    let clsid = a.GetGUID(&MFT_TRANSFORM_CLSID_Attribute).ok();
                    let flags = a.GetUINT32(&MF_TRANSFORM_FLAGS_Attribute).ok();
                    let url = string_attr(&a, &MFT_ENUM_HARDWARE_URL_Attribute);
                    let vendor = string_attr(&a, &MFT_ENUM_HARDWARE_VENDOR_ID_Attribute);
                    let merit = a.GetUINT32(&MFT_CODEC_MERIT_Attribute).ok();
                    let outputs = blob_attr(&a, &MFT_OUTPUT_TYPES_Attributes)
                        .map(|b| {
                            b.chunks_exact(32)
                                .map(|c| {
                                    let info = c
                                        .as_ptr()
                                        .cast::<MFT_REGISTER_TYPE_INFO>()
                                        .read_unaligned();
                                    subtype_name(&info.guidSubtype)
                                })
                                .collect::<Vec<_>>()
                                .join(",")
                        })
                        .unwrap_or_default();
                    println!(
                        "  #{index} {friendly:?} clsid={clsid:?} flags={flags:?} hw_url={url:?} vendor={vendor:?} merit={merit:?} outputs=[{outputs}]"
                    );
                }
                CoTaskMemFree(Some(activates.cast_const().cast()));
            }
        }
    }
}

/// The transforms the reader holds for `stream`, with their types.
unsafe fn chain(
    label: &str,
    reader: &IMFSourceReader,
    stream: u32,
    available: bool,
) -> Option<IMFTransform> {
    let Ok(ex) = reader.cast::<IMFSourceReaderEx>() else {
        println!("  CHAIN {label}: no IMFSourceReaderEx");
        return None;
    };
    let mut decoder = None;
    println!("  CHAIN {label}:");
    for index in 0..8 {
        let mut category = GUID::zeroed();
        let mut transform = None;
        if let Err(e) = ex.GetTransformForStream(stream, index, Some(&mut category), &mut transform)
        {
            println!("    (end at #{index}: {e})");
            break;
        }
        let Some(transform) = transform else { break };
        let attributes = transform.GetAttributes().ok();
        let name = attributes
            .as_ref()
            .and_then(|a| string_attr(a, &MFT_FRIENDLY_NAME_Attribute));
        let clsid = attributes
            .as_ref()
            .and_then(|a| a.GetGUID(&MFT_TRANSFORM_CLSID_Attribute).ok());
        println!(
            "    #{index} category={} name={name:?} clsid={clsid:?}",
            key_name(&category)
        );
        if let Some(a) = &attributes {
            dump(&format!("#{index} transform attributes"), a);
        }
        match transform.GetInputCurrentType(0) {
            Ok(t) => color_line(&format!("{label} #{index} input current"), &t),
            Err(e) => println!("    #{index} input current: {e}"),
        }
        match transform.GetOutputCurrentType(0) {
            Ok(t) => {
                color_line(&format!("{label} #{index} output current"), &t);
                dump(&format!("#{index} output current"), &media_type_attrs(&t));
            }
            Err(e) => println!("    #{index} output current: {e}"),
        }
        if available {
            for k in 0..64 {
                match transform.GetOutputAvailableType(0, k) {
                    Ok(t) => color_line(&format!("{label} #{index} output available {k}"), &t),
                    Err(_) => break,
                }
            }
        }
        if category == MFT_CATEGORY_VIDEO_DECODER {
            decoder = Some(transform);
        }
    }
    decoder
}

fn flag_names(flags: u32) -> String {
    let mut names = Vec::new();
    for (bit, name) in [
        (MF_SOURCE_READERF_ERROR.0, "ERROR"),
        (MF_SOURCE_READERF_ENDOFSTREAM.0, "ENDOFSTREAM"),
        (MF_SOURCE_READERF_NEWSTREAM.0, "NEWSTREAM"),
        (
            MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0,
            "NATIVEMEDIATYPECHANGED",
        ),
        (
            MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0,
            "CURRENTMEDIATYPECHANGED",
        ),
        (MF_SOURCE_READERF_STREAMTICK.0, "STREAMTICK"),
        (MF_SOURCE_READERF_ALLEFFECTSREMOVED.0, "ALLEFFECTSREMOVED"),
    ] {
        if flags & bit as u32 != 0 {
            names.push(name);
        }
    }
    format!("0x{flags:x} [{}]", names.join("|"))
}

/// The NV12 bytes of `sample` (coded `width`x`height`, `stride` or the
/// buffer's pitch), cropped to `dw`x`dh` at the top left.
unsafe fn nv12_bytes(
    sample: &IMFSample,
    width: u32,
    height: u32,
    stride: Option<i32>,
    dw: u32,
    dh: u32,
) -> Option<Vec<u8>> {
    let buffer = sample.GetBufferByIndex(0).ok()?;
    let (pointer, pitch, two) = if let Ok(two) = buffer.cast::<IMF2DBuffer>() {
        let mut scan = std::ptr::null_mut();
        let mut pitch = 0;
        two.Lock2D(&mut scan, &mut pitch).ok()?;
        (scan, pitch as isize, Some(two))
    } else {
        let mut data = std::ptr::null_mut();
        let mut length = 0;
        buffer.Lock(&mut data, None, Some(&mut length)).ok()?;
        println!("    buffer: 1D, {length} bytes");
        (data, stride.unwrap_or(width as i32) as isize, None)
    };
    println!("    buffer: pitch={pitch} 2D={}", two.is_some());
    let mut out = Vec::with_capacity((dw * dh * 3 / 2) as usize);
    for y in 0..dh as isize {
        let row = pointer.offset(y * pitch);
        out.extend_from_slice(std::slice::from_raw_parts(row, dw as usize));
    }
    let uv = pointer.offset(pitch * height as isize);
    for y in 0..(dh / 2) as isize {
        let row = uv.offset(y * pitch);
        out.extend_from_slice(std::slice::from_raw_parts(row, dw as usize));
    }
    if let Some(two) = two {
        two.Unlock2D();
    } else {
        buffer.Unlock();
    }
    Some(out)
}

/// Opens `path` as `select_nv12` does (`advanced` turns on advanced video
/// processing; `upfront` sets the colors on the partial type), prints the
/// output type at each step, and gives the first frame's NV12 bytes cropped
/// to `dw`x`dh`.
pub fn run(
    path: &Path,
    label: &str,
    advanced: bool,
    upfront: bool,
    dw: u32,
    dh: u32,
) -> Option<Vec<u8>> {
    start();
    let label = format!(
        "{label}{}{}",
        if advanced { "+advanced" } else { "" },
        if upfront { "+upfront" } else { "" }
    );
    println!("=== RUN {label} ({})", path.display());
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).ok()?;
        let attributes = attributes?;
        if advanced {
            attributes
                .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
                .ok()?;
        }
        let reader = match MFCreateSourceReaderFromURL(&HSTRING::from(path), &attributes) {
            Ok(r) => r,
            Err(e) => {
                println!("  MFCreateSourceReaderFromURL: {e}");
                return None;
            }
        };
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let native = reader.GetNativeMediaType(stream, 0).ok()?;
        color_line(&format!("{label} 1 native"), &native);
        dump("native", &media_type_attrs(&native));
        chain(&format!("{label} before selection"), &reader, stream, false);

        reader
            .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
            .ok();
        reader.SetStreamSelection(stream, true).ok();
        let partial = MFCreateMediaType().ok()?;
        partial.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok();
        partial.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok();
        if upfront {
            partial.SetUINT32(&MF_MT_YUV_MATRIX, 1).ok();
            partial.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, 2).ok();
            partial.SetUINT32(&MF_MT_VIDEO_CHROMA_SITING, 5).ok();
        }
        let result = reader.SetCurrentMediaType(stream, None, &partial);
        println!("  SetCurrentMediaType(partial NV12): {result:?}");
        let current = reader.GetCurrentMediaType(stream).ok()?;
        color_line(&format!("{label} 2 after select_output"), &current);
        dump("after select_output", &media_type_attrs(&current));
        let decoder = chain(
            &format!("{label} after select_output"),
            &reader,
            stream,
            true,
        );

        current.SetUINT32(&MF_MT_YUV_MATRIX, 1).ok();
        current.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, 2).ok();
        current.SetUINT32(&MF_MT_VIDEO_CHROMA_SITING, 5).ok();
        color_line(&format!("{label} 3 after SetUINT32"), &current);
        let result = reader.SetCurrentMediaType(stream, None, &current);
        println!("  SetCurrentMediaType(NV12 color): {result:?}");
        if let Some(decoder) = &decoder {
            match decoder.GetOutputCurrentType(0) {
                Ok(t) => color_line(
                    &format!("{label} 4 decoder output current after SetCurrentMediaType"),
                    &t,
                ),
                Err(e) => println!("  decoder output current: {e}"),
            }
        }
        let current = reader.GetCurrentMediaType(stream).ok()?;
        color_line(
            &format!("{label} 5 GetCurrentMediaType after SetCurrentMediaType"),
            &current,
        );
        dump("after SetCurrentMediaType", &media_type_attrs(&current));
        chain(
            &format!("{label} after SetCurrentMediaType"),
            &reader,
            stream,
            false,
        );

        // The decoder's own answer to the colored type.
        if let Some(decoder) = &decoder {
            let probe = MFCreateMediaType().ok()?;
            current.CopyAllItems(&probe).ok();
            probe.SetUINT32(&MF_MT_YUV_MATRIX, 1).ok();
            probe.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, 2).ok();
            probe.SetUINT32(&MF_MT_VIDEO_CHROMA_SITING, 5).ok();
            let test = decoder.SetOutputType(0, &probe, MFT_SET_TYPE_TEST_ONLY.0 as u32);
            println!("  decoder SetOutputType(colored, TEST_ONLY): {test:?}");
        }

        let mut frame = None;
        for index in 0..4 {
            let mut flags = 0u32;
            let mut time = 0i64;
            let mut sample = None;
            let result = reader.ReadSample(
                stream,
                0,
                None,
                Some(&mut flags),
                Some(&mut time),
                Some(&mut sample),
            );
            println!(
                "  ReadSample #{index}: {result:?} flags={} time={time} sample={}",
                flag_names(flags),
                sample.is_some()
            );
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 || index == 0 {
                if let Ok(current) = reader.GetCurrentMediaType(stream) {
                    color_line(
                        &format!("{label} 6 GetCurrentMediaType after ReadSample #{index}"),
                        &current,
                    );
                    if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                        dump("after type change", &media_type_attrs(&current));
                    }
                }
                if let Some(decoder) = &decoder {
                    if let Ok(t) = decoder.GetOutputCurrentType(0) {
                        color_line(
                            &format!("{label} 6 decoder output current after ReadSample #{index}"),
                            &t,
                        );
                    }
                }
                // Round 2: re-apply the colors to the changed type.
                if !upfront
                    && !advanced
                    && flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0
                    && let Ok(changed) = reader.GetCurrentMediaType(stream)
                {
                    changed.SetUINT32(&MF_MT_YUV_MATRIX, 1).ok();
                    changed.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, 2).ok();
                    changed.SetUINT32(&MF_MT_VIDEO_CHROMA_SITING, 5).ok();
                    let result = reader.SetCurrentMediaType(stream, None, &changed);
                    println!("  REAPPLY after ReadSample #{index}: SetCurrentMediaType {result:?}");
                    if let Ok(again) = reader.GetCurrentMediaType(stream) {
                        color_line(
                            &format!("{label} 7 GetCurrentMediaType after re-apply"),
                            &again,
                        );
                    }
                    if let Some(decoder) = &decoder
                        && let Ok(t) = decoder.GetOutputCurrentType(0)
                    {
                        color_line(
                            &format!("{label} 7 decoder output current after re-apply"),
                            &t,
                        );
                    }
                }
            }
            if index > 0 && !upfront && !advanced {
                if let Ok(current) = reader.GetCurrentMediaType(stream) {
                    color_line(
                        &format!("{label} 8 GetCurrentMediaType after ReadSample #{index}"),
                        &current,
                    );
                }
            }
            if let Some(sample) = sample {
                if frame.is_none() {
                    let a: IMFAttributes = sample.cast().unwrap();
                    dump("first sample attributes", &a);
                    let current = reader.GetCurrentMediaType(stream).ok()?;
                    let size = current.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
                    let stride = current
                        .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                        .ok()
                        .map(|v| v as i32);
                    frame = nv12_bytes(&sample, (size >> 32) as u32, size as u32, stride, dw, dh);
                }
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        if !upfront && !advanced {
            chain(&format!("{label} after reading"), &reader, stream, false);
        }
        frame
    }
}

/// Opens `path` with advanced video processing and RGB32 output, as the
/// RGBA fallback does; prints the chain and types, and gives the first
/// frame's size and its per-row mean of the green channel.
pub fn run_rgb(path: &Path, label: &str) -> Option<(u32, u32, Vec<f64>)> {
    start();
    println!("=== RGB32 {label} ({})", path.display());
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).ok()?;
        let attributes = attributes?;
        attributes
            .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
            .ok()?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path), &attributes).ok()?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader
            .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
            .ok();
        reader.SetStreamSelection(stream, true).ok();
        let partial = MFCreateMediaType().ok()?;
        partial.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok();
        partial.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok();
        println!(
            "  SetCurrentMediaType(RGB32): {:?}",
            reader.SetCurrentMediaType(stream, None, &partial)
        );
        let current = reader.GetCurrentMediaType(stream).ok()?;
        color_line(&format!("{label} RGB32 after select"), &current);
        dump("RGB32 after select", &media_type_attrs(&current));
        chain(&format!("{label} RGB32"), &reader, stream, false);
        let mut flags = 0u32;
        let mut sample = None;
        reader
            .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))
            .ok()?;
        println!("  RGB32 ReadSample #0 flags={}", flag_names(flags));
        let current = reader.GetCurrentMediaType(stream).ok()?;
        color_line(&format!("{label} RGB32 after ReadSample"), &current);
        dump("RGB32 after ReadSample", &media_type_attrs(&current));
        chain(
            &format!("{label} RGB32 after ReadSample"),
            &reader,
            stream,
            false,
        );
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
        let (w, h) = ((size >> 32) as u32, size as u32);
        let stride = current
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .ok()
            .map(|v| v as i32);
        let buffer = sample?.ConvertToContiguousBuffer().ok()?;
        let mut data = std::ptr::null_mut();
        let mut length = 0;
        buffer.Lock(&mut data, None, Some(&mut length)).ok()?;
        let pitch = stride.unwrap_or(w as i32 * 4);
        println!("  RGB32 buffer {length} bytes, stride {pitch}");
        let mut rows = Vec::new();
        for y in 0..h as isize {
            let row = if pitch < 0 {
                data.offset((h as isize - 1 - y) * (-pitch) as isize)
            } else {
                data.offset(y * pitch as isize)
            };
            let pixels = std::slice::from_raw_parts(row, w as usize * 4);
            let sum: u64 = pixels.chunks_exact(4).map(|p| u64::from(p[1])).sum();
            rows.push(sum as f64 / w as f64);
        }
        buffer.Unlock().ok();
        Some((w, h, rows))
    }
}
