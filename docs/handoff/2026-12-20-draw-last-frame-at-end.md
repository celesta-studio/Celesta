# The editor draws the last frame at the end position

The playhead rests one past the last frame after playback stops, and
**Go to end** seeks there (`TimelineClock::end_frame`, the composition's
length in frames). The preview evaluated the composition at that frame,
which no export contains: every `<Sequence>` and `<Scenes>` window has
closed there, so only layers outside them drew. A film whose end card sits
in a scene showed a black frame (or, in `examples/delta/film-0.12.0.tsx`,
the avatar alone) at `00:01:00:00`, and a reader took the export for a frame
short.

## Change

`TimelineClock::drawn_frame()` is `min(frame, end_frame - 1)` when the
composition has a frame, and `drawn_time()` is its time. The playhead and
`frame()`/`time()` are unchanged, so the end position and its timecode stay.

What draws or reads the current frame uses the drawn frame:

- the preview request (`refresh.rs`: `scene_at(drawn_time())` and
  `timeline_frame`); every element lookup, the Properties rows, keyframe
  jumps, **Set timing**, and the add tool compare against the preview's
  `timeline_frame`, so they follow;
- the selection's scene impact (`layer_panel.rs`, `timeline_drag.rs`) and
  the current chapter in the Chapters row and the React Preview list;
- a clip's volume at the playhead in the Properties tab (`panels.rs`);
- the comment pins on the canvas (`review_panel.rs`), so a comment placed
  at the end, which lands on the last frame, keeps its pin;
- the external-media drop hit and its request match (`external_media.rs`).

So at the end position **Set timing** and the add tool act on the last frame
as well: an element drawn there gets a one-frame `<Sequence>` instead of
"No frame left after the playhead", which the end of the composition no
longer reaches.

The playhead keeps: playback and its end check, looping (`loop_range`,
`[start, end)`), audio seeks, meters, the timecode, stepping, the ruler and
scrubbing, snapping to the playhead, In/Out marks, the frame a reload
restores, and the comment composer's `At` (the review model already places
a comment at the end on the last frame).

## Validation

- `cargo test -p celesta-editor-core`: `timeline_clock_draws_the_last_frame_at_the_end`
  and `timeline_clock_without_frames_draws_frame_zero` are new.
- `cargo test -p celesta-editor`, `cargo clippy -p celesta-editor-core -p celesta-editor --all-targets -- -D warnings`,
  `cargo fmt --all -- --check`.
- Screenshots (in the PR, not committed): `examples/scene-timing/film.tsx`,
  1440×900, from `main` and from this branch, at `00:00:10:00` (the end) and
  `00:00:09:29` (the last frame). On `main` the end is black with no current
  chapter; on this branch it shows the last frame's "The end" with Outro
  current, as `00:00:09:29` does.
- In the fixed editor with **Select layers** on, "The end" selected at
  `00:00:10:00` resolves in the Properties tab (Appears in Outro, the
  Transform rows, and the **Set timing** button on its band).

## Not changed

**Mark Out** at the end position sets the out-point to `end_frame + 1`, one
past the composition. That predates this change and is left as is.
