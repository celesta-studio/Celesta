use crate::clip::{ParentState, clip_coverage};
use crate::composite::blend_with_mode;
use crate::paint::fill_rect;
use crate::types::{Color, RgbaFrame};
use celesta_composition::Point;

pub(crate) fn render_placeholder(
    frame: &mut RgbaFrame,
    anchor: Point,
    state: &ParentState,
    color: Color,
    width: f64,
    height: f64,
) {
    let width = (width * state.scale.x.abs()).round() as i32;
    let height = (height * state.scale.y.abs()).round() as i32;
    let left = (state.position.x - f64::from(width) * anchor.x).round() as i32;
    let top = (state.position.y - f64::from(height) * anchor.y).round() as i32;
    let clip = &state.clip;
    let mode = state.blend_mode;
    fill_rect(
        frame,
        left,
        top,
        width,
        height,
        color,
        state.opacity,
        mode,
        clip,
    );

    let border = Color::rgba(255, 255, 255, 180);
    fill_rect(
        frame,
        left,
        top,
        width,
        2,
        border,
        state.opacity,
        mode,
        clip,
    );
    fill_rect(
        frame,
        left,
        top + height - 2,
        width,
        2,
        border,
        state.opacity,
        mode,
        clip,
    );
    fill_rect(
        frame,
        left,
        top,
        2,
        height,
        border,
        state.opacity,
        mode,
        clip,
    );
    fill_rect(
        frame,
        left + width - 2,
        top,
        2,
        height,
        border,
        state.opacity,
        mode,
        clip,
    );
}

#[derive(Clone, Debug)]
pub(crate) struct DecodedImage {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
}

pub(crate) fn render_image(
    frame: &mut RgbaFrame,
    image: &DecodedImage,
    anchor: Point,
    state: &ParentState,
) {
    render_image_pixels(
        frame,
        image.width,
        image.height,
        &image.pixels,
        anchor,
        state,
    );
}

pub(crate) fn render_image_pixels(
    frame: &mut RgbaFrame,
    image_width: u32,
    image_height: u32,
    pixels: &[u8],
    anchor: Point,
    state: &ParentState,
) {
    render_tinted_image_pixels(
        frame,
        image_width,
        image_height,
        pixels,
        anchor,
        state,
        [255; 4],
    );
}

/// `render_image_pixels` with every texel's straight colour and alpha
/// multiplied by `tint / 255`; white draws the image as it is.
pub(crate) fn render_tinted_image_pixels(
    frame: &mut RgbaFrame,
    image_width: u32,
    image_height: u32,
    pixels: &[u8],
    anchor: Point,
    state: &ParentState,
    tint: [u8; 4],
) {
    let multiply = |value: u8, by: u8| ((u16::from(value) * u16::from(by) + 127) / 255) as u8;
    let width = (f64::from(image_width) * state.scale.x.abs())
        .round()
        .max(1.0) as u32;
    let height = (f64::from(image_height) * state.scale.y.abs())
        .round()
        .max(1.0) as u32;
    let left = (state.position.x - f64::from(width) * anchor.x).round() as i32;
    let top = (state.position.y - f64::from(height) * anchor.y).round() as i32;
    // Only the destination pixels that land in the frame are visited, so a
    // zoomed-in image costs what it covers rather than its scaled size.
    let visible = |start: i32, size: u32, frame_size: u32| {
        let start = i64::from(start);
        let size = i64::from(size);
        (-start).clamp(0, size) as u32..(i64::from(frame_size) - start).clamp(0, size) as u32
    };
    let columns = visible(left, width, frame.width);
    for destination_y in visible(top, height, frame.height) {
        for destination_x in columns.clone() {
            let source_x = u64::from(destination_x) * u64::from(image_width) / u64::from(width);
            let source_y = u64::from(destination_y) * u64::from(image_height) / u64::from(height);
            let source_offset = ((source_y * u64::from(image_width) + source_x) * 4) as usize;
            let x = (i64::from(left) + i64::from(destination_x)) as i32;
            let y = (i64::from(top) + i64::from(destination_y)) as i32;
            let coverage = clip_coverage(&state.clip, x, y);
            if coverage == 0.0 {
                continue;
            }
            let destination_offset = ((y as u32 * frame.width + x as u32) * 4) as usize;
            blend_with_mode(
                &mut frame.pixels[destination_offset..destination_offset + 4],
                Color::rgba(
                    multiply(pixels[source_offset], tint[0]),
                    multiply(pixels[source_offset + 1], tint[1]),
                    multiply(pixels[source_offset + 2], tint[2]),
                    multiply(pixels[source_offset + 3], tint[3]),
                ),
                state.opacity * coverage,
                state.blend_mode,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::ParentState;

    #[test]
    fn scaled_image_samples_its_last_column_without_overflow() {
        // 4096 source columns scaled to 1_100_000 destination columns: the
        // last destination column times the source width is past u32::MAX.
        let image_width = 4096;
        let mut pixels = [0, 0, 255, 255].repeat(image_width as usize);
        let last = pixels.len() - 4;
        pixels[last..].copy_from_slice(&[255, 0, 0, 255]);
        let destination_width = 1_100_000.0;
        let mut frame = RgbaFrame {
            width: 4,
            height: 1,
            pixels: vec![0; 16],
        };
        let state = ParentState {
            position: Point {
                x: -(destination_width - 4.0),
                y: 0.0,
            },
            scale: Point {
                x: destination_width / f64::from(image_width),
                y: 1.0,
            },
            ..ParentState::default()
        };

        render_image_pixels(
            &mut frame,
            image_width,
            1,
            &pixels,
            Point { x: 0.0, y: 0.0 },
            &state,
        );

        assert_eq!(frame.pixels, [255, 0, 0, 255].repeat(4));
    }
}
