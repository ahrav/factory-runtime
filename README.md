# factory-runtime

factory-runtime is a portable runtime for a software factory. Its aim is the orchestration,
scaling and durability that the factory's work runs on; the tree holds today one update of a target
on a local stack and no scaling, and "What stands today" names what the tree holds.
The project is under construction: its crate holds
the parts of the runtime built so far, and each release is cut as
[docs/RELEASING.md](docs/RELEASING.md) says and recorded under [release/notes/](release/notes/).

## What stands today

The `kit` commands publish complete releases, reconcile each campaign's selection on
a separate Temporal queue, and read back the version used by an ordinary job. A
campaign opts in with a compatibility policy and a trusted adapter. This feature
has no live campaign configured in the repository.

The tree holds these parts of the runtime: the eight commands of one update of a target with its
record, its transfer, and its checkpoint's export, reader and resume, the two commands of a
namespace's allocation, the read of a namespace's open updates, the request, result, record,
holders and limits' files, the checkpoint's
layout, the local process runner, and the local stack with its checks. The sections
"What the runtime owns" and "Design" state what the runtime is built toward, and
[docs/DECISIONS.md](docs/DECISIONS.md) gives the order in which the rest follows.

## First outcome

The runtime delivers one update of a target from request through assignment, application, independent
verification and a reply to the requester. The update ends with a result also where the duty's
owner, the lead of this update, loses context or stops responding. The duty's deadline bounds the
holder's answer for as long as it would hand the duty to the successor, and no work behind the
answer: the task that takes the deadline hands an open assignment to the successor where another
name holds the duty, and it stops no application that a counted answer started. Part 2 of
[the contract](docs/contract/v0.md), "The deadlines, the authority version and the answers", says
when it hands nothing on. The request's deadline fails the update. Each takes effect in a task of a
running worker.

### The example's run

The binary `factory-runtime` runs it by three commands on a Temporal server that serves the
namespace, here on a copy of the shipped example in a fresh directory, whose dashboard target is
the file `dashboard/dashboard.md` beside its request, which the request names by its directory
`dashboard`. The commands need a server that listens at
the address `TEMPORAL_ADDRESS` names and holds the namespace `TEMPORAL_NAMESPACE` names, and no
command of the runtime starts a server or registers a namespace. A worker's stop relies on one key
of that server's dynamic configuration, which "The worker and its stop" below names. The
prerequisites of
`./check.sh` under "Checks" below are the example's as well. Its two scripts, `apply.sh` and
`verify.sh`, need a POSIX shell and the host's GNU programs: a shell that runs its own applets in
their place, as a busybox shell does, ends the applier at its listing of the target. In one shell,
from the repository's root,

    ./check.sh stack

starts the stack of the checks, registers the namespace `default` and serves until a TERM, a HUP
or an interrupt of its terminal, which stops and removes the stack however it was started; a
command started with `&` from a script takes no INT, as `request` in the script below takes none,
so such a script stops it with a TERM. A further namespace of that stack is registered by the call
that "Operating a worker" gives in its item 7. Its one line on the standard output names the server
and the namespace to a second shell; with `FACTORY_RUNTIME_PORT_BASE` unset it reads

    export TEMPORAL_ADDRESS=127.0.0.1:17231 TEMPORAL_NAMESPACE=default

and with another base the printed line takes the place of the script's own line of the server.
In the second shell, saved as a script and run by `sh` from the repository's root, the commands
stop at the first one that fails and stop the worker and `request` on exit, an interrupt among
them:

    set -e
    id=dashboard-update-1
    export FACTORY_RUNTIME_COMMIT="$(git rev-parse --verify HEAD)"
    cargo build --target-dir target
    export PATH="$PWD/target/debug:$PATH"
    demo=$(mktemp -d)
    cp -R examples/dashboard-update/. "$demo"
    sed "s/dashboard-update-1/$id/" examples/dashboard-update/request.json > "$demo/request.json"
    cd "$demo"
    mkdir dashboard
    printf '# Dashboard\n' > dashboard/dashboard.md
    export TEMPORAL_ADDRESS=127.0.0.1:17231 TEMPORAL_NAMESPACE=default
    factory-runtime worker --apply "sh apply.sh" --verify "sh verify.sh" & worker=$!
    factory-runtime request request.json & request=$!
    trap 'kill $worker $request 2>/dev/null || true' EXIT
    trap 'exit 1' HUP INT TERM
    until grep -qx -- '- authority: 1' "assignments/ada/$id.md" 2>/dev/null; do kill -0 $worker; kill -0 $request; sleep 1; done
    factory-runtime answer --request "$id" --as ada
    while kill -0 $request 2>/dev/null; do kill -0 $worker; sleep 1; done
    wait $request

A second example, [examples/planned-job](examples/planned-job/README.md), holds a duty that outlasts
any application: the driver of a plan, which starts agents and campaigns for hours, runs until the
plan has ended.

### The worker and its stop

The worker runs the workflow and its activities until it is stopped; it creates no namespace, and
it starts the scripts in its own working directory. It reads its umask at its start, ahead of its
connection, and leaves it as it is: where that takes off the owner's read, write or search bit,
which the worker needs on the files and directories it creates, it ends at status 1 with one line
that names the umask and the bits. It splits each command into words at blank
space, so a script is named by a path free of blanks. It keeps no run of a workflow between tasks:
each workflow task replays the update's history whole, at the tasks' own times, so an answer, a
timer's end or an activity's end is judged in the task that reads it also where a read of the
record reached a worker ahead of that task. The price is time on a long history. The worker serves
up to 4 workflow runs at once, each in a room of its own. A room is one of the worker's 4 inner
workers of the client library: it takes one workflow task or read at a time and keeps its workflow
run only for that task or read. A room takes its next task as it reports the last,
so a task taken in that moment waits in the room for the last workflow run's eviction alone, and the
others wait on the server for a free room, where no start-to-close timeout of theirs runs: reads
of one update's record no longer hold the other updates' tasks in the worker's hands. A task or a
read of the record costs the update's whole history, which its room replays for each, and the
history grows with each move of the duty and with the request's text, which the input of each step
carries. One
task's time grows faster than the history's events do; inside the engine's bound of 2,000
transfers of one duty an update still completes and no task is handed out twice only where one replay
of its history takes its worker less than the workflow task's timeout of 10 seconds, since an
update's tasks end only so. A debug build or a loaded host stretches a replay, and more workers on
the same cores do not shorten it. An update whose replay takes longer goes on once its worker is
fast enough again, and nothing is lost meanwhile, while its deadlines run on. An answer's task
waits for a free room inside the duty's deadline, so on a worker whose rooms long updates fill an
answer given in time can be read behind the deadline, where it counts for nothing; an operator
who moves many duties under large requests starts more workers. A read of the record costs its
room a replay of the update's whole history, as a task does, so each `record` of a long update
costs what one of its tasks costs, and so does the one read of the record that each `answer` makes
behind the task that judged it, and a server with its default matcher serves waiting reads of
the record ahead of queued tasks: more loops of `record` on long updates than the worker has rooms
can hold its tasks back past a duty's deadline, so a monitor reads one record at a time. One host's
runs of these
costs, on a worker of one room, stand on issue 122. A room runs no activity: one worker more of
the SDK in the process takes them all by its polls, up to 100 at once, and on a connection of its
own. So an attempt, a first one as well, goes to whichever worker of the namespace has a free slot
and polls, and none comes to the room that scheduled it with that room's completed task, also where
the server's key `system.enableActivityEagerExecution` stands on, as by default. Beside these the
worker serves the allocation's one run on a task queue of its own, with the SDK's own slots ("The
allocation"). The worker installs its
handlers of SIGTERM, SIGINT and SIGHUP behind its connection, one by one, as part 6 of
`docs/contract/v0.md` states: once its own handler stands, each of these signals asks it to drain,
also where it was started with that signal ignored, as `nohup` starts it with SIGHUP. Before then
each signal follows the disposition the worker inherited: the default ends the worker at once, and
an inherited ignore, as `nohup`'s
of SIGHUP, drops the signal, and the worker goes on to connect and to poll. A draining worker
polls for no new task, though a poll that stands at the signal can still hand it a task that the
engine handed out behind the signal, which it runs, but for a workflow task that it no longer takes
in (below); it waits for the scripts it runs, reports them
and ends at status 0 once that ends, which a worker in a namespace that the server does not hold
never reaches. It takes SIGCHLD from an inherited ignore, so that each script's process is left to
its wait: a worker that is to outlive its terminal is started in a session of its own, as `setsid`
starts it, where no hangup of the terminal reaches it. The stop goes to the worker's process
alone, and whoever sends it waits longer than 60 seconds, the most that a script's limit (below)
can be, before it kills, with time for the worker's syncs, behind
each script and ahead of an install's (a run of the applier's command on an instruction with no
change, which asks the applier to store the authority version that the instruction states and to
change nothing else) and an application's as well, and for its
report, which have no bound of their own. That
grace does not lengthen the engine's attempt: its 60 seconds run from the attempt's start, ahead
of the script's, and hold the dispatch, an application's take of its hold (the file under `holds/`
that keeps the result's path to one request's id, in a result directory that one namespace serves:
"Attempts, the close and a rerun"), the syncs and the report as well, so the engine
can refuse the report of a script that
ended in time, and a drained worker can end at status 0 behind an application whose attempt the
engine ended at its timeout, which the record reads `unknown`, as one that passed its bound. A
signal that reaches a script as well can end that script, which may also handle or ignore it; where
the script ends by it, the worker reports the failure. A worker killed over an open application
loses its outcome. Under systemd that is
`KillMode=mixed` with `TimeoutStopSec` above 60 seconds, since the default
`KillMode=control-group` signals the scripts with the worker; a container runtime's default of 10
seconds ahead of its kill is too short. The worker reaps its scripts' leaders alone, and not a
process that a script leaves behind, which a container's first process adopts. Run a reaping init
as container PID 1, with the worker as its child; forward the stop to the worker alone. The tree
ships no unit file. A room whose run fails stops the other rooms and the worker of the activities
at once, as a signal does: the process waits for the scripts it runs, reports them and ends at
status 1 with the failure's line, and an application handed out in that moment can be lost as at a
signal (below), its update then failed with no applier run. While it serves, the worker of the
activities does not fail over polls for activities that the server refuses. By a status that
the SDK does not mark, such as PERMISSION_DENIED, the SDK's client sends the poll again 10
seconds behind each refusal that reaches it up to 60 seconds behind that poll's first, so a
refusal at 59 seconds is followed by a send at 69; the first refusal later than those 60 goes
to the SDK's poller, which keeps the error to itself and polls anew behind a pause of its own,
at most 10 seconds with a spread of a fifth, for as long as the server refuses. By
RESOURCE_EXHAUSTED, CANCELLED or DEADLINE_EXCEEDED, which the SDK marks for its scaling of
polls, the client sends no poll again, and the poller pauses and polls anew. An error that the
client retries inside itself, such as UNAVAILABLE, reaches the poller at no time (below).
A worker whose polls are refused
neither ends by itself nor says a line of the refusal. `updates` shows the work that waits, an
item with `taken` false whose `at` has passed ("Every open update in one read", item 6), and
names neither a worker nor a cause. Meanwhile its rooms serve on, what they schedule waits for a
worker that polls, and once the server takes the polls again the worker runs what waits, with no
restart (issue 247: the cases of `tests/stack/healed_link.rs`,
`a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again` first, and
the fourth case of `tests/stack/failed_room.rs`). This holds of the polls for activities alone:
a room's polls keep the SDK's own behavior for the namespace, and where that hands a room the
error of a refused poll, the room's run fails as above; no case refuses a room's polls. Where
the server refuses the worker's heartbeats and reports as well, as behind a cut link, a script
that ends is reported to no one, the engine ends its attempt at the attempt's timeout, and an
open action hears no word of the engine, so one that has started no script can start it behind
its update's end, where the look at the result's path lets it: its last check stood inside its
own 60 seconds, and the making and the syncs
behind that check can carry the script's start past them ("Attempts, the close and a rerun").
A stop is the exception, in two courses. Behind a SIGTERM, SIGINT or SIGHUP the SDK hands the
worker the error of the first poll, refused by a status that it does not mark, that its client
hands on, and at once that of one that stands in its pause: the run of the activities ends
there, and the process, which reports the first error of its workers' runs, ends at status 1
with the line of the failed polls once the scripts it runs have ended. A poll refused by one
of the three marked statuses hands no error over, and a worker with such polls alone drains and
ends at status 0. Behind the stop that a failed room brings, the run of the activities ends by
such an error or by its drain, and the first error is the room's either way: the process ends
at status 1 with the room's line. With the server's key (below) a refused poll in the SDK's
hands at the stop is sent again until the client hands it on; without the key the SDK races
such a poll against an interrupt of its own, which its variable
`TEMPORAL_POLL_SHUTDOWN_INTERRUPT_WAIT_MS` delays, so the poll can be dropped at the stop, and
a signal's stop ends at status 0 where no failure reaches the runtime; neither end of that race is
promised. A poll that is still sent again behind the end of the activities' run can take a task
that is neither run nor given back, as at any stop (below), where the server takes polls again
before the process has ended.
A worker that ends by another cause than SIGTERM, SIGINT or SIGHUP starts
nothing again by itself: until a worker of the namespace runs, the update stays open. An answer
that the server took meanwhile waits for that worker's first task on the update: while the duty's
deadline would still hand the duty on, it counts only where that task comes ahead of that deadline.
A worker killed over an open
laying of an instruction or an open reply loses that attempt alone: the engine ends it once 3
seconds have passed with no heartbeat, and its next attempt, 1 second behind a first one, goes to
a worker that runs. So beside a second worker a caller sees the instruction, inside the deadline
that bounds it, or the end of `request` some seconds late, and the result can stand ahead of that
end. A worker that
waits outlives a restart of the server and polls again by itself, but an application that ends while
the server is away can be lost to it; a `request` whose wait meets the server's absence can end at
status 3,
the outcome not known, with the line that names `record`. The engine counts a pause of
its own, of its database or of the worker's link to it as the silence of each command that runs
then: a working application outlasted a pause of 4 seconds of the database in the stack's case,
a pause past its 30 seconds ends its attempt `unknown` and the read behind it decides, and an
install or a read that a pause past its 3 seconds ends takes its next attempt, where one is left.
A workflow task that the engine
handed out and that never reached the worker, as a cut link or a pause of the database at the
wrong moment can leave it, waits out the engine's 10 seconds, so an answer that the engine took
inside the duty can be read behind the duty's deadline, where it counts for nothing and the duty
goes to the successor. Behind an outage of the engine's server the worker takes its next task up
to 10 seconds late, the client library's pause between two polls.

Behind each task the worker frees the workflow run that it built for the task, with the request that
the workflow run carries, so its memory does not grow with the tasks it handles; a stack case holds
it so while an application is open.

The stop relies on the server's dynamic configuration key
`frontend.enableCancelWorkerPollsOnShutdown`, which the local stack sets. Each room and the
worker of the activities read it once, at their start, as a capability of its namespace, so the
key stands ahead of the workers' start.
Without the key the worker ends its polls at the signal, and an activity task that the engine
handed to one of them in that moment can be lost: the worker ends at status 0 with the task
neither run nor given back, and the engine holds the attempt as started for its timeout, 60
seconds for a script; behind it a verification takes its next attempt where one is left, and an
application, which has one attempt, fails the update with no applier run. With the key the
server ends the worker's polls, and the worker runs and reports a task that reached it through
one of them. A task handed out in the moment in which the server ends the polls can still be
lost, since the SDK takes the first poll for the activities that the server ended as the end of them
all. With the key the worker ends once the server has ended the polls of every room, those for the
activities and those for the allocation,
which each asks for in one call that the SDK does not repeat: where the server does not take such a
call, the polls it names stand until they end by themselves, and of those for the activities the SDK
takes the first that ends with no task, by its expiry as by a cancellation, as the end of them all.
A task that reached the worker ahead of that end is run, also one that the engine handed
out behind the signal, and a task that the engine hands to another standing poll for the activities
behind it is neither run nor given back. A poll that
ends with an error that the SDK retries is sent again, with no bound, also to a server that
answers: a stopped worker whose server answers each poll with such an error does not end by
itself, and such a poll can take a task handed out behind the signal. While the server does not
answer at all, a stopped worker does not end by itself either. One idle worker without the key
ended in half a minute in the measurement of pull request #99, which bounds no worker: one inside
an assignment's or a reply's activity runs no script either. The stopper's kill ends such a
worker. The key does not keep a workflow task from a loss: one that the engine handed the worker in the
moment of the signal or behind it, and that the worker did not take in, can be neither run nor
given back, and
the update then stands until that task's
timeout, 10 seconds by the server's default, which the runtime does not set, and a worker's next
poll behind it, so an answer sent inside a duty can be read behind the duty's deadline, where it
counts for nothing and the duty goes to the successor.

### `request`, the answer and the result

`request` starts the update and waits for its end, no longer than the request's deadline and 12
seconds more; an update whose history passes the engine's limit ends with no reply, and a duty's
moves alone do not take it there, by their count in "The authority version and the transfer"
(issue 127). A cancel request that a client of the server sends is taken as the request's
deadline: the open stage fails, and the update replies as behind that deadline (part 6 of
the contract).
It refuses, ahead of any start, a request file whose text is larger than
196,608 bytes (192 KiB) of UTF-8, since each carried form escapes the text again and the engine
refuses a payload above its limit: measured on a quote-dense request, at 256 KiB the record's
encoded read-out at acceptance already exceeded 1 MiB, the cap on it, and at 192 KiB it
was 786,757 bytes, leaving 261,819 bytes of that 1 MiB for other record data. An update goes on
where its `request` ends ahead of the reply, and its result
stands at the request's `result` path once a worker has replied, save where the reply's own
writing meets an end that no further try changes, as another request's result at that path: a
`request` that waited ends then at status 3, no outcome of this run, with a line that says what
stands there, how the engine ended the update and by what cause, that a result need not stand at
that path, and that `record` shows what the update did to the target, which can hold the change.
The owner `ada` finds an
instruction in `assignments/ada/dashboard-update-1.md` and answers with the third command once it
stands. By hand, the owner answers inside the request's `duty_deadline_seconds`, 20 in the
shipped request, or answers as the successor from `assignments/lin/<id>.md` with its
`--authority 2`: behind that deadline an answer in `ada`'s name counts for nothing, and `answer`
ends at status 1 with the reason. `answer` ends at status 0 only where the answer counted, so the
script, which runs under `set -e`, stops where it did not. While it waits for the line
`- authority: 1` of `ada`'s instruction, since the
file of a holder that the duty left can be a notice with no such line, and while it waits for the
reply, the script
ends where
the worker or `request` ends first: it asks for each of the two by a `kill -0` of its own, since a
shell's `kill` of two processes can succeed while one of them lives. Its second trap turns a HUP,
an INT or a TERM into an exit, since a shell such as dash ends on such a signal without its EXIT
trap, and `request`, started in the background, takes no INT. The script names its worker and
`request` by their process ids, in its trap and in the `kill -0` of its waits: where one of the
two has ended and the host has given its id to another process that the script's user may signal,
a `kill -0` of the id succeeds, so the script takes the one that ended for running, and the
trap's TERM reaches that process. Where the assignment is still open
when the duty's deadline takes effect in a worker's task, the deadline hands the duty to the
successor `lin` under the next authority version, with an instruction of its own. Both deadlines
count from the moment the server accepts the request, and the line of `request` behind its start
names both. The deadlines count by the engine's time, which the host that
serves the engine keeps: that host's clock is slewed and never stepped while an update is open,
since a step of it moves both deadlines and the heartbeat's timeout of an action on the target.
A step moves neither an attempt's latest start, counted on the worker's monotonic clock from the
time the engine allowed the attempt, nor the worker's stop of a command at its 60 seconds, a
timer of the worker; [docs/TRUST.md](docs/TRUST.md) states it. One process applies the change,
another reads the target and verifies it, and
`request` ends at status 0 once `result.json` reads `completed` with the verifier's evidence, and
at status 1 where it reads `failed` with the failed stage; a failed result says what
the target holds in its `effect` alone, which a failed application or verification states,
below. A line at status 1 of `request`, `answer`, `transfer` or `record` that names the request
opens with one of six words, `stale`, `early`, `same`, `ended`, `unknown` and `invalid`, by which a
script tells what comes next, and ends with that next step; part 6 of
[the contract](docs/contract/v0.md) states the words and the three lines that take none. `request`
ends at status 3, no outcome of its run, where the update ended with no result of its
own at that path or the engine ended it with no reply, whatever result stands there, and then it
says what stands there; where its wait saw no end of the update, and where the wait got no word of
the update from the server: with no result of its `id` at the path, it then says where the result
will stand, and behind either of the two, with a result of its `id` at the path or with none, a
line on standard error names `factory-runtime updates
--prefix <id>`, which shows with no worker what the update waits on and when a worker of the
namespace last polled ("Every open update in one read"); and where it started no update or its
start got no answer. Where one of its `id` stands
there in either case, `request` reads its own update's history at the engine once, for 12 seconds at
the most: where the reply has completed there, it ends at the status that the result states, 0 or 1,
and says on standard error that the update had not ended at the engine inside the wait, or that the
engine gave the wait no word of its end; where it has not, or the read gives no word in that time,
it ends at status 3 and says that the result is not taken as this workflow run's, since the same
file started in another
namespace writes at the same path. The server bounds how many such waits of one namespace each of
its frontends holds at once, 1,200 by the default of its setting `frontend.namespaceCount`: a
`request` whose wait it refuses past that bound ends as one whose wait saw no end or got no word of
it, and its update goes on. An `answer` holds one such wait as well, for up to 15 seconds behind the
server's taking it: past that bound the answer stands taken, and the command can end at status 3 with
no verdict read. A termination behind the wait of `request` changes nothing of the status that
a result gave: a script that must know the engine's own end reads it at the engine. The same
file asks again: a later `request` of it starts nothing, ends at status 3, and says whether the
update of its id is open or how it ended, behind a failed assignment or an `effect` of `absent`
also what a further update of the change takes once this one has ended, a new `id` among it,
behind `applied` or `unread` that the target is read, once no applier of that update can write,
ahead of any further request (part 3 of [the contract](docs/contract/v0.md)), and from a copy of
the file in
another directory the result's path that the update's own request named; `record` shows how it
stands. A request of a new `id`, once the server admits it and its result's path is free, is a
new change to the applier, which applies it again where it stands: behind `applied` and `unread`
read the target first. The
result names the failed stage,
and the stages
leave their files: a failed application or verification leaves each run's instruction and output,
and the evidence where the run wrote one, under `runs/<id>/` beside the result, and a failed
assignment, at which no application started, leaves the laid instructions under `assignments/`,
a former holder's as the notice that takes its place behind a later instruction, where one was
written,
and, where a transfer or the handoff took a version, under `runs/<id>/` that version's install.

