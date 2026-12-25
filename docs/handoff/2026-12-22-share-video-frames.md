# Share a video frame between motion blur samples and trail copies

A `<MotionBlur>` draws its children 8 times by default and a `<Trail>` 5
times, and a `<Video>` inside is the same layer id, file and time each time.
The renderer asked the media plugin for the frame, copied it and uploaded it
every time. The repeated time also stopped decode-ahead, which needs two
equal, positive steps (`MediaProcess::predict`).

## What is shared

`GpuRenderer::video_frames` (`SharedVideoFrame`) holds the frames of the
render being prepared, replacing `plane_video_frames`, which did this only
between measuring and drawing a plane.

- A decoded frame is keyed by layer id, path and exact source time (after a
  looping video's time is wrapped). Layers with other ids have decode
  sessions of their own and never share.
- A frame has at most two textures, without mipmaps and with them. The
  texture limit and the render quality, which also affect a texture, are the
  same for a whole render.
- Everything is dropped when the walk over the layers ends, also when it
  fails. A kept entry would hold a texture `VideoUploads` could not reuse, and
  the next render asks for its frames again.
- Until the walk ends, each video layer's decoded pixels stay in memory, as a
  plane's already did, so a layer drawn with and without mipmaps is still
  asked for once. A scene with several videos holds one frame of each in RAM
  for that long (12.4 MB for 4K NV12) where it held one at a time.

- The texture cache `GpuRenderer::textures` and its budget
  ([GPU texture budget](2026-12-22-gpu-texture-budget.md)) are separate: video
  does not use that cache, so shared frames neither count towards the budget
  nor outlive the render.

## Checks

`crates/gpu-renderer/src/tests/video_sharing.rs` counts requests, uploads and
bytes for RGBA and NV12, and compares each scene's pixels with the same scene
under ids that share nothing. `crates/exporter/tests/integration/shared_video.rs`
(Unix) reads what a real plugin process is asked for with decode-ahead on, past
the end of the video and looping.

Exports of the scene below with a 960x540 RGBA clip of 20 frames, 24 frames
each, through the lossless test codec on lavapipe (`decodeVideo` requests
counted on the plugin's stdin; one of the 25 is asked ahead and not used):

| Mode | Requests: main → branch | Pixels in the answers |
| --- | ---: | ---: |
| `blur` | 192 → 25 | 398.1 → 51.8 MB |
| `trail` | 110 → 25 | 228.1 → 51.8 MB |
| `plain` | 25 → 25 | 51.8 → 51.8 MB |

All three output files are byte-identical between main and the branch. Main
was `20fb15a3`; on `9fa8037a` (2026-12-25), which has the texture budget, the
counts are the same and the files again identical. The figures below are from
`20fb15a3`.

A video drawn once pays one small heap allocation a frame, its layer id's.
`prepare_draws` for one 4K video layer, NV12 and RGBA, with and without
mipmaps, on main and the branch: one request, one upload, the same bytes
staged, no texture or staging buffer made after the first frames, one of each
kept, and exactly one more allocation (4 bytes for the id `clip`) on the
branch.

### On a Mac

M5, the script's 4K H.264 scene, 300 frames, medians of rounds 1 to 5. The
stills were identical in every mode. The machine was under other load and main
always ran first, so the times are indicative only:

| Mode | Render: main → branch | Peak footprint: main → branch |
| --- | ---: | ---: |
| `blur` | 10.20 → 4.31 s | 825 → 466 MB |
| `trail` | 7.71 → 2.60 s | 623 → 362 MB |
| `plain` | 2.24 → 2.50 s | 355 → 360 MB |

`plain` was then compared by counters, in 5 alternating pairs, against two
pairs of main with itself. The branch is within main's own spread:

| `plain`, exporter process | Branch against main, median | Main against main |
| --- | ---: | ---: |
| Instructions retired | +0.44% | −0.85 to +1.18% |
| Cycles | +5.68% | −1.31 to +8.94% |
| Peak footprint | +4.3 MB | +3 to +37 MB |

## Measuring time and memory on a Mac

Needs Xcode's command line tools, mise, and Homebrew's `ffmpeg@8`. Save this
as `video-share.sh` and run `bash video-share.sh` at the root of a checkout.
The FFmpeg plugin has no H.264 encoder on macOS, so the MP4s need the
AVFoundation plugin too. The script stops at the first export that fails.

```sh
set -euo pipefail
git fetch origin
export W="$HOME/celesta-video-share"
export FF="$(brew --prefix ffmpeg@8)"
export PKG_CONFIG_PATH="$FF/lib/pkgconfig"
mkdir -p "$W"
git worktree add --detach "$W/main" "$(git merge-base origin/main origin/hina-orca-bot/ballyhoo)"
git worktree add --detach "$W/branch" origin/hina-orca-bot/ballyhoo
"$FF/bin/ffmpeg" -y -f lavfi -i testsrc2=size=3840x2160:rate=30:duration=10 \
  -c:v libx264 -preset fast -pix_fmt yuv420p "$W/clip.mp4"
cat > "$W/video-blur.tsx" <<'TSX'
import { Composition, MotionBlur, Rect, Trail, Video, defineProjectProperties, useCurrentFrame } from '@celesta.studio/react';
import { useProjectProperty } from '@celesta.studio/project';
defineProjectProperties({
  file: { type: 'string', label: 'File', defaultValue: 'clip.mp4' },
  mode: { type: 'string', label: 'Mode', defaultValue: 'blur' },
  frames: { type: 'number', label: 'Frames', defaultValue: 300, min: 1, step: 1 },
});
function Moving() {
  const frame = useCurrentFrame();
  const file = useProjectProperty<string>('file');
  return <Video src={file} width={1280} x={320 + 300 * Math.sin(frame / 8)} y={180} muted />;
}
export default function Root() {
  const mode = useProjectProperty<string>('mode');
  const frames = useProjectProperty<number>('frames');
  return (
    <Composition width={1920} height={1080} fps={30} durationInFrames={frames}>
      <Rect width={1920} height={1080} fill="#1B1D24" />
      {mode === 'trail' ? <Trail><Moving /></Trail> : mode === 'plain' ? <Moving /> : <MotionBlur><Moving /></MotionBlur>}
    </Composition>
  );
}
TSX
for tree in main branch; do (
  cd "$W/$tree" && mise trust && mise install &&
  mise exec -- pnpm install --frozen-lockfile &&
  mise exec -- pnpm --dir packages/react run codegen &&
  mise exec -- pnpm run build:runtime &&
  mise exec -- node scripts/plugins/build.mts plugins/ffmpeg plugins/avfoundation &&
  mise exec -- cargo build --release --locked -p celesta-exporter &&
  cp "$W/clip.mp4" "$W/video-blur.tsx" packages/cli/examples/
) || exit 1; done

# round,tree,mode,render s,wall s,peak MB,instructions (millions)
for round in 0 1 2 3 4 5; do
  # Each tree goes first in every other round.
  if [ $((round % 2)) = 0 ]; then order="main branch"; else order="branch main"; fi
  for mode in blur trail plain; do for tree in $order; do (
    cd "$W/$tree" || exit 1
    if ! CELESTA_EXPORT_TIMING=1 mise exec -- /usr/bin/time -l \
      target/release/celesta-exporter --plugin-dir "$PWD/plugins/dist" \
      --react packages/cli/examples/video-blur.tsx "$W/$tree-$mode.mp4" \
      --overwrite --props "{\"mode\":\"$mode\"}" 2> "$W/log" > /dev/null
    then cat "$W/log" >&2; echo "failed: $tree $mode" >&2; exit 1; fi
    awk -v id="$round,$tree,$mode" '/timing: render/ {r = $4} / real / {w = $1}
      /peak memory footprint/ {p = $1 / 1e6} /instructions retired/ {i = $1 / 1e6}
      END {print id "," r "," w "," p "," i}' "$W/log"
  ) || exit 1; done; done
done | tee "$W/results.csv" || exit 1

# Pixels: no difference may be printed
for mode in blur trail plain; do
  for tree in main branch; do (
    cd "$W/$tree" && rm -rf "$W/stills-$tree" && mkdir "$W/stills-$tree" &&
    mise exec -- target/release/celesta-exporter \
      --plugin-dir "$PWD/plugins/dist" --react packages/cli/examples/video-blur.tsx \
      "$W/stills-$tree/f.png" --frames 0,1,30,77,150,299 \
      --props "{\"mode\":\"$mode\"}" > /dev/null &&
    cd "$W/stills-$tree" && shasum -a 256 *.png > "$W/$tree-$mode.sha"
  ) || exit 1; done
  diff "$W/main-$mode.sha" "$W/branch-$mode.sha" || exit 1
  echo "$mode: same pixels"
done
```

- Leave out round 0 and compare the medians of `render s` and `wall s`, main
  against branch. `blur` and `trail` should fall; `plain` is the control and
  should stay within the noise. On a machine doing other work, compare the
  instructions, and main with itself for the noise.
- `peak MB` is the exporter process's peak footprint. On Apple silicon the
  GPU shares the system's memory, so its textures are expected to be in it;
  the plugin's process is not. On main a 4K `blur` frame needs 8 NV12 frames
  of 12.4 MB copied and 8 textures, and on the branch one of each
  (calculated, not measured).
- The stills are the pixel check. The MP4s are not, as a hardware encoder need
  not write the same file twice.

Clean up from the checkout's root with
`git worktree remove --force "$W/main"` and the same for `"$W/branch"`.
