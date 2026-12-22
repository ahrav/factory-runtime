## 2026-12-22: The one command's stop holds to what it started, and its waits count by the clock

**Decision:** this entry adds to the entry of 2026-12-20, "The pinned stack, and the local stack
as processes of the caller", which stays as written. `./check.sh` takes `/proc` as its own pid
namespace's where the row `NSpid` of the shell's status holds one id, the shell's; two ids, or no
such row, end it at status 1 ahead of its first job. The row stands in the kernel since Linux 4.1,
in a kernel built with pid namespaces, so the command asks for such a kernel, 4.1 or later, and
refuses a sandbox that writes no such row. `spawn` records a job's start only from a record whose
parent is the shell, and records `-`, a start no record holds, for another process: the stop then
takes neither a process at the id nor a group of it for the job. Where a process's record cannot be
read, the ownership check asks the kernel by a signal 0 and takes the id as the job's where no
process that the caller may signal holds it; its limit is that a job whose leader holds its id
with a record that cannot be read counts as stopped, with its group and its session, and none of
them is signalled. A `postmaster.pid` that holds bytes and whose first line cannot be read or is
no process id counts as a cluster that runs, so its directory stays; an empty or absent record
behind the wait reads as before. The stop's and the readiness wait's deadlines count by a clock of
hundredths of a second, `now_hundredths`, beside `now`, which keeps the whole seconds that the
line of the earlier build's time prints, and the readiness loop reads the clock behind a
successful probe as well: a probe that succeeds behind the deadline ends as a frontend that did
not serve. A stop's scan whose `awk` fails counts as a member that stands.
`grep`'s status stays passed over: it ends at 2 where a process's record goes between the list
and its read, and at 0 where a process ends during the scan behind the read of its record. If
`grep` cannot start or is interrupted, the stop can take an incomplete scan for an empty one and
remove directories while a member still runs. At the
prerequisites a `sync` that ends at status 0 for a file that does not stand is refused by a line
that names GNU coreutils 8.24.

**Reason:** the rows of issue #112 that the reviews of the one command left open at critical or
high, each of which let the command signal or remove what it did not start, or give a server up
or take it as serving against its own stated wait; and the row of issue #70 on the example
verifier's `sync FILE`, which an older `sync` passes with its operand unread. On a mount of an
ancestor's namespace the row lists two ids even where the shell's number is the same in both,
which is the case in which the id of `/proc/self/stat` alone matched; the guard asks for no new
program. The probe asks what `sync` does, not its version: a compare of versions would refuse a
`sync` of another make that syncs a named file. That reason is the design's and is untested: one
make of `sync` stands on the hosts the gate runs on, and no case holds another. The probe's limit:
it refuses a `sync` that passes a file that does not stand, and a make that refuses such a file
but syncs every file system in place of the named one passes it. The ownership
check keeps its limit, as issue #112 allows: no signal goes to a process the command cannot
identify, and `kill -0` also ends above 0 for a process that the caller may not signal. The three
`OTHER_LEADER` cases signal a saved PID or group number; if the helper ends early and the number is
reused, that signal can reach an unrelated process. A success
behind the deadline is a failure: the other rule, that a probe in flight at the deadline counts
for its own 2 seconds, would leave the deadline's row open.

**What would change it:** a host the command must serve whose kernel writes no row `NSpid`; a
host whose `/proc` hides the processes of the command's own user; a `sync` that syncs a named file
and passes a file that does not stand; a host whose `sync` refuses a file that does not stand and
syncs every file system in place of a named one; a wait that must count a probe in flight at its
deadline as served.
