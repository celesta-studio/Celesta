# CI ends a hung test at 20 minutes

In main run 50852795576, `decodes_the_frame_shown_at_each_time` hung in
Plugins (Windows arm64) and held the job until its 150-minute timeout, which
cancelled it without the test's output. Where and why it hung is not known.
#1105, still open, is a similar hang: HEVC, in `ReadSample` after a seek on the
RGB32 path. This test decodes H.264 and also reads RGB32 after a seek, but
nothing shows that the cause is the same. This change contains such hangs and
does not fix them.

## Change

`[profile.ci]` in `.config/nextest.toml` and `plugins/.config/nextest.toml`
sets `slow-timeout = { period = "60s", terminate-after = 20 }`. nextest kills
the test at 20 minutes, reports `TIMEOUT` with its output, and goes on with
the others. The period is nextest's default, so `SLOW` lines come as before.
Runs without `--profile ci` have no limit, as before.

## Why 20 minutes

Only a test far beyond its usual time should be cut. nextest's times in the
logs of the successful Test and Plugins jobs of 39 CI runs (2026-12-17 to
2026-12-22; 322 jobs ran tests, about 760,000 results), slowest pass by job:

| System | Test | Plugins |
| --- | --- | --- |
| Windows x64 | 131.5 s | 95.3 s |
| Windows arm64 | 87.5 s | 25.1 s |
| macOS arm64 | 40.2 s | 14.0 s |
| Linux x64 | 33.5 s | 11.6 s |
| Linux arm64 | 29.6 s | 18.7 s |

The slowest is `celesta-gpu-renderer`'s `every_target_draws_the_same_scenes`
(median 106.3 s on Windows x64). 20 minutes is 9 times it, and 12 times the
slowest plugin test. The test that hung passes in at most 8.8 s.

## With overrides and retries

- An override's `slow-timeout` replaces the profile's whole value. The three
  Media Foundation tests that had 3 minutes keep it (slowest pass 31.8 s).
- A second override gives the same 3 minutes to the test that hung and the
  other six tests of `plugins/mediafoundation/tests/decode.rs` (with its
  `yuv_decode` module) that read RGB32 after a seek (slowest pass 9.0 s). A
  request at 0 s seeks too when the file has an edit list, on Windows 11,
  whose reader gives composition times. The other five tests of the file read
  no video, or read it without a seek, and have the 20 minutes. It is an
  override of its own because the first also prints passing tests' output.
- Neither config sets retries. If one is added, each attempt gets the full
  limit, so a test that hangs every time takes the limit times the attempts.

## Checks

With nextest 0.9.152 on Linux x64, and temporary sleeping tests, since removed:

- Root config with the limit cut to 4 s, a sleeping test in `celesta-budoux`:
  `TIMEOUT` at 4.0 s with its output, the other 7 tests passed, exit 100.
  `junit.xml` holds the failure and the output.
- Plugins config with the limit cut to 4 s and the override's to 9 s, in a
  scratch crate named `celesta-codec-mediafoundation`: the plain test ended at
  4.0 s, the one the override matches at 9.1 s. With `--retries 1` each ran
  twice, up to its limit each time.
- The plugins config again after the second override, limits cut to 2 s and
  6 s, in the scratch crate with the names of all 15 tests of `decode.rs`: the
  ten in the two overrides ended at 6.0 s; the other five, and a test of the
  same name in another binary, at 2.0 s.
- Both configs as committed load and run passing tests.

Not checked: the plugins' own tests, which need libclang and FFmpeg here, and
a termination on Windows by the new limit.
