## 2026-12-25: A record is read in by one pass over its entries, and a kept file holds the verdicts

**Decision:** no rule of `Record::read_in` walks a list for each entry of
another. The rules keep their order and their words, so a text is taken or
refused as before and by the same line. A version is found by its number, since
the rule of `versions` runs the numbers from 1 by one; the first version of a
name and the answer that counted under a version are each looked up in a map
made once; the moments that the entries state are sorted once; and what a rule
asks of the entries ahead of an action or behind it is kept along one walk of
`actions` in each direction. `Record::owed` gives, by one walk from the last
entry, the entries that are open and those of unknown end with something owed. A
duty that fails over one closes, but for an assignment that fails with no
application started, which is fixed with no close. Where no close stands and no
other item is open, `safe_pause` names the first of them in the list's order. Both
are as before.

The group of a refused answer is told by one rule, `grouped`, from the versions
that name the answer's name. The read-in asks it of the first of them alone,
found in its map, since a text that it takes holds no later version at an
earlier moment. The writer's step, by `Record::own`, asks it of each of them, as
it did before: a task's time is the engine's, and nothing in the step holds it
behind the task before, so a later version of a name can stand at an earlier
moment than its first. On a course whose tasks' times run on, the two give one
answer: the step's look ends at the first version of the name that gives the
group, and asks each version of the name where none does.

`tests/transitions/read_in_verdicts` holds the read-in to its verdicts: the
read-outs of the walk of every order of events, one edit of each, and a record
of 2,000 moves with its edits, as one line for each kind of text with a count,
the count refused and a digest of the verdicts; and the read-outs of seeded
courses under seeded edits, as one such line for each run of seeds. The read-in
that walked the lists made the file: the walk's lines in the commit ahead of the
change, and the seeded courses' by their own case over that commit's read-in. A
change of the read-in
that means to keep every verdict leaves the file as it stands; one that means to
change a verdict rewrites the lines it moves and names the texts. A line moves as
well where the walk reaches other texts, or where what a verdict prints of a
record changes; such a change makes the file again in a commit that leaves the
read-in as it stands, and names the cause.

The walk's lines leave unheld a text under two edits, a retry of an install or an
application behind a failed one and its wait, a request that names no pair, and a
record behind a resume; they hold a read's retry behind a read that found the
change absent. The seeded courses hold what the walk's lines leave, at the texts
that their seeds reach and at no others. A verdict holds no value of a record that
a later task alone reads, as the moment that named the present laying is; a seeded
course reads such a value only where a task behind one of its resumes does.

Three walks of the lists stay as they were. `Record::files` and the checkpoint's
comparison of paths each look through the paths ahead of a path. `Refused::stated`,
which the read-in reaches through the read-out it compares, looks through the
counts it has listed for each version, one for each name with more refused answers
than the record keeps.

**Reason:** a successor's turn on a resumed update and each command that reads a
checkpoint read the whole record in, and the time grew by the square of its
entries. A copy of the former read-in in the tree, to compare with, would be a
second owner of the rules; the kept file holds its verdicts and none of its
code. The rules are not merged into one walk by moments: the read-in takes a
text whose `instructions` stand in another order than their moments, and such a
walk would judge it otherwise. The moments are sorted since the retry's rule,
which asks for the first one behind a due moment, takes more than a tenth of the
read-in's time on a long record whose installs each failed once.

**What would change it:** a rule that needs more of the other entries than a
lookup or a running value gives, or a record long enough that one pass over it
is too slow, which a carried form of the record would answer. A step that held
each task's time at or behind the record's last moment would let the writer ask
the first version of a name alone, as the read-in does.