### The verifier's two items

The example's verifier reads the dashboard once, into a copy that it makes in its temporary
directory, `TMPDIR` or else `/tmp`, and removes as it ends. It ends its evidence with the list
item
`- revision: <value>`, the SHA-256 of the dashboard's bytes as it read them, and with
`- found: present` where it passes or `- found: absent` where no line of the dashboard ends with
`(request <id>)`; it states no finding for any other reading, and it copies each line of the
dashboard behind `> `. That directory needs room for the whole dashboard: where the copy cannot be
made whole, the verifier ends above status 0 with no evidence, and that read ends `failed`. Over a
dashboard that it may not read it writes its evidence, which states
no finding, and ends at status 1. The worker's instruction to the
verifier asks any `--verify` command for the same two items: `- found: absent` only where a
complete read of the target finds the change of the request nowhere, on a side of the target that
would show a change which an applier of this request handed to it: in a target that marks a
change's line as the example's does, no line that ends with `(request <id>)`; where the target's
applier marks nothing that the read can find, no finding and a status above 0; over a side that
can lag behind an applier's write, no finding and a status above 0 while the read does not show
the line; for every other
reading no finding at all and a status above 0, and a revision only where the read gave one;
and each line copied from the target behind `> `, since a line of the evidence that begins
`- revision: ` or `- found: ` is read as that item.
Behind an application that ended `failed` or `unknown`, and in the update's close, a pass that
states `- found: present` and a failure that states `- found: absent` are the reads that count,
and any other is inconclusive; a verification behind a completed application completes the
update on any pass. The first line that begins with each item's name counts, up to 256 bytes
with the name and the line's end; a first line longer than that, or with no value but white space,
states nothing, and no later
line takes its place. A read whose evidence the worker cannot open or read to its end ends
`failed`, also where the verifier passed, and states nothing.

### Attempts, the close and a rerun

Each run of the applier or the verifier is one attempt of up to 60 seconds, with a heartbeat
each second, the first one interval behind the hand-over of the attempt's work, or at once where
more has passed, and a heartbeat timeout,
30 seconds for an application and 3 for an install and a
read of the verifier, and the engine retries none of them: the
update counts up to 3 attempts of an install, of an application and of a read of the verifier under
each authority version, a read's behind the latest application; these are working values. A
heartbeat timeout counts the silence since the last heartbeat that the engine recorded or, where
it recorded none, since the attempt's start, so the
engine ends the application of a worker that died once 30 seconds have passed since then, and a
pause of the engine counts as that silence: the runtime promises no pause that an attempt rides
out, and no wait counted from a worker's death. Behind an
install, an application or a read that ended `failed` by the runner's report, the next attempt
of its kind starts 1 second behind that end, and 2 seconds behind the second such end, working
values, at a timer the record names, `attempt` in its `open`; an attempt that ended `unknown` is
followed at once, and so is the read behind a failed application. A read that states no finding
ends `failed`, so the wait stands between such reads: behind a completed application an update
over a target that shows a change up to about 3 seconds late completes on a later read where the
request's deadline leaves time for it, and fails
at `verification` with `effect` `unread` where its reads are spent or that deadline comes first
with no read open. Inside its
attempt, a making of the attempt's directory or files that the file system refuses for a while,
as a directory under `runs` that takes no name, or a start that the system refuses for want of a
resource, is made again 1 second later, a working value, while the attempt's allowance stands,
the time the engine allowed it on the worker's monotonic clock from the hand-over of its work to
a thread, which the stage's entry checks, and the engine, by its last word, holds the attempt: no
command started, so nothing is repeated, and where the allowance ends first the attempt fails as
one whose command did not start. An application's take of its hold (below), ahead of its first
making, is ridden out as a making is where a system error meets it that time can cure, a sync that
fails among them; a further try of it writes the hold's own line again and syncs that, and counts
no line that stood behind a failed sync as made. A fault beside an entry that stands at the
result's path is not ridden out. Ahead of each further
making or take, and behind each wait, the worker reads its own allowance and the word of the engine
that its last heartbeat's answer brought, one heartbeat a second behind the first, with no word
ahead of the first answer. At the stage's entry and ahead of
each further making or take it also looks for an entry at the result's path, by name with no link
followed, and once one stands there, the update's own result or another's entry, the attempt starts
no command and fails. So a command starts behind its update's end only where its making had passed
that look when the result was linked, or where no entry stands at the path of the ended update, as
behind a termination or where its result was moved away, and then the engine's word alone stops it,
about a second behind the end, and later where that answer is late or, as "The worker and its stop"
has it, where the server refuses the worker's heartbeats. Where the update closed (below), the close's
install, where it returned, has the target refuse a late install or application, as an applier
refuses a lower version; a late read, which states no version, changes nothing and counts for
nothing. Where that install did not return, a result that states the target reads `unread`, a
failure at
`assignment` states nothing of the target, and a duty that `resume` took up ends with no result
where no install of its version returned ("The resume of a checkpoint"). The last of
these checks stands ahead of the making of the attempt's files, with the syncs ahead of the
command's start, so a making that takes long can
start its command behind the allowance or an update's end. Ended at once, with the runner's report: a
name too long for
the file system, a link where the runtime expects its directory, and a program that does not
stand or may not be run, with its reason in the attempt's `output.log`. An attempt that ends with
no report of its run, past its bound, stopped at its script's limit or at its output's bound
(both below), lost by the runner
behind its start, behind a missed heartbeat, never started, ended by the engine otherwise,
left open at a transfer or the update's end, or with a report that the workflow
cannot read, ends
`unknown`, and its later report counts for
nothing. A start of an attempt that the host refuses, for want of a thread, is a failed attempt
and runs nothing later, and an attempt whose work begins once the time the engine allowed it
has passed, counted on the worker's monotonic clock from the work's arrival, starts no command.
What an applier or a verifier prints stays in `output.log` in its attempt's directory,
`runs/<id>/apply/attempt-<n>`, `runs/<id>/install/attempt-<n>` for an install, or
`runs/<id>/verify/attempt-<n>` beside the result, behind the runner's
own lines, two of an applier's and one of a verifier's. Where a
command does not end at status 0 or writes no evidence, its stage's failure in the engine's history
and the worker's line on its standard error hold the command's end, that file's path and, where the
command wrote evidence that reads, the evidence file's, and no line of the output ("Operating a
worker").
The log has a bound: while a script runs, the worker reads the log's length every 100
milliseconds, and above 16,777,216 bytes, both working values, it sends SIGKILL to the script's
group as at its limit. A script can write past the bound until the next look. The look asks the
host for the log's length with no sync of the file's attributes, and where the host does not answer
the look, the SIGKILL at the script's limit waits behind it as well.
When a script has run to its limit, the worker sends SIGKILL to the process group of the applier or
the verifier. The limit is what is left of the attempt's 60 seconds when the making that starts the
script begins, the time that earlier makings of the same attempt rode out and that an
application's take of its hold (below) took taken off, and the worker
counts it on a timer of its own from behind the script's start. A process ends once the kernel
delivers that signal, and a leader inside a kernel
wait that takes no kill, an unanswered NFS or FUSE request, a stalled sync or a frozen file
system, does not end at it: neither the leader's end, the release of the activity's slot nor a
stopping worker has a deadline. An applier that the signal ends can leave the target changed in
part,
and a process that left the script's group runs on. A script's work ends with its leader, the
process the worker started: at the leader's end, by an exit at any status or by a signal, the
worker sends SIGKILL to the rest of the group as it does at the limit, and a process of the
group takes no step of its own once the signal reaches it, though one that runs on another
processor can still execute until it takes it, a store into a shared mapping among its steps. The
worker waits for the leader alone: a system call that a killed process was inside can still finish
behind the report of the script's end. A process that must outlive its command has left the group by
the command's end: the command waits for that process's own word that it runs in a group or a
session of its own, since the worker's signal follows the command's end at once. A process that a
shell started with `setsid` and `&` is still a member of the group until its own call; `nohup`, a
subshell and `disown` leave the group at no time. Such a process closes the lock's descriptor and
closes or redirects the command's output, or the lock stays held and the attempt's log open until
it ends. It does both ahead of its word, and it closes its own copy of the descriptor and does not
unlock the file, since an unlock would free the lock that the command still holds. The lock is the
applier's own over its target, where the process inherited one, such as the example's
`dashboard.lock` ("Two updates of one dashboard").
Where the host refuses the worker's signal to the group, as a sandbox or a service's policy can,
the attempt does not pass: at the limit the worker's wait need not end, and where the
script then ends, the attempt ends `unknown` as one the runner lost, not as one stopped, while a
signal at the limit that the host took leaves the attempt stopped, whatever the signal at
the leader's end
then gives, where the worker's look at the leader's end and its wait for the leader's status both
succeed, an error of either coming first; at the leader's end it fails also where the script
ended at status 0 with valid
evidence, which the failure then does not name nor call unwritten, and its message names the
refusal, while an applier that ended at status 3 with evidence stays a refusal at the target. A
group's signal is one call for the whole group, and the worker reads it as sent where the host
accepted that call for at least one process of the group, the ended leader among them, which is
no word on its delivery to each; so a refusal by a part of the group is not reported, and a
process that the host keeps from the signal runs on. Where the worker's look at the leader's end
fails by another error
than finding no child, the worker sends the signal ahead of its wait for the leader; where it
finds no child, it sends none for that look, since the leader's id can then name a later group; a
signal that the limit's timer sent earlier stands. An install, an
application and a read whose run the runner lost behind its script's start, by either such look,
a limit's timer that does not start, a refused signal at the limit or a wait that fails, each
end `unknown`, as one stopped at its limit does. An application whose signal at the leader's
end was refused ends `unknown` as well, also where its evidence fails its sync, but for one that
ended at status 3 with evidence, which stays `refused`; an install, but for the same refusal, and a
read so ended are `failed`, and name the evidence of a script that did not end at status 0 where
that evidence reads as text and its syncs pass. Behind an
application that failed or ended `unknown`, the next action on the target is the verifier's
read: a read that finds the change present completes the update with no second application, one
that finds it absent alone lets a further application start, and one that finds neither is
read again. The runtime takes a verifier's `- found: absent` as true and does not bound how late
the target shows a change, so a verifier states it only of a side that would show what an
applier handed over, and over a side that lags states no finding until the line shows. An
application of unknown end that no later version's install fences can still
write, so no further application starts behind it: the update closes. Where the update ends, at
the request's deadline or otherwise, behind such an application, over an action that is open,
or over an action of unknown end with no read behind it that found the change present or
absent, the update closes: it takes the next authority version, which no name holds,
installs it at the
target, which then refuses every action under an earlier version, reads the target and replies,
the install and the read each in one attempt inside 5 seconds, a working value; the close's read
alone states the effect. A result that
failed at `application` or `verification` states `effect`: `applied` or `absent` with the
evidence of the read that found it so, or `unread` with no evidence where the close's install or
read did not end inside its bound or no read found either; a result that reads `unread` says
nothing of the target. A change found behind the deadline leaves the result `failed`, with
`applied`. A run that outlives its attempt runs on until it ends or the signal at its limit
ends it, and the target
refuses it once a later version is installed. A worker killed just behind a heartbeat leaves its
applier running. While no later version is installed, a write that the applier makes then, as
inside the application's 30 seconds, can land as that attempt's own, and a read behind the
attempt's end that states it present ahead of the request's deadline completes the update with no
second application; the heartbeat timeout puts off neither that deadline, nor a transfer, nor the
attempt's 60 seconds. Where the request's deadline
takes effect over an open install, application or verification, the attempt's script runs on until
it ends or the signal at its limit ends it: where no application started, the reply names
`assignment` at once, and behind
an application the update closes, as above, ahead of its reply. A rerun of the example in the same
namespace takes a new id in the script's line `id=`, which the script writes into its own copy
of the request and names in the instruction's path it waits for and in the `answer` command; the
tree's example stays as shipped. A rerun meets
four refusals: the server refuses an id that the namespace has seen, for as long as the
namespace keeps the ended update, and `request` refuses a result that stands at the request's
`result` path, an id whose `runs/<id>` its lookup finds beside the result and an id whose
instruction stands under `assignments/` beside the result, and ends at
status 3 where that lookup fails other than on a missing entry, so `runs` must be searchable by
the user that runs `request`, and `assignments` listed and each holder's directory in it
searchable. So a rerun in the directory of an earlier run takes, beside the
new id, another `result`, or, once the earlier update has ended, its result moved away. A second
`request` of the file starts
nothing and says how the update of its id stands, while the server's namespace still holds that
update or its result or its `runs/<id>` still stands.

A result's path is held by one update at a time. An update takes the path's hold, the file
`holds/<the result's file name>` beside the result, whose one line is the request's id, ahead of
its laying, its application and its reply, each by the writer's once-only publication, so that of
two takers one links and the other reads the line that stands; an equal line counts as taken.
A laying or an application that reads another's line, or that finds an entry at the result's path
behind its take, ends at once; one that finds such an entry first syncs the result's directory
and removes the hold where its own take linked it or where that entry is its request's own
result, and leaves any other equal hold to its update's reply. A laying that
ends so fails the
update at `assignment` with nothing laid, or at `application` where an application started ahead of
its end or, on a duty that a resume took up, an answer had counted, and an application that ends so
starts no command, and the update goes on behind it as
behind any failed application. A reply
under another's hold writes nothing and ends at once, unless its own equal result stands at the
path, which it settles. `request` writes no hold. At its start, behind its look at the result's
path, it reads the hold, and where the hold of another id stands there it asks the server, in its
own namespace and inside one wait of 12 seconds for the connection and the question, whether that
id's update is open, starts nothing and ends at status 3 with one
line: that the holder holds the path and its update is open; that the holder's update ended, with
the hold's file to remove once no update writes at the path; that the server does not know the
holder's id, with the same step; or, where no connection or answer came inside that wait or the
server gave a status this build does not name, that it gave no word of the
holder's update. An entry at the hold's path that reads as no hold, which can be another
request's result, is named as such, with the step to remove it only where the operator knows it
as the hold of an update that ended.
Its own id's hold refuses it as a
later `request` of the file. It also refuses an id whose instruction stands under `assignments/`
beside the result, under any name, as one whose runs stand, since an earlier update's instruction
of that id would else have an owner answer for another change, and, as for `assignments` and
`runs`, a result named `holds` or a target under `holds/`, and a result in a directory named
`holds`, whose path is the hold of a result in the directory above, each name in any ASCII letter
case; the contract's part 2 says which spellings that check does not tell. A target is judged by the
place it reaches once each directory missing on it is made, so one through a link to `runs`, or
itself a link to a name there, is refused while `runs` does not stand yet, and so is one whose links
do not end. A lookup on the target's path or on the result's directory's that fails for another
cause than that nothing stands there, as in a directory that gives no search right, refuses as well,
with the path and the system's error, since it does not tell where the path leads. A more distant
directory
named `holds` does not itself cause refusal; if it is a runtime hold tree, a deeper result's
directory can block another result's hold. Of two requests that pass these
looks at one moment the link decides: the other's laying, application and reply each end at once
where they meet its hold. Where that hold stands to the other's reply, its update fails, and its
`request` says that the update ended with no result and who holds the path, read from the hold's
file where it still stands. An install takes no hold, whatever raised its version, so an update
that another's hold excludes can still install a version at the target, as by the handoff at the
duty's deadline or by a transfer, ahead of the laying that then meets the hold. While that hold
stands such an update lays, applies and writes nothing at the path.
Losing a take does not bar a later activity of the same request
from taking the path once the winner has replied and its result has been moved.

What frees a path is its own update, by what stands on disk and with no memory across attempts:
a reply, behind its result's publication and behind an end at once at another entry at the
result's path, and a laying or an application that ends at an entry at that path, behind the
sync of the result's directory, where that try of its take linked the hold or where that
entry is its request's own result, each removes the hold where the line is its own. An equal
hold beside another entry, as one that an attempt linked ahead of a failed sync, stays for the
update's reply, which frees it. An update that
was ended from outside, that failed ahead of its reply or whose reply was refused leaves the hold
it took; that file is
the operator's to remove once no update writes at the path, and `request` names it. A reply that
cannot read its hold there is tried again and frees it once the read passes, and stays open while
it fails, as over a take that fails. One result
directory is served by one namespace: a hold of another namespace is read by what this one knows
of its id. Read from the design and not run, one window stays open: a request file started in a
second namespace that serves the same result directory, ahead of the first start's laying, is not
told apart from the first at the hold, which holds the same id, and nothing orders the two
starts' applications, so the change can be applied by both, or by one with a result that reads
`failed` at `application` beside a change that stands. A portable checkpoint passes holds over:
a hold is an installation's claim for an open update, and a resumed duty takes its hold where it
next lays, applies or replies.

