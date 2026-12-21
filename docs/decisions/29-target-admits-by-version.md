## 2026-12-21: The target admits by version, in one step with the change

**Decision:** the target refuses a former holder's action by the version alone
(the parent's D4). Every instruction to the applier states the authority
version in `- authority: <n>`; one with no change is an install. The target's
side keeps, for each request id, the highest version it admitted, none
reading as 0, and under one mutual exclusion compares, refuses a lower
version at status 3 with evidence of both versions and the target unchanged,
stores the version, and makes the change unless the target holds that
request's change already. The applier's command installs each version a
transfer or the handoff takes, ahead of anything else under it: until the
install has returned the duty is `moving`, no instruction is laid, no answer
counts and no application starts; its return makes the duty `held` where the
version is still the record's, and the version's entry states that moment.
An install with its attempts spent leaves the duty moving to the request's
deadline, unless a transfer or the handoff takes a further version first. A
refusal is recorded `refused`, as the engine's non-retryable
failure, and one under the present version fails its stage.

This changes the entry above, "A transfer is one update", on one point: a
transfer over an open application no longer leaves the stage as it is. That
entry read D3 narrowly, as the lead ruled, while nothing fenced the target and
left to this unit what a new holder may start over an application of unknown
end; with the fence in place D3's words hold, as the lead confirmed for this
unit. Between this unit and the close's, a second application behind an entry
of unknown end relies on the applier's own look at the target ahead of its
write (the shipped applier looks under its lock); the close puts a read of
the target ahead of it. The
application is left to run, its entry ends `unknown` and its later end
counts for nothing, and the stage goes back to the assignment of the new
holder, who answers under the new version. A transfer over an open
verification does the same with it, so nothing of a former version closes
the duty ahead of the new version's install (panel finding C11). The
duty's deadline is read once by the first task at or behind it over any open
stage, and hands the duty on only where that task finds the assignment open,
so an application that gives way to an assignment behind that deadline meets
no handoff.

One departure stands until the next unit (U4), which reads the target behind
an entry of unknown end and owns the close: a result that fails at the
assignment behind a transfer over an application or a verification names
that stage and no `answered_by`, as the
result's format asks today, where D6 would name the application and the
holder whose answer counted last; the change can stand at the target behind
such a result. An install left open at a close keeps its
entry `open`, as an application does at the request's deadline.

The example's applier keeps one file `<id>.authority` a request beside
`dashboard.md` and takes `flock` of `dashboard.lock` beside them for its
whole run: its look for the request's line and its append, which stood in two
steps, moved under the lock with the compare and the store. The store writes
a new file, syncs it, renames it into place and syncs the target directory,
under the lock and ahead of the applier's return, a failed sync failing the
applier, so a version the record shows as installed is one the disk holds.
Weighed against `flock`: a lock made by `mkdir`, which needs no program
beyond POSIX but stays behind a killed holder and holds every later applier
out; and a rename of the stored file with no lock, which leaves the look and
the append in two steps. `flock` of util-linux is the one program the example
adds, and the kernel releases its lock once no process of the holder holds
the file open. The new version is written and synced by `dd conv=fsync`
through one descriptor. The application replaces the dashboard by one
rename, as the store does its version: the dashboard's bytes and the line go
into a file `mktemp` makes for the run, with the dashboard's mode, synced
through its descriptor, renamed onto the dashboard's name, and the name
synced, so a kill leaves the dashboard whole as it was or whole with the
line and no run reads a last line for a cut of its own; this takes the place
of the completion in place of a last line that a killed append cut (the
second review round, C3), which could extend another request's line.

The walk of `tests/transitions.rs` now delivers each install's and each
application's three ends by the runner's report, and reaches 11,897 records
where it reached 3,367; `serde_json` is built at full optimization in the
dev profile, which takes that run from 135 to 99 seconds.

**Reason:** a version that the target learns ahead of the successor's first
instruction leaves no window for the former holder's write, and a compare,
a store, a look and a change under one lock that dies with its holder keep
both the version and the change exact under a killed applier, two requests
and a late action, with no workflow in the path. A refusal by version alone
needs no clock and no state of the runtime at the target.

**What would change it:** a second target, which keeps its own stored
version and mutual exclusion; or a party other than the worker's user
inside the target's directory, which docs/TRUST.md leaves outside this
increment.
