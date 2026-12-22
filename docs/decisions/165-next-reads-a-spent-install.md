## 2026-12-22: `next` reads a duty whose installs are spent

**Decision:** `next` reads at status 0 the set of a duty that moves to a version whose installs
spent their attempts and none of whose entries owes anything, and says what moves the duty on,
since such a
duty is at a safe pause: its record keeps its deadlines' timers open and nothing else, and no
action is open or owes. Spent installs alone are no safe pause: an older application of unknown end
that no install fenced still owes, and so does the mark of a resume whose own installs are spent,
and `next` and `export` refuse either with that entry named.

**Reason:** `export` writes such a duty's set by `record::safe_pause`, as the entry "A wait
between two attempts is no safe pause" (2026-12-22, issue 135) has it, and `next` refused the
same set ahead of the duty's deadline (issue 165). The line names the holder, the version, the
failed installs, and a transfer or the deadline that moves the duty. Weighed and set aside: a
predicate that refuses such a duty, which would hold back a checkpoint of a duty with nothing
under way at the target.

**What has changed since:** the resume of issue 52 takes such a duty up in its assignment, under the
next authority version, and refuses one that stands in its verification, which `export` and `next`
take. The line still names what moves the duty in its own course, since a resume
is a start on another installation, whose own lines say whether it takes the set.
