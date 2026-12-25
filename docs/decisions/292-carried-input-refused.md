## 2026-12-24: A workflow run that a later build started from a carried record is refused with a line of its own, and its input ends no worker

**Decision:** an update's workflow run starts from one of three forms of its one
JSON payload, told by one reader: a request's file, a record's read-out under
the member `record`, or a carried record, which is any JSON object that holds
the member `carried`, whatever its value, its version and its other members. A
later build that cuts an update's history hands its record on so. This build
fixes the member alone: it takes no cut, writes no such object and reads no
further into one. The reader looks for `carried` ahead of `record`. An object
that gives one member twice is refused for that ahead of the mark, as in each
other form. This change lands on `main` behind the tag `v0.2.0` and stands in no
release, and `v0.2.0` does not know the member.

The workflow takes its input raw, as the allocation's does, so no input fails
its creation, a payload that the library takes as a reference to its external
storage aside, which fails ahead of the workflow's own code and still ends the
worker at a later query. For an input that is a carried record, or is of none of the three
forms, it keeps the refusal as its state and fails its workflow task with it:
the workflow run stays open with its input whole. A request's file or a record's
read-out that its own reader refuses fails the workflow, as before.

Where no record came to `record` or `export`, the command takes the first event
of the workflow run's history, by the one question to the server that `request`
asks behind a refused start, and for a carried record it ends with the line
`request <id>: a later build started this update's run from a carried record,
which this build does not read; a worker of that build carries it on`, at
status 3, also where the update refused its query or the server did over the
update's failed task.
Behind that line `record` says how the engine ended the update, where it did, as
in each other line at 3 behind a query that brought no record. For a start that is
not one JSON payload, whatever its first payload holds, both commands end at status
1 with the worker's refusal, which says that the input does not read, or, where no
record came otherwise, at status 3: with the line of a query that the server
refuses over the update's failed task, which gives the way back
(`188-lines-where-two-builds-meet.md`), or, where no worker answers, with the line
that a running worker returns the record. They never end with a carried record's
line: the commands ask the worker's own test of a start,
by which a carried record is one JSON payload. Where the update's refusal of the
query says
that the start is a carried record, `export` takes that word as `record` does and
asks for no first event. `transfer` keeps its lines and its status 3.

This adds to three landed entries, which stay as written. The entry of the resume
(`52-resume.md`) names two forms of the input. The entry on the ends of `record`
and `transfer` (`153-ends-of-record-and-transfer.md`) ends `record` at 1 wherever
the update refused the query; a carried record is now the one refusal at 3. The
entry on `record` with no connection (`219-record-with-no-connection.md`) added a
case at 3, and this adds one more.

**Reason:** the pinned library decodes a typed input ahead of the workflow's
construction, and ends the worker, with the service of every other update there,
at a later task of a workflow run whose construction failed. So one `record` of a
workflow run that a later build carried on would end each worker of this build
that it reached. The line comes from the first event, since the engine gives the
command no other word of the input where it refuses the query or no worker takes
it: it hands a query to a worker only behind a completed workflow task, and
refuses it behind two failed tries. A worker that takes the query refuses it in
the line's own words, which both commands take with no further question. Status
3 is both commands'
word that the same command can bring the record later, which it does once a
worker of the later build serves the namespace.
A release that knows the mark ahead of the first cut lets a rollback over the cut
cost one stalled update and no worker.

**What would change it:** the cut itself, whose change gives the carried record a
version and members and a reader; or a pinned library that fails such a workflow
run's task and serves on.
