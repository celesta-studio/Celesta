# Restore the editor's reset and reopen icon

GPUI Kit names the counterclockwise arrow `RotateCcw` but does not ship it
in its default asset bundle. That left Inspector's icon-only
**Reset to default** button looking empty and the **Reopen** button in the
Comments tab without its icon.

Embed the SVG in the editor's existing Lucide bundle. Keep the buttons'
labels, hit areas, keyboard behavior, and layout unchanged.

The asset regression test loads `RotateCcw` through the same asset source
as the desktop app and checks that it resolves to an SVG.

Compared the same paused React scene on Linux before and after the fix.
Only the reset glyph changed in the frame comparison. Reset restored the
default value and removed the button; Reopen returned a resolved comment
to the open state.