Laying an instruction, resolving an address and replying are the runtime's own writes. Each runs
in an activity that the engine tries again with no count of attempts, in attempts of 60 seconds,
a laying's and a reply's with a heartbeat each second, the first a second behind its hand-over, and a
heartbeat timeout of 3 seconds, the
resolution's of 5 with no heartbeat, 1 second behind the first try and twice as long behind each
later one, up to 30 seconds, the resolution's 1 second behind each try, until the deadline that
bounds it: an
instruction until the duty's deadline while that deadline would hand the duty to the successor,
and any other until the request's; the resolution until the request's; the reply, whose equal
retry counts as written, with no bound. The engine counts a deadline's timeout from the worker's
completion of the task that schedules the activity: a few milliseconds behind the task's start,
up to the workflow task's timeout of 10 seconds on a delayed worker, so an attempt can start that
much behind the deadline; the deadline's timer ends the stage, at the deadline or behind it by
the lag that a timer carries (below). Tried again: a system error on the runtime's own files, as a
directory that takes no name for a while; a failed lookup on a request's paths, but for one on the
`target`'s, which the reply takes for no refusal; and a
file that stands with its sync unconfirmed. Ended at once, the same at every attempt: a request
that the reader refuses; an entry at a publication's name other than its own (at the result's
path anything readable but its own equal result, another request's result among it; at an
instruction's name other bytes, a link or a directory); a link where the runtime expects its
directory; a name too long for the file system; a laying for a name that no holder can have, one
of more than 200 bytes or no id; a holders file that names no holder of the
address. Where the engine ends the tries at the deadline, the deadline's timer ends the stage,
so no refused write ends a stage early, and a holder's instruction refused to the duty's deadline
hands the duty to the successor. The record lists such a laying as `failed` in the task that reads
that deadline, with its last try's error where the engine's end came ahead of that task or in it,
else with the reason that the deadline came ahead of its end; a laying that ended for good and a resolution
that found no holder stand there as `failed` with their reasons as well.

The limits of the retries. An activity that the record bounds is tried at a spacing of 1 second
that doubles up to 30 seconds, so the engine ends its tries where the next would fall behind the
bound, up to 30 seconds ahead of it, and the record's timer ends the stage, at the bound or
behind it by the lag that the timer carries (below); the
resolution of an address, spaced 1 second with no growth since the repair of issue 120, is
tried to within one second of it. A refusal that names the path itself, as a directory that takes no
name, is tried until its holder's deadline and no further. A reply's system error that time does
not cure keeps the update open until it is ended from outside. While a result waits for its
disk the duty is outside a safe pause. An update that v0.1.0 resolved from a holders file to a
name of over 200 bytes does not replay on this build ("The order of a move" in
[docs/UPGRADING.md](docs/UPGRADING.md) says what "v0.1.0", "this build" and "a later build"
name): the record holds a resolved pair to the
holders' rules, and fails the assignment where v0.1.0 laid an instruction or installed the
successor's version, so a worker of v0.1.0
carries that update on; this build's
worker refuses such a holders file at its start. An update that v0.1.0 moved by a transfer, at its
assignment as over an open application or an open verification, does not replay on this build:
[docs/UPGRADING.md](docs/UPGRADING.md) gives its signs and the way back. Read in the code
and not run: an update whose `result` or `target` an earlier build took under one of the
runtime's own names beside the result (`assignments`, `runs`, `holds`) in another ASCII letter
case, or whose `result` stands in a directory so named as `holds`, does replay, and each activity
that this build runs for it, save the resolution of an address, is refused, its reply among them:
it ends with no result, and what an application changed and any hold it took stay. Let such an
update end on the earlier build first. So too, read in the code and not run, an update whose
`target` an earlier build took inside one of the three by a second spelling of the result's
directory. Where that spelling is another name of the same directory, by a second mount of it that
shows the same device or in another letter case on a directory that folds case, each such activity
is refused, whether the directory stands or not, but while it does not stand another letter case is
told only as `str::to_lowercase` joins the names; where a worker of the earlier build published the
result and stopped ahead of the reply's end, that result stays, and the hold may be gone. Else,
where the `target` differs by letter case alone from a path in one of the three and the host does
not tell whether the directory folds case, it is refused only while the result's directory does
not stand, which is at its first laying, with nothing laid, and at the reply behind it. Where the
host tells that the directory does not fold case, this build refuses no `target` for its letter
case that the earlier build takes.
The record's timers are relative: the server counts
each from the completion of the
task that starts it, as it counts an activity's timeout, so a timer carries the same lag as an
attempt's bound above, and a task that completes late can put the duty's wake behind the
request's deadline, which then closes the assignment with no turn of the successor. The server can
also set a timer's task up to one second behind its due moment where it makes that task less than
a second ahead of it: at the end of an earlier timer of the same update, or at the timer's own
start where less is left. The time to process and deliver the task comes on top, with no bound
here. So where a deadline stands inside that time, a read or an application that was due ahead of
it can be left unmade, and the reads, or the applications, can come to one fewer. That second is the default of
the server's dynamic configuration key `history.timerProcessorMaxTimeShift`, which an adopter can
set; the runtime relies on no value of it, and the local stack does not set it. An attempt
blocked in a file call that never returns keeps its slot of the worker's 100, and a worker whose
slots are all held starts no activity until it is started again, while another worker of the
namespace still does. A directory under `runs` that takes no
name for longer than an action's attempts fails the update at its stage, with the effect that
the read states, and a command that cannot start is counted as an attempt. An install or a read
that the record no longer names is left to run: while the update waits for its reply,
such an attempt can still make its files and start its command once a refused directory opens,
inside its bound. A laying that the record no longer names is cancelled: a try that waits is never
made, an attempt in flight runs on, and the next holder's instruction waits for the end that the
engine records of it, at one of the attempt's own timeouts at the latest, and for the task that
reads that end, for which there is no bound (parts 4 and 5 of the contract). A write that hangs has
these
limits at the hold, read and not run, and so has
one whose worker is stopped, or cut from the engine, past the heartbeat timeout: an attempt
that hangs while it removes its hold, or while an application puts its hold's line written again in
its place, keeps the lock of `holds` under which it looked at that hold, so it acts on no later
request's hold where every worker that uses the directory runs a build with this lock, and can
remove one, or write its own line over it, where a worker of an earlier build shares the directory,
and while it hangs each other removal and each other writing of a line again in that directory fails
and none waits: a writing again and a reply's removal are tried again by their own attempts, and
the removal of a laying or an application is tried again for a second and falls then to its
update's reply where no further try of its own makes it; an attempt of a reply that hangs between
its take and its result's link can link its result at the path of a later holder; an attempt of
a laying or an application that hangs ahead of its take until behind its update's reply can,
once the path is free again, take the hold, lay its instruction or start its applier behind an
update that ended, and leave that hold. The lock of `holds` keeps a removal off a later request's
hold on a file system where it excludes every other worker that uses the directory; where the lock
call fails, a removal and a writing again both fail with its error and change nothing. A reply
whose completion did not reach the engine, as
where its worker died behind its release, runs again behind that release: once its result was
moved away, it can publish that result again at a path where `request` has since admitted
another id, whose laying then ends at that entry, or end at once under that id's hold and fail
its update behind the result it delivered. A laying whose end the engine did not record runs
again behind that end: ahead of its update's reply it takes its equal hold and goes on as
before; behind that reply, while the result stands, it ends at once at it and frees a hold of
its own id, as a late application does; either leaves that hold where another removal or writing
again in that directory holds the lock for longer than a second, and a later `request` on that
path then names the file to remove. Once the result was moved away the laying takes the freed
hold, lays its instruction
and leaves that hold, or ends at once under the hold of an id that `request` has
since admitted. An update that this build did not start, open across the change of build, and a
duty resumed past its application hold nothing until their next laying, application or reply,
so a second request can be admitted beside them. Where an earlier build laid the instruction of
a name, in words that this build does not take for its own (part 4 of the contract), a later
laying for that name reads it as another entry
and fails
the update at `assignment`, or at `application` where an application started ahead of its end or,
on a duty that a resume took up, an answer had counted, so a holder who returns, or
whose duty is resumed, behind the change of build ends the update; a laying for a name with no such
instruction takes
the hold and goes on. A second request that is admitted beside such an update takes the hold,
and the earlier build's update then fails each application at that hold and ends with no result.

### Two updates of one dashboard

The example's applier holds an exclusive `flock` of `dashboard.lock` beside the dashboard over
its check and its write, as "The authority version and the transfer" says, so two updates of one
dashboard at once each add their line.

### Who may act and who may read

Each worker of a namespace runs updates that any client of the namespace starts, with the
worker's own
permissions and at the paths the request names, so its Temporal server admits trusted clients
alone. The local stack that `./check.sh` starts authenticates no client. The worker and the
example's scripts act in the directories a request names, the runtime's three trees beside the
result (`assignments`, `runs` and `holds`) among them, with the worker's own permissions, so
those directories are writable by the worker's user and by parties it trusts alone; a
shared-writable directory is no place for a request, as [docs/TRUST.md](docs/TRUST.md) states. The
same
holds for the worker's temporary directory, `TMPDIR` or else `/tmp`, in which the example's
verifier keeps its copy of the dashboard: on a host with other users, start the worker with
`TMPDIR` at a directory that only its
user can write, below none that others can write.
The hold of a result's path is held to the runtime's own second request, and to no party that swaps a
name in `holds`.

The rate of answers is a stated limit, and the runtime bounds none: some hundreds of answers a
second to one update, in any names, hold its tasks back at the server while they come, so an answer
given in time can be read behind the duty's deadline. The operator's bound is the key
`frontend.namespaceRPS` of the server's dynamic configuration, which bounds the requests of the
namespace and of no single update.

