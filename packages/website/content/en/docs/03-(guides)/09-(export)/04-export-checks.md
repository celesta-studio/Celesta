Before you publish a video, check that its sound and picture suit where it is going: bring the soundtrack to the loudness a streaming service or broadcaster expects, and check the picture for flashing, low contrast, and pacing.

## Loudness for streaming and broadcast

Streaming services play every video at about the same loudness, around -14 LUFS on YouTube: a louder video is turned down, and a quieter one stays quiet. Every video export measures the whole soundtrack's integrated loudness (ITU-R BS.1770, as FFmpeg's `ebur128` filter measures it) and its true peak. The command line prints them after `export complete`, the app shows them when the export finishes, and `--json` reports them.

Add `--loudness` to bring the soundtrack to a target: a number of LUFS from -70 to -5, `streaming` (-14), or `broadcast` (-23, EBU R128). One gain turns the whole mix up or down, so its balance stays as you mixed it. Where that gain would take a true peak over `--true-peak` (default -1 dBTP; -9 to 0), a limiter holds the peak there. With `--peak-handling lower`, the gain stops where the loudest peak meets the ceiling instead, which leaves the soundtrack quieter than the target but otherwise untouched; the export then warns how loud it is. A soundtrack that is silent or shorter than 0.4 seconds has no integrated loudness and is left as it is. The same project always comes out the same.

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Export at streaming loudness"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --loudness streaming first-scene.tsx output.mp4
```

:::
:::tab[Windows]

```sh title="Export at streaming loudness"
& "C:\path\to\Celesta\Celesta-export.exe" --react --loudness streaming first-scene.tsx output.mp4
```

:::
::::

The loudness is measured and set on the soundtrack before it is encoded. A `.mov`'s PCM keeps it exactly. AAC (`.mp4`) and Opus (`.webm`) move the loudness by about a tenth of an LU and the true peak by up to about half a dB either way, so the -1 dBTP default can read about -0.5 dBTP in the file; give `--true-peak -2` for more headroom. In the app, the export page's **Loudness** sets the streaming or broadcast target with the -1 dBTP limiter. For another target, ceiling, or `--peak-handling lower`, use the command line, the MCP `export_video` tool, or `@celesta.studio/exporter`.

## Check for flashing, contrast, and pacing

Every export, and `--info`, warns about problems it can read from the layers it evaluates, without extra work: a scene (an outermost `<Composition chapters>` entry, or an item on a JSON project's video track) shorter than one second, a frame 0 that shows nothing but solid rectangles (frame 0 is the thumbnail and the video's first frame), and text whose color is too close to the solid rectangle colors behind it. Each warning starts with a stable code, such as `warning: short_scene: chapter "intro" lasts 0.50 s …`.

`--check-quality` renders every frame (or the `--from`/`--to` span) and measures the pixels, writing no file. It takes about as long as rendering the video, and exits with status 1 when it finds anything:

| Code | Meaning |
| --- | --- |
| `flashing` | More than three flashes (pairs of opposing changes in brightness of at least 10 %, the darker side below 80 %) in one second over more than a quarter of any third-by-third window of the frame: WCAG 2.3.1's general flash threshold, which guards against seizures. The warning gives the frames and the region. |
| `red_flashing` | The same for saturated red (WCAG's red flash threshold). |
| `low_contrast_text` | Text below 4.5:1 contrast against what is drawn behind it (3:1 for text at least 24 px, or 18.66 px bold, on a 1080-pixel short side), measured on its glyph pixels about twice a second. An outline, shadow, or glow counts as the text's backdrop. Text fading or scaling in is measured once it holds still. |
| `short_shot` | The picture between two hard cuts lasts less than one second. |
| `short_scene` | A chapter or video item is shorter than one second (from the layers, as above). |
| `blank_first_frame` | Frame 0 is one flat color. |

::::tabs[Exporter platform]{default="macOS"}
:::tab[macOS]

```sh title="Check a composition"
"/Applications/Celesta.app/Contents/MacOS/Celesta-export" --react --check-quality first-scene.tsx
```

:::
:::tab[Windows]

```sh title="Check a composition"
& "C:\path\to\Celesta\Celesta-export.exe" --react --check-quality first-scene.tsx
```

:::
::::

With `--json`, the result lists every warning under `warnings` and, in full, under `quality`: its `code`, `message`, how it was `measured` (`layers` or `pixels`), its `frames` (`from`, `to` exclusive, and `start`/`end` in seconds), and, where they apply, the `layer`, the `region` on the canvas, the measured `value`, and the `limit`. The MCP server's `check_quality` tool runs the same check, and its `inspect` tool reports the layer checks for the frames it evaluates. These checks are aids, not a certification: review flashing content with a dedicated photosensitivity analyzer before you publish it.
