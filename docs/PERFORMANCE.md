# Performance

These are the definitions of the one end-to-end benchmark, `./bench.sh`. They stand ahead of
every comparison. A measured figure stands in a pull request's body and in a release's text on
the review host, and in no file of the tree: a release's notes and its records under
`release/evidence/` hold none.

## The command

    ./bench.sh [--against REVISION] [--scenario load|idle|recovery] [--rate PER_SECOND]
               [--seconds SECONDS] [--runs RUNS] [--example DIRECTORY]
               [--examples-differ]

`./bench.sh` hands `cargo bench --locked --bench workload` with its arguments to `./check.sh`,
which runs it on the local stack in place of the ignored tests, with the server's address, the
server's process id and the cluster's directory. The bench target `benches/workload/` builds in
Cargo's bench profile, which takes the release profile's settings, with the binary it drives.
The command needs the prerequisites of `./check.sh` and nothing more, and it ends above status
0 where a run has no line, with no figure printed.

Ahead of its first run the command takes the steps of `./check.sh` up to the stack: the pins, the
prerequisites and the ports, the three plain checks in the head's tree, which build it where it is
not built and run its plain tests, and the stack's start. Then cargo builds the bench target. A
comparison builds the base's tree ahead of them all. A tree that fails a check measures nothing.
The runs follow one by one, each over one window, with its warm update ahead of the window and the
wait for its results behind it: at the values below a report of `load` or of `idle` holds 5 windows
of 60 seconds, a report of `recovery` 5 windows of 10 seconds, and a comparison the windows of both
arms, 10. The plain tests of the whole tree are the greater part of a command's time ahead of its
first run, and on a host of the budget's shape they take longer than the windows of a report at these
values, so a command is planned by more than its windows.

The harness runs in the tree it was built in. Where cargo names another tree, or another program of
the worker, at the report's run than the build held, as in a tree copied with its build directory,
the command prints both values, says to build the harness anew, starts no run and ends at status 1;
two names of one directory or file are one place. A base arm's runs make no such check.

## The workload

The workload's identifier is `dashboard-update-3`. Each run's line carries it; a change of
the workload these definitions state changes it. Beside it the line carries `example`, the digest
of the run's copy of the example's directory as laid for its worker, read once a run, ahead of its
first worker's start: the SHA-256, in lower-case hex, of one record for each entry below the
directory, sorted by their whole relative paths in byte order. A record is
`<kind> <length> <path> <length> <body>` and a newline. The kind is `d` for a directory, `l` for a
symbolic link, `x` for a file with any execute bit set and `f` for any other file, and an entry of
another kind is a fault that ends the run; a length is in bytes, in ASCII decimal with no leading
zero; paths and link targets are raw bytes; and the body is a file's bytes, a link's target, which
is not followed, or empty for a directory. Equal digests state equal recorded content and no more:
times, owners and the other mode bits stay out, and so do the worker's binary, the scenario and what
a link's target outside the directory holds, but for the request's text, which the copy holds as a
file. What is written into the copy later stays out as well. A relative link whose target's own steps climb above the example is laid with the whole
path of its place, so its record holds that path; any other target is laid as it reads.