The mode of the request file decides who else on the host reads what the runtime writes for the
request, and only while that file holds the accepted request's bytes: a new file takes the
request file's read and write bits with owner read and no execute bit, and a new directory takes
its access bits with owner `rwx` and with search where read stands, each less what the creating
thread's umask masks, or 077 where the thread reports none; a file that a command writes keeps the
command's mode. Where the request file's path names no regular file when an entry is created, or
the file there cannot be read or holds other bytes than the accepted text, the entry is its owner's
alone: 600 or 700, less the umask's bits. So is each entry of a request whose path passes a link
that a proc file system holds: `/proc/self`, `/proc/thread-self` and every link below a
process's directory there, and so `/dev/fd`,
`/dev/stdin`, `/dev/stdout` and `/dev/stderr`. In the process that creates the entry such a
link can name another file than the submitter's, and a wider one, so it lends no bits. A path with a
link that cannot be read, or whose file system cannot be told, lends none either. An
instruction or a notice that a laying puts in the place of a
standing file takes only the bits that both the mode it would take as a new file and the file
that stood there hold, and the group that the file system gives it at its creation, a set-group-id
parent's included; the standing file's group is not copied. A default ACL of the
parent, under which the kernel applies no umask, can narrow an entry further, and equal bits carry
neither the request file's group nor its ACL. A request file that carries an ACL, or whose ACL
cannot be asked for, lends its owner's bits alone, so a reader whom the owner named by an ACL on it
does not read what the runtime creates, and on a host where no ACL can be asked for every entry of a
request is its owner's alone; an instruction or a notice laid in the place of a file with such an
ACL takes only the bits that its mode as a new file and that file's owner bits both hold. Where the
directory in
which the entry is made, or the deepest above it that stands, holds a default ACL, the file's mode is
lent as it reads, and that ACL names who else reads the entry: so a request file whose own ACL
denies its group, inside a directory whose default ACL admits that group, lends its mask; and a
`runs`, `assignments` or `holds` that stood ahead of the result directory's default ACL did not take
it; where such a directory holds no default ACL of its own, a request file that carries an ACL, or
whose ACL cannot be asked for, lends its owner's bits alone there. Where the directory that is asked
cannot be looked at, the owner's bits alone are lent. To share the entries, the owner gives
the request file the mode bits to lend, with no ACL on it or with a default ACL on the directory in
which they are made, or sets the entries' modes afterwards.
The ACLs meant are the POSIX ones that the file system shows as the attributes
`system.posix_acl_access` and `system.posix_acl_default`. One of another kind is not seen, and
[The record](#the-record) says what an operator does there. A
mode to be handed that lacks owner `rwx` for a
directory the worker creates in, or owner read for a file it reads back, as the umask 0200, 0100
or 0400 of its thread leaves it, fails the operation ahead of that entry, with the path, the mode
and the mask in the failure that the worker reports to the engine at the end of each attempt. An
attempt of a stage, which the engine runs once, meets the refusal again each second while its
allowance stands, as above, and so does an application at its take of the hold, as where `holds`
went missing behind the laying, and the engine's history holds its failure; a laying so refused is
tried again until the deadline that bounds it, and the history holds its failure where that
deadline ended the tries; a reply so refused is tried again with no bound, so the history holds
no end of it while it is tried. An equal file that stands still
counts as written, but a reply takes its hold first: where `holds`, or the hold in it, would be
made at such a mode, the reply is refused at its take, writes nothing and is tried again with no
bound, so the first attempt of a worker whose umask leaves the owner's bits writes the result, or
settles the equal one. A worker of this release ends at its start under a umask that takes off an
owner bit ("The worker and its stop"), where its host reports the umask.

### What a killed process and a loss of power leave

An update's files are written to survive a killed process. Behind a loss of power the runtime
holds to the least that `fsync(2)` promises: a file's content is durable once the file was synced,
and a name once the directory that holds it was synced behind the name's creation, and a sync that
returned 0 is taken as kept. Four things are kept apart here: that a file is visible; that an
activity's end acknowledged it to the worker; that the engine's history holds that end; and that
the file is reachable behind a loss of power under that model. Each end an activity reports stands
behind the syncs of what it asserts, ahead of the activity's return: a stage's evidence, then each
directory from its attempt's up to the result's; each directory from `assignments` up, by the walk
below, then the laid instruction and its directory, and behind them, where the laying writes one, the
former holder's notice and its directory; the result and its directory. The command
of an install or of an application starts behind syncs as well: its attempt's `instruction.md`, then
each directory from the attempt's up, by the same walk; a verification's command starts behind
none. Each take of the hold on the result's path, by a laying, an application and a reply, makes
that walk from the result's directory up, ahead of the hold's link. The walk goes up for as long as
the worker can make a name in the next directory, whatever stood ahead of it, so it syncs what an
earlier call or attempt, or another update, made and left unsynced; it ends, with that directory
unsynced, at the first in which the worker can make no name, by the kernel's own check of the
worker's rights there, or, for a worker that may write everywhere, behind the root's sync. The
second line of an install's and an application's `output.log` says where the walk ahead of its start
ended. A directory that takes a name from the worker and that it cannot open for the sync, as one
at mode 1733 of another user, fails the walk as a failed sync does: it refuses each start, laying
and reply below it, also where the whole path stood ahead of the update, and a reply so refused
writes no result and is tried again with no bound, so give the worker read there or no write. A
stage whose
command leaves its evidence as a symbolic link fails its attempt ahead of every sync behind the
command, since the
walk reaches the link's name alone. The example's verifier syncs the dashboard's content, and the
target directory, which holds its name, ahead of its one read of it, so a change that it reports
is reachable under the model also where the applier was cut between its rename and its own sync.
So each file an end names is reachable behind a loss of power under the model,
and that loss leaves at the target no version and no change that no file of the duty states. That
rests on the directories of the result's path in which the worker can make no name: another party
made what lies in them, and the path's names there must stand durable (the end of this section).
The update's
own state, who holds the duty and what is open, is the engine's history, whose durability is the
Temporal server's and its database's and no promise of the runtime; the stack that `./check.sh`
starts is removed when the command ends.

What is not held: no test cuts power, so the tests show the order of the calls, and the model is
taken on trust for the host's file system and disk. A write that a loss of power cuts inside one
call can leave part of its bytes; no end names such a file, since each end comes behind the sync
that follows the write. The `output.log` that a failed stage's message names is synced by no step,
so a loss of power can take it. A sync of an attempt's own files that fails ahead of a command's
start starts nothing, and those files are made again as behind any refused making (above), whose
removal no step syncs, so a
loss of power can bring back the directory of a making that started nothing; any
other that fails fails its attempt with an error that names the path, but
for one in an application's take, which is ridden out as above while the attempt allows it; that
failure names no file as its end; it can leave its file visible, with its durability
unconfirmed, and a later sync of the same file or directory that returns 0, by an equal retry, a
stage's next making or attempt or, for a directory, a further try of that take or of a notice, is
taken as kept by the model, though Linux does not promise it; that further try relies on it for no
line of its own. A
further attempt comes by the rules above: a stage's is a new entry of the record in a new
attempt's directory, and an instruction's or the result's is a further try of the same write,
the equal retry where the file stands and a fresh one where it does not; a notice's is a further
try of its whole laying, which syncs the notice's directory again where the notice stands. A reply
is tried
again while a sync of its result fails, so a result that stands with its sync unconfirmed leaves
the update open until a try settles it; a reply that ends at once, at an entry other than its
own equal result at the path, ends the update with no result of its own, and `request` says what
stands there. Where the runtime creates a directory at or above the result's, that directory's name
is durable once a walk that synced its parent has returned with success. Where the creating attempt
failed or was killed ahead of that, or another update makes the directory while this one runs, the
next take, laying or start of this update finds it standing and syncs its parent all the same,
ahead of its own work. A stage's evidence is synced up to the result's directory, and on up to the
deepest that stood when the stage began, and a written result in its directory: both rest above
that on the walks that the update made ahead of them. The walk's end leaves these names of the path
to the caller, who makes each durable ahead of the request by a sync of the directory it lies in:
each that lies in a directory in which the worker can make no name, and each above that one, as
`srv` and `duties` of `/srv/duties` for a worker that can write below `/srv/duties` alone. A
directory whose rights are narrowed behind the runtime's making of a name in it ends the walk as
well. The walk goes up from the directory that the path leads to, with each link and `..` resolved,
so the name of a link on the path is the caller's too.

### The live step

The live step stays outstanding. A live update needs a dashboard of a running factory as its
target, an applier and a verifier for that dashboard, and the adopting factory's grant of one live
target for a pinned release. In this release every result reads `live_adoption` as `pending`,
whatever its target: the field states that the project's own live step is outstanding, no
request, option or variable changes it, it asks nothing of a holder, and it says nothing of the
update it stands in, whose `outcome` and evidence do.

## The authority version and the transfer

    factory-runtime transfer --request dashboard-update-1 --to kai --expect 1
    until grep -qx -- '- authority: 2' assignments/kai/dashboard-update-1.md 2>/dev/null; do sleep 1; done
    factory-runtime answer --request dashboard-update-1 --as kai --authority 2

The wait between the transfer and kai's answer reads the line `- authority: 2` of kai's
instruction and not the file's presence, since an instruction of an earlier version can stand at
that path: the instruction is laid behind the version's install at the target, and an answer
ahead of it counts for nothing; a script bounds the wait by the request's deadline.

A duty has an authority version, 1 at the acceptance, and one holder once a name holds it.
`transfer` hands the duty to `--to` where it stands at the version `--expect` names, below the
count of the duty's moves: the record raises the version by one and names the holder in one step, so of two transfers that expect the
same version exactly one is taken. It ends at status 0 once the record took the version and its
holder, with a line that says that the record reads `moving` until that version's install has
returned and whether an
instruction is then laid for the new holder, at `assignments/<holder>/<id>.md` beside the result,
or the holder is asked nothing, as behind a transfer over an open verification. A further version
taken ahead of that return has its own install and instruction in place of these. Each call sends a
token of its own, which the outcome carries back, so the same command again returns the first
outcome behind the mark `replayed`, in the past tense; an outcome under the transfer's id that
moves the duty to another holder or version is none of this transfer's and ends it at status 3.
It ends at status 1 with the reason in one line where the update refused it, with the version it
was judged at where the handler refused it by value: another version stands, the duty is closed, the duty is unassigned, `--to` holds the duty already or is no name of a
request's form, the duty's moves are spent (below), or a resume took the duty up and no install behind that resume has returned, also
while a failed one waits for its retry; at status 1 as well where no open update of the id stands, saying whether it
ended by its reply, ended with no reply and no result, as a resumed duty with no install returned
does, or has ended, where its history was not read, the engine ended it, or the namespace holds none of
the id; and at status 3
where no outcome came: no connection to the server was made, the server's rate limit held the
call back, its call timeout of 15 seconds, a working value, passed, or the call ended with
another error. Behind the refusal that `--to` holds the duty already, and no other, it reads the
record once, which costs a worker a replay of the update's history: over a version whose installs
are spent the line says so and names the way on, a transfer to another name and one from that name
back; where the record still names that holder at that version, that nothing is to do; and where
no record was read, or the record reads another holder or version by then, the line says so and
its next step is the record. A sent transfer is then taken when a worker returns, unless the
server lost it,
and the same command again returns its outcome; `record` shows the version only where it was
taken. **The count of a duty's moves.** The engine's bounds limit how often one duty
moves. Each step's input carries the request's text, and the engine ends an update, with no reply,
whose history passes 52,428,800 bytes or 51,200 events, so `transfer` refuses a move that would
leave the update no room for its reply: at status 1, with the limit that refused it, the count of
moves the request's size leaves or the 2,000 transfers below, what the record opened, the version
the duty stays at, what still moves it and what remains. That count is some 1,380 moves under a
text that the history carries in 16 KiB, 113 at 192 KiB, and 49 under a text of quotes at the
reader's bound, whose carried form is twice its bytes; a move is refused where twice the installs
that the record opened, each further try among them, plus its applications and its reads reach
twice that count, so a holder that answers ahead of each move leaves about half as many. The
duty's deadline still hands such a duty to the successor, and the holder's answer completes it,
but for a version whose install spent its attempts: no answer counts and no transfer moves it on,
and the refusal names the deadlines alone.
Under a small request the count is the server's bound of 2,000 transfers, compared with the
installs alone.
A duty that tells the allocation has fewer moves, since each move writes its summary three times:
1,434 under a small request, and 41 under a scope of 180,000 letters, where the same request
without `tell` has 125.
A duty that a resume took up is counted with every install, application and read
that its record holds, those of the installation it left and the application that the resume
entered among them, so a resume gives it no further moves.
**The bound of updates.** The pinned server takes at most 2,000 transfers of one duty, the
default of its setting `history.maxTotalUpdates` for the engine's updates of one execution;
behind them it refuses each further transfer, and `transfer` ends at status 1 with the server's
message and no word of a repeat, while the duty goes on: its holder's answer and its deadlines
still move it (issue 127). `transfer` tells that refusal by the server's message, which opens
with `The limit on the total number of distinct updates`; the server's other failed
preconditions of an update, of a paused execution or of one whose workflow task failed three
times, end at status 3, since a repeat can cure them. A read of the record of an open update
that is under way while no
worker serves the update is answered in a pass of its own, at an earlier task's time, and can
show an answer or a deadline that arrived meanwhile as no task judges it, such as the owner's
answer as counted where the task that reads it refuses it (issue 122); the update's tasks judge
them at their own times, whatever the read showed. So a reader starts a worker and lets it take its
first task before it reads the record of an open update. Status 0
says nothing of the target. The duty's
deadline hands the duty to the successor by the same step, once, at the first workflow task at or
behind that deadline, where the assignment is open, no answer has counted under the present
version and the successor does not hold it already;
that one task reads the deadline, so where it finds an application or a verification open, it hands
nothing on, then or later: a holder that a later transfer over the open application names holds
the duty until a further transfer, below the count of the duty's moves, moves it or the duty ends,
at the request's deadline at the
latest. A duty with no holder yet leaves the deadline to the task of its
resolution's return, and a duty that a resume took up leaves it, once the resume's version stands
and while no install behind that
resume has returned, to the task that reads that return;
both deadlines stay as the acceptance set them through every transfer. The first task of a resumed
workflow reads a due deadline ahead of the resume's raise, so a handoff due then can take the
version in the place of the resume's own. A transfer that expects
the version the handoff would take, in a task ahead of the duty's deadline, passes the door, below the count of the duty's moves, and is
refused by value, and that refusal stays the outcome of its transfer's id. Once that version stands,
by the handoff or by another transfer, the same command again reads the record's version once. Where
it
shows the version `--expect` names, the command says so, sends the transfer again under one
further id for that `--expect` and name, and ends with the second outcome. Where it shows a later
version, the command asks once for the outcome that stands under the further id, which starts no
transfer, and prints it behind `replayed`; where that look brings no outcome, a failed call or its
15 seconds among them, it prints the first refusal, and that line does not say that the further
call was not taken. So a
transfer spends at most two of the server's ids for an `--expect` and a name, and a refusal by
value is one of the 2,000 transfers while a refusal at the door is none. Behind a refusal of the
further id what remains is the record and a move at the version that stands, or the way round: a
transfer to another name under the standing version, then one from that name. `transfer` checks the
expected version and the name alone and grants no use of the runtime: who may call it is the
adopting factory's to decide.

Each holder's instruction states the request, the target and the change, its version in the list
item `- authority: <n>`, its result's path in
`- result: <path>`, the moment by which its holder answers in `- answer by: <moment>` where the
duty's deadline would hand the duty to another, and the moment of the request's deadline in
`- the update ends: <moment>`. It sends a holder who comes late to the record first, and gives an
answer command
that repeats the version in `--authority <n>`. An answer counts while the assignment is open and the
target holds the present version, in the holder's name, under the present version, once a
version; an answer with no `--authority`
counts only while the present version is the first its name holds, so a holder that returns
under a later version answers with it. On a duty that a resume took up no answer counts until the
read behind that resume's install has stated the change present or absent. Any other answer, a
message that is no answer of this
form, that gives its name or its version twice or whose name holds more than 200 bytes among them,
changes nothing but what the record keeps of the refused answers, the entry that states its reason
among it ("The record"); the
one input that still fails a workflow task is a payload the SDK takes as a reference to
external storage, which it refuses ahead of every handler. A
delivered answer or transfer, or a laid instruction, completes nothing by itself. Once the server took
it, `answer` waits up
to 15 seconds for the workflow task that judges the answer and up to 15 more for the record, and ends
by the verdict: at status 0 where the answer counted; at status 1 where it was refused, with the
reason and the next step, the reason while that entry is among the last 3 refused of its group
("The record"), and also where nothing was taken, as with no connection or no open update; and at
status 3 where no verdict was read, as with no worker, where an earlier task of the judging task's
millisecond read an equal answer, or where a lost call left open whether the
server took the answer. Its line then says what `record` can show: the verdict under `answers`, once a
task has read the answer, unless the read-out left the entry out under its cap or holds an equal one of
an earlier task at the same moment. The same
command again sends a second answer. `answer` refuses an `<id>` outside its rule,
a name of more than 200 bytes, the bound of a holder's name, one outside a holder's form of ASCII
letters, digits, `-` and `_`, and the version 0, each at status 1 ahead of its connection. It judges
neither the name against the duty's holder nor the version, which the record does, and it holds no
credential of a holder: whoever reaches the namespace
and types the holder's name answers for the holder. Who may call it is the adopting factory's to
decide, as part 8 of the contract has it for the server. An
instruction is laid for whoever holds the duty, also a name the request does not hold, save a
holder that a transfer named over an open verification, who holds the duty under the new version
with no answer due while the target is read again, and on a duty that a resume took up only once
the read behind that resume's install has stated the change; a laying
replaces a standing file only where its bytes are exactly this request's own instruction for that
holder at a lower version, or the notice of one, and is refused by any other, one of a higher
version among them; one
that ends for good, as at such a refusal, fails the update at once at `assignment`, or at
`application` where an application started ahead of its end or, on a duty that a resume took up,
an answer had counted. Behind the
instruction of a version that a transfer or the handoff took, the laying puts a notice in the place
of the former holder's own instruction: it names the request and that version, holds no answer
command and points to the record; any other file there stays as it is. A workflow
task reads, in this order, the request's deadline and a handoff that is due, both by the task's
time, then its answers, its transfers, a cancel request, and last the ends of what the update waits
for; an end of something the record no longer names counts for nothing.

### The refusal at the target

The target admits by version. Every instruction to the applier states the authority version in
the list item `- authority: <n>`, and one with no change is an install. A version that a transfer
or the handoff takes is installed at the target by the applier's command first: until that
install has returned the duty is `moving`, and no instruction is laid, no answer counts and no
application starts under the version; behind its return the duty is `held` and the holder's
instruction is laid, once a cancelled laying of the update has ended, unless a further version
overtook it, whose own install opened at once;
behind a transfer over an open verification no instruction is laid, and the new holder holds the
duty under that version, with no answer due, while the target is read again.
An application or a verification that is open when the duty moves is left to run: its entry in
the record ends `unknown` and stays so, and its files stand in its own attempt directory. Over an
application the next holder is assigned anew and answers under the new version, and behind the
install's return the verifier reads the target ahead of any application under that version;
over a verification the target is read again once the install returned, with no second
application. An install whose attempts are spent leaves the duty `moving`, with nothing started
under its version, until the request's deadline fails the update, unless a transfer, below the count of the duty's moves, or the
handoff takes a further version first. A refusal at the target ends its entry `refused` and is
never retried; one under the present version fails its stage. On a duty that a resume took up,
until an install behind that resume has returned, neither a transfer nor the handoff takes a
further version, and a refused install, or the request's deadline once no install is open, fixes
no failed stage: the duty ends with a closed record, no result and no reply.

The example's applier keeps, beside `dashboard.md`, one file `<id>.authority` for each request
id, which holds the highest version it admitted for that request, and takes an exclusive `flock`
of `dashboard.lock` beside them for the whole of its run, which the kernel releases once no
process of the holder holds the file open, so a killed applier leaves no lock behind. Under that
lock it compares the instruction's version with the stored one, none reading as 0. It reads the
stored version by its file's path, and reads none only where a listing of the target names no
such file either; a failed read or listing, a listing that names the file its path does not, or a
stored version in anything but a plain file of at most 19 bytes, a link among them, ends it at
status 1 with nothing written. On a target that folds case, two ids that differ by
case alone share one stored version, and the applier lowers no stored version. A lower
version ends it at status 3, with evidence of both versions in the list items `- stated: <n>` and
`- stored: <n>`, and leaves the dashboard and the stored version as they were. Else it writes the
version anew in a file of its own, renames it onto `<id>.authority`, and syncs the file and its
name in the target directory ahead of its return, a failed write, rename or sync failing it, so a
version the record shows as installed is one the disk holds; an
install then ends at status 0, and an application writes the dashboard anew with its line unless a
line of the request stands, and ends at status 0. It replaces the dashboard by one rename: its
bytes and the line, a newline ahead of the line where the last line has none, go into a file of
its own with the dashboard's mode, synced, renamed onto `dashboard.md`, and the name synced. A
reader sees the dashboard whole as it was or whole with the line, never a part of it, and the
file's identity changes at each application. The new file keeps the dashboard's mode bits, and no
access list, owner or group: where the old one had an access list, the group's bits are that list's
mask, which can give the owning group more than the list gave it. An instruction with no version,
one of more than 18 digits, or with no request
or target, ends it at status 2 with no evidence. The names `dashboard.lock`, `<id>.authority`
and those that begin `.authority-stage.` or `.dashboard-stage.` in the target directory are the
applier's own: a request, its
result and a file `record --out` writes take none of them, and once an applier holds the lock it
removes each file at a name of the last two kinds, a stopped applier's or a result laid there.
The example needs `find` of findutils, by which it finds those files, and `flock` of
util-linux beside the programs it used before: its `mktemp`, `dd`, `sync`, `mv` and
`chmod` are of coreutils, as its `cat` and `tail` are.

## The address and the holders file

    factory-runtime worker --apply "sh apply.sh" --verify "sh verify.sh" --holders holders.json

A request names its address, `scope` and `responsibility`, each of ASCII letters, digits, `-`
and `_`, as an id is. `owner` and `successor` are a pair it may leave out whole; one without the
other is refused by the missing field's name. A pair the request names holds the duty at the
acceptance, whatever a holders file says, as the shipped request's pair does. A request with no
pair is `unassigned` until one activity resolves its address from the worker's holders file:
no answer or transfer counts meanwhile, and nothing else starts. The resolution gives the holder
and the successor of version 1, and the instruction is laid for that holder; a resolution that
returns at or behind the duty's deadline hands the duty to the successor in the same step. Where
the file names no holder of the address, or the worker was given no file, the resolution's
attempt that found none is tried no further, and the update fails at `assignment` in the task
that takes its end. The resolution is tried in attempts of 5 seconds, 1 second apart, a working
value: one that a lost worker held ends at its 5 seconds, and the engine's next attempt, 1 second
behind it, goes to the next worker that polls. The engine tries no more where the next try would
fall past the activity's own bound, which it counts from its record of the scheduling and which can
so lie behind the request's deadline; that bound can cut a lost attempt short of its 5 seconds,
and inside the last interval the read-out can name `resolve` open while no attempt runs. The
first workflow task at or behind the request's deadline ends a request that is still unassigned,
and that task can come late, as part 2 of the contract says.

The holders file is one JSON object of `version` 0, read by the request's rules: the version
first, and a missing, unknown or repeated field, or a value outside the rules, refused by the
field's name, an entry's field by its place, `holders[<n>].<field>`:

    {
      "version": 0,
      "holders": [
        { "scope": "dashboards", "responsibility": "build-report", "owner": "ada", "successor": "lin" }
      ]
    }

Each name is an id, the successor differs from the owner, and an address stands at most once.
The file holds at most 1,048,576 bytes, a working value: the worker reads no further than one byte
above it, and refuses a longer file with the file and that bound named.
It refuses at once a path that leads to no regular file, as to a named pipe, and follows a link to
one.
The worker reads the file once, at its start: a change of the file takes effect at each worker's
next start, and a file it cannot read by these rules ends the worker above status 0 at its
start, ahead of its first task. The resolution runs on whichever worker of the namespace takes
it, so workers of one namespace that loaded different contents can assign one request with no
pair differently: every worker of a namespace is started with the same file, and an operator
stops every worker of the namespace ahead of a change of the file. The file is the caller's; the
runtime reads it and grants no use by it.

The request's id is the workflow's: an update started under another id fails with the field `id`
ahead of its first activity. The request's id stands, equal, in the request, the record, each
instruction and the result
through every transfer, and the runtime writes no namespace, task queue's name or workflow run's id
into a file an update lays or reads out. The request's text, a holder's name from the holders file
and what an adapter's command writes into its evidence are the caller's, and the runtime copies them
as they stand. The
instruction with its `answer` command and the process runner with its two commands stay the two
adapter boundaries.

## The record

    factory-runtime record --request dashboard-update-1 --out record.json

`record` writes the update's record at the file `--out` names, whole or, where the record as one
JSON string would pass its cap, with the oldest entries of its lists left out and counted, as one
JSON object of `version` 0, while the update runs and after it ends. How long an ended update can be
read is the namespace's retention, which the party that makes the namespace sets. The record is the
workflow's own state in Temporal, which a query of the workflow returns as it stands: the command
keeps no copy, and
reading a record changes nothing in the record and grants no use of the runtime. It writes a new
file beside `--out`. Where no file stands at `--out` it links the new file there, and looks up
again where an entry came to stand there meanwhile, 3 lookups at most. Where a file stands there
it renames the new file over it and keeps that file's access bits and, where the caller may give
it, its group; a group it cannot give has no more access than others; where that file carries an
extended ACL, the new file has its owner's bits alone, so a file of mode 644 comes back 600, and no
one the ACL denied reads it as one of the others; neither set-ID bits, nor the sticky
bit, nor an ACL are carried, and where the directory holds a default ACL, the new file holds none
of its entries. The command sees an ACL only where the file system shows it as the attribute
`system.posix_acl_access`: on a mount whose server keeps a list of another kind, name an output path
that no such list guards. Where no `/proc` is mounted it cannot ask for one, and every replaced file
comes back with its owner's bits alone, 600 for 644, with an ACL or none: set the group's or others'
bits on the file behind the command where they are wanted, or mount `/proc`. It ends at status 0
once the file stands. A link at `--out` to a file outside the directories that the runtime writes
beside the result (below) is replaced by a file with its target's bits; a
link that points to nothing is not replaced, since the writer's link meets its name on each of
three tries, and `record` ends at status 1 with nothing written; an entry
that is no regular file is refused. `--out -` writes the record to standard output and no file,
with the same lines and statuses. Where the namespace holds no update of that id it ends at status
1 at once; where no connection to the server was made, or the server answered the question for the
namespace by another status than `NotFound`, it ends at status 3 with that failure's
line; where no worker answers the query within its call timeout of 15 seconds it ends at
status 3 behind the engine's question below, and says that a running worker returns the record, of an ended update as well;
where the update refused its request's file, as an update started under another id than the
request's does, it ends at status 1 behind that question with the line `request <id>: invalid: no
record came: <the refusal>; the same command again is refused alike`; where a later build started the
update's workflow run from a carried record, it ends at status 3 with the line that part 6 of
[docs/contract/v0.md](docs/contract/v0.md) gives; in each case it writes nothing.
Where the record that came is of another request than `--request`, it ends at status 1 with the word
`invalid` and both ids named, and writes nothing.
Behind the query, whatever it gave, it asks the engine once, within
a bound of 15 seconds of its own, how the update stands, so that a word of an open update holds
for the record that came, and the command waits up to 30 seconds in all: where the engine ended it with no reply, terminated, cancelled, timed out
or with its reply's attempts failed, `record` writes the record as the last task left it, says
how and when the engine ended it and that nothing the record names open is waited for, and ends
at status 1, and where no record came its line at status 3 says that the engine ended it; where
the engine gives no word, it ends at status 3. A read of the record, of an open update or of one
that has ended, costs the worker a replay of the update's whole history, as a task does, so its
time grows with the history, and it waits for one of the worker's rooms and holds it within the call
timeout of 15 seconds ("The worker and its stop"). Reads of the record that overlap take one of the
worker's rooms
each, and the tasks of other updates wait on the server for a free room: the reads of one update's
record no longer hold them in the worker's hands. While more reads of the record overlap than the
worker has rooms, the server can hand a room that frees another of them ahead of such a task, whose
duty's and request's deadlines run on; a monitor that waits for each `record` to end before it sends
the next takes one room. An operator whose many reads of the record hold a worker's tasks back can
set the server's dynamic configuration key `matching.useNewMatcher` to `false`, at the cost of the
server's
priority and fairness matching, which no command of the runtime uses; the runtime does not
require the key, and the local stack does not set it. A record reads out however many entries it
keeps. Where the record, as one JSON string, would hold more than 1,048,576 bytes, the lists
`versions`,
`instructions`, `answers` and `actions` leave out
their oldest entries, from the list that holds the most bytes first, and the member `left_out`
names how many each of them left out; every other member is whole, the counts of `refused` among
them. Refused answers alone, however many, do not bring a duty that never moved to that cap. Each
transfer adds an entry to three of the record's lists, and each former holder can keep 3 refused
answers and their count, so many hundreds of transfers do, and fewer where the names are long and
the request is large: under a request at the reader's bound and among names of 200 bytes, 173 with
no answer kept, and some tens with answers
(the decision that a record keeps a count and the last three of its refused answers, in
`docs/DECISIONS.md` or `docs/decisions/`, works three sizes). A worker of a build ahead of
`left_out` refuses such a read of the record, or returns the record whole, and a record whose other
members alone pass the cap is refused as well: `record` then ends at status 1 with the size and the
cap and writes nothing. A checkpoint near that cap passes it by what its resume writes: the install
returns, `resume`, which takes the whole record alone, ends at status 3, `record` writes the record
with its oldest entries left out, whose newest say whether that install returned, and the duty
goes on. A read of the record that meets an open task has its outcome, the record or the refusal, in
that task's message, and the update goes on where
its own commands and the transfers that task takes leave space for it in the pinned stack's 4 MiB a
message, with one query buffered for an update; `docs/DECISIONS.md` gives the measured sizes.
An `--out` that ends with `/` or `/.` names a directory and no file: `record` ends at status 1 with
that path in its line ahead of any connection, and writes nothing.
Ahead of any staging `record` checks `--out` in this order: against the result, against the three
directories the runtime writes beside it, and for a reserved staging name; a directory of `--out`
that does not stand is told ahead of them, and of any connection, where the path alone tells it
(below). An `--out` gets the
line of the first check that refuses it, and each line below follows the program's name on
standard error, as `factory-runtime: <line>`. If
`--out` names this request's result entry, or lies at any depth in `assignments/`, `runs/` or
`holds/` beside that result, the directories the runtime writes there, `record` exits with status 1
without writing a snapshot; choose a separate output file. The refusal covers that result and
the three directories beside the result of the request whose record is read: only that request's
paths are checked, and no other request is looked up, so an `--out` in directories that only
another request's result stands beside is not told. Where `record` cannot tell whether `--out`
lies in those directories, as where its directory has no absolute path, or lies outside them and
does not resolve whole, as below a file,
it ends at status 1 ahead of any staging with `request <id>: invalid: <out>: not compared with the
directories the runtime writes beside its result: <error>, and no record was written; choose a
separate output file` and creates nothing. It ends so as well where the links of `--out` or of the
result's directory do not end, and where a lookup on either path fails for another cause than that
nothing stands there, as in a directory that gives no search right. Where it lies outside them
under another name than the result's and the lookup of its
directory finds nothing, as through a directory that does not stand or a link that points to
nothing, the line is `request <id>: invalid: <out>: the directory of --out does not stand, and no
record was written; make that directory, or name an --out in a directory that stands`; where no
name of the path, resolved in either of the two ways below, is one of the three in any ASCII
letter case, the path alone tells it, and `record` ends so ahead of any connection, whatever the
name.
Those directories are told by `--out` resolved whole and by its directory resolved with its last name
as given, so that neither a link in it, a link at `--out` itself nor a `..`
passes, and by the names alone where the directories do not stand yet; as in
`request`'s check, each of the three names in any ASCII letter case.
The result's directory is told by its identity, so also under another spelling of it, as on a
directory that folds case, and through a second mount of it that shows the same device; the names
of one that does not stand yet are told without regard to case unless the host tells that the
directory above them does not fold case. A second mount of one of the three directories alone is
not told. The paths are read as the record carries the request's and as the `record` process
resolves them.
An `--out` whose final name begins with `.result-staging-`, in any ASCII case and in any
directory, is a name the runtime reserves for its staging files: `record` ends at status 1 ahead
of any staging with `<out>: a name the runtime reserves for its staging files; no record was
written; choose a separate output file` and creates nothing.
Ahead of any connection `record` and `allocation` refuse with that line an `--out` whose final
name ends in `.<digits>-<digits>.tmp`, in any ASCII case, the form under which either stages its
file beside `--out`; one that a command that died left there is the operator's to remove.
Both refuse as well, ahead of any connection, an `--out` in the staging directory of an export, told
by its name as for `export`, since that export removes the directory where it fails.
The staging name is cut where it would pass the 255 bytes of a file name. `allocation` refuses a
name that begins with `.result-staging-` as well, with that line and ahead of any connection.
Where `--out` ends in the result's name, or in one equal
to it without regard to case, and it cannot compare the two, as where a parent of either path is
no directory or its lookup fails, or, for a name that differs by case alone, where the file system
does not tell whether the directory folds case, it ends at status 1 with `<out>: not compared with
the result: <error>`, which names the directory whose lookup failed, and writes nothing, but for a
result's directory that plainly does not stand
yet: its first component that does not resolve is no entry at all, with no `..` behind it. Under any
other name it ends so where a lookup of either directory fails for another cause than that nothing
stands there, as in a directory that gives no search right. A clear
case-folding attribute tells that a directory does not fold case on ext4, F2FS, tmpfs and Btrfs
alone. So on any other file system, XFS among them, `record` writes at no name in the result's
directory that differs from the result's by case alone, whether or not that directory folds case.
The entry is told by its directory, as the `record`
process reads the result's path, and by its name: the same bytes; in a directory set to fold
case, the result's name lowercased alike; or a name at which a result that stands is found, no
link followed, which tells a published result and no pending one. Where that result holds more
than one link, as where the staging name it was published from stayed, such a name is another
entry only where the directory's listing holds it and the result's final name, each byte for byte;
any other is refused as the result, and a listing that fails ends `record` at status 1 with the
line of a comparison that failed, as above. Not
refused: a name that the file system's folding joins to a pending result's and lowercasing does
not, such as another normal form of a letter, and the entry the worker writes where its process
reads that path to another directory, as through a per-process link. Part 11 of
[the contract's document](docs/contract/v0.md) states the read-out in a table for the object,
one for each list, one for `left_out` and one for `refused`, with each field's type, when it is
written and its fixed words, and five
fixtures under `docs/contract/v0/record` hold one read-out of each state. In short, a field that
holds nothing is left out,
every time is RFC 3339 in UTC to the millisecond, and every list keeps the order of its events,
but `open` the order of its table in part 11:

- `request`: the accepted request as the runtime carries it, its file's path and text.
- `accepted_at`: the workflow's start time as the engine recorded it, for a resumed duty that of
  its first workflow; both deadlines count from it.
- `state`: `unassigned` while a request with no pair waits for its address's resolution, `held`
  while a stage is open under the first version or one whose install returned, `moving` while
  the install of the present version has not returned, `closing` while the update's close
  installs its version and reads the target, `closed` once neither a stage nor the close is open. A
  result that was fixed is decided then and need not be published yet: while `open` names `reply`
  its file may stand or not. A resumed duty that ended with no install behind the resume returned is
  `closed` with no result to write. With `open` left out the record waits for nothing. It holds
  `result` once it has taken the end of the reply that wrote it, and none where the reply ended
  without one. The record does not say that the update has ended, which the engine does ("Operating
  a worker", item 7): a resumed duty that is `closed` with no result and tells the allocation still
  waits there for the outcome of its last tell.
- `holder`: who holds the duty: the owner, and the holder of each later version; no name holds
  the close's version; left out until a holder is named, as `versions` and `successor` are, also
  in a duty closed with none.
- `authority_version`: the duty's authority version, 1 at the acceptance and until a holder is
  named, also in a duty closed with none.
- `left_out`: where the whole record, as one JSON string, would pass its cap, how many of their
  oldest entries the lists `versions`, `instructions`, `answers` and `actions` left out, each by its
  name.
- `versions`: each version, less the oldest that `left_out` counts, with its holder, its cause
  (`accepted`, `transfer`, `deadline`, `close` or `resume`, which keeps the holder), when the
  record took it and, for each version but the first, when its install returned.
- `successor`: whom the duty's deadline hands the duty to.
- `target_revision`: the target's revision as the latest read of the verifier that stated one read it.
- `open`: what the update waits for: its timers with their due moments, `request` and `duty` for the
  two deadlines, and `attempt`, which is no deadline but the wait for the next attempt on the target
  behind a failed one; the resolution of the address; the laying of an instruction with its file,
  and its `reason` once the engine ended
  its tries ahead of their bound; the answer with the holder's name; the install, the
  application or the verification with its stage's directory `runs/<id>/<stage>`; and the reply with
  the result's file. The member `evidence` holds each of these paths: it is the path that the entry
  writes to, which is no evidence and need not stand.
- `instructions`: each laying that ended, and a resolution that found no holder, less the oldest
  entries that `left_out` counts: to whom, its version, its file, when it ended, `laid` or
  `failed`, and a failed one's `reason`, the last
  error cut to 1,024 bytes, a working value, or the refusal of the pair that a resolution
  returned; a resolution's entry names no holder and no file.
  Two entries of one name share its one file, which holds at least the name's last `laid`
  version or the notice of a later one, another name's. A `failed` entry says that the record saw
  no file laid by the task that listed it;
  an attempt of such a laying in flight can still write its file. A laying that ends behind the task
  that stopped naming it, the task of an answer that counted, of the handoff, of a transfer,
  of the request's deadline, of a cancel request or of a read that ended the duty while the
  assignment was open again, as behind a transfer over an open application, is cancelled and its
  end stands in no entry; one that ends in that task is listed, and where that task read the
  deadline that bounds the laying's tries, or a cancel request, it lists the laying as `failed`, as
  it does a laying whose
  tries the engine ended ahead of that task, with the last try's error. The record tells
  a task by its time, so it reads two tasks at one moment as one (part 11 of the contract).
- `answers`: each answer that counted, and the last 3 refused ones, a working value, of each
  name that has refused answers of its own and of all others together, less the oldest that
  `left_out` counts: for one in a name, that
  name, of at most 200 bytes, and
  the version where it named one; `at`, the workflow's time at which the answer was judged and not
  the moment at which the holder gave it; and `counted`, or `refused` with the reason. A read of the
  record that a worker serves ahead of the task that judges the answer can show an earlier time and
  another verdict, as part 11 of the contract has it; a later one shows what that task judged. A
  refused
  answer is its name's own where the first version of the request's pair names that name as holder,
  or where a version that names it stands at an earlier millisecond than the answer; else it joins
  the others, and it stays where it joined.
- `refused`: how many answers were refused, `held` for each such name, in the order of `versions`,
  and `others` for all others, each once it is above the 3 that `answers` lists; each count is
  whole also where `left_out` counts some of those 3.
- `actions`: each install, application and read of the verifier that the record opened, less the
  oldest that `left_out` counts, each for one
  attempt at most: none is scheduled where a later step of the same task ended the entry, as a
  further version does an install's, and a scheduled one can end ahead of its start by a worker.
  An entry holds its number, its place in the whole list, `install`, `apply` or `verify`, its
  holder and version, its start and
  end, `open`, `completed`, `failed`, `refused`, or `unknown` with the `reason` its end is not
  known, as where no report of its run came or could be read, its evidence,
  `found` with what a read found of the change and, on an application,
  what a read behind it found, and, on a read, the revision. A resume enters one application that
  it did not start, `unknown`, for what the installation that the duty left may have run.
- `result`: the result as the reply wrote it.

Where nothing stands at `--out`, the file that `record` creates takes the read and write bits
that the request file named in the record has on the command's host when `record` writes, with
owner read, no execute bit and less the umask's bits, while that file holds the record's request
text; where no regular file stands at that path, where the path passes a link of a process's own,
or where `record` cannot read the file or reads other bytes there, it takes 600 less them.
An ACL on the request file leaves the read-out its owner's bits alone, unless the directory of
`--out` holds a default ACL, as above.

`record --out` syncs nothing, neither the file nor its name: its status says that the write and
the link or rename returned. A read-out that a loss of power takes, or that a write error the
file system reports only behind them leaves damaged, is read again by the same command while the
engine keeps the workflow run, and is then a later reading of a duty that has moved since.

### Every open update in one read

    factory-runtime updates [--prefix <text>]

`updates` prints one JSON object a line for each open update of the namespace, from the engine's
own record alone: it asks no worker, so it answers with every worker stopped, and it changes
nothing. With `--prefix` the engine lists only the updates whose id begins with `<text>`. A line
holds the update's `id`, its `accepted_at` as the record gives it, which is the update's first start
also behind a reset through the engine's own tools, and `pending`, what the engine
holds for the update that is not done. For a duty that `resume` started, `accepted_at` is the start
of the workflow that the resume started; its record keeps the first acceptance, which `record`
prints and from which both deadlines count. An item of `pending` has:

- `kind`: `task` for the update's own next step, which reads its answers and its timers, or the
  runtime's work by its word: `lay`, `resolve`, `install`, `apply`, `verify` or `reply`; `other`
  is work that a worker of another build added.
- `taken`: whether a worker holds it, as the engine counts it: a killed worker holds its item
  until the engine ends that attempt.
- `at`: when a task was scheduled; for the runtime's work, when the attempt that a worker holds
  started, or else when the next attempt is due, which lies ahead between two attempts.
- `attempt` and `last_failed`, on the runtime's work alone: which of the engine's tries of this one
  item it is, and whether the try before it failed. The engine tries a `lay`, a `resolve` and a
  `reply` again; each run of an `install`, an `apply` or a `verify` is an item of its own, so
  these read 1 and false there, also behind a run that failed. `record` counts those runs in its
  `actions`, each with how it ended.

The last line holds `updates`, the count of the lines ahead of it; `polled_at`, when a worker last
asked the engine for a task, or `null`; and `read_at`, the moment of the read by the host's clock.
A read with no last line is a part, whatever its status. An operator's seven questions of many
open updates, with what answers each:

1. Which updates are open, and since when: each line, by its `accepted_at`.
2. What each waits on: `pending` names the runtime's own work, or a `task` that no worker has
   taken. An empty `pending` means that the update waits for an answer or a timer, and `record`
   says which; a timer that fired with no worker shows as a `task` that no worker has taken. An
   update or an activity that was paused through the engine's own tools is listed as any other, and
   no line says that it is paused.
3. Whose move it is, and under which version: `record`.
4. Since when it waits so: the item's `at`.
5. What takes effect next: `record`.
6. What stands still out of course: an item with `taken` false whose `at` has passed, and a `lay`,
   a `resolve` or a `reply` with an `attempt` above 1 and `last_failed` true. An install, an
   application or a verification that failed before shows in `record` alone.
7. Whether a worker polls: `polled_at`. One poll stands for up to a minute, so `null` or a moment
   older than that suggests that no worker waits for a task: the engine reports the polls of one
   part of its queue, so a worker that polls another part leaves that moment as it stood. A recent
   one does not tell that one polls now.

Questions 3 and 5 take one `record` for each open update, one at a time ("The record"), and a
worker that runs. With `jq`, one line for each open update, with its id, its state, its holder
and version, the name whose answer it waits for, empty where it waits for none, and its timers
with their due moments:

    factory-runtime updates | jq -r 'select(.id) | .id' | while read -r id; do
      factory-runtime record --request "$id" --out - | jq -r --arg id "$id" '[$id, .state,
        .holder // "-", .authority_version,
        ([.open[]? | select(.kind == "answer") | .name] | join(",")),
        ([.open[]? | select(.kind == "timer") | .deadline + " " + .due] | join(", "))] | @tsv'
    done

With no worker each `record` waits its 15 seconds and ends at status 3, and the laid files tell
who is asked. In the directory of the results, these lines print, for each open update with
nothing pending, each instruction that stands for it, `assignments/<holder>/<id>.md`, with its
version:

    for open in $(factory-runtime updates | jq -r 'select(.id and .pending == []) | .id'); do
      grep -H -- '^- authority: ' assignments/*/"$open".md
    done

That holder's answer is what the update waits for, but where the answer has counted and the
update waits between two attempts on the target, and where the duty went on to a holder whose
instruction is not laid, as behind a version whose installs are spent. Where two files print
for one id, a former holder kept its instruction, as behind such a version, and the higher
version was laid last. The files alone do not prove who is asked, which `record` does. A
holder's directory alone does not tell what is owed, since the instruction of an ended update
reads as it was laid: the ids of `updates` tell which are open. Where a command of either
block fails, its line on standard error says so and its rows are missing, while the block
ends at status 0.

The read is a scan and no snapshot: an update that starts or ends meanwhile may be missed, and so
may one that started a moment ahead of the read, since the engine's list trails its record of a
start. A last line tells that the list was read to its end. The read ends at the first line that
standard output does not take, with no last line. Its
statuses stand in part 7 of [docs/contract/v0.md](docs/contract/v0.md).

## The export of a checkpoint

    factory-runtime export --request dashboard-update-1 --to checkpoint

`export` writes the update's checkpoint at the directory `--to` names, which must not stand, in
a directory that stands already,
while the update is at a safe pause: its instruction stands and its answer is awaited, it moves
to a version whose installs are spent and each ended `failed`, or its record is `closed`
with no reply open, whatever an earlier attempt read. An open update is at none while an attempt
that ended `unknown` still owes a read that states the change present or absent or, for an
application, a
later version's install that fences it ("A safe pause" in [docs/MIGRATION.md](docs/MIGRATION.md)).
The application that a resume entered is such an attempt, also where that resume's own installs
are spent.
An update that waits for its next attempt behind
a failed install, application or read is at none, and the refusal names that wait and its due
moment, 1 or 2 seconds behind that failure. It takes the record by the query that `record`
uses, twice, so an export needs a running worker of the namespace, also for an ended update. Where
no worker answers either read of the record within its call timeout of 15 seconds, it ends at
status 3 with `record`'s line, which says that a running worker returns the record, and leaves
nothing new at `--to`.
It writes `record.json`, a copy of each instruction and evidence file the record
names and the manifest in a new directory beside `--to`, which one rename puts in place. It
ends at status 0 with one line that names `--to`. Outside a safe pause,
where `--to` stands or the directory above it does not, where `--to` is the request's result or
lies in `assignments`, `runs` or `holds` beside it, told as for `record`,
where `--to` lies in the staging directory of another export, told by its name, where the record
that came is of another request than `--request`, where a file the record names does not
read, where the read-out leaves entries out under its cap, since a checkpoint needs the whole
record, or where the two read-outs differ, with the first place where they do named,
it ends at status 1 with one line and leaves nothing new at `--to`. It ends at status 3, also where no
worker answers, where a later build started the update's workflow run from a carried record, which
this build does not read, and leaves nothing new at `--to`: the
line is `request <id>: a later build started this update's run from a carried record, which this
build does not read; a worker of that build carries it on`, with which `record` ends at status 3 as well
(part 6 of [docs/contract/v0.md](docs/contract/v0.md)). Where the update's refusal of the query says
so itself, `export` asks no further question, and behind each other query that brought no record it
takes the start from the server, inside 15 seconds more. It changes nothing in the
update and neither waits for a pause nor holds the update at one.
The set's two directories, its `record.json` and its manifest take the request file's bits, as a
new read-out does.

## The next safe action of a checkpoint

    factory-runtime next --from checkpoint

`next` reads a checkpoint directory with no server standing and needs neither
`TEMPORAL_ADDRESS` nor `TEMPORAL_NAMESPACE`. It checks that the directory is whole, reads the
record in, and prints the request's id and the next safe action at `--at`, or now: the
answer awaited, the install of the successor's version where the duty's deadline is due, the
reply where
the request's deadline is due, or `none` and how a closed duty ended, with the target's revision
or that none was read, and each item the record keeps open. For a duty that moves to a version
whose installs are spent, where no entry of unknown end owes anything, it names the holder, the
version and the failed installs, and
what moves the duty on: a transfer to another name, below the count of the duty's moves, or the deadline that moves it with its due
moment. It refuses a set with a file missing or
changed with that file named, one whose `files` is a link or no directory,
and a record outside a safe pause with the open item and the way on
named, a closing duty, an open duty's action of unknown end that no read behind
it settled and the wait for a next attempt behind a failed one among them. It
starts nothing and changes no file. It speaks of the set alone; with `--trees` it also prints one
line for each instruction under `assignments/` and `runs/<id>/` beside the result that states an
authority version above the set's, and for each attempt's instruction there that is not whole or
is gone from its directory, and refuses an instruction there that is a link, no plain file or
longer than 262,144 bytes, with that file named. [docs/MIGRATION.md](docs/MIGRATION.md) gives the layout,
what a checkpoint carries, each line, and what a safe pause is.

## The resume of a checkpoint

    factory-runtime resume --from checkpoint

`resume` starts the duty of a checkpoint directory on a server that knows no update of its id,
under the next authority version and the original deadlines, and restores no file: the target, the
version stored beside it, the result's path and the files the record names stand where they stood.
A duty paused in its verification, whose latest `apply` in `record.json` reads `completed` while
the duty is open, is exported and read by `next` and is not resumed: leave it to the installation
that holds it. For any other, stop every worker of the installation that the duty leaves first, and
resume one checkpoint once.
`next` and `resume` refuse a checkpoint whose record names as an action's evidence a path that is
not absolute.
The resumed update installs its version at the target ahead of anything else, reads the target,
and goes on as the checkpoint had it. `resume` ends at status 0 once that install returned, also
behind the request's deadline, or
with nothing started where the checkpoint's record is `closed` with no reply open; at status 1 with
one line where it refuses, where the server holds an update of the id, where the target stores a
higher version, since
the checkpoint is then behind, or where it saw the record closed with no result, as the request's
deadline closes it once no install is open and none has returned, and with
one line for each instruction beside the result that states a version above the set's, which a
raise behind the export leaves there, and an earlier duty of the id or an earlier resume can as
well, or for an attempt's instruction there that is not whole or is gone from its directory, as a
carry that ended early leaves it, or with one line for the first of them that `next --trees` refuses;
and at status 3 where 15 seconds for the start and the query, counted behind the connection,
bring no outcome, which `record` settles once a worker
answers. [docs/MIGRATION.md](docs/MIGRATION.md) gives what must finish ahead of a migration, what
the new version fences and what a result says.

## Operating a worker

1. **What to read for a failed update.** The result names the failed stage and, behind an
   application, its effect. For an attempt that failed, the worker that ran it wrote one line on
   its standard error, `factory-runtime: request <id>: <what> failed at attempt <n>: <why>`, with no
   number where the attempt left no directory:
   `lay`, `resolve` and `reply` are the runtime's own writes, numbered by the engine's attempt, and
   `tried no more` marks one that no try cures; `install`, `apply` and `verify` are the scripts',
   numbered by the attempt's directory `runs/<id>/<what>/attempt-<n>` beside the result, whose
   `output.log` holds what the script printed behind one line with the worker's process id and
   working directory and, for `install` and `apply`, one that says up to which directory the
   worker synced ahead of the script ("What a killed process and a loss of power leave").
   A refusal at the target is written as such, `apply at attempt <n> was refused at the target: <why>`,
   and a read that did not pass and states the change absent as `verify at attempt <n> found the
   change absent: <why>`. `<why>` names the `output.log`, the evidence file where the script wrote one
   that reads, a program that cannot start, and a path that the system refused.
   The line's number is not the `number` of the action in `record`, which counts installs,
   applications and reads in one row. An action's `evidence` there, where it has one, is a file in
   its attempt's directory; where it has none, the line's number names the directory.
   A version's install that the target refused fails the update at once. One that failed otherwise is
   tried again, up to 3 attempts, and where none passes the update fails at the request's deadline.
   Both hold unless a further version comes first, and the update fails at the stage then open,
   `assignment` ahead of any application. A duty that `resume` started ends with no result where no
   install of its version returned ("The resume of a checkpoint").
   `record` shows each action's outcome and the reason of each refused answer that
   it lists, the last 3 of each group ("The record"). Part 6
   of the contract names the attempts that write no line and the lines that are lost: read `record`
   and the update's history at the engine there.
2. **A worker's restart.** Stop it by SIGTERM, SIGINT or SIGHUP, sent to its process alone: it polls
   for no new task, reports the scripts it runs and ends at status 0 where that drain completes ("The
   worker and its stop"). Wait for that end ahead of any
   kill: a script's limit is at most 60 seconds, and the worker's syncs, behind it and ahead of
   an install or an application, and its report have no bound. An
   open update waits for the next worker of the namespace, which replays its history: its
   instructions and the answers the server took stand, and a deadline that passed meanwhile takes
   effect in that worker's first task on it. A worker that is killed loses the outcome of the
   scripts it ran, which run on with no bound: the open application ends `unknown`, and no
   application starts behind it ahead of a read of the target. The worker started again runs in
   the directory and with the commands of the worker it takes the place of. Commands that do not start
   in that directory fail each update whose answer counts, inside seconds and for good.
3. **The server's restart.** A worker that waits polls again by itself and needs no restart. An
   application that ends while the server is away is lost to it, as at a kill, where its report comes
   behind the engine's end of the attempt, and a `request` that waits can end at status 3 with the
   outcome not known. `record`, which that line names, ends at status 3 as well until the server
   listens again. A worker stopped while the server is away does not end: its drain waits for the
   server to end its polls, and behind the server's return for as long as a poll stands. Where no
   script ran at the signal, its line there says so: `the worker stops: it runs no command now, takes
   no new task but one that a poll standing at the signal still hands it, and ends once the server has
   ended its polls`; it says nothing of a script that ended whose report the server has not taken,
   nor of a laying or reply that is open then, for which the worker waits as well. A
   kill ends
   it, and loses the outcome of a script that runs, which `ps --ppid <the worker's process id>` shows,
   and of one that ended while the server was away, whose report the worker sends again for about ten
   seconds, its client library's default, and that list does not show; an open laying or reply loses
   that attempt alone, which the engine tries again, a laying inside the deadline that bounds it.
4. **Several workers of one namespace.** Any of them takes any task of any update, so each is
   started with the same two commands, in a directory where they name the same scripts, and with the
   same holders file, and reaches the requests'
   directories at the same paths. So a factory with two kinds of target gives every worker one applier
   and one verifier that each tell the kind, as by the instruction's `target`: a worker started on one
   kind's commands takes the other kind's updates as well. A namespace of its own for each kind keeps
   them apart too, since a worker serves its own namespace alone. An update's lines spread over the
   workers that ran its attempts,
   and the first line of an attempt's `output.log` names the worker's process. The worker's line at
   its start shows both commands whole, so a credential belongs in the worker's environment or in a
   file that a command reads, not among a command's arguments; `<instruction> <evidence>` stands
   there for the two paths that the worker adds to each. Behind them it names the holders file by the
   path that the worker was given, or says that it was given none, so the lines of a namespace's
   workers show one that differs. Where a start would find no program of a command, by its path or,
   where `PATH` is set, by its name, the worker says so
   in a line of its own behind that one, `the worker cannot start the program ...`, and serves on:
   each run of that command fails until the program stands.
5. **Another build.** `factory-runtime --version`, the worker's line at its start and the build id
   at the engine name the build: the version, and behind a `+` the commit where the build was
   given one.
   The commit is given by the variable `FACTORY_RUNTIME_COMMIT` in the environment of its
   `cargo build`, as the script of "The example's run" sets it. A build made with the variable unset
   or empty reads as the version alone in all three places; v0.1.0 has no `--version` and writes no
   line at its start. Nothing that the engine shows tells two builds that read alike apart, so give
   each build that is to run beside another its commit.
   The runtime promises to replay an update's history only on the build that wrote it,
   and the build id keeps no update to one build: the engine hands a task to whichever worker
   polls. So start no request from any client of the namespace, and wait until `updates` lists none
   and the engine shows no open update (item 7). Both lists trail a start, so an empty one is no
   proof: look up each id that was sent, also one whose start the server did not confirm, and go on
   once each has ended. Then stop every worker of the namespace, keep each from being started again,
   and start the other build's once the process of each has ended (item 2); "The order of a move" in
   [docs/UPGRADING.md](docs/UPGRADING.md) gives each step. The namespace's
   allocation stays open across the change, and the other build's workers serve it where that build
   holds one ("The allocation"), but for the two cases that "Two builds in one namespace" there names:
   a workflow run on a queue that they do not poll, as the duties' queue of the earlier name, and a
   workflow run that a turn carried, where that build has no turn. `record` and `export` of an ended
   update replay its history as well: take the ones you need ahead of that stop.

   A worker ends at the first read, by `record` or `export`, of a workflow run that its build cannot
   create, on a queue it polls, once that workflow run's first task has completed: a workflow of a
   type that the build does not hold. On the updates' queue it ends at status 1 with the line
   `the worker stopped: a read reached run <run id>, whose workflow this build cannot create; a worker
   of the build that started that run serves it, and the engine names the run's workflow and type:
   workflow activation processing failed`, and a supervisor that starts it again
   meets the next such read. The engine's list of workflows (item 7) finds that workflow run's workflow
   and its type by the query `RunId="<run id>"`. On the allocation's queue the worker says, with the
   run named the same way, that it serves the allocation no
   longer, and serves its duties on. A `transfer` to such a workflow run does not end the worker: by
   its pinned client library the worker fails that workflow task and polls on, and where no outcome
   comes in 15 seconds the command ends at status 3 with its line that says so. In a run against the
   pinned server it ended with that line, and the server's history held the failed task and its next
   try.

   `record` and `export` of an update whose workflow run started from an input that this build does
   not know end no worker, a payload that the worker's library takes as a reference to its external
   storage aside, which it refuses ahead of the workflow's own code: that workflow run waits with its
   input whole for a worker of the build
   that started it. For a carried record, from which a later build may start one, each ends at
   status 3 with the line that says so
   ([docs/UPGRADING.md](docs/UPGRADING.md), "Two builds that share one queue"). A start that is not one JSON
   payload is no carried record, whatever its first payload holds: `record` and `export` of it end
   at status 1 with the worker's refusal, which says that the input does not read, or, where no record
   came, as by the engine's refusal of the query, at status 3 with `record`'s line, and never with a
   carried record's.
6. **Ending an update.** An update ends by its reply, and no command withdraws it. A deadline settles
   the result, and the update stays open while its reply cannot be written.
   A termination that a client of the server sends ends it at once with no reply. A cancel request is
   taken as the request's deadline: the open stage fails, and the update ends with its reply, or with
   none where a resume took the duty up and no install behind it returned. Neither stops a
   script that runs, so the target can still change behind it. `request` ends at
   status 3, also beside a result of its own id, where its wait sees an end with no reply.
7. **The engine's own view.** An update is the workflow of type `TargetUpdate` whose id is the
   request's, on the task queue `factory-runtime-target-update`; a worker's identity there is
   `<process id>@<host name>`, and its build id is the one above. A namespace's allocation is one more
   workflow, of type `Allocation` under the id `factory-runtime.allocation`, on the queue
   `factory-runtime-allocation`, which the same worker polls; it never ends by itself and is no
   update, so `updates` does not list it. The engine ends an update with
   no reply in four ways: terminated; cancelled, which only a worker of an earlier build does behind
   a cancel request; timed out, the end of an update whose start set a timeout, which `request` sets
   for none; and failed, where its reply's attempts
   failed or the workflow refused the request's file. These names stand outside the contract (its
   part 7).

   The engine alone holds an update's waits, its retries and its recovery. The runtime's one
   command that asks the engine alone is `updates`; for the rest an installation uses its server's own
   tools. On the stack of `./check.sh stack` the engine answers over HTTP two ports above the server's
   address, under `/api/v1/namespaces/<namespace>`, which `...` stands for here:
   - one update with its `status`: `GET .../workflows/<id>`;
   - its history, in pages: `GET .../workflows/<id>/history`, and where an answer holds a
     `nextPageToken`, the same call with that parameter gives the next page;
   - the workflows that run, the allocation among them: `GET .../workflows` with the `query`
     `ExecutionStatus="Running"`; this list trails a start, so look up one update by its id, with the
     first call here; where none runs the answer is `{}`, an object with no member `executions`;
   - the workers that polled one part of the updates' queue, each with its identity, its last poll and
     its build id: `GET .../task-queues/factory-runtime-target-update`, which reads workflow tasks
     alone;
   - on the pinned server, the workers that polled any part of that queue, for either type of task:
     `GET .../task-queues/factory-runtime-target-update?apiMode=DESCRIBE_TASK_QUEUE_MODE_ENHANCED&reportPollers=true&taskQueueTypes=TASK_QUEUE_TYPE_WORKFLOW&taskQueueTypes=TASK_QUEUE_TYPE_ACTIVITY`,
     which lists them under `.versionsInfo[].typesInfo`, where the member `"1"` holds the pollers for
     workflow tasks and the member `"2"` those for activities; seconds behind a worker's clean stop
     the call above can list no poller while this one still lists that worker under both;
   - a termination and a cancel request, which end an update as item 6 has it and each answer `{}`:
     `POST .../workflows/<id>/terminate` and `POST .../workflows/<id>/cancel`;
   - a further namespace, by its name and a retention, as `check.sh` registers `default`:
     `POST /api/v1/namespaces` with
     `{"namespace":"<name>","workflowExecutionRetentionPeriod":"86400s"}`;
   - the namespace's description, which shows the server's key for a worker's stop ("The worker and
     its stop") as the capability `.namespaceInfo.capabilities.workerPollCompleteOnShutdown`:
     `GET /api/v1/namespaces/<namespace>`; the member reads `true` where the server holds the key,
     and where it holds none the member is absent, among the capabilities that read `true`, and does
     not read `false`.

   An update that ended by its reply reads `WORKFLOW_EXECUTION_STATUS_COMPLETED` whatever its result
   says, and an open one `WORKFLOW_EXECUTION_STATUS_RUNNING`.
