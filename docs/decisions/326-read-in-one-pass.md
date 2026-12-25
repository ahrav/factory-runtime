## 2026-12-25: A record is read in by one pass over its entries, and a kept file holds the verdicts

**Decision:** no rule of `Record::read_in` walks a list for each entry of
another. The rules keep their order and their words, so a text is taken or
refused as before and by the same line. A version is found by its number, since
the rule of `versions` runs the numbers from 1 by one; the first version of a
name and the answer that counted under a version are each looked up in a map
made once; the moments that the entries state are sorted once; and what a rule
asks of the entries ahead of an action or behind it is kept along one walk of
`actions` in each direction. `Record::owed` gives, by one walk from the last
entry, the entries over which a duty that ends closes, and `safe_pause` names
the first of them in the list's order, as before.

`tests/transitions/read_in_verdicts` holds the read-in to its verdicts: the
read-outs of the walk of every order of events, one edit of each, and a record
of 2,000 moves with its edits, as one line for each kind of text with a count,
the count refused and a digest of the verdicts. The read-in that walked the
lists made the file, in the commit ahead of the change. A change of the read-in
that means to keep every verdict leaves the file as it stands; one that means to
change a verdict rewrites the lines it moves and names the texts.

What the file leaves unheld: a text under two edits, a retry behind a failed
entry and its wait, and a record behind a resume. The walk of every order holds
none of the last two; other cases read such records in.

Two walks of the lists stay as they were, `Record::files` and the checkpoint's
comparison of paths: each looks through the paths ahead of a path.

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
is too slow, which a carried form of the record would answer.
