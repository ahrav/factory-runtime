## 2026-12-24: The read-in takes a resume's read for the completing one only where an answer of the checkpoint's set stood

**Decision:** `Record::read_in` rebuilds a result by the writer's rules, and the writer completes
an update on a read that states the change present only where an answer stood at that read. Behind
the entry that a resume adds, the reader tells that by the versions: the read completes the update
only where an answer counted under a version at or below the entry's, which the checkpoint's set
carried; an answer behind the resume counts under the raised version or a later one, behind that
read. Where such an answer counts and the duty ends ahead of the application's start, by a cancel
request in the answer's own task or by the request's deadline behind a transfer in that task, the
reader rebuilds the writer's result, `failed` at `application` in that answer's name, whether the
reply wrote it, ended with no result or is open: with the effect that the resume's read stated
where the duty ends with no close, and else with the close's. `export` writes the set once the
reply has ended. The writer and the read-out's form stay as they were.

Of the landed entries, this one narrows a sentence of "A cancel request is taken as the request's
deadline" (issue 185), which stays as written: where an answer of the request's own task counted
and no application started, the failed stage is the assignment, but on a duty that a resume took
up it is the application, by the writer and by part 4 of `docs/contract/v0.md`. Part 6's sentence
of that course ("Where no application had started before, the result then reads `failed` at
`assignment`") gains the exception in its own words. It leaves the resume's entry
(`52-resume.md`), whose rule of the completing read the reader now follows, and "A closed duty is
read and exported whatever an earlier attempt of it read" (issue 119), which now holds for this
duty too.

**Reason:** the reader took the resume's read for the read that completed the update once any
answer had counted, whenever it counted. It rebuilt `completed` for a duty whose record and result
file state the failed application and refused the closed record at `result`, so `export` ended at
status 1 with no set (issue 332); where the reply had ended with no result, the record read in
held `completed`, and `next` printed `none completed` for its set. The versions give the order
where the moments cannot: one millisecond can hold the read
and the answer. Weighed and set aside: a writer that fails such a duty at the assignment, whose
result would be silent on a change that the record's own read found.

**What would change it:** a read-out that states the order of a counted answer and a read across
its two lists, inside one millisecond too. The reader's rewrite to one pass (issue 326) carries
this rule as it is.
