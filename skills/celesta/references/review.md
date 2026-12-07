# Addressing review comments (`celesta-comments/`)

Reviewers pin feedback in the Celesta app to a scene (`chapter`), frame or frame span (`[from, to)`), optional `layer` ID, and normalized canvas `point` (`0..1`). Threads live as committed JSON files under `<project-root>/celesta-comments/*.json`. **Never hand-edit `celesta-comments/*.json` to reply or resolve**—always use the MCP tools so metadata stays intact.

## Comment file structure

```json
{
  "version": 1,
  "id": "c-7f3a9b2e01",
  "entry": "film.tsx",
  "composition": "main",
  "anchor": { "chapter": "intro", "from": 45, "to": 90, "layer": "title", "point": { "x": 0.42, "y": 0.31 } },
  "lastSeen": { "frame": 165, "chapterName": "Intro" },
  "author": "Kanon",
  "createdAt": "2026-11-22T10:00:00Z",
  "body": "Make the title fade in faster",
  "replies": []
}
```

- When `anchor.chapter` is set, `anchor.from` and `anchor.to` are **chapter-relative frames** (add the chapter's start frame when resolving manually without MCP). Open comments omit `"resolved"`.

## Workflow

1. **List open comments:** Call MCP `list_comments { entry }` (optional `status: "all"`, `chapter`, or `check: false` if the entry currently fails to load). It computes current absolute `frame` / `toFrame`, `seconds`, `chapterName`, and `orphaned` (`"chapter"` | `"layer"` | `null`). Without MCP, `inspect.mjs` prints a `comments:` summary line and you can inspect `celesta-comments/*.json` + chapter offsets directly.
2. **Inspect the visual context:** Call `render_frames` on the comment's `frame` (or sample across `[frame, toFrame)`) and check `anchor.layer` / `anchor.point`.
3. **Edit the source and re-verify:** Update the composition and re-render the affected frame(s) to confirm the fix visually.
4. **Resolve or reply:**
   - Fixed: `resolve_comment { entry, id, reply: "Shortened fade-in to 10 frames", author: "<agent-name>" }` (`resolved: false` reopens).
   - Ambiguous or needs reviewer decision: `reply_to_comment { entry, id, body: "…", author: "<agent-name>" }` and leave the thread open.
   - Orphaned (`orphaned: "chapter"` after a `defineScenes` ID rename): locate the scene via `chapterName` and `lastSeenFrame`, apply the fix, and note the scene rename in your resolution reply.
