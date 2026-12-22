## 2026-12-22: The one command's stop holds to what it started, and its waits count by the clock

**Decision:** this entry adds to the entries of the one command, which stay as written.
`./check.sh` takes `/proc` as its own pid namespace's where the row `NSpid` of the shell's
status holds one id, the shell's; two ids, or no such row, end it at status 1 ahead of its first
job. The row stands in the kernel since Linux 4.1, so the command asks for Linux 4.1 or later.
`spawn` records a job's start only from a record whose parent is the shell, and leaves it empty
for another process; the stop then signals no process that holds the id. Where a process's record
cannot be read, the ownership check asks the kernel by a signal 0 and takes the id as the job's
where no process that the caller may signal holds it; a process of the job's own whose record
cannot be read is not signalled and counts as stopped. A `postmaster.pid` that holds bytes and
whose first line cannot be read or is no process id counts as a cluster that runs: the cleanup
tries its stops, keeps the scratch directory with its line and ends above 0; an empty or absent
record behind the wait reads as before. `now` counts hundredths of a second, so each wait stands
its whole interval, and the readiness loop reads the clock behind a successful probe as well: a
probe that succeeds behind the deadline ends as a frontend that did not serve. A stop's scan whose
`awk` fails counts as a member that stands, and a scan that keeps failing ends in the line that
names the job, with both directories kept. `grep`'s status stays passed over: it ends at 2 where a
process's record goes between the list and its read, and at 0 where a process ends during the scan
behind the read of its record. At the prerequisites a `sync` that ends at status 0 for a file that
does not stand is refused by a line that names GNU coreutils 8.24.

**Reason:** the rows of issue #112 that the reviews of the one command left open at critical or
high, and the row of issue #70 on the verifier's `sync FILE`. Each of them let the command signal
or remove what it did not start, or give a server up or take it as serving against its own stated
wait. The guard compares the shell's ids in the mount's namespace, which differ from the shell's
own on an ancestor namespace's mount, and asks for no new program. The probe asks what `sync`
does, not its version: a compare of versions would refuse a `sync` of another make that syncs a
named file. That reason is the design's and is untested: one make of `sync` stands on the hosts
the gate runs on, and no case holds another. The ownership check keeps its limit, as issue #112
allows: no signal goes to a process the command cannot identify, and `kill -0` also ends above 0
for a process that the caller may not signal. A success behind the deadline is a failure: the
other rule, that a probe in flight at the deadline counts for its own 2 seconds, would leave the
deadline's row open.

**What would change it:** a host whose kernel is older than 4.1 among those the command must
serve; a host whose `/proc` hides the processes of the command's own user; a `sync` that syncs a
named file and passes a file that does not stand; a wait that must count a probe in flight at its
deadline as served.