Each run has a namespace and a worker of its own: the release build's `worker` subcommand as
a child process on the example's applier and verifier, ended by its process id. `--example`
names the example's directory, the tree's `examples/dashboard-update` by default. Each update
is the example's request with an id and a directory of its own, its target `dashboard` and its
result `result.json` in that directory whatever the example names, written as a file, read by
the request reader and started as `request` starts it; its deadlines stay the example's (the
shipped request's 20 and 120 seconds), and the run's parameters name them, so arms whose
deadlines differ compare as differing workloads. The worker runs on a copy of the example's
whole directory in the run's directory, its scripts by the paths `example/apply.sh` and
`example/verify.sh`, so a script finds the files beside it by its own path, as it does in the
example's directory. Each run copies the directory anew and states its copy's digest, so one that
`--example` names is to stand unchanged from the command's start to its last run: where two runs read
two digests, the command ends with no figure, but for two arms that `--examples-differ` compares, as
"A comparison" says. The worker starts with the harness's environment but for two variables:
`TEMPORAL_NAMESPACE` names the run's own namespace, and `LD_LIBRARY_PATH` is taken out, a caller's
own value as well, since cargo sets one for the harness that the loader of each program that a
script starts would search. A scripted owner answers each update by the signal that `answer`
sends, a stated time behind its instruction file's appearance, read as the moment the runtime
linked it into place (the file's change time), in the owner's name and, behind a handoff, in
the successor's. The notice that the runtime puts in the place of a former holder's instruction
(part 4 of [the contract's document](contract/v0.md)) is no instruction's appearance and is owed no
answer. An answer that does not go is a fault of the run, whatever became of its
update, unless the server refused it as sent to no open workflow and the update's history, read
behind the refusal, records its workflow's close; an instruction that stands at its name and does
not read is a fault as well. The run joins every answer that the owner has decided on ahead of
its line. Requests and answers go by the library calls
behind `request` and `answer` on one client. No agent and no model is called. A run works in a
directory of its own under the scratch directory of `./check.sh`, which the teardown removes.
A run that ends with no line, by a fault that names an update, first prints on the error stream the
last 20 lines of each `output.log` of that update's attempts, and of those at most the file's last
4,096 bytes, or the last 4,096 bytes of its last line where that line alone is longer, since the
worker's lines name those files and the directory is removed with the run; the files are read in the
directory that the run named for the update, as "What a run reads" says of each result, target and
instruction, and where that directory resolves elsewhere one line says so in their place.
Behind each worker's end the teardown stops every process of the run that outlived it, with the
group each leads:
the run reaps the orphans of its processes, so each script of an ended worker, and each process
a script left behind, is its child, and a process that does not end, or a record in `/proc` that
does not read, leaves the run with no figure.

An example of the caller's own, a directory that `--example` names, is held to five things. The
harness lays the target of every update itself: the directory `dashboard` in the update's own
directory, with one file, `dashboard.md`, whose content is the one line `# Dashboard`; nothing of
the example's own target directory is laid in it. An update that ends `completed` must leave its
request's line, `- <change> (request <id>)`, exactly once in that file, as a whole line, where
`<change>` is the `change` of the example's request and `<id>` the update's id, as `warm` or `u-1`;
the line in another file alone, or in another form, ends the run with no figure, behind the lines of
that update's `output.log` files that the paragraph above names. The worker starts
the example's applier and verifier as `sh example/apply.sh` and `sh example/verify.sh`: the two
names are fixed, and `sh` runs them, so a script's first line chooses no interpreter, and a program
of another kind under one of these names is read by `sh` as a script. Of the example's
`request.json` a run sets `id`, `target` and `result` itself, whatever the example's say,
and keeps every other member, the pair of `owner` and `successor` among them, which it needs;
`duty_deadline_seconds` and `deadline_seconds` stay as they are but for the update that `idle`
reads, whose two deadlines stand the window behind the example's. No command of the example puts a
link in the place of a directory that holds an update's result, target or instruction: where the run
would read one of those files through such a link, it ends with no figure, as "What a run reads"
says.

One update ahead of the arrivals warms each run, must complete, and stands outside the figures;
its workflow closes ahead of any reading.

Arrivals are open: one update starts each 1/rate seconds from the run's start, that interval
rounded up to the whole nanosecond, whatever the replies do.
A start that the server accepts later than the bound behind its moment makes the
run invalid, since the delays count from the acceptance: a start held back on its way, in the
client as well, is as late as one sent late.

## The values

Each value is a working value, set from the harness's first runs; the first baseline adopts it
or sets another.

- The reference rate, `--rate` of `load`: 1 update a second.
- The arrival window, `--seconds` of `load`: 60 seconds.
- The owner's answer in `load`: 100 ms behind its instruction's appearance.
- The runs of a report, `--runs`: 5 runs, also the fewest an arm that a comparison judges.
- The bound on a late send: 100 ms from its moment to the server's acceptance of its start.
- The bound on the clocks' drift: 5 ms between two readings of the watch, 100 ms apart.
- The grace of the wait for results: 60 seconds behind a request's deadline, counted from its
  acceptance.
- The files' tick: 20 ms, the most that the result of an update open at the recovery's kill may
  appear ahead of the kill: two ticks of a kernel of 100 ticks a second, the slowest that Linux
  offers on arm64 and amd64. A file's change time is the kernel's coarse clock, which moves by whole
  ticks alone and so stands under two ticks ahead of the clock itself. The run's work directory
  stands on a file system whose change times hold that clock; on one that rounds them further a
  recovery can be refused, and a recovery's time can read too small by up to the rounding.
- The kill's bound: 1 ms, on the monotonic clock, between the readings of the clocks on either
  side of the recovery's kill.
- The meter's bound: 50 ms, the most that the first reading of a window's CPU time takes, and the
  most that the last returns behind the window's end.
- The idle window, `--seconds` of `idle`: 60 seconds from the instruction's appearance.
- The recovery's rate, `--rate` of `recovery`: 8 updates a second.
- The recovery's window, `--seconds` of `recovery`: 10 seconds.
- The owner's answer in `recovery`: 1000 ms behind its instruction's appearance.
- The threshold of a comparison: 0.1 of the base arm's median.
- The workload's identifier: `dashboard-update-3`.

## The scenarios

- **`load`**, the default: the arrivals at the rate over the window.
- **`idle`**, the cost of one campaign at rest: the stack and one worker with one update open
  and unanswered, its deadlines the window behind the example's, read over the window from its
  instruction's appearance. The owner is held over the window; at its end the owner answers,
  and the run ends as any run does. The window's end, with the meter's bound behind it, must
  stand ahead of each of the request's two deadlines counted from its acceptance, else the run
  is invalid.
- **`recovery`**: the arrivals at the recovery's rate over its window. At the window's end the
  owner holds its answers until one pass over every update's history finds no activity open in
  it, and its reply's completion, or its instruction's with no answer sent and that answer due by
  the owner's rule, its instruction standing the owner's delay behind its appearance, so every
  update open at the kill is open in its assignment, no activity is open on the worker, and the
  owner answers every one of them in its first pass behind the kill; then the worker is killed
  by its process id, the next one starts at once, and the owner answers again.
  So the kill falls no earlier than the owner's delay behind the appearance of the instruction of
  each update open at it, and stands behind each start's reply and behind the settle's own
  passes. These definitions state no bound from the window's end to the kill; a settle
  that has not passed by the grace's end leaves the run with no line. The clocks are read on
  either side of the kill, with the worker read running between the two; the kill's moment is
  the later reading of the wall clock, and a run whose signal does not go, or whose two readings
  stand further apart on the monotonic clock than the kill's bound, is invalid. The run reads the
  times from
  the kill to the first workflow task started behind it that a worker completed, as the
  update's history names it by its start, and to the last result of the updates open at the
  kill, each of which must end `completed` with its line once. A task the server handed to the
  killed worker's poll in the moment ahead of the poll's drop is stamped behind the kill and
  times out, so it does not count, and a run with no task behind the kill that a worker
  completed is invalid. The report states how many stood open, and a comparison reads the two
  recovery times `inconclusive`, its line naming the cause, where the arms' medians of that
  count differ: the median by nearest rank of `open_at_kill` over the runs of the head against
  the same of the base, each over its arm's runs that hold the count, so that a latest result
  among more updates open at the kill, which comes later by a recovery no slower, is not judged.
  The owner's first pass behind the kill goes as the hold ends, which wakes it with no wait for
  its next look each 10 ms. The worker keeps no run of a workflow between tasks, so a killed
  worker leaves no queue of its own for a task to wait on: the first task behind the kill comes
  with the next worker's start and its first poll, and the time to it holds that worker's time
  from its start to its first task. A run's figures stand in the pull request that changed this
  item and in each comparison's own report. A run with none open is
  invalid. So is a run in which the result of an update open at the kill appeared ahead of the
  kill by more than the files' tick, since that update had ended by then; one ahead by no more
  reads as at the kill, which is read on the clock itself where a file's change time is read on
  the kernel's coarse one. So is a run whose worker had ended
  ahead of its kill, or ended by anything but the signal KILL, or left behind its end a command
  that ran under it at the kill, where a process that an ended command had left to the run by then
  does not count, and one in which the history of any update, one with its reply or its
  result as well, shows an activity open at the kill: scheduled by the later of the kill's two
  readings and not ended by the earlier. An activity with a started attempt that was retried, or
  that the server timed out, counts open until the start-to-close timeout behind its last
  attempt's start, since the history records no earlier attempt, and the server's timeout does
  not tell that the attempt's command ended; an attempt that the worker reported failed or
  cancelled has ended, and an activity that ends with no attempt's start recorded ends by that
  event, since the runtime retries only a resolution, a laying and a reply, which start no
  command, so what an earlier attempt still runs ends with its worker. So is a run in which an answer owed to an update open at the kill came due behind
  the kill by the owner's rule, as an instruction a handoff lays behind the settle's reading
  does. So the two times hold no wait for an activity that the killed worker had in its hands: an
  open laying, reply, install, application or read ends at its heartbeat timeout behind the kill,
  an open resolution at its own timeout, and the next attempt or the update's next step comes
  behind that end. No figure of this scenario shows that wait.

## What a run reads

The two delays are figures of `load` alone, and verified completions a second one of `load` and
of `recovery`. `load` reads each group's CPU time over its arrivals and for each verified
completion, the worker's for each verified completion also in its two parts, `idle` each group's
CPU time over its window, and both each group's peak memory; the
two recovery times and the count of updates open at the kill are `recovery`'s, which reads no CPU
time and no memory.

Every time of an update is read from its workflow's history, on the server's clock, but for two
that are read from a file's change time: its result's appearance, and its instruction's, which
the owner's rule, the recovery's settle, the audit of its kill and the start of the idle window
read. The
accepted request is the workflow's start event, and the queue delay ends at its first started
workflow task. The end-to-end latency ends at the completion of the reply, the activity that
writes the result file, as the history records it, a moment at or behind the result file's
appearance. A run takes the median and the p95 of each over every update it started, by
nearest rank: the ⌈p·n/100⌉-th smallest. A result's time is its appearance at its name, the
runtime's link of it into place, read as the file's change time, as an instruction's is; it
must stand at or behind its update's acceptance and at or ahead of its reply's completion, and
no pair of an update's times may stand reversed, else the run is invalid. A file's change time
stands ahead of the clock's reading at the change by the lead of the kernel's coarse clock, and
each count and each time that compares one with a stamp or with a moment of the run carries that
lead.

The server's stamps, the files' times and the moments of the schedule and of the kill are all
read on the host's wall clock. A watch reads that clock against the monotonic clock every
100 ms, from the run's start to its line, and a drift between two readings of more than 5 ms,
as a step of the wall clock or a suspend of the host gives, makes the run invalid.

Every update started is counted once: `completed` behind a passed verification, `timed out`
where its `failed` result appeared at or behind its request's deadline counted from its
acceptance, and `failed` for any other `failed` result. A run waits for every update it started
until it has its result, and at the longest until the grace behind each request's deadline
counted from its start's reply, which comes behind its acceptance; a result must appear by the
grace behind its deadline counted from its acceptance, in every scenario, else the run is
invalid. Verified completions a second, a figure
of `load` and of `recovery`, are the `completed` updates whose result appeared inside the
arrival window, over that window's length; `idle` has no arrival window.

Correctness is read from the files behind each run: every update started has its one result,
and every `completed` one has its request's line, `- <change> (request <id>)` as "The workload"
defines it, exactly once in its target; the target of a failed or timed-out update is asked nothing.
A run that fails either names the update and the fault, prints no performance figure and ends the
command above status 0, as an invalid run does.
Each result, target and instruction is read in the directory that the run named for it: a
directory of its path that resolves elsewhere at the read than at the run's preparation, as one
that a command of the example replaced by a link does, is a fault of the run that names the
directory.

CPU time and memory are read from `/proc` for three groups: the worker, the server, and the
database's postmaster, each with its descendants. CPU time is the group's user and system time,
that of its ended children included, in `load` from 50 ms ahead of the first arrival to the
moment the run sees the last result, whatever the starts' replies do, and also for each verified
completion, that is each `completed` update; in `idle` over the window, from the meter's first
reading behind the run's sight of the instruction, which must end within 50 ms of the
instruction's appearance, to the window's end. A timer
that fires or an activity scheduled inside the idle window, as a duty deadline shorter than the
instruction's latency gives, makes the run invalid; the owner's assignment, which laid the
instruction, is ahead of the window whatever its stamp reads, where it has one, since a file's
change time is the kernel's coarse clock and can stand ahead of the server's stamp of it.
The worker's CPU time for each verified completion, `worker_cpu_per_completion_ms`, has two parts
that add up to it. `worker_own_cpu_per_completion_ms` is the worker process's own user and system
time, which a change of the runtime moves; `worker_commands_cpu_per_completion_ms` is the rest of
its group's, the group's time less the worker's own, which shows a change of the example or of what
the worker hands its commands. A process whose parent ignores the signal of a child's end is reaped
by the kernel with no wait of the parent, and its time goes into no record: where an applier or a
verifier of a caller's own starts programs so, the group's time and the commands' part leave out
those that have ended, and read low. The shipped scripts start none so. A program is handed an
ignored signal by the process that starts it, and can set its own handling anew, as bash does for the
end of its children, or keep the ignoring, as GNU `awk` does. So the line `trap '' CHLD` in a script
does not by itself say that its shell ignores the signal, and a script with no such line can lose
time where a program between the worker and the work was handed the ignored signal and keeps it. What
tells is `SigIgn` in `/proc/<pid>/status` of each process of the command that has children: its bit
of signal 17, `0x10000`, is set in one that ignores the signal.
A comparison therefore does not judge `worker_cpu_per_completion_ms` and
`worker_commands_cpu_per_completion_ms` for an example that is not the shipped one: it prints both
as `not judged`. `worker_own_cpu_per_completion_ms` stays judged for any example, since the worker's
own time is in its record whatever its commands ignore.
A process that a script of the run left behind, or one of a command that the worker stopped at its
limit, is no descendant of the worker once its command has ended, so no group's readings hold it,
and one that is the run's own child at a window's end makes the run invalid.
The meter's bound holds the time of the readings at both ends of a window: the first takes no
longer, and the lead of `load` to its first arrival follows it; the last returns no further
behind the window's end, in `load` the meter's own sight of the last result; else the run is
invalid.
Each reading of it comes from a census of `/proc` that the census behind it agrees with, each
group of the same members in both, each member under the same parent with the same time of its
reaped children, so a process reaped while the census reads is counted once; where no pair
agrees within 100 censuses the run has no figure. Memory is the peak of the group's summed
proportional set size, sampled each second, every member's read: a member whose record does not
read, or is not there while the process stands, leaves the run with no figure, and one that has
ended counts none. The one exception is a program that an applier or a verifier of a caller's own
runs and whose first thread ends while another works on: the kernel gives such a process no
record, as it gives an ended one, so its memory is left out of the sample and the figure reads
low. A child
of the worker that has not yet executed its program, which shares the worker's address space
until then, is not counted in a memory sample. One stack
serves every run of a command, so a report states the order of its runs.

## The report

A report gives each count and each figure with its least, median and greatest over its runs,
5 by default, and where a run holds no value of a figure the row says how many of the arm's runs
hold one, as `(2 of 3)`. It names the scenario with its parameters, the workload's identifier,
the digest of the example that each arm ran on, the commit of the harness with whether its tracked
files stand as committed, or that git names no commit, and the host's architecture, cores and
memory, and no name or path of the host. The digest, `example` in a run's line, stands on the
report's third line, which says whose it is: the tree's `examples/dashboard-update`, or a directory
of the caller's with the digest of the tree's own example behind it, in a comparison as in a report
of one arm. Where `--examples-differ` compared two digests the line states both, and with `--example`
the tree's as well. The tree is the head's, and its example's digest is read ahead of the first run
where `--example` names a directory: where that example does not read, the command starts no run and
ends at status 1. A copy of the tree's example, equal by its digest, reads as the tree's, and so does
every report with no `--example`, whose arms each ran the example of their own tree. A figure holds
for the host shape its report states and is no claim of capacity.

The rows are these by name, each with the scenarios that hold it; in a report the rows of one group
stand together. The end of a figure's name is its unit, `ms` for milliseconds, `s` for seconds and
`mib` for mebibytes; `verified_per_second` is in completions a second, and a count has no unit.

- `started`, `completed`, `failed`, `timed_out`: the counts of updates, in each scenario.
- `open_at_kill`: the count of updates open at the kill, in `recovery`.
- `queue_delay_median_ms`, `queue_delay_p95_ms`: the queue delay, in `load`.
- `latency_median_ms`, `latency_p95_ms`: the end-to-end latency, in `load`.
- `verified_per_second`: verified completions a second, in `load` and in `recovery`.
- `recovery_first_task_s`: the time from the kill to the start of the first workflow task behind it
  that a worker completed, in `recovery`.
- `recovery_last_result_s`: the time from the kill to the last result of the updates open at it, in
  `recovery`.
- `worker_cpu_ms`, `server_cpu_ms`, `database_cpu_ms`: each group's CPU time over the arrivals, in
  `load`.
- `worker_cpu_per_completion_ms`, `server_cpu_per_completion_ms`,
  `database_cpu_per_completion_ms`: that time for each verified completion, in `load`.
- `worker_own_cpu_per_completion_ms`, `worker_commands_cpu_per_completion_ms`: the two parts of the
  worker's, the worker process's own and its commands', in `load`.
- `worker_idle_cpu_s`, `server_idle_cpu_s`, `database_idle_cpu_s`: each group's CPU time over the
  idle window, in `idle`.
- `worker_peak_mib`, `server_peak_mib`, `database_peak_mib`: each group's peak memory, in `load` and
  in `idle`.

A comparison judges each of these rows but the counts and the three groups' CPU time over the
arrivals and, for an example that is not the shipped one, `worker_cpu_per_completion_ms` and
`worker_commands_cpu_per_completion_ms`; it prints those as `not judged`.

The parameters of the report's first line are values of the run by these names: `rate` and
`seconds`, `answer_ms` for the owner's answer, `late_ms` for the bound on a late send, `grace_s` for
the grace, and `deadline_s` and `duty_deadline_s` for the `deadline_seconds` and
`duty_deadline_seconds` of the run's requests, which in `idle` stand the window behind the
example's. `idle` has no `rate`, no `answer_ms` and no `late_ms`.

A run's last line is its line only where it is whole: the identifier and the scenario are text,
the parameters an object, `example` a digest of 64 lower-case hex digits, each count a whole number
of 0 or more, `started`, `completed`, `failed` and `timed_out` among them, and each figure empty or
a finite number of 0 or more, with
the counts and the figures that the command's first line names and no other. Any other line is
no line of a run: the command names the run and the reason, prints no figure and ends above
status 0. An attempt of the command with a run that is invalid, or that gives no line for another
cause, ends the same way at that run: no later run starts, and no figure of the runs ahead of it
is printed.

The identifier, the scenario and the parameters of a line are read first and held to the first
line's, since what else a line holds is its identifier's to say: a line of an earlier identifier is
refused as another workload's, and no digest is stated for it. The runs of one arm state one
digest: at the first line that states a second the command names both, prints no figure and ends
at status 1, with `--example` by the refusal of a directory that changed, in "A comparison".

## A comparison

`./bench.sh --against REVISION` compares the head, the tree the command runs in, with the
commit REVISION names, normally the commit the head is based on. That commit's tree is laid
once under `bench/<commit>/` of the cache directory of `./check.sh`, and its build stays there
with it. A tree stands under its commit's name only whole and as its commit holds it: it is
laid under another name, marked with its commit and moved into place, and it goes by a move
aside ahead of its removal. Ahead of every build it is compared with its commit's archive, its
files by their content and its names one by one, the mark and the build apart, and a tree with
no mark, or with a file changed, missing or added, goes with its build and is laid again; while
another comparison runs, that tree stays and this comparison is refused. A mode, an owner and a
time are not compared. The archive is made by no attributes file of the caller's configuration
or of the system's, with no line end converted by a setting of the caller's and in no repository
that a variable of the caller's names to git; a clone's own attributes file (`info/attributes`)
that holds a byte or is no plain file ends the command ahead of the archive, and a tree whose
paths are not its commit's, as
where a commit's own `.gitattributes` leaves one out, is refused by the first that differs, ahead
of its move into place, or in its place where another run laid it there meanwhile.
The trees of 3 commits stay, a working value:
the one compared against and the 2 compared against last before it; an older one goes with its
build once no other comparison runs, and a later comparison against it lays and builds it again.
The path of the cache directory holds no quote, no backslash and no control character, or the
comparison is refused. A revision with no workload
is refused by name, and so is one that tracks a path at `target`, where the base arm's build
stands, and one that tracks a symbolic link, through which the build can read out of the
commit. The two arms run by turns on one stack, and the arm that goes first changes
from pair to pair. Each arm runs on its own revision's harness, and one line of JSON for each
run is all that passes between them: the workload's identifier, the scenario with its
parameters, the example's digest, the counts and each figure by name. Arms are compared only where
the identifier, the scenario, its parameters and the count of started updates are equal: two
revisions whose schedules round otherwise can start another count at one rate.

`--example` names one directory and both arms run it, so with it the command compares two revisions
on one example and never two examples, as long as that directory stands unchanged. Two examples are
compared only as a change of the tree's own `examples/dashboard-update` between the two revisions,
and `--examples-differ`, which takes no value, is the word for that case. The head's tree must pass
its checks with that change first, since the plain checks of `./check.sh` stand ahead of every run,
and cases of theirs run the shipped example's scripts and hold what they write and how they end.

Arms whose examples' digests differ are refused at the first line that shows it, behind the refusal
of another workload and ahead of any figure, at status 1. With no `--example` the command prints
both digests, as the head's and the base's. With `--example` the one directory changed under the
command: the refusal names the directory and two runs by their numbers, each with the digest it
read, and says to leave the directory as it is while the command runs. With `--examples-differ` the
command compares the arms, and the report says that they ran two examples, with both digests. The
word waives the equality of the two arms' digests and nothing else, so under `--example` it lets a
directory that changed between the arms pass as well; it changes nothing where the digests are
equal, and is handed to no arm's run. A cached tree stands as its commit's also where a file's mode
differs, so one whose script lost its execute bit reads another digest, and the refusal names both.

A comparison judges the two delays by their medians and their p95, the CPU time for each
verified completion, with the worker's two parts of it, and over the idle window, the peak memory
and the two recovery times, where the greater is the worse, and verified completions a second, where
the smaller is the worse. It
prints the counts for both arms and judges none. For an example that is not the shipped one it
judges neither the worker's CPU time for each verified completion nor the commands' part of it,
which can read low there, as "What a run reads" says beside what tells whether the programs of a
caller's own do so: it prints both, with `--examples-differ` as without it, and still judges the
worker's own part. With no `--example` each arm runs the shipped
example of its own tree. A directory that `--example` names is the shipped one where the digest that
each line states is that of the shipped example in the head's tree, so a copy of it loses no row.
Where the arms' ranges of a judged figure do not
overlap and their medians differ by more than the threshold, the figure reads `slower` if the
head's median stands on the worse side and `faster` otherwise. Else it reads `inconclusive`, as
it does with fewer than 5 runs an arm, whatever `--runs` says, or with a run that holds no
value of the figure, or, for the two recovery times, with arms whose medians of the updates
open at the kill differ. The threshold is a tenth of the base arm's median, and a difference
within a billionth of the greater median of it stands at it, so that medians a tenth apart in
decimal, as 0.33 against 0.3, whose difference in floating point is a hair above, read
`inconclusive`.
It is a working value held against the spread of the head compared with itself:
the first baseline keeps it where that comparison reads `inconclusive` in every judged figure,
and sets a greater one where it reads a difference.

A reading speaks of the head: `slower` says that the head is the worse in that figure, `faster` that
it is the better, by this rule. `inconclusive` says that the runs do not tell the arms apart by this
rule, and not that the arms are equal: a difference at or under the threshold reads so, as does any
difference between arms whose ranges overlap. A row that is not judged reads `not judged`.

## The budget

The budget is text: a report prints figures and judges none against it. It holds for the
reference workload, so for a report whose third line gives the digest as that of the tree's example,
on a host of 16 cores, as working values.

- End-to-end latency, p95, the row `latency_p95_ms`: 250 ms. Queue delay, p95, the row
  `queue_delay_p95_ms`: 10 ms.
- Updates `failed`, the row `failed`: 0. Updates `timed out`, the row `timed_out`: 0.
- CPU time for each verified completion: 60 ms for the worker, the row
  `worker_cpu_per_completion_ms`, 120 ms for the server, `server_cpu_per_completion_ms`, 30 ms for
  the database, `database_cpu_per_completion_ms`.
- Peak memory: 64 MiB for the worker, the row `worker_peak_mib`, 1,024 MiB for the server,
  `server_peak_mib`, 512 MiB for the database, `database_peak_mib`.
- CPU time over the idle window of 60 seconds: 0.1 s for the worker, the row `worker_idle_cpu_s`,
  2 s for the server, `server_idle_cpu_s`, 0.5 s for the database, `database_idle_cpu_s`.
- Recovery: 15 seconds to the first workflow task behind the kill that a worker completed, the row
  `recovery_first_task_s`, 20 seconds to the last result, the row `recovery_last_result_s`.

The worker's CPU time counts the programs that the example's commands start.

## The ladder

The baseline's procedure for the stack's limit: the reference rate, then 4 updates a second
and each doubling, one run a rung (`--rate R --runs 1`), up to the first rung where verified
completions a second fall under 0.9 of the rate or the queue delay's p95 passes one second.

A baseline runs on the stack's settings as the tree has them, `stack/temporal.yaml` and
`stack/dynamic.yaml`: 4 history shards, and the server's default of one write to a shard at a time,
since the stack does not set `history.shardIOConcurrency`, so that every baseline stays
comparable. The limit that the ladder finds is the stack's and not that of the runtime's code: the
stack is held at its last rung by how many commits one sync of the database's log carries, and the
runtime's own syncs hold no rung, as a reading by measurement states with its runs and figures in
[a comment on issue 14](https://github.com/ahrav/factory-runtime/issues/14#issuecomment-8048461864).

## The records

- The first baseline is the report in the body of the pull request that landed the harness, at
  that pull request's head, taken by a session other than its author and other than the author
  of the measured code, on an idle host, by the command alone.
- An identifier's first baseline is the first report under it taken as the first one was, added to
  the body of the pull request that changed the identifier.
- A pull request that changes a file under `src/`, `benches/` or `stack/`, a command of the
  example, or `Cargo.toml`, `Cargo.lock` or `rust-toolchain.toml` states in its body its
  comparison against the commit it is based on, where that commit holds the workload; a change of
  documents, tests or decision files alone owes none. A change of the example is compared with
  `--examples-differ`. One that changes the workload's identifier says so in the comparison's place,
  since the command refuses it. A release publishes its own.
- A change of what the harness calls or reads changes the harness in the same pull request.
- `./check.sh` with no argument runs the workload's cases on the stack among the ignored tests and
  prints no report. The short form, 5 updates at once on one worker through the harness's code,
  is read for correctness and for what the run leaves behind, and for no figure. It holds each
  revision's harness to its own runtime, which a comparison rests on. Beside it a request that
  names no pair ends its run, `idle` over 2 seconds gives its six figures, `load` and `idle` over a
  process that a script left are refused, a `load` of one arrival states its copy's digest and the
  worker's two parts, and `recovery` runs in three cases: at the definitions' values, on the shipped
  applier and on one slower by a planted delay whose half stands above what a
  neighbour's load adds to a recovery, which must move the last result, and twice
  with two updates open, where a command that the killed worker left refuses the run and an ended
  child of a completed activity does not. Each runs under the workload's bounds that its scenario
  reads, of those on a late start, on the clocks, on the meter's readings, on the kill and on the
  grace, so a host that stalls past one can fail its case with the bound named. A recovery that the
  kill's bound refuses, and a run of the cases of `idle`, of the process left and of the `load` of
  one arrival that is invalid by a bound, is made again, since a busy host can make it so, up to the
  count of runs that the cases set.
