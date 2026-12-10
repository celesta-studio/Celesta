# README refresh for first-time visitors

## Specification

The README now leads with what makes someone want to try Celesta and how it
differs from similar tools. Design: `docs/superpowers/specs/2026-12-11-readme-refresh-design.md`.

Section order: icon and tagline, demo video, code sample, Why Celesta, How
Celesta compares, Get started, Use with AI agents, Contributing, License.

## Implementation

- `docs/assets/readme/celesta-icon.png`: the macOS app icon artwork
  (`packaging/macos/AppIcon.icon`), downscaled to 256 × 256 with `sips`.
- The code sample is `packages/website/examples/remotion-migration.tsx`,
  copied verbatim, so the website build already compiles it. Keep the two in
  step if that example changes.
- The comparison table covers Remotion, raea, and fframes. Every claim comes
  from that project's own README, license, or docs, read on 2026-12-11:
  - Remotion renders with headless Chromium and FFmpeg (`renderMedia()` docs);
    Remotion License is free up to 3 people, with a paid company license above.
  - raea is React/TypeScript on a native Rust GPU engine, FSL-1.1-ALv2.
  - fframes is Rust, drawn with Skia on the GPU, MIT.
  Among similar repositories only html-to-video names other tools (neutrally);
  the table follows that style, dates itself, links each project, and says
  when to choose each one. No speed numbers are claimed.
- Moved word for word:
  - "Develop Celesta", "Repository guide", and "Report a problem" →
    `CONTRIBUTING.md` (stale `05-(more)` build-guide path fixed to `06-(more)`).
  - "License" → `docs/licensing.md`, with relative links prefixed by `../`.
  - `packaging/linux/README.md` linked `README.md#license`; it now links
    `docs/licensing.md`.

## Checks

- Every relative link and image path in `README.md`, `CONTRIBUTING.md`, and
  `docs/licensing.md` exists.
- Every `celesta.natsuneko.cat/en/docs/<id>/` link matches an `id:` in
  `packages/website/content/en/docs/**/*.meta.ts`.
- `gh api markdown` (GFM, repository context) renders the centered icon,
  heading, badges, the demo `<video>`, and both tables.

When another tool's license or rendering changes, update the comparison table
and its "checked" month.
