## 2026-12-21: The allocation's record holds the requested limits under a version and each open duty's latest summary

**Decision:** one record holds a namespace's allocation, in
`src/allocation/record.rs`: the standing version, each version's number with
the moment of the task that took it, the limits that stand, and each open
duty's latest summary by its request's id. It starts empty at version 0 and
changes by `transition(record, event, at)` alone; `task(record, events, at)`
applies one task's changes in their order of arrival, then its open tells, then
its closing ones, and then
drops each duty whose `closes_by` the task's time reaches. Neither reads a
clock, a file or an engine.

A change carries a limits' file as its path and its text, and the version it
expects. Where that is the standing version and the limits' reader takes the
text, the record takes the next version with the file's limits in one step
that touches no duty; any other change changes nothing, so a version never
falls and a rollback takes a higher one. `versions` keeps numbers and moments
and no earlier limits, and the standing version is its last number. The
record keeps the limits as the reader gives them and not the file's path and
text: the ticket that carries the record in a workflow adds its carried form,
which for the limits is that path and text.

A tell carries a duty's summary. The record keeps, for each open duty, the
summary of the greatest `authority_version`, then of the greatest `number`;
an equal or lower one leaves the record equal. A summary with no work state,
which a closed record alone tells, drops its duty and keeps no numbers, so an
earlier open tell read behind it in a later task stands until the first task
at or behind its `closes_by`. The record holds no summary at or past that
moment, also one told in that task: each transition, a change's among them,
drops the duties whose `closes_by` its task's time reaches. Inside one task a
close applies behind its duty's open tells, whatever their order, so a task
that holds a duty's close ends with no summary of it.

The read-out is one pretty JSON object of `version` 0 with a line's end
behind it: `version`, `allocation_version`, `versions` (each entry's `version`
and `at`, in RFC 3339), `requested` (the resolved `instructions` and, as
`limits`, each key's entry with the file's five field names) and `actual`: for
each key with an open duty, its `scope`, `responsibility` and `holders`, each
holder's open duties counted as `active`, `queued`, `idle` and `blocked`. Keys
stand by scope and then responsibility, and holders by name; the duties that
name no holder are counted first, in one entry with no `holder`. A field that
holds nothing is left out: an empty list or no limits. A count of 0 is
written, so each holder's entry has the four words. The text lists no single
duty and names no engine.

**Reason:** the engine keeps no order between two tells of one duty and can
deliver one twice, so the record orders them by their own two numbers; a
change judged by the version alone tells a repeat from a refusal by what the
record holds, with no wait, while no further change has been taken behind
it. The four counts are written whole so a reader
tallies a holder's duties from one entry, and the order of keys and holders
makes the text a function of the record alone.

**What would change it:** a further field of the summary that orders tells, a
change that must keep earlier limits, or a reader of the read-out that needs
a count of 0 left out.
