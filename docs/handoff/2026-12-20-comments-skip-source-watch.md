# Comment edits no longer reload the project

## Problem

When a file in `celesta-comments/` changed, the editor did a full project
reload: it rebuilt the JS bundle and reloaded the audio. The intended
behavior is that only the Comments tab reloads.

## Cause

The editor's source watcher (`watch_react_entry` in
`crates/editor/src/refresh.rs`) checks `watched_stamp` every 800 ms. That
function walks the entry's folder through `walk_sources` in
`crates/editor/src/source.rs` and treats every `.json` file as a source.
Each comment thread is a JSON file in
`<project root>/celesta-comments/<id>.json`. When the entry sits in the
project root, the walk picks those files up, so adding, replying to or
resolving a comment (in the editor, or from an agent through MCP) changed
the sample and started `request_react_reload`.

## Fix

`walk_sources` now skips the comments folder, the same way it skips
`node_modules`, `dist`, `.tmp` and `.git`. It skips only the real
comments folder: `COMMENTS_DIR` (`celesta_project::review::COMMENTS_DIR`)
directly under `project_root_of_dir` of the walked folder, the same root
the editor's `CommentStore` opens. It also skips the comments folder of
any nested project under the walked folder, meaning `COMMENTS_DIR` directly
in a folder that holds `celesta.config.json`. Such a project keeps its own
comments, so replying to one there must not reload the parent's preview.
A folder with the same name anywhere else, such as `scenes/celesta-comments/`, is still watched and still
searched for scenes. An earlier version of this fix skipped every folder
with that name. Review pointed out that this also hid scene definitions in
such a folder from the watcher and from scene search. The Comments tab already polls
that folder on its own (`watch_comments` in `review_panel.rs`, compared by
`folder_stamp`), so comments still reload without a project reload.
`source_files`, which lists scene entries, uses the same walk and now
leaves comment JSON out as well. Comment JSON can never be an entry, so
this changes nothing there.

## Checks

- New test `source::tests::review_comments_do_not_change_the_watcher_sample`
  failed before the fix, with `celesta-comments/c-1.json` in the sample,
  and passes after it.
- New test `source::tests::a_scene_folder_named_like_the_comments_folder_is_still_watched`:
  `scenes/celesta-comments/intro.ts` changes the sample and is listed by
  `source_files`.
- New test `source::tests::a_nested_project_s_comments_do_not_change_the_watcher_sample`:
  writing `alternate/celesta-comments/c-1.json`, where `alternate/` holds
  `celesta.config.json`, leaves the parent's sample unchanged.
- `cargo test -p celesta-editor`: 1071 passed.
- `cargo clippy -p celesta-editor --all-targets -- -D warnings`: clean.
- I have not checked this manually in the running editor.
