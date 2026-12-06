# Documentation restructure: smaller chapters and a new overview (2026-12-06)

## Scope

The user guide had three chapters of 630 to 730 lines (Preview, Export,
Content plugins), and a thin Overview whose three links did not follow the
sidebar order. This task splits the long chapters by topic, rewrites the
Overview, and reorders Getting started, in `packages/website/content/en/` and
`packages/website/content/ja/`. Section text moved between files unchanged,
except for the cross-references listed below; no behavior is documented
differently.

## New structure

Groups: Getting started, Guides, **Edit in the app** (new), Reference,
Packages, More. The group directories are renumbered (`03-(editor)`,
`04-(reference)`, `05-(packages)`, `06-(more)`).

- Getting started, in reading order: `installation`, `first-video`,
  `react-compositions`, `preview`, `create-project`, `remotion-migration`.
  Installation's old steps 2–3 (create a project, edit a scene) duplicated the
  next chapters; they are now one "Open Celesta" step that points to
  `first-video` and `react-compositions`. `first-video` and `create-project`
  end with a pointer to the next chapter.
- `preview` keeps opening, playback, shortcuts, audio, debug guides, scene
  errors, and review comments, and ends with a pointer to the editor section.
- Edit in the app (`03-(editor)/`), from the rest of `preview`:
  `editor` (find a layer's source, see what an edit changes, undo),
  `editor-transform`, `editor-properties` (properties and text on the canvas),
  `editor-scenes`, `editor-timing`, `editor-add`.
- `layout` is split into `layout` (coordinates, skew/3D, shapes, groups,
  panels, vertical video, clip, mask) and `effects` (blur/shadow/glow, color
  correction, stylize, chroma key, shaders, blend modes).
- Export becomes a nested group `02-(guides)/10-(export)/`: `export` (browser,
  app, CLI, subtitles), `export-settings` (encoders, presets, AVFoundation,
  Media Foundation), `export-formats` (loops, GIF, audio only, transparent,
  stills), `export-checks` (loudness, flashing/contrast/pacing), `export-gpu`
  (graphics API, Linux without a GPU).
- Plugins becomes a nested group `06-(more)/05-(plugins)/`: `plugins`
  (install, trust, Plugins tab, components, samples, write a plugin),
  `plugin-registry`, `plugin-dependencies`, `media-plugins`, `vrm`.

The longest chapter is now about 215 lines. URLs of existing chapters are
unchanged; anchors that moved to a new chapter now break on old links, such as
`/en/docs/plugins/#registry-plugins` (now `/en/docs/plugin-registry/`).

## Implementation details

- Sections were split by H2 heading; the en and ja files have the same heading
  structure, so both locales were split at the same indices. A chapter made of
  one old H2 section drops that heading (it becomes the chapter title) and
  promotes its subheadings one level.
- Links whose anchor moved were rewritten to the new chapter, in the docs and
  in the root `README.md`. Quoted section references ("Edit one scene or every
  scene", 「キャンバス上でレイヤーを動かす」, "see Export presets below",
  "the next section") that now cross chapters became links.
- Each new chapter has a short introduction in both locales, and the first
  chapter of each new group lists the others.
- The ja Overview headings are 仕組み, はじめ方, and ドキュメントの構成. The ja
  `editor-scenes` chapter is titled 共有された要素の編集, and the links to it
  use that title.
- Chapter descriptions say what the reader can do or needs to know (for
  example, that `--loudness` targets -14 LUFS), not only which topics the
  chapter covers.
- New Japanese text (Overview, chapter introductions, pointers) was written
  with the yomiyasu skill (`run --material <English> --final`, then
  `verify`); commas after short topics were removed per its lint.
- `tests/content.test.ts` lists the new chapters and groups, checks the Export
  and Plugins sub-pages sit after their parent, and counts tab groups per new
  chapter (still 14 per locale).

## Checks

- `pnpm --dir packages/website test`: 9 files, 57 tests passed.
- `pnpm --dir packages/website check`: no issues. Its anchor warnings are all
  on Japanese links (Makit compares percent-encoded anchors), as before this
  change; English links have no anchor warnings.
- A script resolving every internal link and `#anchor` in both locales against
  github-slugger heading IDs found 0 problems in 100 pages (before and after).
- `pnpm --dir packages/react run codegen --locked`, then
  `pnpm --dir packages/website build`: built 100 pages across two locales. The
  built `/ja/docs/`, `/en/docs/`, `/ja/docs/editor/`, and
  `/en/docs/export-settings/` were checked in Chromium for the sidebar groups
  and page layout.