8. **An update that stopped.** An update that began under a build ahead of the change of issue 236
   can stop for good: each later workflow task of it fails, the engine tries it again without end,
   and the update stays running past both of its deadlines. A worker of this build meets such an
   update only where a build with the present names (item 7) started it: a build of `main` behind the
   change of the engine's names and ahead of that of issue 236. An update that a build with the
   earlier names started, v0.1.0 among them, can stop the same way under its own build's workers, and
   no command of this build lists it or reads its record, since `updates` and this build's workers
   look under the present names alone. An update that began under this build does not stop so under
   its workers ([docs/UPGRADING.md](docs/UPGRADING.md)).
   - **How it shows.** `updates` lists it with a `task` whose `taken` is true and whose `at` moves on
     at each of the engine's tries, so it reads as a task in a worker's hands. `request` ends at
     status 3, `answer` ends at status 3 with the line that no completed workflow task behind it was
     read, and a `transfer` may have ended at status 0 with its line that the duty moves.
     `record` ends at status 3 with the engine's words `Workflow Task in failed state`, or at some
     tries with the line that no worker gave the record in 15 seconds; the end of either line, which
     names a running worker, does not help here, since a worker runs. The worker's log can hold lines
     of the update's last commands; it holds no line of the stop. For an update of the earlier names
     the same signs are read with that build's own commands and at the engine, but that its `answer`
     ends at status 0, since the server took the answer; v0.1.0 has no `updates`, its `request` waits with no limit, and its `record` ends at status 1.
   - **Where to read it.** The update's history at the engine holds the failed workflow tasks, each
     with `[TMPRL1100] Nondeterminism error`. The engine's own command-line tool reads it, which the
     local stack does not bring, and so does the engine's HTTP interface, which that stack serves two
     ports above the server's: `GET /api/v1/namespaces/<namespace>/workflows/<id>/history`, a long one
     in pages. The first completed workflow task there says which rule the update keeps: its
     `sdkMetadata.coreUsedFlags` holds 5 where each task is replayed at its own time, and an update
     whose list lacks 5 can stop.
   - **What to do.** First rule out an update that a worker of another build took: its tasks fail
     alike, and it has a way back, a worker of the build that started or moved it
     ([docs/UPGRADING.md](docs/UPGRADING.md), "Two builds in one namespace"). One that still fails
     under that build has stopped: **terminate it** (item 6), which ends it with no result; `record`
     gives no record of it behind that either. Then read the target, where what its commands did
     stands, and have the caller send the change anew under a new `id`. The ended update still holds
     its result's path, so the new request names another `result`, or waits for the removal that
     `request`'s line names.
   - **The engine's own reset** has no command in the runtime, and the project promises no outcome of
     one. Its point would be the completion of the workflow task that stands right ahead of the
     transfer's own task; a reset to the transfer's own task stops again. What it gives depends on
     the hour. Ahead of both deadlines the new workflow run took the transfer again and went on.
     Past the request's deadline it reads that deadline first and ends the update `failed`: an
     answer that had counted reads `refused` in the new record; a command that was open at that
     point runs
     again at the target, where the example's stored version refuses it; and a transfer that is
     applied again is left with no outcome, so the same `transfer` again ends at status 3. At either
     hour a `request` that still waits ends at status 3, and an action behind that point stays done
     at the target, while the new workflow run's record does not hold it.
