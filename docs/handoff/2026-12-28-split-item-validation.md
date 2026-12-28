# Split the timeline item validation

`Validator::item` (`crates/project/src/validation.rs`) was 219 lines long. Its
effect checks are now in `effects` and its dialogue checks in `dialogue`,
called where the code was. The checks, their order, and the messages do not
change.

`dialogue` takes the whole `TimelineItem` rather than the dialogue's fields:
it also needs the clip's duration, and the separate values would exceed
clippy's `too_many_arguments`. Its early return for a missing character only
skipped the other dialogue checks before, too, since nothing followed the
`match` in `item`.

`item_errors_keep_the_order_of_the_checks` (`crates/project/src/tests.rs`)
compares the full error list of an item with broken effects and dialogue, and
of the same item with a missing character. It passed before the split.

## Checks

- `cargo fmt --all --check`
- `cargo clippy -p celesta-project --all-targets --locked -- -D warnings`, and
  with `--features codegen`
- `cargo nextest run -p celesta-project --locked`
