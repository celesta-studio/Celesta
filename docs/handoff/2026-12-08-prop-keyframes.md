# Edit component prop keyframes in the inspector

Select the primitive layer rendered by a component that forwards a prop.
The **Properties** row offers the same keyframe list, jump, add, edit, and
delete controls as a track written on the primitive itself. It writes back
to the selected component's JSX call, independent of the scope switch.

Only a one-hop prop with an inline numeric `keyframes()` call and inline keys
on a spread-free call is supported. The current scene scan must identify
one instance for the call. Multiple distinct JSX calls are independent;
one call reused across parent chains, repeated in a frame, or without a
consistent common root layer in the scan is not editable.
The normal clock limitations still apply.

The write re-resolves the selected primitive and its forwarding from both
current source texts and checks that the track and call site still match.
Only the call-site file is returned to the recorded write, preserving undo
and preview reload. The editor tests cover selecting the second of two calls,
adding/updating/deleting, stale source in both files, and reused call sites.
The source-edit tests cover inline keyframes and locked indirect/spread forms.

Validation commands: `cargo test --locked -p celesta-source-edit -p celesta-editor`,
`cargo clippy --locked -p celesta-source-edit -p celesta-editor --all-targets -- -D warnings`,
and `cargo fmt --all -- --check`.