9. **A server that lasts.** `./check.sh stack` keeps its stack for one run. For a server that lasts
   on one host, `stack/keep.sh` makes one directory with the pinned server, a PostgreSQL cluster of
   its own that syncs its writes, a password file and the ports, all on the loopback address:

   ```sh
   stack/keep.sh init "$HOME/runtime-server" 7230   # once
   stack/keep.sh postgres "$HOME/runtime-server"    # a service: runs in the foreground
   stack/keep.sh server "$HOME/runtime-server"      # a service: waits for the database
   stack/keep.sh namespace "$HOME/runtime-server" decisions
   stack/keep.sh env "$HOME/runtime-server" decisions   # the variables of the runtime's commands
   stack/keep.sh dump "$HOME/runtime-server" "$HOME/runtime-server.sql.gz"
   ```

   Run `postgres`, `server` and the worker as three services that the host starts at its boot and
   starts again when they end, with SIGINT as the stop signal of `postgres`. The worker ends at
   status 1 while the server does not answer yet, so give its service a pause of 2 seconds ahead of
   each new start and no limit on their count. Under systemd that is `RestartSec=2` and
   `StartLimitIntervalSec=0`. The server asks no login, so each user of the host reaches it
   (docs/TRUST.md).

   Take a dump each hour and keep a copy on another disk: this server has one database and no second
   host. A dump goes into a new directory, ahead of its server's first start:

   ```sh
   stack/keep.sh init "$HOME/runtime-server-2" 7230
   stack/keep.sh postgres "$HOME/runtime-server-2"    # the service, started
   stack/keep.sh load "$HOME/runtime-server-2" "$HOME/runtime-server.sql.gz"
   stack/keep.sh server "$HOME/runtime-server-2"      # the service, started behind the load
   ```

   What the server brings back is the hour of the dump. An update that was open then goes on. One
   that ended behind the dump is open again, and its holder is asked once more, while the result file
   stays as it is. One that started behind the dump is lost, and its `request` sent again is refused
   until its files under `holds` and `assignments` are taken away. The dump holds no file of an
   update, so the results' directories and the target need a backup of their own.
