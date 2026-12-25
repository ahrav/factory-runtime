## 2026-12-25: The version behind a resume's mark counts as a resume's only by a cause that a resume raises it by

**Decision:** an application whose reason is that the installation the duty left may have run it is
the one that a resume entered only where the version behind it was taken by the cause `resume`,
`deadline` or `close`. `Record::read_in` refuses at `actions` a text that holds such an application
ahead of a version by another cause, where the rules tried ahead of that one take the text. It asks
this in its one pass over `actions`, in the rule that places that application, of the next version
that the pass looks up by its number for each entry, so it adds a comparison and no look-up.

Before, the reader asked the reason alone. The version behind the mark then had what only a resume
gives: entries may stand behind the duty's deadline and ahead of its handoff while that version
waits for its install; its install may end behind the request's deadline; and until an install
returns the duty's timer may stay open behind its deadline, and the duty may end with no result. A
record edited by hand to give that version to a transfer kept them all.

The three causes are the ones that the version can have behind a resume's first task, by the
writer's lines in `src/update/record.rs` at this change. `Record::reckon` raises it:

- by `close` (line 2260, through `Record::fail`, which takes it at line 2701), at or behind the
  request's deadline or on a cancel request;
- by `deadline` (line 2267), at or behind the duty's deadline where no task had read it, the
  assignment is open and another than the successor holds the duty;
- by `resume` (line 2274), where neither of those took one.

The deadlines are read ahead of the task's answers and transfers. A cancel request is read behind
them: it takes out the version that they met, whose install no driver started, and the close takes
the same number, while an answer keeps the reason that it was refused by.

The writer raises a resume's version by no fourth cause. A transfer in that task is judged behind
`Record::reckon` (line 2355), and `Record::refusal` refuses it until the install has returned (line
2375).

This follows the entries of issue 326 (`326-read-in-one-pass.md`), whose one pass kept the former
reader's rule, and of issue 332 (`332-resumed-record-reads-in.md`), whose rule of the completing
read stays as it is. No writer and no read-out's form changes, and an update gets the same commands
but for one that an earlier build resumed from a record edited so: the row of issue 355 in
`docs/REPLAY-BREAKS.md` states that break.

This change moves ten lines of `tests/transitions/read_in_verdicts`, as the entry of issue 326
provides for a change that means to change a verdict. They move by 15 texts of the seeded courses,
each a resumed duty's read-out in which one edit turned the cause of the version behind the mark
from `deadline` to `transfer`:

- five read in before and are refused at `actions` now: `seeded-11250` texts 579 and 8834,
  `seeded-12500` text 13334, `seeded-13750` text 31251 and `seeded-15000` text 5757;
- ten were refused at `open` and are refused at `actions` now, which is tried first: `seeded-2500`
  text 26994, `seeded-5000` text 1868, `seeded-7500` texts 17145 and 22235, `seeded-8750` text
  23340, `seeded-10000` text 15149, `seeded-11250` text 15921, `seeded-12500` text 15593,
  `seeded-13750` text 25505 and `seeded-18750` text 25396.

No text that the writer makes was found refused: `tests/resumed_walk.rs` broke no rule over 160,000
seeds, with 1,126,405 records read in and 13,314 of them resumed, nor over 3,000,000 seeds, with
21,108,750 read in and 249,451 resumed. That is what those runs reach and no proof.

**Reason:** `docs/MIGRATION.md` admits those entries only for the time in which the version that a
resume raised waited for its install's return, and no resume raises a version by a transfer.
Counting the mark for the first two of these only where the cause fits, with no refusal of its own,
was weighed and set aside: a text whose mark stands ahead of a transfer's version would still read
in wherever it claims neither, and the text of issue 355 would be refused at `versions`, for a late
handoff, and not at the mark that is false.

**What would change it:** a resume whose first task can take its version by a further cause, which
the rule would have to name.
