## 2026-12-31: Run up to eight tests at once in the hosted test step

**Decision:** set `RUST_TEST_THREADS` to eight for the workspace test command on both hosted
architectures. Local runs keep the default. The test profile and the list of tests stay the same.

**Reason:** the host cases wait for processes and timers. On four Linux CPUs the test runner
can use that time to run other cases. The host tests account for most of the time in the job.

**What would change it:** lower the limit if the extra processes cause timeouts or exhaust
shared memory, or if the full job takes longer on either architecture.
