# CSS generic font families in `fontFamily`

## Specification

- `fontFamily`, each family of a font stack, and a font run's family take
  the CSS generic families `sans-serif`, `serif`, `monospace`, `cursive`,
  and `fantasy`, matched ignoring ASCII case as CSS keywords are. Any other
  string, including `system-ui`, `ui-monospace`, `"sans serif"`, or a
  keyword with spaces around it, is a family name as before.
- The set is the CSS generics that fontdb has a generic family for
  (`fontdb::Family::{SansSerif, Serif, Monospace, Cursive, Fantasy}`).
  `system-ui` and the other CSS Fonts 4 generics have none, and guessing an
  installed family for them would be a different font from the browser's.
- Native renderer: each generic draws with one installed family, chosen
  when the `TextRasterizer` is created (after DirectWrite's fonts on
  Windows): the database's own generic family if it is installed, else the
  first installed family of a fixed list (`GenericFamily::candidates` in
  `crates/renderer/src/generic_family.rs`): browser defaults for macOS and
  Windows first (Helvetica, Arial; Times, Times New Roman; Menlo, Consolas,
  Courier New; Apple Chancery, Comic Sans MS; Papyrus, Impact), then common
  Linux fonts (DejaVu, Noto, Liberation, Adwaita, Cantarell, Ubuntu).
  cosmic-text's `FontSystem::new` sets the database's generics to Open Sans,
  DejaVu Serif, and Noto Sans Mono, overwriting fontconfig's choice, and
  those are often not installed, so the list is needed. Fonts loaded with
  `<Font>` are never candidates.
- From there the generic behaves exactly as that family's name: weight
  matching (static faces and the variable `wght` clamping), font stacks,
  runs, `fontFallback: 'loaded'`, and missing-glyph reports. Warnings keep
  the name the composition wrote (`"monospace"`), and `FontFallback` is
  reported only when no candidate is installed.
- Text without `fontFamily` is unchanged: it still uses cosmic-text's
  default (`Family::SansSerif` with cosmic-text's setting and its fallback).
- Browser preview: `cssFont` writes a generic keyword unquoted and in lower
  case, so the browser treats it as the generic family; every other name
  stays quoted, and `system-ui, sans-serif` is still appended.

## Implementation

- `GenericFamilies` (`generic_family.rs`) holds the chosen family per
  generic; `TextRasterizer::generic_families` is set in `new()` and copied
  by `fork()`. `GenericFamilies::resolve(name)` returns the installed family
  for a keyword, or `name`.
- Names are resolved where a `FontFamily`'s names are read:
  `primary_family`, `stack_faces`, `fallback_faces` (font stack module),
  `has_face` (so `font_fallback` and `missing_glyphs`), and
  `missing_characters`' face check. Everything after those works on the
  concrete family name, so shaping, `matched_weight`, and `matched_face`
  needed no change.
- Stylesheet families are looked up after resolution, so a stylesheet
  `font-family: "serif"` does not override the generic, as an unquoted
  keyword in CSS is always the generic.
- This supersedes the note in `2026-10-09-rich-text.md` that generic names
  are not generic families in `cssFont`.

## Checks

- `cargo test -p celesta-renderer --lib generic_family`: keyword parsing,
  candidate choice, no `FontFallback` and Plex glyphs for `monospace` (any
  case, at a weight the static face lacks, in a stack, in a font run),
  missing-glyph reports through a generic, and a generic on the variable
  fixture drawing the same pixels as the family name at 437 and 900.
- `pnpm --dir packages/web test` (`cssFont leaves generic family keywords
  unquoted`).
- On a Linux machine with only Adwaita Sans and Adwaita Mono installed, the
  debug overlay's `fontFamily: 'sans-serif'` no longer reports a fallback
  (it draws Adwaita Sans), `monospace` draws Adwaita Mono, and `serif`,
  `cursive`, and `fantasy` still report one since none of their candidates
  is installed.
