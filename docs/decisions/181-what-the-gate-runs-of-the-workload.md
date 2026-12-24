## 2026-12-24: The gate runs the workload's cases on the stack, and no report of it

**Decision:** the entry of 2026-12-20, "The benchmark's command and the seam
of `./check.sh`", ends its decision with the words that with no argument "the
gate never runs the workload". It reads now that the gate prints no report of
the workload and compares nothing. With no argument `./check.sh` runs, among
the ignored tests, the cases of `tests/workload.rs` that drive the harness on
the stack: the short form of `load`, a request that names no pair, `idle` over
2 seconds, `load` and `idle` over a process that a script left, and
`recovery`, at the definitions' values and with two updates open. Each case judges whether the harness reads its own runtime correctly,
under the workload's own bounds. The case that asks whether a slower applier
moves the recovery's last result plants a delay whose half stands above what a
neighbour's load adds to a recovery, and takes the least of up to three
recoveries on the shipped applier.

**Reason:** a comparison runs each arm on its own revision's harness, so each
revision has to show that its harness reads its runtime, and a scenario that no
case runs can break with nobody told. A neighbour's load adds to a recovery's
time and takes nothing from it, so the least of a few readings stands closer to
the recovery's own time than one reading does; but a load that outlasts all of
them moves the least as well, so the planted delay has to stand clear of it.

**What would change it:** a case whose verdict turns on the host's load, or a
scenario whose run takes the gate longer than its check is worth.
