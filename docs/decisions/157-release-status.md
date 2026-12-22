## 2026-12-22: What the project states of a release today, as a table on `main` and a reader's check

**Decision:** `release/status.tsv`, read on `main`, holds a row a release,
`current` or `withdrawn`, with the commit its tag names and issues: in a
withdrawn row the one that holds the reason, in a current row those that state
a limit of the release. A row of a kind of evidence stands only to withdraw
that kind's record, and a withdrawn row stays. `release/status.sh`, a script of
POSIX `sh` over `git`, `awk` and `sed`, takes a reader's pin and the kinds its
use rests on and reads at one view of a clone whether the tag names the pinned
commit, whether the project has withdrawn the release or a record, whether each
kind's record was made at that commit and on the reader's platform, and between
which two commits its run stands. It ends at 0 for `current` alone, reads no
clock and grants no use. The fifth act behind a landing adds a release's row,
and no cut does. Two cases of `tests/release.rs` hold the table's form, and
`tests/status_check.rs` runs the check on repositories that it makes. A short
`--ref` is the remote-tracking branch of that name alone, since by git's rules
a tag of the name would give another view. The check words each bound on a run
or a withdrawal as one by the dates that the commits state. Each change of the
table runs `release/withdrawals.sh` at its head ahead of its landing, which
ends above 0 where a row that `main` reads `withdrawn` is not held there byte
for byte.

The column is `issues` and not `cause`, under which the issues of a current row
would read as the cause of its being current. The table types no day: the bound
the check prints is the table's landing, which git holds with its committer.
The first row names the issues that the release's text on the review host lists
under its known limits.

**Reason:** a tag's tree cannot say that its release was withdrawn later, and a
reader who composes the answer from git alone needs a command for each
question and has none for the withdrawal, which stood in no file. One file on
`main` is read by a fetch, with no account and no service, and a statement that
nobody has to renew does not lapse by neglect.

**What would change it:** a release signed by the project, whose status would
be signed as well; a withdrawal whose own day a reader needs from the check,
which would ask for the landing of a row; or a second table of the project that
states a release's state.
