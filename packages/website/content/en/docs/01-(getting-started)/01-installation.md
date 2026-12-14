Download the Celesta package for your operating system from the release assets. Check the release notes for the supported OS versions and available architectures.

- [Download for macOS ↓](celesta:download/macos)
- [Download for Windows ↓](celesta:download/windows)

Looking for another version or architecture? [Browse all releases](celesta:download/all).

> [!NOTE]
> **Everything you need to run Celesta**
> The macOS and Windows packages include the React runtime, Node.js, and the FFmpeg media plugin that reads and writes video and audio. You do not need to install Rust, Node.js, pnpm, or FFmpeg separately to create and export videos.

Of the FFmpeg builds, the app includes only **standard `ffmpeg`**, for media
decoding, ProRes/MOV, and WebM (VP9 and Opus). macOS also bundles AVFoundation
and Windows Media Foundation; their H.264 encoders provide MP4 when available.
Linux H.264/MP4 needs the separate **ffmpeg-x264** download. See
[Optional codec downloads](/en/docs/media-plugins/#optional-codec-downloads).

## 1. Install the app

::::tabs[Installation platform]{default="macOS"}
:::tab[macOS]

1. Download the `macos-arm64.dmg` package (Apple Silicon). The full filename includes the release version. Release builds do not include an Intel Mac (`x64`) DMG; on an Intel Mac, see [Build from source](/en/docs/build-from-source/).
2. Open the disk image and drag **Celesta** into **Applications**.
3. Eject the disk image, then open Celesta from Applications.

:::
:::tab[Windows]

Download the `windows-x64-setup.exe` installer, run it, and open Celesta from the Start menu. The full filename includes the release version.

Prefer a portable app? Download the `windows-x64.zip` package, extract the entire archive, and launch `Celesta.exe`. Keep the runtime directory and DLLs beside the executable.

:::
:::tab[Linux]

For headless Linux on x86_64 (Ubuntu 22.04 or newer, glibc 2.35+), download
`Celesta-<version>-linux-x64.tar.gz` from the release assets. It contains the
unified CLI, the standalone exporter, Node.js, the React runtime, and the
standard FFmpeg plugin, but no desktop editor.

On Ubuntu, install the system libraries, a software Vulkan driver, and a
font (hardware Vulkan also works if your system already has a driver):

```sh
sudo apt-get install ca-certificates libatomic1 zlib1g libvulkan1 mesa-vulkan-drivers fonts-dejavu-core
tar -xzf Celesta-<version>-linux-x64.tar.gz
./Celesta-<version>-linux-x64/bin/celesta doctor
```

Replace `<version>` with the release version. Move the entire extracted
directory together; if you want `celesta` on PATH, add its `bin` directory.
See [Create a project](/en/docs/create-project/) to start from the CLI, or
[Build from source](/en/docs/build-from-source/) for the Linux desktop editor.

:::
::::

## 2. Open Celesta

Open Celesta from Applications or the Start menu. To make a video right away, continue with [Make your first video](/en/docs/first-video/): it creates a project from a template, changes one line, and exports an MP4, without writing code. To start from code instead, see [Your first React composition](/en/docs/react-compositions/).

Keep your projects outside the installed app, such as in `Documents/my-video`. The app includes React examples such as `title.tsx`. See [where to find them](/en/docs/examples/).

## Updating Celesta

To see which version you have, choose **Celesta → About Celesta**. The window also shows your operating system, GPU, and Node.js version. Click the version to copy all of it, for example into a bug report.

The app tells you when a newer release is out; see [Update notifications](/en/docs/updates/). Quit Celesta and install the newer release package. For portable Windows builds, extract the new version into its own folder and launch it from there. Keep your projects and media in your Documents directory so they stay separate from app updates.

## Install only the CLI

For CI, servers, headless machines, and agents, each release also has the
`celesta` command alone, without the desktop editor. It contains the
unified CLI, the standalone exporter (`celesta-exporter`), Node.js, the
React runtime, and the standard FFmpeg plugin.

With [Homebrew](https://brew.sh) on Apple Silicon macOS 26 or later, or on
Linux x86_64:

```sh
brew install celesta-studio/tap/celesta-cli
celesta doctor
```

Upgrade with `brew upgrade celesta-studio/tap/celesta-cli`, and remove it
with `brew uninstall celesta-studio/tap/celesta-cli`. The formula and the
`celesta` app cask can be installed side by side. On Linux, install the
system libraries listed in the Linux tab above.

Without Homebrew, download the archive for your system from the release
assets, extract it, and keep the extracted folder together:

| System | Asset | Program |
| --- | --- | --- |
| macOS (Apple Silicon) | `Celesta-<version>-macos-arm64-cli.tar.gz` | `bin/celesta` |
| Linux x86_64 | `Celesta-<version>-linux-x64.tar.gz` | `bin/celesta` |
| Windows x64 | `Celesta-<version>-windows-x64-cli.zip` | `celesta.exe` |

Add the folder that holds the program to `PATH` to run `celesta` by name.
The CLI does not check for updates; download a newer archive, or run
`brew upgrade`, to update it.

## Try a pre-release

Before some releases come pre-releases, such as `0.12.0-beta.1`, to try new
features early. They can have bugs, and what they add can change before the
release. Download one from [all releases](celesta:download/all), or with
Homebrew, install the beta channel, which follows the newest release,
pre-releases included:

```sh
brew install --cask celesta-studio/tap/celesta@beta
brew install celesta-studio/tap/celesta-cli-beta
```

`celesta@beta` installs the same app as `celesta`, and `celesta-cli-beta` the
same commands as `celesta-cli`, so uninstall one before installing the other.
`brew upgrade` moves the beta channel to the next pre-release, or to the next
release when that is newer.

Working on Celesta itself? See [Build from source](/en/docs/build-from-source/) for the developer setup.
