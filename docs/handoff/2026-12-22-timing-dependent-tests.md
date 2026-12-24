# Timing-dependent tests (2026-12-22)

Two kinds of tests failed in CI because a runner was slow. Only tests change.

## `a_body_that_keeps_arriving_is_not_cut_off` (`crates/remote`)

It failed on macOS arm64 (run 50609254488) with `Timeout(PerRead)`: bytes came
every 100 ms against a 300 ms stall limit. The limit is now 3 s for this test
alone, with 35 bytes 100 ms apart, so one gap can stretch by 2.9 s. The test
also asserts that the download took longer than the limit; without that, a
limit on the whole body could pass. It takes about 3.5 s. It still uses the
wall clock, because the limit under test is ureq's own socket timeout.

## `runtime.test.ts` (`externals/aivis-speech`, `externals/voicevox`)

The packaged AivisSpeech test failed on Windows x64 (run 50036115002) with
`null !== 0` while staging the runtime. The log does not name the signal, but
the test had run for 42.6 s, past the child's 30 s limit, and a null status
means that the child was stopped. Staging normally takes about 2 s there.

- Each child process now has 120 s, which only has to stop a hang.
- The test's own limit is four times that. Vitest's 60 s from the
  configuration would otherwise fail a slow test whose children all succeeded.
- A failure now gives the status, the signal, and the error (`ETIMEDOUT`).

## Checks

- Replacing `timeout_per_read` with `timeout_recv_body` fails the Rust test.
- Staging workspace packages without `dist` fails the packaged test.
- A 300 ms child limit fails with `signal SIGTERM` and `ETIMEDOUT`.
- Repeated runs under CPU load pass, and so does the Rust test when its
  process is frozen for 2 s in the middle of the body.
