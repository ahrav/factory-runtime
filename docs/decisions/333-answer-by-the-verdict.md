## 2026-12-25: `answer` ends by what the duty's record made of the answer it sent

**Decision:** `answer` ends at status 0 where its answer counted, at 1 where the
record refused it, with the reason and one of the six words but for the first end
below, or where nothing was taken, and at 3 where no
verdict was read. It sends the answer under a signal request id of its own
making, waits up to 15 seconds for the first completed workflow task that
started behind that signal in the update's history, and then reads the record by
the query of `record`, for up to 15 seconds more. This is a declared change,
which stands on `main` behind the tag `v0.2.1` and in no release: by `v0.2.1`,
`v0.2.0` and each build ahead of them status 0 says that the server took the
answer. No message, command, timer or kept text of the workflow changes.

An entry of the record names no signal and gets no such field, so the command
ties its answer to an entry by the task's time, to the millisecond, by the name
and the version, and by its place among the answers of those that the task read.
Of equal answers in one task the first alone can count, since a refused one
changes nothing that the next would meet otherwise. Where fewer refused entries
stand than the task read, those that stand are the last ones. Where more stand,
the further ones came behind the task: a read can show an answer that no task
has judged yet at the time of the task before. The own entry then stays ahead of
theirs, but where three or more refused ones of its own group stand there they
can have pushed it out, and the end is 3: a refusal drops the earliest entry of
its own group and of no other. The command tells the groups from the read-out's
versions and request by the record's own rule; where those do not tell them, as
where the cap left versions out, every refused entry there counts. A cap leaves
out the oldest answers. Where it left some out and none older than the task's
time stands, the own entry can be among them and a later equal one can stand
first in its place, so the end is 3; an older one that stands shows the entries
of that time whole, so the verdict is then read as from a whole read-out. Two
tasks that start in one millisecond share a moment. Where the earlier one read an
answer of the same name and version, the later one's command cannot tell the
entries of that moment apart, so the end is 3. Two limits stay. Where eight or
more answers meet inside the task and the read behind it, those that the task read
hide those that came behind it. And of two commands whose tasks start inside one
millisecond, the earlier one reads the later answer's entry where three or more
later refusals of its group dropped its own ahead of its read of the record and an
equal answer of the later task counted: that needs four further answers inside
the command's own read, an equal answer in that name and version counted in each
such course, and an entry that names its signal would end it.

Three ends the ticket left to the change:

- an answer whose entry later refusals pushed out was refused for a reason that
  stands no longer, so its line, at status 1, takes none of the six words. Only a
  count of its own name's group or of all others' tells that. An
  entry of its name and version that counted behind the task could be its own in
  an update whose tasks were taken as one, so there the end is 3;
- an update that the engine ended with no task that read the answer ends the
  call at 3, by a line that says so and that the answer counted for nothing: no
  record gave a verdict, and the six words tell what the record or the engine
  answered to the call;
- a record that the update refuses to give, as one whose request does not read,
  ends the call at 3 with that refusal, and its line names no later read.

Since 2026-12-25 a former holder's answer is told as `stale`. Two sentences of
the ticket fit one answer, and neither says which holds: "`the duty is
<holder>'s`: `invalid`", and "No version, in a name that held the duty ahead of
the one that stands: `stale`". Where the record refuses an answer since another
holds the duty, and the answer's name holds an earlier version of the read-out,
the word is `stale`, whether or not the answer names a version, since the record
looks at the name ahead of the version. The step says what moved the duty and
when: the duty's deadline, a transfer or a resume, or the close, behind which
nobody answers. It is told from the read-out's last version, which can be later
than the task that judged the answer, while the reason says what that task found.
A name that holds no version there keeps `invalid`, and so does one whose version
the cap left out. A task hands the duty on ahead of its answers, so an owner whose
answer the server took ahead of the deadline and whose task came at or behind it
is refused as well: on `main` without this change, with one worker and 100 duties
due inside 0.1 seconds, 117 of 500 answers sent one second ahead of the deadline
were refused so, and a worker that is down across the deadline gives the same
entry. The command reads this from the versions that the read-out holds; the
record's step, its reasons and the read-out's members are as they were.

A call that failed with no word of whether the server took the answer looks for
it by the same request id and ends by the verdict where it finds it. Where the
history shows no answer of the call inside the wait it ends at 3, where it ended
at 1 ahead of this change: no task has judged the answer, and the server can
still have taken it.

`answer` and `transfer` behind a not-found read the history of an update that
the engine holds as completed once, and say of one with no completed reply that
it ended with no reply and no result, as a resumed duty with no install returned
does. Where that read fails they say that the update has ended, and no more.

The library's `answer` takes the request id, so a caller that sends two answers
passes two: the server drops a later one under an id that it took, unseen.
`workflow::token` makes such an id for the commands, the workload's scripted
owner and the cases: the process's id and 128 random bits, since two hosts or two
process namespaces can share an id and a moment. `transfer`'s token is made the
same way.

This entry changes a sentence of three. Of 2026-12-23, "What a laid file tells
its holder, and the notice a former holder is left": the line of `answer` and
its usage say that status 0 is the server's taking. Of 2026-12-24, "A line at
status 1 opens with one of six words, and the first word is the contract's": two
lines at status 1 take none of the words, and by this change three take none. Of
2026-12-22, "What `record` and `transfer` say of an update that the engine ended
or the server does not hold": `transfer` asks the engine once and says of each
completed update that it ended by its reply.

**Reason:** issue 333. A script that read status 0 went on as if the duty had
its answer where the record had refused it, and had to read `record` behind each
call to know. The record is the one place where an answer is judged, so the
command reads the verdict there and keeps none. A field in the entry that names
the signal would change what a history's replay reads out and what a checkpoint
holds. A request id made of the name and the version would let the server drop a
second answer that a later version of the duty would count. An update of the
engine in place of the signal, which returns its outcome, would change the
messages of every open duty.

**What would change it:** an entry that names its signal, an answer sent as an
update that returns its verdict, or a duty that continues in a new run, whose
closed run can hold the signal while a later one judges it.
