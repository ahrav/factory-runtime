## 2026-12-24: A duty whose working directory is lost is resumed by rebuilding it, and no attempt takes a path that the record names

**Decision:** a duty whose working directory is lost with its installation, the
request's file and the `assignments/` and `runs/` beside the result, is resumed
from its checkpoint as any other. The target, the version stored beside it and
the result's path have to stand. This changes one point of the entry "A duty is
resumed from its checkpoint by one workflow that raises the version once,
installs it and reads the target first" (`52-resume.md`), whose documents asked
that the files the record names stand.

An attempt's number lies above each that stands in its stage's directory, as
before, and above each that an entry of the record of the same kind names by its
`evidence`. The record gives that number from its entries, by the runner's one
reader of an attempt's name; the driver hands it to an install, an application
and a read in the activity's input; the runner counts on from the higher of the two.
The record gains no field and the runner keeps no state. This
takes the half that `169-runner-and-course-rows.md` left of two rows of issue
17, round 1's C3 and round 2's C45, on a number that comes back once the highest
attempt is removed. A number that no entry names can still come back: an attempt
that ended with no evidence is named by none.

The input of the three activities changes with no reader of the earlier form,
which is a declared break (`docs/REPLAY-BREAKS.md`, the row of issue 189).

`resume` lays none of the checkpoint's copies. The copies stay in the set for
one workload, a duty that is to be exported again behind its recovery, and the
operator lays them ahead of the resume (`docs/MIGRATION.md`, "Rebuilt or
restored"). The maintainers confirm this recommendation in the review.

**Reason:** the runner read the disk alone, so over an emptied directory the
first attempt behind a resume took the path of an earlier entry, and the record
then named one file as the evidence of two actions. The record is the one place
that still holds those paths where the disk is lost. A floor in the record's
open items would have changed its read-out for a number that its entries give
already.

A comparison from one pause, whose measures stand in the change's pull request,
ran the rebuilt duty beside one with its copies laid back, one whose files
stood and one that was not interrupted. All ended verified with the change once.
The copies brought the verified end no nearer, since a resume installs, reads,
lays and verifies anew whatever stands. What they prevent is one refusal: a
later export of a rebuilt duty names files that are gone. A restore inside
`resume` would spare an operator that step and add a second way to take a duty
up, for a second move that nobody has yet needed.

**What would change it:** a duty with a lost working directory that is moved a
second time as a common case, which asks for the restore inside `resume`; an
entry that names an attempt with no evidence, which would let no number come
back; or a verification that costs enough that a resume must not make it anew.
