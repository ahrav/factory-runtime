## 2026-12-24: The workload is `dashboard-update-3`, each line states its example's digest, and a line of `load` the worker's own CPU time

**Decision:** the workload's identifier becomes `dashboard-update-3`. The
entries that state `dashboard-update-2` stay as written: of 2026-12-21, "The
recovery's kill waits for the owner's answers that are due" (issue 136); of
2026-12-22, "A comparison is read from whole lines alone and built from a tree
that equals its commit" (issue 166) and "The workload's figures come from runs
whose kill, windows and answers the driver held" (issue 172); of 2026-12-23,
"A run of the workload is held to the schedule, the deadlines, the entries and
the processes that it started with" (issue 180); and of 2026-12-24, "The
files' tick is two ticks of the kernel's slowest clock" (issue 181). The
harness starts the worker without `LD_LIBRARY_PATH`. Each run's line carries
the digest of its copy of the example, by the rule in `docs/PERFORMANCE.md`. A
line's identifier, scenario and parameters are held to the first line's ahead
of all else it holds. Two arms whose digests differ are refused, unless the
command names `--examples-differ`; one arm's runs that state two digests are
refused with the word as well. `load` states the worker's CPU time for each
completed update also in two parts, the worker process's own and its
commands', and a comparison judges both; the budget holds their sum alone. A
report whose harness was built in another tree, or with another worker's
program, than cargo names at its run starts no run. The cases on the stack that
the entry of 2026-12-24, "The gate runs the workload's cases on the stack, and
no report of it" (issue 181), lists gain one: a `load` of one arrival, whose
line states its copy's digest and the worker's two parts.

**Reason:** cargo sets the library path for the harness, and the loader of
every program that the example's scripts start searched it, a cost that no
operator's worker has. Taking it out changes what the worker's CPU time of a
valid run means, so the identifier changes, once for these rows together. The
example is a part of the workload that an edit changes with no change of the
identifier; its digest tells two arms apart that ran two examples. A cached
tree is taken for its commit's where a file's mode differs, so the digest
holds the execute bit and no other bit. A change of the runtime moves the
worker's own time, and the programs of its commands take the greater part of
the sum, which can hide it. In a tree copied with its build directory cargo
keeps the harness's build, whose compiled paths are the first tree's, so its
runs would measure that tree's worker under the copy's commit.

**What would change it:** a scenario that runs on more than one example; an
example with a link out of its directory that two trees lay by two paths; a
budget for either part of the worker's time; or a harness that looks for its
worker at the run.
