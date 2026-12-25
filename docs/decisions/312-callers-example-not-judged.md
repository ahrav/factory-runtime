## 2026-12-25: A comparison judges the commands' CPU time, and the worker's whole, for the shipped example alone

**Decision:** for an example that is not the shipped one a comparison prints
`worker_cpu_per_completion_ms` and `worker_commands_cpu_per_completion_ms` as
`not judged`. The entry of 2026-12-24, "The workload is `dashboard-update-3`,
each line states its example's digest, and a line of `load` the worker's own
CPU time", has a comparison judge both parts of the worker's time. From this
change, which the releases `v0.2.0` and `v0.2.1` do not hold and `main` holds
behind the tag `v0.2.1`, it judges the commands' part, and the whole, only for
the shipped example, and the worker's own part for any. The rest of that entry
stands. With no `--example` each arm runs the shipped example of its own tree. A
directory that `--example` names is the shipped one where every line of both
arms states the digest of the shipped example in the head's tree.
`--examples-differ` waives the equality of the arms' digests and not this. A
run's line and a report of one arm keep both figures, and the workload's
identifier stays `dashboard-update-3`.

**Reason:** the kernel releases the child of a process that ignores the signal
of a child's end with no wait, and that child's time goes into no record. A
caller's applier or verifier can start its programs so, and then both figures
read low. An equal loss in both arms does not cancel, since the threshold is a
tenth of what was counted: with 100 ms uncounted in each arm, a worker's group
that goes from 140 to 130 ms reads 40 against 30 and so `faster`, where the
whole is `inconclusive`. The worker's own time is in its own record whatever
its commands ignore, and the shipped scripts start no program so.

**What would change it:** a count of the group's time that holds the processes
that the kernel released, by which both rows could be judged again for any
example.
