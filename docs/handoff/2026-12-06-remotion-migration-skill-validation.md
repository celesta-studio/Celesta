# Remotion migration skill: sample validation (2026-12-06)

## Specification

Use the migration skill to port two official Remotion samples. Inspect each
Celesta entry, compare rendered PNGs with the Remotion reference, and produce a
CLI MP4. Fix gaps found in the skill without checking the samples or outputs
into Celesta.

## Results

| Sample and source revision | Port and export |
| --- | --- |
| [template-helloworld](https://github.com/remotion-dev/template-helloworld/tree/9e62d0d1da1953463a4d77ed635928d8d3635dfe), `HelloWorld` | Ported the main composition, logo, title and hint, including the hidden sequence offsets and final fade. 1920×1080, 30 fps, 150 frames, 5 s, H.264, no audio. |
| [template-audiogram](https://github.com/remotion-dev/template-audiogram/tree/7e94b47bda632567c44c592a1b2ef5992e1d8517), `Audiogram` | Ported default props for the original image and WAV, calculated frame count, timed captions, and an offline-sampled waveform. 1080×1080, 30 fps, 814 frames, 27.134 s container duration, H.264 and stereo 48 kHz AAC. |

Neither is a pixel-identical port. HelloWorld uses Celesta springs and shapes
in place of Remotion's spring easing, perceptual scaling, and SVG DOM. The
logo center and title layout differ slightly. A blank first frame and the
initial low-contrast hint reflect the source fades. The separately listed
Logo and Title compositions were not ported. Audiogram uses an offline PCM
waveform and Celesta text layout rather than Remotion's audio hook and
browser-measured captions. Waveform shape, caption wrapping, and highlights
differ. Studio interactivity and Audiogram's other visualizer settings were
not ported.

## Skill changes and checks

- Document wrapper timing, interpolation output types, easing differences,
  explicit pivots, and SVG path coordinates.
- Document where project properties come from, when to use `prepare()` or
  fixed-input preprocessing, and how to preserve duration rounding.
- Add reference-still, native inspection and plugin preflight advice,
  explicit stream verification, and guidance on reporting waveform and
  caption differences.
- Built the source exporter with `cargo build --locked -p celesta-exporter`.
  Used Mesa Vulkan and the released 0.11.0 standard FFmpeg and x264 plugins.
  Selected boundary and end frames passed native inspection without missing
  media or evaluation errors. Visually compared stills at frame 60 and frame
  150 respectively. Probed both full MP4s; decoded Audiogram audio correlated
  above 0.999 with the source WAV in three time windows. Audio was not
  auditioned.
- Entries live in `~/remotion-samples/`. The PNG comparisons, MP4s, native
  inspection logs, and ffprobe JSON are under `~/remotion-samples/out/`.
