# The update toast opens only github.com pages

"View Release" passed the `html_url` of GitHub's release list to the OS
unchecked (#1114).

## Change

- `celesta-update`: `Release::page` is an `Option<String>`, kept only when
  the URL starts with `https://github.com/`. The slash ends the host, so
  `github.com.evil.example` and `github.com@evil.example` do not pass. A
  release with any other URL is still listed and offered.
- Editor: without a page, the toast has no "View Release" button. Like any
  toast without an action, it then closes by itself.

`CELESTA_UPDATE_URL` pointing at a server whose release pages are not on
github.com loses the button; that is intended. The editor's toast is the
only place that uses the URL; the CLI does not check for updates.

## Checks

- `cargo nextest run -p celesta-update` (24 passed) and `-p celesta-editor`
  (1077 passed).
- `cargo clippy -p celesta-update -p celesta-editor --all-targets
  -- -D warnings` and `cargo fmt --all --check`.