10. **Why a duty passed to its successor.** A duty passes at its deadline or by a `transfer`.
    - **That it passed.** Beside a result that reads `completed` and whose `answered_by` is
      another name than the request's `owner`, `request` writes one line more on its standard
      error, at the end of its wait and, ahead of its refusal, where a later `request` of the
      file finds the result:
      ``factory-runtime: request <id>: <name>'s answer counted, and the request's owner is
      <owner>, so the duty moved on; `factory-runtime record --request <id> --out -` shows each
      version with its cause``. `grep -c 'so the duty moved on; '` over the standard error of
      many requests counts those lines, one for each `request` that met such a result, a later
      `request` of the same file among them; the usage's text holds no such words. Given
      several files, `grep -c` prints one count a file, and
      `cat <files> | grep -c 'so the duty moved on; '` prints the one sum of them. The line
      marks a completed result whose last counted answer is another name's than the owner's, as
      the request's file names the owner at that call, and is no list of every move: a failed
      result gets none, nor does a request that names no `owner`, nor a duty that moved and
      whose result names the owner all the same (part 3 of the contract says whose name
      `answered_by` holds). `versions` of `record` shows each move, for as long as the
      namespace's retention keeps the update ("The record"). In the files, the instruction of
      the version's holder stands at `assignments/<holder>/<id>.md` once it is laid, and the
      former holder's file, where one was laid, becomes a notice that opens
      `# Assignment moved on`. So `grep -lx '# Assignment moved on' assignments/*/*.md`, in the
      directory of the results, lists one file for each holder that a duty left and whose
      notice stands, of an open update, a completed one and a failed one alike: it names the
      passed duties that the line of `request` leaves out, those still open and those that
      failed.
    - **Why.** `factory-runtime record --request <id> --out -` lists the versions under
      `versions`, less the oldest where `left_out` counts some. Each version behind the first
      reads its `cause`, `deadline` for a duty that fell due and `transfer` for one that was
      handed on, and its `at`, when the record took it. Under `answers`, an answer of the former
      holder that a task read behind that moment has the `verdict` `refused` and a `reason`,
      which read `the duty is <successor>'s` behind a deadline's handoff and ahead of the
      successor's answer; a reason's words stand outside the contract.
    - **A holder that answered late, or an answer in time that a task read late.** This reading
      holds for the version whose `cause` is `deadline`, `versions[1]` where no transfer came
      ahead of it, and for an answer of the holder that it took the duty from. The record reads
      alike for both: an answer's `at` is the time of the task that read it, behind the deadline
      in each. The duty fell due at `accepted_at` plus the request's `duty_deadline_seconds`,
      and that version's `at` less that moment is how late the task that handed the duty on
      came. The moment at which the server took an answer stands in the update's history (item
      7, `GET .../workflows/<id>/history`, page by page): it is the `eventTime` of the event
      whose `eventType` is `EVENT_TYPE_WORKFLOW_EXECUTION_SIGNALED` and whose
      `workflowExecutionSignaledEventAttributes` hold the `signalName` `answer` and an `input`
      with the name in its first item, as `[{"name":"ada"}]`; each answer in a name is one such
      event. An `eventTime` behind the due moment is a holder that answered late. One ahead of
      it, on an answer that reads `refused` at or behind that version's `at`, is an answer in
      time that the worker read late: its task came late, as where the worker was stopped, since
      a deadline that passed meanwhile takes effect in the next worker's first task on the
      update (item 2), or where its rooms were full, since the tasks of other updates then wait
      on the server for a free room ("The record"). `accepted_at` holds no fraction of a
      millisecond, so an `eventTime` inside the due moment's own millisecond tells neither. The
      event's names are the engine's and stand outside the contract, as item 7 says of its own.
      With the update's id in `id` and the engine's HTTP address of item 7 in `http`, which on
      the stack of `./check.sh stack` with its default ports is
      `http://127.0.0.1:17233/api/v1/namespaces/default`, these lines print the moment of the
      handoff and the moment at which the server took each answer, in milliseconds behind the
      due moment, a number below 0 for a moment ahead of it. They read a history's first page,
      by `jq`, `curl` and GNU `date`, with a worker that runs, and need no request file, since
      the record holds the request's text:

      ```sh
      ms() { date -u -d "$1" +%s%3N; }
      record=$(factory-runtime record --request "$id" --out -)
      due=$(( $(ms "$(printf %s "$record" | jq -r .accepted_at)") + 1000 * $(printf %s "$record" |
        jq -r '.request.text | fromjson | .duty_deadline_seconds') ))
      printf %s "$record" | jq -r '.versions[] | select(.cause == "deadline") | .at + " " + .holder' |
        while read -r at name; do echo "handed to $name: $(( $(ms "$at") - due ))"; done
      curl -sSf "$http/workflows/$id/history" | jq -r '.history.events[]
        | select(.eventType == "EVENT_TYPE_WORKFLOW_EXECUTION_SIGNALED")
        | select(.workflowExecutionSignaledEventAttributes.signalName == "answer")
        | .eventTime + " " + .workflowExecutionSignaledEventAttributes.input[0].name' |
        while read -r at name; do echo "answer of $name taken: $(( $(ms "$at") - due ))"; done
      ```

      How long an answer waited for a worker stands in that history as well. In two runs with
      the worker stopped across the due moment, the task that read the answer was the one whose
      `EVENT_TYPE_WORKFLOW_TASK_STARTED` stood first behind the answer's event, and by its
      `scheduledEventId` that event named the task's `EVENT_TYPE_WORKFLOW_TASK_SCHEDULED`:
      right behind the answer's event in one run, and ahead of it in the other, where a task
      already waited for a worker. In both the task was scheduled ahead of the due moment and
      started behind it, once the next worker ran: from the later of the answer and the
      schedule to that start is how long the answer waited for a worker.
    - **What the runtime does not give.** No command lists the updates that have ended: `updates`
      lists the open ones alone, so which ended updates passed is read from the lines of their
      requests, or by a `record` of each id inside the namespace's retention. The engine lists
      them inside that retention (item 7): `GET .../workflows` with the `query`
      `WorkflowType="TargetUpdate" AND ExecutionStatus!="Running" AND ExecutionStatus!="Paused"`
      gives each ended update's id as `.executions[].execution.workflowId`, with its
      `closeTime`, a list of many in pages as a history is, which trails an end as item 7's
      list trails a start. Its `status` reads alike for an update that ended by its reply
      whatever the result says (item 7): the `result` of its `record`, or the result's file,
      says how it ended, and `versions` whether its duty passed. With `http` as above and a
      worker that runs, which returns the record of an ended update as well, these lines print
      one line for each ended update of the list's first page, with its id, its end, its
      outcome, its failed stage, its `answered_by` and each move of its duty; an update whose
      record does not come has no line, and `record` names it on standard error:

      ```sh
      curl -sSf -G "$http/workflows" --data-urlencode 'query=WorkflowType="TargetUpdate"
        AND ExecutionStatus!="Running" AND ExecutionStatus!="Paused"' |
        jq -r '.executions[]? | .execution.workflowId + " " + .closeTime' |
        while read -r id closed; do
          factory-runtime record --request "$id" --out - |
            jq -r --arg id "$id" --arg closed "$closed" '[$id, $closed,
              .result.outcome // "no result", .result.failed_stage // "-",
              .result.answered_by // "-", ([.versions[]?
              | select(.cause == "deadline" or .cause == "transfer")
              | .cause + " to " + .holder] | join(", "))] | @tsv'
        done
      ```

      Of an update whose first `request` is gone and whose result stands at its path, a later
      `request` of the same file says how it ended, from that file and at status 3, behind the
      line above where the duty moved on: `the result of request <id>, which completed`, or
      `which failed at <stage>`.
      No line of the worker tells a handoff: of an update it writes a line for a failed attempt
      alone (item 1).

## The allocation

    factory-runtime allocate --file limits.json --expect 0
    factory-runtime allocation --out allocation.json

A namespace holds one allocation: the limits a factory requested, under a version, beside the
namespace's open duties. It is the state of one workflow of the engine, on a task queue of its
own, and the first change starts it: neither the worker nor `request` starts one. A `worker` of
this build or a later one serves it beside the duties, as one process with one stop; a worker of a
build that holds no allocation, as the release v0.1.0's, takes no task of it and serves its duties
on, so with such workers alone `allocate` ends at 3 and `allocation` at 1. Where a worker's part
for the allocation alone fails, the worker says so on its standard error and serves its duties on.
Where its part for the duties fails, it stops the other and ends at status 1 with one line.
An allocation that an unreleased build started on the duties' queue of the earlier name is served by
no worker of this build. It moves to its own queue once every caller of `allocate` and `allocation`,
of any build, has stopped and its calls and retries have ended, and each change that was formed
against the earlier allocation is discarded, whatever its end and also where it expects 0, since the
new allocation counts its versions from 1 again and takes a change whose `--expect` matches. The
workflow run is then deleted, which loses its record, and the next first change of this build or a
later one follows.
The limits' file is the one part 10 of [docs/contract/v0.md](docs/contract/v0.md) states.

`allocate` reads the file by the limits' reader ahead of any call, as a request is read, and a
file the reader refuses ends it at status 1 with the reader's words and no connection. It then
reads the allocation, sends the file's path and text as a change where it stands at the version
`--expect` names, none being version 0, whose change starts it, and reads it again, all inside 15
seconds; so a repeat, a refused change and one with no first read add no signal to the
allocation's history. The allocation takes a change that expects its standing version at
the next version with the file's limits, and any other change changes nothing; a change moves no
duty. `allocate` ends:

- at 0, printing `allocation: version <v>`, where the allocation stands at n+1 with limits equal
  to the file's, whichever caller set them, so the same command again returns the version it
  set;
- at 3, no outcome, with a line that names the cause:
  - `no outcome in 15s; allocation says whether a worker answers, and the same command again
    settles it once one does`, where the 15 seconds were spent, as with no worker;
  - `the change has no outcome: <cause>; the same command again or allocation settles it`, where
    it ended ahead of them: no connection came, with the connection's own cause, the address and
    that the commands need a server at the address `TEMPORAL_ADDRESS` names; the call that sent
    the change failed, or ahead of it the question for the namespace, and then nothing was sent; or
    the engine gave no read-out, ahead of a change it then did not get or behind one, as for a read
    it refused as busy beside another that waits for the same task, or as not ready, as while the
    allocation's task keeps failing, or for a paused allocation;
- at 1, with `expected version <n>, the allocation stands at version <v>`, otherwise, also at
  n+1 with other limits, and with `the allocation of this namespace has ended` where it has
  ended. No allocation reads as version 0. Where the server holds no namespace of the name that
  `TEMPORAL_NAMESPACE` holds, it ends at 1 as well, with a line that says so and names the
  variable, and nothing was sent; so it does with an unset or empty `TEMPORAL_ADDRESS` or
  `TEMPORAL_NAMESPACE`, or an address that is no `host:port`. The engine's limit of signals,
  below, ends it at 1 too, with a line that says that the change was not taken and what makes
  room for it, where a worker answers the read ahead of the change and the workflow run holds its
  10,000 signals already; where no task of the allocation completes, `allocate` ends at 3 at that
  read.

The first change comes ahead of the requests it is to count. A repeat of `allocate`, or
`allocation`, settles a change only while no further change was accepted behind it: the
allocation keeps each version's number and moment and no earlier limits, so a change whose end is
read behind a further accepted one reads refused though it stood. A rollback is a further change,
at a higher version.

`allocation` writes the allocation's read-out whole at the file `--out` names, as `record` writes
a duty's record, and ends at status 0 once the file stands; a new file is its owner's alone, 600
less the umask's bits. `--out` names a file of the caller's own: the command reads no hold and no
request, so a caller names no path that a request's result or the runtime's directories use.
Where no allocation stands, where it has ended, where the engine gives no read-out, where no
worker answers within 15 seconds, where no connection comes and where the server holds no
namespace of that name or the question for it fails, it ends at status 1 with one line of its
own and writes nothing, so it ends above 0 ahead of the first change. The read-out is one JSON
object of `version` 0; a field that holds nothing is left out, and a moment is RFC 3339 in UTC to
the millisecond, the time of the task that took it:

- `allocation_version`: the standing version, 0 ahead of the first change.
- `versions`: each version's number with the moment the allocation took it.
- `requested`: the standing limits, the resolved `instructions` and each key's entry.
- `actual`: for each key, a scope with a responsibility, that has an open duty that told the
  allocation, each holder's open duties counted as `active`, `queued`, `idle` and `blocked`:
  an action on the target is open; the runtime's own step toward the holder is owed; the
  holder's answer is awaited; or timers alone are open. A key's leads stand beside them by
  state, and `waiting` where the key has limits.
- `leads`, `instructions`, `answers` and `open`: the leads on record, a holder that a duty names
  among them, and what the allocation's rule names under the standing limits, its asks and moves
  among it. The read-out states those and nothing carries them out yet: no lead is asked, no duty
  is moved and no lead retires.

A request with `"tell": "allocation"` says that its duty tells the allocation of its namespace.
The duty then sends its summary, who holds it, under which version and in which of the four
states, in each task that changes it, the last in the task that fixes the result; the field takes
no other value, and a duty whose request lacks it tells nothing and is not counted. The duty waits
on nothing for it: its deadlines, its transitions and its result are those of the same request
without the field, but for its lower count of moves, also where no allocation stands, where the
allocation has ended and where the
engine refuses the tell, and the only trace is the signal in the duty's own history with the task
that its outcome brings, for which a resumed duty that ends with no reply waits ahead of its close.
Both count toward the server's limits of that history, 51,200 events and
50 MiB, and a tell on its way toward the 2,000 signals that one workflow may have undelivered; a
duty tells once a changed summary, four times in a course of one answer. A tell starts
no allocation, grants nothing and authorizes nothing, so the first change comes ahead of the
requests it is to count: a duty that told no allocation is counted from its next change of its
summary on.

The read-out needs one polling worker and no holder: `allocation` reads the counts out while a
holder is stopped and answers nothing, and that holder's duties read `idle` in it until their own
deadlines hand them on. A read-out shows what the tells that reached the allocation said; it waits
for none on its way. A summary leaves the record with its duty's last tell, and at the request's
deadline at the latest, at the first task behind it that brings the allocation a change or a tell.

The allocation never ends by itself. Where its history reaches 4,096 events or 4 MiB, the pinned
server's figures for the suggestion of a new history, the turn of the allocation's history starts
one at its next task that brings a change or a tell, under the same id and with the record whole,
and a read-out behind the turn equals the one ahead of it. The worker keeps no workflow run between
tasks, so each task and each read replays the workflow run's whole history. The rule's evaluation
there costs, for most tasks, the few keys that the task reached: by an event, by a duty's
`closes_by` or a span's end that fell due, or by what the last evaluation changed. It costs every
key with a duty or a lead at the
first task of a workflow run that a turn carried, at a taken change of the limits and at a task
earlier than the last one; and a turn writes the whole record.
An allocation of long names meets the read-out's cap, below, while its replays end in time. A task
whose replay passes the engine's 10 seconds completes late, at a later attempt; until then
`allocate` ends at 3 and `allocation` at 1. That attempt reads the signals that wait by then, and it
turns the history where the engine suggests a new one at that attempt and the record, as the signals
leave it, fits the bound below; no turn is owed from an earlier attempt. The engine's own setting of
the suggestion for a namespace, `limit.historyCount.suggestContinueAsNew`, gives a shorter workflow
run: it counts a history's events and not its tasks, and it trades shorter replays for more turns,
each of
which carries the whole record, with no promised time of a read-out. The
server's limit of 10,000 signals of one history is met where that many arrive and the history does
not turn: with no task of the allocation completed between them, where the next completed task
reads every signal that waits and turns; with a record too large to turn, where no task makes
room; and in a workflow run that an earlier build with no turn filled, which no further signal, and
so no task, reaches. A further tell then fails in its duty's history, and a change is not taken:
`allocate` sends none and ends at 3 in the first case, and at 1 with its line in the other two,
where a worker answers its read. A record of more
than 2,000,000 bytes in the form a turn carries, near 5,000 open duties of 350 bytes each, does not
turn, since the server ends a history whose turn carries more than 2 MiB. And the server ends a
history above 50 MiB, as its source reads and no check runs, so where no task of the allocation
completes, as with no worker of it or with one whose tasks fail, the signals that go on arriving
can end it. No worker brings such an allocation back, and its record is gone with it: it is one
ended from outside, below.

The read-out grows by one entry of `versions` with each accepted change, and one of more than
1,048,576 bytes as a JSON string is refused, as a duty's record is, so `allocation` then ends at 1
and `allocate` at 3. By the read-out's form an entry takes 82 bytes and one for each digit of its
number behind the first: with the two keys of
[two-keys.json](docs/contract/v0/limits/accepted/two-keys.json) and no duty the read-out passes
that cap at the 12,316th accepted change, and with a limits' file of 196,608 bytes, the largest
that `allocate` takes, between the 7,848th, where the file holds as many keys as fit, and the
10,034th, where it holds one.

Two limits stand here. Both commands read the whole read-out, so one above that cap stops both,
whatever brought it there, and no retry reads the allocation while the read-out stands above the
cap. And a duty's `scope` and `responsibility` have no bound of
their own, only the 196,608 bytes of a request's file. A duty that names a holder, alone in its
key, puts both into the read-out twice, in `actual` and in `leads`, and into the form that a turn
carries twice, in its summary and in its lead. So three such duties of three keys, each with
174,763 bytes of the two together, pass the cap, and six with 166,667 bytes pass the 2,000,000
bytes above which the history does not turn.

A worker of a build that has no turn cannot serve an allocation whose history turned: its tasks
fail, or reach no worker of a build that polls the duties' queue alone, `allocate` and
`allocation` give no value, and the record waits, inside the server's 50 MiB,
for a worker of a build with the turn. A build that does not know `tell`, the release v0.1.0 among
them, refuses a request that holds it, and so does its worker: where that worker takes such a
duty's first task it fails the update for good, and one that takes an activity of it can fail it;
any later task alone fails and waits for a worker that knows the field. So start a request with
`tell` once no worker of such a build polls the namespace, and go back to such a build once every
duty with the field has ended, its reply written.

An allocation ended from outside, as by a termination, refuses each
change and its read-out with the line of an ended allocation while the engine keeps the ended
workflow run, as long as the namespace's retention. Behind that, a first change starts a new
allocation with an empty record, which the engine's source shows and no check runs, with three
limits: the
version starts again at 1; the leads' numbers start again at 1, so the factory gives a new
`instructions` directory and ends the earlier leads' sessions itself; and no duty accepted earlier
is counted until its summary next changes. The factory sends that first change only once every
caller of `allocate` and `allocation`, of any build, has stopped and its calls and retries have
ended, and each change that was formed against the earlier allocation is discarded, whatever its end
and also where it expects 0, since the new allocation counts its versions from 1 again and takes a
change whose `--expect` matches. The callers stop ahead of the end of the namespace's retention,
from which the id is free and a waiting change that expects 0 would itself start the new allocation,
and they stay stopped until the factory's first change stands at version 1.

Neither command prints the allocation's id in the engine, the namespace or a task queue's name,
and the read-out holds none of them. The namespace is the one `TEMPORAL_NAMESPACE` names, and it
stands ahead of the first change: no command creates one. The directories a limits' file names are
trusted as [docs/TRUST.md](docs/TRUST.md) states for those a request names, and no command admits a request
or a change from another party. Who may call `allocate` is the factory's.

## What the runtime owns

- Durable execution.
- Routing: a request is addressed by scope and responsibility and keeps a stable ID across handoffs.
- Deadlines, handoffs and recovery: one authoritative record for each duty and one owner for each retry.
- A local process runner.
- Compatibility tests and migration tools.

## What the factory owns

The factory owns plans, priorities, budgets, permissions, staffing policy and success criteria. A
small adapter, pinned to a runtime release, connects a factory to the runtime. It stands under
`adapter/`, and [adapter/README.md](adapter/README.md) states it.

## Design

- Rust, self-hosted Temporal and standard PostgreSQL: one production backend, one scheduler and one
  workflow database.
- Temporal handles durable waits, retries and recovery. Agent calls and external actions run outside
  replayed workflow code. Workflows upgrade independently.
- The interface is a command and plain files. Request and result formats carry versions. Instructions
  and evidence are Markdown.
- Engine IDs, cloud services, terminal sessions and agent-specific formats stay behind adapters.
- Delivery of a message alone completes no duty.
- At a safe pause the runtime exports a portable checkpoint: the request, the target revision, the
  owner and the authority version, the successor, the original deadlines, and the outstanding actions,
  callbacks, retries, results and evidence. A reader finds the next safe action in the checkpoint
  without Temporal, and a fresh installation resumes from it with no prior engine history.
- One lead serves quiet work. Independent work is redistributed ahead of the start of further leads,
  and behind a span of spare capacity each lead that the runtime asked for and spare names retires
  once no duty and no unsettled move names it, an empty one ahead of one whose duties still move or
  end; a lead's own duties transfer, or end where they stand, ahead of that lead's retirement.
- Mandatory infrastructure carries OSI-approved licenses. Each release documents its pinned versions
  and their licenses.

## Limits

Each limit of this release stands where its value is stated; this index names that place and
states no value.

- The bytes of a request file and of a request's `id`: part 2 of
  [docs/contract/v0.md](docs/contract/v0.md), its first paragraph and its table.
- The bytes of a request's `owner` and `successor`: part 2, the same table.
- The seconds of the two deadlines: part 2, the table's `duty_deadline_seconds` and
  `deadline_seconds`.
- The bytes of a verifier's item `- revision: ` or `- found: `: part 4, the verifier's
  instruction.
- A command's seconds, the bytes of its output, its heartbeat, the attempts of an install, an
  application and a read of the verifier and
  the time between two of one kind, and the seconds and the spacing of the tries of a laying, a
  reply and a resolution, which have no count: part 5, "The time and the attempts".
- The bound of the close's install and read: part 5, "The close".
- The bytes of a holders file: "The address and the holders file" above.
- How many activities a worker runs at once: part 5, "How many at once".
- How many workflow runs a worker serves at once: "The worker and its stop" above.
- The seconds of one dial of the server: part 6, "The two environment variables".
- A workflow task's timeout behind a worker's stop: part 6, "`worker`", and "The worker and its
  stop" above.
