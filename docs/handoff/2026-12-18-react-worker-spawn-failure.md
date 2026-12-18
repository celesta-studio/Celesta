# Report React worker startup failures

If the OS refuses to start a React frame worker, fail the export through its
normal error path, including with `--json`. Use fallible scoped thread
creation, stop the React runtime group on failure, and let the scope join the
started workers after the frame receivers are dropped.

The exporter runtime suite passed all 33 tests under Xvfb. On a Tesla T4,
forcing `pthread_create` to return `EAGAIN` for the second React worker
produced JSON with `status: "error"` and `error.code: "io"`, exited with
status 1, and did not publish the output.
