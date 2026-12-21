# Verification

What each check of the runtime that ties a model to a run of the code shows, under which
assumptions and bounds, and what it does not establish. A proof about a model alone establishes
nothing of the runtime, so each model here is tied to the code by a run.

## A loss of power

**What is recorded and judged.** One stack case,
`power::no_crash_state_of_a_recorded_update_breaks_a_rule` in `tests/stack_update.rs`, runs one
update of the shipped example on the stack of `./check.sh`: the owner answers, and the result is
named in the update's own directory, which stands ahead of the worker. The worker runs under
`strace`, which follows its threads and the applier and the verifier it starts, and keeps, with
each path and each written byte, the calls that make, write, cut, link, rename or remove a file or
a directory, or sync one. The case keeps the update's directory as it stood ahead of the worker,
ends the worker and the recorder behind the reply, and reads the directory again. It reads each
file, the record among them, up to 16 MiB (`MOST` in `tests/stack/power/states.rs`), about 11
times the record and 15,800 times the update's largest write, and fails by the file's name
where one holds more; the replay refuses a content above that bound. The record,
the logs and the judge's own runs stand beside the update's directory, outside it, in the case's
temporary directory, and reach no log or output: the case prints counts, and for a broken rule
the call behind its first broken state, by paths relative to the update's directory, with the
process id in a staging file's name replaced. Where `strace` is absent, cannot trace a child or
refuses the recorder's options (`--kill-on-exit` asks for strace 6.6 or later), `./check.sh`
fails at its step "the tracer" and the case alone fails, each with one line that names it. Where
it takes those options, traces a child and refuses the recorder's filter of calls alone, the
case fails by another line: that is a fault of the filter, on every host with that tracer.

Test code replays the record on the update's directory, in the record's order: a directory
made, a file made or cut, a write taken as an append, a link, a rename of a regular file between
paths it can place (`rename`, `renameat`, and `renameat2` with no flag or `RENAME_NOREPLACE`), a
removal, a file's sync and a directory's sync. A rename of a directory is not replayed: it is
refused as a file's op on a directory. It joins a call that another call's line splits, drops
failed calls and calls outside the directory, and passes an open that changes nothing and a copy
out of the directory.
A record it cannot account for ends the replay, with the record's line. It refuses:

- a line that is no call, signal or exit of a process id, a call whose arguments do not close,
  a resume of no call or of a call of another name, a call of one process ahead of its last
  one's end, and a call that never ended;
- a call in the directory whose return the record does not show, as of a process that ended
  inside it: it is no failed call, and it may have run;
- a sync or a rename that returned other than 0 or a failure, wherever it lies;
- a call it does not know that touches the directory or names a path relative to the working
  directory, that names an fd whose path the record shows in a form the replay cannot read, or
  that changes the file of an fd for which the record shows no path;
- a call it knows through an fd that the tracer marks `(deleted)`, a file whose name was
  removed, where that former name lies in the directory; outside it such a call is no op;
- a write into the directory whose bytes the record cut: a string with the tracer's mark of a
  cut, or fewer bytes than the call returned;
- two calls that overlap on one entry or on a directory and a name in it, and two that overlap
  on one file's content (a write, a cut, a sync or a link of it) under whatever names;
- a change or a write that began ahead of a sync's return and ended behind it, whatever the
  sync names: placed where it returned, it would stand behind a sync that it may stand ahead
  of;
- a call that the directory as replayed so far cannot take, which the kernel would have
  failed there: a directory or a link over a name that stands, a rename with
  `RENAME_NOREPLACE` over a name that stands, a name of the same file among them, or onto a
  directory, and a removal, a cut, a write or a sync of what does not stand;
- a record that, replayed whole, is not the directory as it stood behind the reply, byte for
  byte.

The recorder's filter and its string length are no promise of a whole record, so a record that
fails that comparison is refused ahead of any state.

**The model** is the least that `fsync(2)` promises. A file is one object with its content as last
synced and each it held since, whatever names it has. A change of an entry (a name comes to name an
object, or goes) is open from its call until a sync of its directory behind it; a rename is two
such changes, its new name's and its old name's: where one directory holds both names they are
one choice, applied or skipped together and closed by that directory's sync, as the kernel makes
them one change of it, and across two directories each is a choice of its own parent; a content
is open from a cut or a write until a sync of it; a sync of a content makes no name durable, and
an `fdatasync` of a directory, which promises no entry, is refused. The
directory as it stood ahead of the worker is durable. A crash point stands ahead of the first op
and behind each, and its states are:

