## 2026-12-21: A loss of power is checked by the crash states of one recorded update

**Decision:** the ordered syncs are held by a stack case that records the
file system calls of one update of the shipped example under `strace`,
replays them on the update's directory, builds the states that the least
`fsync(2)` promises allow behind each op there, each call one step, and
judges each distinct state by the runtime's own readers on four rules:
`whole`, `evidence`, `target` and `published`. The model is the one the
ordered syncs hold to, stated in [VERIFICATION.md](VERIFICATION.md). The
recorder is `strace`, a tool of the check alone: where it is absent, older
than 6.6 or cannot trace a child, the case says so in one line and is passed
over; where it traces a child and refuses the recorder's filter of calls
alone, the case fails, since that filter is the case's own. The plain tests,
which hold the model, the replay and the rules on records written by hand,
need no tracer. This departs from the design note's
D11, which made the recorder a prerequisite of `./check.sh` that fails the
command where it is missing: the tests that run `check.sh` itself on
stand-ins would then need a tracer on the host as well, so the recorder is
the case's alone.

**Reason:** no test can cut power on a host that gives no root, and a check of
the order of the calls alone says nothing of which states that order leaves.
The recorder was weighed against a committed record, which stays green when
the syncs are reverted and is no public text, and against a recorder in Rust,
which would bring the tree's first `unsafe` and a direct dependency. A
recorded run reads the code of its own commit, and the record stays in the
case's temporary directory.

**What would change it:** a host or a file system that promises less than
`fsync(2)`, a rule that breaks under a journaling file system's model and
holds under this one, or a second scenario whose record shows a defect.
