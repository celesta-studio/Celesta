# README refresh for first-time visitors

## Intent

Make the GitHub README work for people who have never heard of Celesta:
they should want to try it, and they should understand what Celesta does
better than similar tools (Remotion, raea, fframes).

- **Goals:** a strong first screen (identity, pitch, demo), a code sample
  that shows the authoring model, a "Why Celesta" list, and a neutral
  comparison table.
- **Non-goals:** new website pages, a Japanese README, benchmark numbers,
  changes to product behavior or the user guide.
- **Anti-goals:** disparaging other projects; claims about them that a
  reader cannot check; a README whose first screen is setup or licensing.

## Approaches

| Approach | Trade-off |
| --- | --- |
| **A. Comparison table in the README** (picked) | Answers "how is this different?" on the page itself; the table must be kept current and worded neutrally. |
| B. "Why Celesta" only, no named projects | Never goes stale, but does not answer the comparison question. |
| C. Comparison page on the website, summary in the README | Room for detail; most work (en + ja pages), and README-only readers miss it. |

A was picked. Among similar repositories only html-to-video names other
tools, in a neutral table that credits their strengths; Remotion, raea and
motionscript name none. The table follows that style, adds a date and links,
and ends with "choose X if" guidance that credits each project.

## Structure

1. Centered app icon (the existing `packaging/macos/AppIcon.icon` artwork,
   downscaled), name, tagline "Motion, written down.", one-sentence pitch,
   link row (browser playground, download, docs, 日本語, showcase).
2. Demo video (Reel), with a link to the gallery and showcase.
3. A short TSX sample using `useCurrentFrame` and `interpolate`, followed by
   one line on what happens next (save → preview reloads → export).
4. **Why Celesta**: open source (MIT OR Apache-2.0, no seat or render fees);
   native GPU renderer, no headless browser; canvas edits written back to the
   source; synced audio and character dialogue tools; Agent Skill and MCP
   server; desktop app, browser playground, and Linux headless CLI.
5. **How Celesta compares**: Celesta, Remotion, raea, fframes. Rows: what you
   write, how frames are drawn, license, editing in a GUI, agent integration.
   Dated "December 2026", each project linked. Celesta's main limitation
   (no HTML/CSS DOM; scenes use Celesta layers) is stated, with the Remotion
   migration guide linked. "Choose X if" lines credit the others.
6. Get started (browser, desktop in three steps, Linux headless).
7. Use with AI agents (shortened).
8. Contributing: two lines linking a new `CONTRIBUTING.md`, which receives
   the current "Develop Celesta" section and repository guide unchanged.
9. License: short summary; the full FFmpeg licensing text moves unchanged to
   `docs/licensing.md`, linked from the README.

## Builder's calls

- The README stays in English; Japanese readers get the 日本語 docs link.
- No banner image: the icon plus the demo video carry the first screen.
- Fix the stale build-guide path (`05-(more)` → `06-(more)`).
- Claims about other projects are limited to what their own README, license,
  or docs state, checked on 2026-12-11.