- four ends: no open change or every one, each with every content as synced or whole;
- for each open choice, the least end with it and with the open changes that made the
  directories on its path, and the most end without it, and without the open change that made
  the old name too where the choice is a rename inside one directory;
- for each content a file held since its last sync, the least end with the file holding it, and
  the most end with it holding each content ahead of its whole one, its synced one among them.

A state is the tree reachable from the update's directory, so a name under a directory whose own
name is lost falls with it. Each distinct state is laid at the update's own directory in turn and
judged there by the runtime's own readers. Plain tests hold the model's rules on records written
by hand: a content's sync makes no name durable, a directory's sync makes its entries durable and
no content, a content stands at a crash point as last synced and as each content held since there,
a crash point's states are its ends and the states one choice away from them, a
name under an open directory falls with it, a staging file with its link and its removal leaves
one file under one name, a rename inside one directory is one change beside two creates, a
rename of a staged file onto a target that stood durable leaves, as whole trees ahead of the
directory's sync, the old target alone, the staged file beside it or the target with the new
bytes, the first not where the staged file stood durable too, so the replaced name is never
gone, and a split call is joined. Plain tests hold each of the four rules
on a record that breaks it, at the crash point worked by hand, and on one that holds it; the
one for `target` runs the shipped verifier on each laid state. One plain test holds the counts
and the line of a broken rule on a record whose counts are worked by hand.

**The four rules**, each judged at every crash point:

- `whole`: a result that stands is one that `UpdateResult::read` accepts.
- `evidence`: the evidence a result names stands and holds text by the process runner's rule.
  That rule is private to the runner, so the judge runs a copy of the evidence through the
  runner, as a command that writes the copy as its evidence.
- `target`: where a result reads `completed`, the shipped verifier, run by the process runner on
  the request's verifier instruction, passes on the state's target.
- `published`: the owner's or the successor's instruction, or the result, that the runtime
  published by a link stands with its bytes in every state from the crash point behind the first
  sync of its directory that follows the link, and at the record's end whether or not that sync
  was recorded.

The case prints the counts of crash points, states and distinct states, and of the states in
which a result stands, in which it reads `completed`, in which it names evidence, and that stand
behind a publication, and fails where one of the last four is 0, so a rule that no state reaches
cannot pass for one that holds. The case fails on the tree ahead of the ordered syncs, by
`evidence`, `target` and `published`, and passes on theirs.

**What is not established.**

- No power was cut. The model is the least that `fsync(2)` promises, taken on trust for the
  host's file system and disk, and a sync that returned 0 is taken as kept.
- A call is one step, so no write is torn and no file stands in part, which `fsync(2)` does not
  promise; `evidence` asks for text, not for the whole text.
- At most one chosen change, with the changes that made the directories on its path, is turned
  away from an end, the two changes of a rename inside one directory counting as one; a state
  that needs two such choices is not built.
- A call stands where it returned. Two calls that overlap and are not refused (two changes of
  different entries, two syncs of different entries, or a sync that ends behind a change of
  another entry) are taken in the order of their returns.
- The directory ahead of the worker is read as files and directories by their paths: two names
  of one file that stood there would be taken as two files. The case lays none.
- A change that a kept call made is replayed with its own crash points or refused. What nothing
  sees is a change that a call the recorder did not keep made and a later call undid ahead of
  the reply: the round trip compares the directory behind the reply, so a call that was not
  kept shows only by its effect there.
- The engine's history is taken as durable, and a state is read as it lies: no state is handed
  back to a worker, and no rule speaks of what the engine was told.
- One scenario of the shipped example, on one host, shell, kernel and file system; a handoff, a
  failed verification and a result directory that the runtime creates are not recorded.
- The replay reads the call forms that some platforms alone have (`open`, `creat`, `mkdir`,
  `unlink`, `rmdir`, `link`), and no record holds them, recorded or written by hand: the
  tracer of the one platform the case ran on prints none of them.
