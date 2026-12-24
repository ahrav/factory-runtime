## 2026-12-22: An activity reads its update's request back from the engine

**Decision:** this entry changes "A request has one form and one reader". The carried form, the
request file's path and its text, stands in an update's history once, as the workflow's input, and
no activity's input holds it. An activity's input names what the record names of its action alone:
a laying's holder and version with the record's terms of it (`156-laid-files.md`), an install's and
an application's version, a reply's answerer and end; a resolution and a read of the verifier are handed nothing. Each activity reads the carried
form back from the engine at its start, as the one payload of the input of the first event of its
own run, and reads it by the one reader as before, so the version and every rule still travel with
the request.

A duty that a resume took up starts from its record's read-out (`52-resume.md`), so the first event
of its run holds that record, and the request's text once inside it. Each activity takes the request
from there by the readers that the workflow's start is read by, one for each of the two forms, and
the read-back has none of its own. An input is as small there as elsewhere, and the first event can
be far larger than a request's file: the read-out of a set that `export` wrote holds up to 1,048,576
bytes as one JSON string, and the field's name and the braces are 11 more. Each activity's start
reads that event back whole.

The record that such a start holds states the counts of a duty's refused answers
(`233-refused-answers-kept.md`), and the read-back takes the request out of it as out of any other.
It refuses what the start refuses: a record that lists a fourth refused answer of one group, as a
build ahead of the counts wrote it, ends an activity for good, as it ends the start.

A call that has no answer, by an error of the transport or by its time, is made again inside the
attempt while the attempt's latest start stands; any other refusal fails the attempt at once, and
the client library's own tries are off for this call, since they would ask a refusal again. The
latest start is the lesser of the attempt's heartbeat timeout and what is left of its bound, on the
worker's monotonic clock from the hand-over of its work; the engine's zero means no heartbeat
timeout. It bounds the read-back and the check on entering a stage, and no command's start: the
riding-out of a refused making goes on to the attempt's own bound while its heartbeats reach the
engine. An application enters its stage at its take of the hold, so the check stands ahead of that
take, and a take that was ridden out past the latest start still starts its command. Behind the
latest start the attempt fails with nothing made.

An attempt's latest start rests on the engine's task carrying both close timeouts, the one that the
command left out as well, since the client library gives an attempt a deadline only where both stand;
`each_kind_of_attempt_is_scheduled_with_both_close_timeouts` (`tests/stack/cancel.rs`) holds that each
kind's scheduled event, which the task repeats, has both. The case reads the events and not the
library's deadline, so a library that asked for more than both timeouts would pass it.

This entry also changes "A duty's moves are counted, so that its update keeps room for its reply":
an input is taken at 2,048 bytes whatever the request, so the request's size no longer weighs. The
engine's bounds and that entry's reserve stand. The count, worked by hand:

- the bytes left beside the reserve's: 52,428,800 - 1,048,576 = 51,380,224; the 31 inputs of the
  reserve take 31 x 2,048 = 63,488 of them, and leave 51,316,736;
- a move takes two inputs, 4,096 bytes, so the bytes hold 51,316,736 / 4,096 = 12,528.5, that is
  12,528 moves;
- a move takes 20 events, so the events hold (51,200 - 1,000) / 20 = 2,510 moves;
- the engine takes 2,000 updates, the least of the three: a duty has 2,000 moves, and one whose
  holder answers ahead of each move is refused by the 2,510, where twice its installs with its
  applications and its reads reach 5,020.

A duty that tells the allocation writes three tells a move, each `T` bytes, its summary as it
encodes and 1,024 more, with 5 events; the reserve holds 1.5 of them for each of its 31 inputs. So
the bytes hold (51,316,736 - 46.5 T) / (4,096 + 3 T) moves and the events
50,200 / (20 + 15) = 1,434.3. A summary is 325 bytes, the scope's letters and the version's digits
under the request of the cases. So a scope of 7 letters gives `T` 1,360, by which the bytes hold
6,268, and the duty 1,434; the bytes take over from the events at a scope of 9,098 letters, with
`T` 10,451 and 50,830,765 / 35,449 = 1,433.9; and a scope of 180,000 gives `T` 181,351 and
42,883,915 / 548,149 = 78.2 moves.

That entry's table, with an input of the request's bytes and 2,048 more, and with one of 2,048:

| Request | Moves by its size | Moves from here on |
|---|---|---|
| its file encodes to 16,384 bytes | 1,378 | 2,000 |
| to 65,536 | 364 | 2,000 |
| to 196,608 | 113 | 2,000 |
| to 393,216, a text of quotes at the reader's bound | 49 | 2,000 |
| tells, with a scope of 7 letters | 1,434 | 1,434 |
| tells, with a scope of 180,000 letters | 41 | 78 |

An install's output is its evidence path, once a move, and no input. Under a deep directory it
holds more than 2,048 bytes, up to the 4,096 of a path; beside a move's two inputs that leaves
51,316,736 / 8,192 = 6,264 moves by the bytes, above the 2,000 still.

For a duty that a resume took up the count stands as it is, though its first event can take the
whole 1,048,576 bytes of the reserve, where the answers' room is:

- one that tells nothing is refused at 5,020 inputs at the latest, so with the reserve's 31 its
  inputs take at most 5,051 x 2,048 = 10,344,448 bytes; beside them and the first event's 1,048,587
  the engine's bound leaves 41,035,765 for the answers;
- one that tells can have as many moves as leave those 1,048,576 bytes alone. But the record counts
  entries that the resumed run's history does not hold: the application that the resume entered, one
  input with half a move's tells, 2,048 + 1.5 T bytes, and each install read in, 4,096 + 3 T. The
  first alone is 17,724 bytes at the scope where the bytes take over, with `T` 10,451, above the 11
  by which the first event can pass the reserve. So the reply keeps its room, and the answers of
  such a duty have those entries' room in the place of the reserve's.

It also changes one sentence of the entry "A duty's record keeps each counted answer, and of the
refused ones a count and the last three of each group" (`233-refused-answers-kept.md`), on the count
that the validator of `transfer` holds. That count binds no earlier under a large request than under
a small one: a duty that tells nothing, under a request at the reader's bound, can be moved 50 times
and on, to the 2,000, or to about 1,250 where each version leaves a counted answer and an open
application. So the read-out's cap binds first there as well, and past it the read-out leaves its
oldest entries out. The three sizes that the entry works stand.

It leaves the bound of "A request's text holds at most 192 KiB" as it stands: the text still stands
in the workflow's input and, escaped twice, in the read-out, and no longer in a reply's input, whose
payload that entry's reason names. The cap of the read-out stays as well.

**Reason:** each install, laying, application, read and reply wrote the text into the history
again, twice for each move of the duty, and a worker that keeps no run replays the whole history at
every task, so the text's size times the duty's moves set a task's time and the room under the
engine's bounds. The start's input is the text that the workflow's reader accepted: the engine
holds it for the run's life, every worker of the namespace reaches it, and it does not change with
the file at the request's path. Three other ways were weighed. The file read again under a digest
stops an update whose file changed or went behind the start, against the contract's part 6. A copy
beside the result stands in a directory that the update's own commands write, and needs an action of
its own ahead of every other. The engine's memo holds the text a second time and returns it with
every description of the update. An attempt that waited for its request past its heartbeat timeout
could start a command behind an end that the engine had already recorded, so the read-back ends
there. The price is one call to the engine at each activity's start.

**What would change it:** an activity's host that cannot reach the engine's frontend; a first page
whose time grows with the history; or a start whose input is neither the request's file nor a
record that carries it.
