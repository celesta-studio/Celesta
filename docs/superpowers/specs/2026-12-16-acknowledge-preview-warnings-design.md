# Acknowledging preview warnings

## Intent

The yellow warnings strip over the preview shows the current frame's
preview warnings and cannot be closed. A VRM layer's plugin reports the
model's terms of use on every frame (thirteen lines for one avatar), so
the strip covers the lower part of the preview for as long as the avatar
is in the scene. The user wants to put those away once read, without
losing sight of a warning that is new, and still be able to read the ones
put away.

- **Goals:** the strip can be closed; a warning not seen before brings it
  back; acknowledged warnings stay readable in the Problems tab and can be
  brought back.
- **Non-goals:** remembering acknowledgements across launches (the user
  chose "while the app runs"); changing what an export reports; changing
  what plugins report.
- **Anti-goals:** a new warning that stays hidden because an older one was
  acknowledged; a closed strip with no way to read what it held.

## Approaches

| Approach | Trade-off |
| --- | --- |
| **A. Acknowledge all shown warnings at once; new ones bring the strip back** (picked) | One click puts the strip away; a new warning is noticed. Cannot keep one old warning on screen while hiding another. |
| B. Acknowledge each warning on its own | Finer control; thirteen clicks for one avatar, and a strip of × buttons. |
| C. Only drop `note:` lines from the strip | No new state; the VRM case still shows three warnings forever. |

A was picked, together with C's split of notes from warnings.

## Design

1. **Notes are not warnings.** A plugin notice at `info` level (rendered
   with a `note: ` prefix today) becomes a preview *note*: listed in the
   Problems tab with the info icon, not shown in the strip, not counted
   in the status bar's ⚠ or the Problems tab's count. Warning-level plugin
   notices and every other preview warning stay warnings.
2. **Acknowledge.** The strip gets a close button ("Acknowledge"). It marks
   every warning shown now as acknowledged and hides the strip.
3. **Identity.** A warning is recognized by a key that leaves out where it
   came from: a plugin notice's key is its plugin, every notice its model
   reported (a VRM avatar's name and authors head them; its motions do not
   change them), and its message, without the layer path, so reordering layers does not bring
   it back, and another model with the same terms is warned about again
   (owner's choice in review); any other warning's key is its text. A
   warning that lists names (unresolved components) is one warning, so a
   new name brings the whole of it back.
4. **New warnings bring the strip back,** listing only the warnings not
   acknowledged, and a muted "N acknowledged" line for the rest.
5. **Problems tab:** lists every preview warning; acknowledged ones are
   muted and marked "acknowledged". A "Show acknowledged warnings again"
   button forgets all acknowledgements.
6. **Counts:** the status bar's ⚠ and the Problems tab suffix count only
   warnings not acknowledged.
7. **React Preview dock panel** shows the same summary as the strip
   (unacknowledged warnings, "N acknowledged").
8. **Lifetime:** acknowledgements live in the editor view for as long as the
   app runs; they survive preview reloads and reopening the same project
   (Reload Plugins, a plugin allowed), are dropped when another project
   opens, and are lost on quit.

## Left to the builder

Exact labels and icon for the close button; where the acknowledged set
lives (`Problems` is the natural owner); test placement.
