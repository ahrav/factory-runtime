## 2026-12-24: The read-in takes a resume's read for the completing one only where an answer of the checkpoint's set stood

**Decision:** `Record::read_in` rebuilds a result by the writer's rules, and the writer completes
an update on a read that states the change present only where an answer stood at that read. Behind
the entry that a resume adds, the reader tells that by the versions: the read completes the update
only where an answer counted under a version at or below the entry's, which the checkpoint's set
carried; an answer behind the resume counts under the raised version or a later one, behind that
read. Where such an answer counts and the duty ends ahead of the application's start, by a cancel
request in the answer's own task or by the request's deadline behind a transfer in that task, the
reader rebuilds the writer's result, `failed` at `application` in that answer's name with the
effect that the resume's read stated, whether the reply wrote it, ended with no result or is open,
and `export` writes the closed duty's set. The writer and the read-out's form stay as they were.

Three entries stay as written. The resume's (`52-resume.md`) states the writer's rule, which the
reader now follows. "A cancel request is taken as the request's deadline" (issue 185) fails the
assignment where an answer of the request's own task counted and no application started: the entry
that a resume adds is an application of the record, so on such a duty the stage is the
application. "A closed duty is read and exported whatever an earlier attempt of it read" (issue
119) now holds for this duty too.

**Reason:** the reader took the resume's read for the read that completed the update once any
answer had counted, whenever it counted. It rebuilt `completed` for a duty whose record and result
file state the failed application and refused the closed record at `result`, so `export` ended at
status 1 with no set (issue 332); with no result written, the record read in held `completed`
unseen. The versions give the order where the moments cannot: one millisecond can hold the read
and the answer. Weighed and set aside: a writer that fails such a duty at the assignment, whose
result would be silent on a change that the record's own read found.

**What would change it:** a reader that takes the entries in one pass and in their order (issue
326), which places an answer behind a read with no version.
