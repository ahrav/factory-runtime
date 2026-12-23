## 2026-12-22: The duty contract's review rows that issue 186 rules as limits

**Decision:** these rows of issues 36, 65 and 107, the last under pull requests
74, 79, 86 and 92, hold and stay as limits, one sentence each, by their ids (r1
and r2 are a review's rounds). None of them gives a caller of a documented
command a wrong result, but for `--out /dev/stdout` as its sentence says.

Of the commands and the reader:

- Issue 36 r1 C35, with pull request 79's second review C11: a FIFO with no
  writer at the request file's path blocks `request` until a writer opens it,
  ahead of any state of an update.
- Issue 36 r1 C17: the check of a request's paths resolves each prefix of a
  path that does not stand in turn: of its `target` and of the directory of its
  `result`, which the text's bound of 196,608 bytes alone bounds.
- Issue 65 r1 C4 and r2 C2, and the check of C1's repair on a longer staging
  name: the staging name adds the process id, a count and `.tmp` to the output's
  name, so an `--out` whose name nears the file system's 255 bytes ends
  `record` at status 1 with that name and nothing written.
- Issue 65, the inline review's finding 5: `--out /dev/stdout` over an output
  redirected to a regular file names a link, which a caller with the right to
  write in that directory replaces with the record's file, at status 0, while the
  redirected file stays empty; `--out -` is the way to standard output.
- Pull request 79's second review C1, with its run 1 C1 and run 2 C9: where the
  look at an over-long file's size fails, the refusal is that look's error and
  not the text's bound.
- Pull request 79's second review C9 and run 1 C2: the error for bytes that are
  not UTF-8 keeps the bytes it read, at most the bound, and its
  debug form shows them; the command prints the error's words.
- Pull request 79's run 1 C4 and run 2 C8: a regular file that yields more
  than the bound and states a size within it, as one below `/proc`, is refused with
  `more` for its size, and no case shows it.

Of what the cases do not show:

- Issue 36 r1 C14: no case ties a refused input's failure to the first workflow
  task. r1 C21: a text that is no JSON object is refused in the reader's cases and
  not on the stack. The check of the critical finding's repair: that unit case
  fails where the temporary directory does not stand, as the tests' helper does.
- Issue 65, the check of C1's repair on a stale test directory: a case whose
  directory is named by the process id alone fails where one of that name stands.
- Pull request 74's round C9: no stack case stands at the cap itself. C3: no
  case reads the size of the task's completion that carries a read-out.
- Pull request 79's second review C10 and run 1 C9: no case gives the reader a
  short read ahead of the file's end, and none counts the bytes it reads past
  the bound.
- Pull request 86: no case runs the command from a removed working directory
  (round C1's test), nor watches for a staging file made and removed (round C14),
  nor gives a bare name with no stack (round C17), nor a bare name from another
  directory than the result's (second run C23), nor reads the command's status and
  line where nothing is compared (C6). One row of a plain case asks `/proc`, as the
  suite does elsewhere (C8), and the carried request is held by one fixed path
  (C17). The entry on the guard does not say that the output's parent is looked up
  first (C19).
- Pull request 92: the cases of the modes that a request lends run at umask 022,
  and one thread of one case at 077 (round C26 and C14, second run C18). The
  directories of the unit cases are named by the process id, and one stays where
  its case fails ahead of removing it (second run C7, first run C14). The
  narrowed request's cases hold the lookup of the mode behind the first
  sync and behind the lock's wait, and not behind each sync of the walk (second run
  C9, first run C9). No row gives a request file a set-ID or sticky bit (second run
  C14), the narrowed request's cases read the nine access bits alone (C13), the
  matrix asks the modes by a call of its own beside the entries' final bits (C16),
  and each call site takes its half of a pair of numbers that no type names (C21).

The worker's notice at its stop says that the worker "polls for no new task, runs
one that a poll standing at the signal still hands it", which changes the words
"takes no new task" of the entry "SIGHUP stops the worker, a command's group ends
with its leader, and what the stop relies on"
(`docs/decisions/87-worker-stop-signals.md`), which stays as written.

**Reason:** issue 186, unit (c). Each was read again on the tree of this change.
A limit that stands in an issue alone is lost to a reader of the project when the
issue closes. The further rows that hold are the tests' strength, style,
refactors and costs, which bind no later change; pull request 222 names each.
Five of the limits that the ticket lists for pull request 92 hold no
longer, since unit (a)'s cases set their umask in a child: round C27, first run
C7, second run C3 and C8, and the half of C14 on a link.

**What would change it:** a caller whom another of them gives a wrong result, or a
change of the place that a limit names, which takes the limit with it.
