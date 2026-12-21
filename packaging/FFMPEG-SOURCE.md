# FFmpeg LGPL build

The distributed `ffmpeg` plugin uses FFmpeg under LGPL-2.1-or-later, with GPL
and nonfree components disabled in distributed builds. It links zlib, libopus,
libvpx, and libaom, all under permissive licenses, and LAME, under LGPL-2.0-or-later,
which may be used under LGPL-2.1, so the build stays LGPL-2.1-or-later. Local
source builds may use a system FFmpeg 8.1.x of either license;
`--check-license` validates releases. FFmpeg's source is at
<https://ffmpeg.org/download.html> and <https://github.com/FFmpeg/FFmpeg>.
Celesta's source and build scripts are at <https://github.com/celesta-studio/Celesta>
(`plugins/ffmpeg`, `scripts/build-ffmpeg-linux.sh`,
`.github/actions/setup-ffmpeg/action.yml`, and
`.github/workflows/ffmpeg-windows.yml`).

The separate optional `ffmpeg-x264` program provides libx264. Its GPL terms and
corresponding-source offer are in that plugin's own `licenses/` folder.

For a distributed Celesta release, request the complete corresponding FFmpeg
source, build configuration, and materials needed to relink the LGPL plugin
with a modified FFmpeg by opening an issue at
<https://github.com/celesta-studio/Celesta/issues>, naming the release and platform.
This source/materials offer is valid for at least three years after receipt.
Modification and reverse engineering for debugging modifications to the LGPL
libraries are permitted. Keep the LGPL notice and these materials with a
redistributed plugin. The full license is stored at
`plugins/ffmpeg/LICENSE-LGPL-2.1` in the repository and copied as
`LICENSE-LGPL-2.1` into the plugin's `licenses` folder. It describes the
linked FFmpeg libraries; Celesta's own source remains MIT OR Apache-2.0.

## Codec libraries

The standard build links:

- libopus (BSD-3-Clause; <https://opus-codec.org/>)
- libvpx (BSD-3-Clause; <https://chromium.googlesource.com/webm/libvpx>)
- libaom (BSD-2-Clause, with the Alliance for Open Media Patent License 1.0;
  <https://aomedia.googlesource.com/aom>). On macOS, Homebrew's libaom also
  links libvmaf (BSD-2-Clause-Patent; <https://github.com/Netflix/vmaf>),
  which is bundled and noticed with it.
- LAME, libmp3lame (LGPL-2.0-or-later; <https://lame.sourceforge.io/>). Its
  source is at that address; the source offer above covers it as part of the
  LGPL plugin.
- zlib (Zlib license; <https://zlib.net/>)

Their notices and versions come with each distribution:

- Windows: vcpkg's share tree (`share/<port>/copyright`) from the
  `Celesta.FFmpeg.Windows.Standard` package, in the app's `licenses/native`.
- macOS: `licenses/homebrew.json` and `licenses/native/<formula>` for each
  Homebrew formula whose library is bundled in the plugin's `Frameworks`
  (`opus`, `libvpx`, `aom` with its `libvmaf`, and `lame`), found from the
  libraries the program actually loads.
- Linux image: the Ubuntu packages `libopus0`, `libvpx12`, `libaom3`, and `libmp3lame0`,
  `libva2` and `libva-drm2`, and the base
  image's `zlib1g` and `libgcc-s1`. Every shared object the program loads but
  glibc's own is recorded, with its binary and source-package versions, in
  `/opt/celesta/plugins/ffmpeg/licenses/native/debian-packages.json`, with
  each package's copyright file beside it. A package whose own doc folder is
  absent carries the copyright file of a package built from the same source,
  which its entry names as `copyright_from` (`libgcc-s1`'s is `gcc-N-base`'s).

The Linux standard build uses [nv-codec-headers 12.1.14.0](https://github.com/FFmpeg/nv-codec-headers/tree/n12.1.14.0)
for NVENC. The following permission notice covers its headers; the host's
NVIDIA driver libraries are loaded at runtime and are not distributed here.

> Copyright (c) 2010-2023 NVIDIA Corporation
>
> Copyright (c) 2016
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in
> all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
> THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
> THE SOFTWARE.

Source requests include the distribution's patches for the exact recorded
source-package version.
