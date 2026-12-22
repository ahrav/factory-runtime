## 2026-12-22: A duty whose install spent its attempts stands at no safe pause

**Decision:** `record::safe_pause` refuses an open stage that keeps nothing but its two
deadlines' timers open: the duty moves to a version whose installs spent their attempts. So
`export` and `next` refuse it, at any moment, by one line of its own and not as a wait: the
version, the failed installs by their entries' numbers, and the two ways on, a transfer to
another name or the deadline that moves the duty with its due moment, the duty's where it hands
the duty to the successor, else the request's. This changes one sentence of the entry "A wait
between two attempts is no safe pause" (2026-12-22, issue 135), "A duty whose install spent its
attempts waits for nothing and stays at a safe pause, as before the wait"; the rest of that
entry stands, and such a duty still waits for nothing. It reads the predicate of the parent's
D4, "timers and the awaited answer and nothing else", for a stage that awaits no answer.

**Reason:** Ahead of this change the export wrote such a duty's checkpoint at status 0, and
`next` refused the same set ahead of the duty's deadline, since no line of `next` states a duty
that nobody can answer and no worker's task moves (issue 165). One predicate judges a record for
both commands, so the two give one verdict, and the reader of a checkpoint is told what moves
the duty on and when. Weighed and set aside: a line of `next` for the state, which would name
an action for nobody, and the export alone refusing by a test of its own beside the predicate.

**What would change it:** a resume that takes such a duty up under the next authority version
(issue 52) and gives `next` a line for it.
