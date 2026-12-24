## 2026-12-22: A command's output has a bound, and the open rows on the runner and an update's course each have an end

**Decision:** while a command runs, the runner reads the length of its
`output.log` every 100 milliseconds and, above 16,777,216 bytes (16 MiB), sends
SIGKILL to the command's group as at the limit. The run ends by an error of its own,
`RunError::Overran`, and the attempt ends `unknown`, as one stopped at its
limit, for the reason "it was stopped at its output's bound". Behind an
application that ended so, the target is read ahead of any further application;
what follows an install or a read that ended so is the rule that part 5 of the
contract and `docs/decisions/30-read-before-retry.md` give them. Both numbers
are working values, for the maintainers to adopt or replace: the bound is 80
times the largest log of the repository's own cases, to the next power of two.
A command can write past the bound until the next look, and a process that left
the group is held to no bound. The look asks for the log's size with no sync of
its attributes, so a network file system can answer it from what the host holds;
a call that the kernel itself holds back holds the look back as well, and the
kill at the limit behind it. Where the host has no `statx`, the look reads as
inside the bound, so the log's bound is not held there and the limit is. The
stop is the runner's own; every wait and retry of the update stays the engine's.

The example's verifier syncs the target directory, which holds the dashboard's
name, as well as the dashboard's content, which alone it synced by the entry "An
end that names a file stands behind the syncs of that file and of its names": an
applier that was cut between its rename and its own sync leaves a name that a
loss of power can undo. It ends above status 0 with no evidence where either
sync fails, and makes both ahead of making its copy's file, so one that is
killed in a sync leaves nothing behind. The stand-in programs of
`tests/processes.rs` stand under Cargo's directory for a test's files, which
runs files where the system's temporary directory runs none.

Eight rows end as limits, stated here:

- Issue 17, round 1's C57: the applier's and the verifier's look for the
  marker hold one line of the dashboard in memory at a time, whatever its
  length.
- Issue 17, round 1's C54 and round 2's C14, one limit: the
  verifier holds every line that ends with the request's marker to count them,
  as many as the dashboard has.
- Issue 17, round 1's C56: the applier's look goes on to the dashboard's end
  behind the first match.
- Issue 17, round 2's C55: each run lists its stage's directory to number its
  attempt. Under each authority version of the update an install and an
  application each take at most 3 attempts; reads count behind the latest
  application alone, at most 3 behind each, so the reads' directory can take
  more than 3 under one version.
- Issue 17, round 2's C62: a failure's tail splits its whole window of 16 KiB
  into lines to give the last 20.
- Issue 33, round 1's C19 and round 2's C34, one limit: every
  command but `next` starts the multi-thread runtime, one thread for each core
  of the host, for the life of a short command.

A row that closes by a run leaves one more, issue 70's C2: the syncs behind a
command have no bound of their own, and one that does not return holds its
activity's slot of the worker, while the engine ends the attempt and the update
goes on.

Each of these shapes and sentences stays as it is:

- Issue 17, round 1's C17: `RunError::Io` is named at each site in place of a
  `From` impl, since two sites beside them map the same error to other
  variants.
- Issue 17, round 1's C40 and round 2's C59: evidence that the runner cannot
  read at its own check reads "wrote no evidence"; each such run is a failure,
  and `Failure::evidence` gives the path.
- Issue 17, round 2's C66: cases splice paths of the temporary directory into
  quoted shell text; the README's checks refuse a `TMPDIR` that holds a quote.
- Issue 17, round 2's C57: an entry of another kind whose name reads as an
  attempt's raises the next attempt's number; the attempt still takes a
  directory of its own.
- Issue 17, round 2's C68: each bounded wait in a case's shell text stands
  beside the gate it waits for.
- Issue 17, round 2's C50: the runner's docs state what the runner leaves
  beside what its caller owns.
- Issue 70, C16: the stage and the applier's end each look at
  `evidence_written`, the one for the syncs and the other for the details.
- Issue 33, round 1's C40: the case of a duty that nobody answers runs on
  deadlines of its own and bounds its result by them.
- Issue 33, round 2's C52: `Ended` admits an effect beside a failed
  assignment; the record builds no such pair, and the writer refuses it.
- Issue 33, round 2's C82: the cases of `tests/command.rs` name the owner in
  each call, also where it is the shipped request's.
- Issue 33, round 2's C69: the stack harness's calls to the server that
  describe an update take no bound of the case's.
- Issue 33, round 2's C71: the cases of a late worker bound `request` from the
  moment ahead of its start.
- Issue 33, round 2's C74: the harness copies the shipped request also for a
  case that writes its own over it.
- Issue 33, round 2's C33: the usage text states a run's 60 seconds as the
  contract's part 5 does: "A command's limit is what is left of the attempt's
  60 seconds when the making that starts the command begins".

**Reason:** a command that prints in a loop fills the file system that every
update of the host writes to, inside the 60 seconds of its limit. The attempt's
directories stay:
the contract's part 4 has the runtime remove none whose command started.

**What would change it:** an applier or a verifier of a user that prints more
than the bound in its ordinary course; a measured cost of the look; or a
dashboard, a stage's directory or a host at which one of these limits is met.