- The bytes of a result that `request` reads at the result's path: part 6, "`request`".
- The seconds that `request` waits for its update: part 6, "`request`".
- A limits' file's `spare_seconds`: part 10.
- The events and the signals of the allocation's history, the bytes of its record at a turn and
  of its read-out, and the call timeout of its two commands: "The allocation" above, which part 7
  puts outside the contract.
- The seconds of each call of `updates` and how many updates it asks about at once: part 7.
- The call timeout of `transfer` and the count of transfers of one duty: part 6, "`transfer`",
  and "The authority version and the transfer" above.
- The two waits of `answer`: part 6, "`answer`", and "The authority version and the transfer" above.
- The call timeout of `record`: part 6, "`record`", and "The record" above.
- The bytes of the record's read-out: part 11, part 6, "`record`", and "The record" above.
- The platforms: "Checks" below and [docs/VERSIONS.md](docs/VERSIONS.md).
- The ports of the local stack and the characters of its scratch directory's path: "Checks"
  below.

On a server older than the pinned one, the end of a laying or of a resolution at its bound can
reach the record as a failure and not as the bound's timer.

## Checks

One command runs the checks and the tests on a local stack, from the top directory:

    ./check.sh

It runs the three plain checks, holds the tree's pins to [docs/VERSIONS.md](docs/VERSIONS.md),
builds the head's base commit beside the head, replays the walks of the two builds under each
other, starts the pinned Temporal server on a
PostgreSQL cluster of its own, runs every test marked `#[ignore]` on them, among them the case
that carries an update across the two builds both ways and the two schedules of the two
transitions ([docs/VERIFICATION.md](docs/VERIFICATION.md), "Replay across two builds" and "The
two transitions"), and then, in a step of its own, the one case
that stops and starts that cluster, and stops and removes what it started. Every
listener binds the loopback address. What the runtime trusts on its host stands in
[docs/TRUST.md](docs/TRUST.md). It ends at status 0 where every step passed, and above status 0
with the failed step named. Where a process of a step's job stands behind the stop's KILL, it
names the job, keeps its scratch and tests' directories and ends above 0; a process that has
ended, which no signal reaches, counts as stopped. With the pins and ahead of the three checks
and of every build, it checks the toolchain's version, the programs of the last three of the
prerequisites below, the PostgreSQL major and `btree_gin`, and that its ports are free, so a
missing one or a taken port is named first. With the word `stack` it runs none of the three
plain checks, no earlier build and no test, and serves the stack of the example above until a
HUP, an INT or a TERM, whichever way it was started; started with `&` from a script it takes no
INT, so such a script stops it with a TERM. The three plain checks run alone with no stack:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo test --workspace --all-features --locked

Hosted CI runs all of this on Linux arm64 for a commit of `main`, and a second time on amd64
(`.github/workflows/checks.yml`). Of several commits of `main` that wait, the newest gets the run. A pull
request gets the one job `checks`, on arm64, which leaves none of them out. Both jobs build the package
`factory-runtime` unoptimized, except for the walks. The three checks and `./check.sh cases`
are together what `./check.sh` runs: with the one word `cases` the command passes over the three plain
checks and does the rest. `.github/merge.sh NUMBER` merges a pull request where `checks` and every other
check on its exact head are green at that moment, and refuses any other.

A new version of a crate waits seven days from its publication (`.github/crate-age.sh`), and
`Cargo.lock` is held to the RustSec advisories twice a day and at each change of it
(`.github/advisories.sh`).

Among the plain tests, the walk of the update's two functions holds the model of the two
transitions at every delivery, with its counts ("The two transitions" in
[docs/VERIFICATION.md](docs/VERIFICATION.md)).

The project holds no Python: `cargo test` fails on a Python file and on a line that calls the
interpreter (`tests/no_python.rs`). In a checkout it reads the files that git lists, and it runs
the commit hook on a scratch repository, so it needs `git`. Enable the commit hook once in a clone:

    git config core.hooksPath hooks

Among its tests, `cargo test` runs `check.sh` itself on stand-ins of `cargo`, of `git`, save in
the one case of a caller's git configuration, of
`flock`, of `rustc`, of the PostgreSQL programs, of `strace` and of the server. For these it
needs the programs of the last two of the prerequisites below, `mkfifo` and `setpriv`
(util-linux), and neither PostgreSQL, Temporal nor `strace`. One case of `tests/processes.rs`,
`an_entry_the_runner_did_not_make_stands_behind_its_refused_making`, needs a kernel that gives
directory notification (`CONFIG_DNOTIFY`, with `fs.dir-notify-enable` at 1, as Linux sets it);
where the kernel refuses it, the case fails and says so.

`./check.sh` runs the commands of "First outcome" as its whole-run case, beside cases of:

- a stopped lead;
- a reported success over an unchanged target;
- no answer at all;
- a failed application;
- a request that waits for its worker;
- a worker that starts behind the request's deadline;
- a linked `assignments` directory;
- a worker stopped over an open application;
- a worker killed over the owner's laying, the successor's and the reply, a second worker beside
  it;
- a read of the verifier whose look-up of its paths, and one whose thread's start, takes past two
  seconds, each open past its heartbeat timeout;
- a laying that ends inside a second, with no heartbeat, one that takes past two seconds, with a
  heartbeat inside each second behind its first, and a worker killed ahead of its laying's first
  heartbeat;
- a request file that the reader refuses, which fails the update ahead of every activity;
- a result named as the runtime's directory `runs`, which the activities refuse;
- an answer that waits with the start;
- the record read out at three moments;
- a read of it under way behind a killed worker, across an answer and across the duty's timer;
- eight such reads across an answer;
- ten readers of a long update in a loop beside the shipped example, none of whose tasks times
  out, and three such readers, beside which it completes as well;
- directories that the file system closes for some seconds or to a deadline;
- entries that stand at a publication's name;
- a `request` that ends over an open update;
- a second request on the result's path of an open one;
- two requests on one path at one moment;
- an update that another request's hold excludes, whose handoff still installs its version;
- holds that an ended update or an unknown id left;
- a checkpoint exported at each safe pause and refused over the running application;
- an update's workflow run that a later build started from a carried record, asked for by `record`,
  `export` and `transfer` beside an update that goes on;
- `updates` over fifty open updates, which it lists, and six ended ones and the namespace's
  allocation, which it leaves out, with a worker and with every worker killed;
- the engine's own view by each call that item 7 of "Operating a worker" names; a plain test holds
  that item's calls, and each word of it that the case sends or reads, to the ones this case runs;
- two duties that passed to their successor, read by the words of item 10 of "Operating a
  worker": one whose holder answered late, and one whose answer the server took in time and a
  stopped worker's next task read late; a plain test holds that item's line, call and words to
  the ones this case reads by;
- the lines that this README gives an operator of many updates, each cut from it and run as
  written by one of five cases, on two updates answered in time, one that passed while its
  worker was away, one that passed and failed and one open behind a transfer: the former
  holders' notices, the handoff and each answer against the due moment, who is asked for each
  open update, by the record and with no worker by the laid files, and how each ended one ended.

The cases of the authority version:

- two competing transfers;
- one answer delivered twice;
- a worker killed and started again behind the duty's deadline;
- one workflow task that holds a transfer with an answer and timers in four ways;
- a transfer in one task with an application's end;
- a transfer behind the handoff;
- a transfer that no worker takes within its call timeout;
- a message that is no answer of the present form;
- a failed laying in the task of the duty's timer;
- a transfer over a laying that waits for its next try and over one in flight, and the duty's
  deadline behind the latter;
- a former holder's late application, which the target refuses behind a transfer;
- an install that fails at each attempt, which fails the update at the request's deadline.

The case of the stopped lead also runs the shipped applier under the former version behind the
handoff, which the target refuses.

The cases of the uncertain effect:

- a reply that comes late behind a missed heartbeat;
- a worker killed behind the effect and ahead of its acknowledgement;
- the request's deadline over an applier that writes behind it;
- an application that runs past the heartbeat timeout;
- a failed application over a target that marks no line, whose reads state no finding or find the
  change once;
- a transfer taken while the verifier runs.

The case of the moves: a duty moved to its count, one move more refused, and the reply behind it.

The cases of a cancel request:

- over an open assignment;
- over a running application, which the target then refuses;
- ahead of the worker's first task;
- over the duty's deadline with no worker, with an answer or a transfer behind it;
- over the request's deadline with no worker and an application open, with an answer behind it;
- over the open install of a resume, at whose return the duty closes.

The cases of the address:

- a request with no pair, resolved from a holders file and scanned for the engine's names;
- a pair that the file contradicts;
- an address that the file lacks.

The cases of the stop:

- a hangup over an open application;
- an applier whose leader a signal ends while its child works;
- an activity task in the worker's hands at the stop.

Each case runs in namespaces of its own, and the cases run side by side.

One more case runs the script above as its text stands, but for the line that names the server
and the namespace: its first run completes the example, a second run of the same id ends at
status 1 where `request` ends first, a rerun in the same namespace under another id in the
script's line `id=` completes and leaves the tree's example as shipped, a run whose worker the
case ends behind the assignment ends above status 0, a run that the case sends a TERM behind the
assignment ends at status 1, and a
run whose worker ends ahead of the assignment ends above status 0; behind each run the worker
and `request` have ended. That case's tree is no repository: there the script's `git` prints its
refusal on the standard error, `FACTORY_RUNTIME_COMMIT` is empty, and the script goes on, since the
line that sets the variable does not end it. The case holds that the script's `cargo build` is given
the variable exported and empty. The case's `cargo` builds nothing; by the code, the
function `version` of `src/main.rs`, a build made with that variable empty names its version alone.
One case more runs alone behind them, since it stops the stack's
database once a made applier has started and starts it again 18 seconds later, a working value,
while the applier changes the target and ends: the target is read, and the update completes
with the change once. It shows one outage of the database at one moment, on one host, with the
server and the worker alive, and no other outage.

One stack case checks what a loss of power leaves of an update: it records the file system calls
of one update under `strace`, builds the states that the least `fsync(2)` promises
allow behind each op on the update's directory, and judges each by the runtime's own readers.
[docs/VERIFICATION.md](docs/VERIFICATION.md) states its model, its rules, its bounds and what it
does not establish.

The prerequisites of `./check.sh`:

- The Rust toolchain that `rust-toolchain.toml` names, with rustfmt and clippy; rustup installs
  it on first use. A C compiler and linker for the build of the dependencies; no `protoc`.
- `strace` 6.6 or later (LGPL-2.1-or-later) on the `PATH`, with a kernel that lets a process
  trace its children, for the stack cases of a loss of power, of a worker killed over the reply
  and of a slow look-up, of a request's paths or of a command's program: where it is absent, older or
  cannot trace a child, `./check.sh` fails
  at its step "the tracer", naming it; where it traces a child and refuses a case's filter of
  calls alone, the case fails.
- `setpriv` (util-linux), for the two-build runs, which fail ahead of the earlier build on a
  host with no `flock` or no `setpriv`; and for those runs the earlier commit in the clone: a
  clone of depth 1 or a tree with no repository passes over them with one line. The stage checks
  for `git` once more ahead of the build, a second guard behind the prerequisites.
- The PostgreSQL server programs `initdb`, `pg_ctl` and `postgres` of the pinned major on the
  `PATH`, with the contributed module `btree_gin` (on Amazon Linux 2023, the packages
  `postgresql19-server` and `postgresql19-contrib`).
- `git`, for the test that the tree holds no Python, the test of a release's status, the test of
  the commit hook, the two cases of a caller's git configuration, which run `check.sh` and
  `bench.sh` on the host's git, and the
  two-build runs.
- The programs and the access below:
  - `bash`;
  - `curl`;
  - `tar`;
  - `gzip`;
  - `sha256sum`;
  - `jq`;
  - `sync` (GNU coreutils 8.24 or later, the first release whose `sync FILE` syncs the named file
    and reports its failure; the example's verifier runs it; an older `sync` ignores its operand:
    a run of a distribution's build of 8.22 on Linux arm64 printed `ignoring all arguments`,
    called `sync(2)`, a sync of every file system, and no `fsync(2)`, and ended at status 0 for
    an operand that does not exist as well);
  - `awk`;
  - `sed`;
  - `grep`;
  - `head`;
  - `readlink`;
  - `setsid` (util-linux);
  - `flock` (util-linux);
  - `find` (findutils; the command finds the server's listener by it, and the example's applier a
    stopped run's stage files);
  - `cmp` (diffutils; the example's applier and verifier find a NUL byte in the dashboard by it);
  - `diff` (diffutils; the script of two builds shows by it where two records' read-outs differ);
  - `env` (GNU coreutils 8.28 or later, the first release whose `env -C` runs a program in
    another directory; the plain tests use it);
  - the other programs of GNU coreutils that the command and the example call;
  - network access to crates.io and to the server's release archive on github.com.

It runs as a user other than root, since `initdb` and `pg_ctl` refuse root, and needs no container
runtime and no system service. It reads `TMPDIR` for its scratch directory, a path that, with its
links resolved, holds the characters `A-Z a-z 0-9 / . _ + -` alone. Three variables move what it
uses:

- `FACTORY_RUNTIME_PORT_BASE`: the first of its 19 ports on 127.0.0.1, default 17230, from 1024
  to 32749, since the server keeps each membership port in a column of PostgreSQL's `smallint`.
  Ten are the stack's, and nine are those of a second server that one stack case starts; with the
  word `stack` the command takes the ten alone.
- `FACTORY_RUNTIME_CACHE`: the directory of the cached server archive, of the earlier build and,
  under `bench/`, of the trees that `./bench.sh --against` lays, beside its locks
  `bench.lay.lock` and `bench.use.lock`, a directory of the caller's own
  outside the tree; default `factory-runtime` under `$XDG_CACHE_HOME`, else under `~/.cache`.
  The earlier build takes one directory there,
  `replay`, beside its lock `replay.lock`; a `replay` that the stage did not make, with no `mark`
  of the stage's in it, or one that is a link, fails the command and stands as it is, as does a
  lock, mark or record that is a link or no plain file, or a target, or a directory of cargo's
  output in it, that is a link. The directory holds about 2.2 GB behind its first build, which
  took 79 seconds with the dependencies on an arm64 host, and more where commits of other
  dependencies were built there. A build behind a changed commit rebuilds the package alone (16
  seconds), and the dependencies where they changed (24 seconds where one dependency's features
  did); one of the same commit, machine, compiler, compiler's host and settings is kept, where
  the stage recorded it behind its compare of the laid tree's paths, with the SHA-256 of its
  copy of the program, which named that commit as its version, and the copy still has those
  bytes. The settings are the caller's compiler flags (`RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`,
  `CARGO_BUILD_RUSTFLAGS` and `CARGO_TARGET_<host>_RUSTFLAGS` of the compiler's host), its
  compiler wrappers (`RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER` and the two of those names
  behind `CARGO_BUILD_`), the host's linker (`CARGO_TARGET_<host>_LINKER`), `CARGO_INCREMENTAL`,
  `CARGO_BUILD_INCREMENTAL` and each `CARGO_PROFILE_DEV_*` variable, so a run under another
  value of one of them builds anew; cargo's configuration files, and the variables that a
  dependency's build script reads, as `CC` and `CFLAGS`, are no part of the record. A clone
  whose own attributes file (`info/attributes` of its git directory)
  holds a byte or is no plain file fails the command ahead of the earlier build, since
  `git archive` obeys that file.
- `FACTORY_RUNTIME_REPLAY_BASE`: the commit of the earlier build, default HEAD's merge base with
  `refs/remotes/origin/main` where it is not HEAD, else `HEAD^1`; empty reads as unset. A value
  that names no commit fails the command, and so does a lookup of that ref that fails for
  another reason than an absent ref, which `git show-ref --exists` of git 2.43 or later tells
  apart, where an older git reads each failed lookup as an absent ref; a line of the stage names
  which of the three gave the commit. With a command given in the place of the ignored tests
  there is no default: the earlier build is made where the variable names its commit, and the
  command gets its program. The word `stack` and `./bench.sh` make none.

It and `./bench.sh` read no `CDPATH`, no `TAR_OPTIONS` and no variable of the caller's
environment that names a repository to git, as `GIT_DIR`, and archive a commit by no attributes
file of the caller's git configuration or of the system's and with no line end converted by a
setting of the caller's; each ends where a tree that it lays would lack a path of its commit,
and where the clone's own attributes file holds a byte or is no plain file.

The platforms: Linux on arm64 or amd64. Hosted CI runs the checks on arm64 for a pull request and on both
for `main`. The release v0.1.0 had no run on amd64, as its notes say.

## Releases

The package's version, `0.2.1`, names the release `v0.2.1`, whose tag a maintainer makes behind
its landing and whose notes stand in [release/notes/v0.2.1.md](release/notes/v0.2.1.md);
[docs/RELEASING.md](docs/RELEASING.md) says how a release is cut and checked, and
[docs/UPGRADING.md](docs/UPGRADING.md) how an installation moves its workers and its clients
between two pinned releases and back, and what must finish ahead of each move. A release's
evidence is written as records under `release/evidence/v<version>/`, which `cargo test` holds to
their table where they stand, and [docs/ADOPTION.md](docs/ADOPTION.md) says which kinds of
evidence each use rests on, which record stands for each kind, and which steps a factory can
remove. The request and
result files carry `version` 0, which [docs/contract/v0.md](docs/contract/v0.md) states and which
promises nothing from one release to the next, so a party pins a release. Of the binary's
commands that contract holds five, `worker`, `request`, `answer`, `transfer` and `record`;
the worker's holders file stands in every release, and `export`, `next`, `resume` and the
checkpoint's layout stand in the release `v0.2.0` and in none ahead of it, as do `allocate`,
`allocation`, `updates` and the `kit` commands,
and a caller relies on none of their forms,
statuses or fields until a release of the duty contract states them (part 7 of the contract);
the read-out that `record` writes is stated in part 11.
The pinned stack and its licenses stand in [docs/VERSIONS.md](docs/VERSIONS.md); the code is
under the MIT License, in [LICENSE](LICENSE). "What stands today" says what the tree holds.

## Performance

One command measures the runtime under the workload that
[docs/PERFORMANCE.md](docs/PERFORMANCE.md) defines, on the stack that `./check.sh` starts, and
prints one report over 5 runs:

    ./bench.sh

`./bench.sh --scenario idle` and `./bench.sh --scenario recovery` measure the idle cost and the
recovery time, and `./bench.sh --against REVISION` compares the tree with the commit REVISION
names. It needs the prerequisites of `./check.sh`. It runs the three checks of `./check.sh` ahead
of the workload, and a report of the default workload holds 5 runs and a comparison 10. A
comparison lays its commit's tree with a release build of it under `bench/<commit>/` of the cache
directory, and keeps there the trees of the 3 commits compared against last, and an older one while
another comparison runs; removing `bench/` clears them, and the next comparison lays and builds its
own again.

The runtime relies on no value of the server's dynamic configuration key
`history.shardIOConcurrency`, by which the server writes to a history shard one write at a time at
its default. The local stack runs the server at that default, since `stack/dynamic.yaml` does not
set the key, with 4 history shards (`numHistoryShards` in `stack/temporal.yaml`). The count of
shards is fixed at a cluster's first start; the key is not, and can change on a cluster that holds
data. What such a cluster kept up with on one host stands, with its runs, in
[a comment on issue 14](https://github.com/ahrav/factory-runtime/issues/14#issuecomment-8048461864).

## Public text

Every text of this repository is public. Commits, issues, logs and release artifacts hold 0
credentials, internal identifiers, raw traces and run records. A release's record under
`release/evidence/` is no such run record but a statement written for publication from a run: its
commit, platform, commands, statuses and counts, and no output as it was printed, no name of a
host, an account or a session, no path under a home or a temporary directory and no measured
figure.
