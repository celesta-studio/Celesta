# dmgbuild settings for the Celesta DMG window. scripts/package-macos.py runs
# dmgbuild with -D app= and -D background= paths, and -D icon= when the app has
# an .icns. The window size and icon centers match the background
# artwork.swift draws.
#
# dmgbuild runs this file with `defines` and its own option names in scope.

files = [defines["app"]]
symlinks = {"Applications": "/Applications"}
# The app's .icns; absent when the app has only Assets.car (macOS 26 minimum).
icon = defines.get("icon")
# dmgbuild finds background@2x.png next to it and makes a HiDPI TIFF.
background = defines["background"]

format = "UDZO"
filesystem = "HFS+"

default_view = "icon-view"
# The frame, title bar included: about 420 points of content.
window_rect = ((200, 160), (660, 452))
icon_size = 128
text_size = 13
icon_locations = {
    "Celesta.app": (190, 228),
    "Applications": (470, 228),
}
include_icon_view_settings = True
include_list_view_settings = False
