## 2026-12-22: An install's and an application's instruction is durable ahead of its command's start

**Decision:** for an install and an application, and for no verification, the
runner syncs the attempt's `instruction.md` through the handle that wrote it,
then each directory from the attempt's up to the result's and on up to the
deepest that stood ahead of the attempt, and starts the command behind the
last of them. A sync that fails is a refused making of the attempt's files: no
command started, the runner removes the files it made and the attempt's
directory where the system lets it and nothing else stands there, and the
attempt makes its files again a second later while its allowance stands, so the
failed sync takes no number of an attempt whose directory went. The syncs of
the making that starts the command take
none of its limit; an earlier making's time, its syncs and the wait behind it,
is taken off. The
crate's activities ask for them; the public `run` syncs nothing, as before.

The signals of the stack's cases go to a process by its number and its start,
read again just ahead of the signal, and a record in `/proc` that cannot be
read fails a case where it read as an ended process.

The walk takes the name of the deepest directory that stood, and of each one
above it, as durable. One that an earlier attempt created and left unsynced, or
that another update makes meanwhile, stands and is not made so by it: the
README's condition, that every directory on the result's path stood, durable,
ahead of the update, holds for this start as for each end.

Limits that stay, by the row that names each:

- Pull request 99, round C23; later review, first run C1 and C4; round C1 with
  second run C23: the limit's timer counts from its own thread's start, reads
  its expiry and not the leader's end against the limit, and is told of that
  end ahead of the signal to the group. A command can so have a moment more
  than its limit, or read as stopped in the moment of it, and no case tells the
  order of the two, whose window is one call of `kill`.
- Pull request 99, later review, first run C21: the members in the cases of the
  leader's end wait at a gate, so a kill that comes late, inside 2 seconds,
  passes them.
- Pull request 99, round C11 and round C40: a worker that a case holds by
  SIGSTOP stays behind a `./check.sh` that is interrupted inside that hold, and
  the stack's dynamic configuration takes no checkout path with a byte outside
  UTF-8.
- Pull request 84, C1: the case of a failed applier's output reads the history
  as debug text, which hides the middle of a long payload.
- Issue 65, round 2, C27: an attempt's number is read from any entry named
  `attempt-<n>`, a file's or a link's too, so the next attempt's number is
  past it.

**Reason:** the applier's writes at the target are durable once it returns,
and the instruction that states them was synced by no step, so a loss of power
could leave a version or a change at the target that no file of the duty
stated, and a reader of the duty's own files would find the target ahead of
them.

**What would change it:** a target whose command must start within a bound
that the host's syncs do not keep, or a duty whose files are read from another
place than the result's directory.
