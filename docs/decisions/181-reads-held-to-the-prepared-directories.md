## 2026-12-24: A run of the workload reads an update's files in the directories that it prepared

**Decision:** this adds to the entry of 2026-12-23, "A run of the workload is
held to the schedule, the deadlines, the entries and the processes that it
started with", which stands as written. That entry makes an entry at the name
of an instruction, a result or a target that is no regular file a fault. A
directory of those paths that resolves at a read elsewhere than where the
run's preparation resolved it is a fault as well. The run resolves its own
directory once, as it makes it, and each directory below it is new behind
that, so each of those paths starts resolved. Each read of an instruction, a
result or a target resolves the file's directory again, by `in_place` of
`benches/workload/record.rs`, and the fault names that directory and the
place it resolves to.

**Reason:** a look at the entry at the name alone follows the directories
above it. A command of the example can put a link in the place of one of
them, and the run then reads files that it did not prepare, so a figure would
stand over something other than what the run started.

**What would change it:** a worker that lays an update's files through a
directory which moves by design, or an example whose applier publishes its
target by pointing a link at another directory.
