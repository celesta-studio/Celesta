The desktop app for macOS and Windows tells you when a newer Celesta has been released, so you do not have to watch the releases page yourself.

## When Celesta checks

- Once the first window is open, at most once a day.
- Whenever you choose **Celesta → Check for Updates…**.

When a newer release is out, a notification shows its version and yours, with **View Release**, which opens its release page. Each version is announced once; choose **Check for Updates…** to see it again. When Celesta is up to date, or the check fails (for example, while you are offline), the check made on its own shows nothing. **Check for Updates…** always answers.

Pre-releases are not offered unless you turn them on (below) or are running a pre-release yourself.

## What is sent

Celesta asks GitHub for the list of Celesta's releases:

```text
https://api.github.com/repos/celesta-studio/Celesta/releases?per_page=30
```

The request carries the header `User-Agent: Celesta/<version>` and no account, token, cookie, or identifier. GitHub sees your IP address, as with any request to it. Nothing is downloaded.

When it last checked, and which version it last told you about, are kept in `update-check.json` beside `settings.json`.

## Turn it off

Add `updates` to `settings.json` in Celesta's settings folder: `%APPDATA%\Celesta` on Windows, `~/Library/Application Support/Celesta` on macOS.

```json
{
  "updates": {
    "check": false,
    "prerelease": false
  }
}
```

| Key | Default | Meaning |
| --- | --- | --- |
| `check` | `true` | `false` stops the checks Celesta makes on its own; it then sends no update request unless you choose **Check for Updates…**. |
| `prerelease` | `false` | `true` also offers pre-releases. |

Keep the file's other keys as they are. Celesta reads the setting the next time it starts.

## Builds that do not check

Only the release packages for macOS and Windows check. Celesta built from source, installed with `cargo install`, the Linux command-line archive, and the Linux container image never check on their own, and **Check for Updates…** says so; update them the way you installed them.
