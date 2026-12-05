# Linux app icon

`hicolor/<size>/apps/celesta.png` is the app icon in the layout of the
freedesktop.org icon theme specification (16 to 512 pixels), for a desktop
package of the editor: install the `hicolor` folder into
`share/icons/hicolor` and name the icon `celesta` in the `.desktop` file's
`Icon=` key.

No Linux package uses it yet. The Linux downloads are the CLI archive
(`scripts/package-linux.py`) and the headless container (`../Dockerfile`),
neither of which has a desktop entry or a window.
