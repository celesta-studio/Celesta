# VRM plugin cleanups (#697, bit-identical part)

The tasks of #697 that keep every frame bit for bit what `main` gives.
The tasks that change output bits land separately (see the end).

## What changed

- **Dead code.** `VrmModel.document` is gone; `load_with` drops the
  document once the model is made. `mtoon::invalid` and its `numbers` are
  gone: every slot index comes from the materials' reader and every
  number is refused as it is read, so it could not fire.
- **Re-checks of gltf's validation.** `gltf::Document::from_json`
  validates every core index, so node children, a texture's sampler, an
  image's buffer view, and a material's index are indexed directly.
  `primitive_geometry`'s empty-triangle `Ok(None)` is a `debug_assert!`
  (an accessor of no elements is refused before it: checked with indices
  and with `POSITION` of count 0), and the model's `else` for a `None`
  geometry an `expect`. A texture without `source` is found through
  `Texture::source()` (`allow_empty_texture`) instead of gltf-json's
  `u32::MAX` default. `read_image` still reads the JSON (gltf's
  `Image::source()` unwraps a missing `mimeType` or `uri`). Kept: the VRM
  extensions' index and range checks, `primitive_geometry`'s `Ok(None)`
  for non-triangles, and the image range check the WebP path shares.
- **Per step.** `motion::Motions` checks and stably sorts a request's
  motions once; `step_pose` takes them. A track's `tracks.{name}.{axis}`
  is formatted only for an error. `Retarget` keeps the hips' ancestors.
  `Transforms` keeps each collider node's `lossy_scale` and each centre's
  inverse, worked out in `new` and again in `turn` for the slot it
  rewrites (the only slot whose world and rotation change mid-step).
- **One rest world.** `NodeTree::world_rotations` replaces `vrma.rs`'s
  and `springs.rs`'s copies; `NodeTree::rest_world` is computed once in
  `load_with` and passed to `LookAt::new`, `Springs::read`, and
  `Retarget::new`. `look_at.rs`'s bottom-up product and `constraints.rs`'s
  `climb` group the products differently and are left as they are.
- **Helpers.** `document::finite_f32` serves the springs, the lookAt, and
  the expressions. `materials::At::finite` stays: it also checks `f32`
  products (the emissive strength's) and words the message.
  `REQUIRED_BONES` is a list of `HumanBone`s, named by `HumanBone::name`;
  the humanoid check sorts by `HumanBone`'s order, which a test checks is
  the names' order.
- **Lazy texture warnings.** The reader dedupes on (texture, material
  name, else index), which is what the message named, and the message is
  made only when it is listed.
- **Not done:** `{:x}` for the digest. sha2 0.11 (locked) returns a
  `hybrid_array::Array`, which has no `LowerHex`, so `hex()` stays.
- **Cache roots.** The editor's (`audio_cache.rs`) and remote's
  (`crates/remote`) cache roots ignore a relative `HOME`,
  `XDG_CACHE_HOME`, or `LOCALAPPDATA`, as the plugin does.
- **Texture cache privacy.** An existing cache of the user's that group
  or others can read or write is set to 0700 when a model opens (it was
  refused only when writable by others, and allowed when readable).
  Refusing it instead would refuse every folder made with a 022 umask,
  `tempfile`'s directories included. Cached images are created 0600.
  When group or others could write to it (mode & 022), the files with
  names the plugin writes are removed as well, before anything is read
  from it: 0700 does not take back a file another user planted, hard
  linked from a file of theirs, or holds open, and `write_cached` would
  find one with the right bytes and answer it (Devin review on #980).
  Failing to remove one refuses the cache. Checked by
  `a_cache_others_could_write_to_is_emptied_of_images`. Removal is not
  what makes a file safe, though: `holds_bytes` answers a file only if
  it is the user's, writable by no one else (mode & 022), and has one
  name (nlink 1), and otherwise writes it again, replacing it. That still
  holds when a removal failed and the folder stayed 0700 (so the next
  open does not remove again), and for a name `kind_of` does not match
  that a case-insensitive volume opens under the plugin's lowercase name
  (Devin review on #980). Checked by
  `a_cache_file_others_could_change_is_replaced`. `forget` is Unix-only,
  as only Unix lets others write to a folder of the user's.
- **Normalized-integer VRMA rotations.** `geometry::rotations` reads
  `FLOAT` or normalized `BYTE`, `UNSIGNED_BYTE`, `SHORT`, and
  `UNSIGNED_SHORT` rotation outputs, widened as glTF 2.0's section 3.11
  does (signed: `max(c / max, -1)`). An integer output that is not
  `normalized` is refused. Other channels stay `FLOAT` only.
- **Docs.** The stepping module's long lines are reflowed, and `put`'s
  doc says its own checkpoints thin like any other's, and only eviction
  spares it. The motion handoff says "bit for bit" holds per platform
  (libm, glam's per-architecture dot products); switching to `libm` and
  glam's `scalar-math` would change output everywhere, and is left for a
  decision.

## Measured

`step_cost` is unchanged. Release build on an Apple Silicon laptop:

- A synthetic avatar with a 64-joint chain and 16,644 sphere colliders
  (1,048,572 pairs, 3,146,165 units a step): the cold frame at the fence
  (45.48 s) took 42.4 s before and 22.1 s after, best of 2.
- Seed-san, a cold frame at 60 s (3,601 steps): 6.4 ms before and 4.6 ms
  after, best of 5, so a unit is now about 2.1 ns. A pair costs about
  7.7 ns, 3.7 units, against the 3 charged (about 5.1 before), within
  the 2× the charges allow.

## Checks

- Frames bit-identical to `main`: a scratch test (not committed) hashed
  the scene model, the notices, and frames at eight times warm and three
  cold, with no data, motions and tracks with eased keys and expressions
  and lookAt, tracks with lookAt `camera`, and a looped clip, for
  Seed-san, the constraint twist sample, the UV animation sample (each
  with `test.vrma`), and the synthetic avatar and clip: 184 hashes equal.
- `cargo test -p celesta-plugin-vrm --locked` with
  `CELESTA_REQUIRE_GPU=1` and `CELESTA_VRM_SAMPLES_DIR`, in `plugins/`;
  `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` for
  the plugin, `celesta-editor`, and `celesta-remote`;
  `cargo test -p celesta-editor --bin celesta-editor -- audio_cache` and
  `cargo test -p celesta-remote --lib`.
- New tests: `bones_are_ordered_and_named_as_vrm_writes_them`,
  `normalized_integer_rotations_are_read_as_floats`,
  `a_cache_others_can_read_or_write_is_made_private`, images 0600 in
  `the_cache_is_made_private`, and `a_relative_cache_directory_is_ignored`
  in the editor and remote.

## Output-changing tasks

Separate, so frames move once (`2026-12-07-vrm-precision.md`): `f32` key
interpolation without overflow, a huge rest rotation refused, unkeyed
bones resting exactly with an explicit hips sentinel, and the tracks'
`KeyframeCursor` with composition's `lerp` (which also changes the sign
of zero at a held `-0.0` key).
