# Documentation restructure: chapters by reader task and a new overview (2026-12-06)

## Scope

The user guide had three chapters of 630 to 730 lines (Preview, Export,
Content plugins), and a thin Overview whose three links did not follow the
sidebar order. This task regroups that material by what a reader is doing,
rewrites the Overview, reorders Getting started, and rewrites every chapter
description, in `packages/website/content/en/` and
`packages/website/content/ja/`. Moved section text is unchanged except for
cross-references; no behavior is documented differently.

A first version split chapters at every H2 to keep each under about 200
lines. A review found that this scattered closely related material (six
editor pages that kept referring to each other, CLI `--json` details left
under a GPU page, plugin-author material mixed into user pages), so the split
was redone by reader task, as below.

## Structure

Groups, in sidebar order: Getting started, **Edit in the app** (new),
Guides, Reference, Packages, More (`01-(getting-started)`, `02-(editor)`,
`03-(guides)`, `04-(reference)`, `05-(packages)`, `06-(more)`).

- Getting started: `installation`, `first-video`, `react-compositions`,
  `preview`, `create-project`, `remotion-migration`.
  - Installation's old steps 2–3 duplicated the next chapters and are now one
    "Open Celesta" step pointing to `first-video` and `react-compositions`.
  - `first-video` no longer installs a pinned v0.11.0 package in its first
    step; it opens Celesta and links to `installation`.
  - `react-compositions` tells a reader without a project to create one
    (File → Create New Project…) before saving `first-scene.tsx`.
  - `preview` keeps opening, playback, shortcuts, audio, debug guides, scene
    errors, and review comments, and points to the editor section.
- Edit in the app (`02-(editor)/`), from the rest of the old `preview`:
  `editor` (find a layer's source, see what an edit changes, move layers on
  the canvas, edit properties and text, undo), `editor-scenes` (titled
  "Shared elements and timing": edit one scene or every scene, change timing
  on the timeline), `editor-add`. It sits right after Getting started, next
  to `preview`.
- Guides: `layout` stays one chapter (effects included). Export is a nested
  group `03-(guides)/09-(export)/`: `export` (browser, app, command line with
  the `--json` report, coded warnings, and time formats, subtitle files,
  `--driver`), `export-settings`, `export-formats`, `export-checks`.
- The old "On Linux without a GPU" section is now "Software rendering" in
  `headless-linux`; its Docker commands were dropped in favour of that
  chapter's Docker section.
- Packages: `vrm` (`@celesta-plugin/vrm`) moved here beside the other
  first-party plugins.
- More: Plugins is a nested group `06-(more)/05-(plugins)/`: `plugins`
  (install, trust, Plugins tab, components), `plugin-registry`,
  `plugin-dependencies`, `media-plugins` (codec downloads, which component
  reads or writes a file), and `plugin-development` for plugin authors
  (samples, plugin parts and the manifest, media plugin manifests, declaring
  dependencies, Celesta's repository, shared memory and other FFmpeg builds).

URLs of the chapters that existed before are unchanged. Anchors that moved to
another chapter break on old links, such as `/en/docs/plugins/#registry-plugins`
(now `/en/docs/plugin-registry/`).

## Implementation details

- Links whose anchor moved were rewritten, in the docs and in the root
  `README.md`. Section references that crossed chapters after the move
  ("see Export presets below", 「上記のユーザープラグインフォルダ」, "as above")
  became links.
- The Overview: what Celesta is, a short reason to write video in code, how
  write → preview → export fit together, the `first-scene.tsx` example with
  why it has no keyframe, and the reading path (はじめ方). The section table
  was removed, since the sidebar shows the same.
- Chapter descriptions are one plain line saying what the reader gets
  (Japanese in 常体 or 体言止め), without options, values, or the page's own
  framing.
- New Japanese text was checked with the yomiyasu skill.
- `tests/content.test.ts` lists the chapters and groups, checks that the
  Export and Plugins sub-pages and `vrm` sit where expected, and counts tab
  groups per chapter (14 per locale).

## Checks

- `pnpm --dir packages/website test`: 9 files, 57 tests passed.
- `pnpm --dir packages/website check`: no issues. Its anchor warnings are all
  on Japanese links (Makit compares percent-encoded anchors).
- A script resolving every internal link and `#anchor` in both locales against
  github-slugger heading IDs: 0 problems in 92 pages.
- `pnpm --dir packages/react run codegen --locked`, then
  `pnpm --dir packages/website build`: built 92 pages across two locales.
