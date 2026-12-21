## 2026-12-20: The benchmark's command and the seam of `./check.sh`

**Decision:** the one benchmark of the project is `./bench.sh`, defined in
`docs/PERFORMANCE.md`. It hands `cargo bench --locked --bench workload` with
its arguments to `./check.sh`, which, given arguments whose first word is not
`stack`, runs them as one command on the stack it started, in place of the
ignored tests, with
`TEMPORAL_ADDRESS`, `FACTORY_RUNTIME_SERVER_PID` (the server's process id) and
`FACTORY_RUNTIME_CLUSTER` (the cluster's directory), and with the scratch
directory as its `TMPDIR`, so the teardown removes the command's files also
behind an interrupt. The script's status is
the command's, then the check that the server still runs behind it, then the
teardown's. With no argument `./check.sh` is the gate as before, and the gate
never runs the workload.

**Reason:** one definition of the stack serves the gate and the measurement,
and a figure measured on another stack would describe another system.

**What would change it:** a change whose subject is the stack's own steps.
