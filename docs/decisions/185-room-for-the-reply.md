## 2026-12-22: A duty's moves are counted, so that its update keeps room for its reply

**Decision:** the validator of `transfer` refuses a move, by value and with no event, where the
update's history could not hold the rest of the update. The count is worked from the pinned
server's bounds, 52,428,800 bytes and 51,200 events of one history and 2,000 updates, and from
the bytes of the request's file as an activity's input carries it: with `A` those bytes and 2,048
more, a move takes two inputs of `A` and 20 events, and 31 inputs, 1,048,576 bytes and 1,000
events stay free, the inputs for the longest course of the rest, the bytes for answers. A move is refused where the installs
that the record opened reach 2,000, or where twice those installs plus the applications and the
reads that it opened reach twice the moves that the bytes and the events leave. The refusal
stands in the validator alone: the handler and the record's own step take a move beyond the
count, so a history that holds more moves replays. A transfer that expects the version of a
handoff that may be due meets the count as well, ahead of the handler that judges it otherwise.

**Reason:** each activity's input carries the request's text, so a duty moved many times under a
large request reached the engine's bound of bytes, and the engine ended the update with no reply
(issue 127, point 2). Issue 185 rules the count and compares it with the installs. An application
and the read behind it carry the text as an install and a laying do, and a holder that answers
ahead of each move opens both, so the installs alone would take moves that the history cannot
hold; they are weighed by their inputs. The server's bound of updates counts no application, so
it is compared with the installs alone. Weighed and set aside: a refusal in the handler, whose
outcome is an event and which every replay runs; and a read of the history's size, which the
engine gives a task and not the record, so that the same record would take a move in one task and
refuse it in another.

**What would change it:** activities that carry no text of the request, under which `A` is the
2,048 bytes alone (issue 185); or a server whose bounds differ from the pinned ones, which the
three constants name by their keys.
