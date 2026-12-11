# README Refresh Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite `README.md` for first-time visitors, as the spec lays out.

**Architecture:** Documentation only. The developer setup and the full
licensing text move unchanged into their own files so the README can lead
with the pitch, demo, code, and comparison.

**Tech Stack:** GitHub-flavored Markdown; `sips` for the icon.

**Spec:** `docs/superpowers/specs/2026-12-11-readme-refresh-design.md`

## Global Constraints

- English only; neutral wording about other projects, each linked, table dated "December 2026".
- Claims about Remotion, raea, and fframes come only from their own README, license, or docs, checked 2026-12-11.
- No benchmark numbers. No banner image.
- Moved text (developer setup, repository guide, licensing) stays word for word, apart from fixing relative links for its new location and the stale `05-(more)` path.

## Review Focus

- Relative links after moving text into `docs/licensing.md` (one level deeper): every `plugins/…` and `packaging/…` link must still resolve.
- Website doc URLs: each `/en/docs/<id>/` must match an `id:` in `packages/website/content/en/docs/**/*.meta.ts`.
- The code sample must be an existing example that the website build already compiles (`packages/website/examples/remotion-migration.tsx`), copied verbatim.
- The icon must render on both light and dark GitHub themes (the artwork has its own dark background, so no transparency handling is needed).
- The README must render without HTML GitHub strips (only `<p align>`, `<img>`, `<a>`, `<picture>` are used).

---

### Task 1: Move developer and licensing text out

**Files:** Create `CONTRIBUTING.md`, `docs/licensing.md`.

- [ ] Copy README's "Develop Celesta" section (with "Repository guide" and packaging links) into `CONTRIBUTING.md` under a `# Contributing to Celesta` heading, plus the "Report a problem" text.
- [ ] Copy README's "License" section into `docs/licensing.md` under `# Licensing`, rewriting relative links with a `../` prefix.
- [ ] Verify: the link check in Task 3 passes for both files.

### Task 2: Rewrite README and add the icon

**Files:** Create `docs/assets/readme/celesta-icon.png` (256 × 256, from `packaging/macos/AppIcon.icon/Assets/IconComposer-1024-fullbleed.png`). Modify `README.md`.

- [ ] Resize: `sips -Z 256 <source> --out docs/assets/readme/celesta-icon.png`.
- [ ] Write the README in the spec's section order (hero, demo, code, Why Celesta, How Celesta compares, Get started, AI agents, Contributing, License).

### Task 3: Verify

- [ ] Run a script that extracts every relative link from `README.md`, `CONTRIBUTING.md`, and `docs/licensing.md` and checks the path exists; expected: no missing paths.
- [ ] Check every `celesta.natsuneko.cat/en/docs/<id>/` link against the `id:` values; expected: all found.
- [ ] Render the README with GitHub's Markdown API (`gh api markdown`) and look at it in the browser pane.
- [ ] Write `docs/handoff/2026-12-11-readme-refresh.md` and commit.
