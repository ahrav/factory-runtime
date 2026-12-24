## 2026-12-22: An answer's name in a duty's record holds at most a holder's bytes

**Decision:** an answer in a name of more than 200 bytes is an answer in nobody's name: the record
keeps its entry `refused`, with no name and no version, and with that reason unless the duty is
closed or closing, which the record names first. The bound is a working value and the one
that a request's owner and successor, a holders file's names and a transfer's name hold to
already. `answer` refuses a longer `--as` at status 1 ahead of its connection, in the words that
refuse a transfer's name. The record's read-in refuses a read-out whose answer states a longer
name. This changes which message is an answer in the entry "A transfer is one update, and one task
reads in one order".

**Reason:** every answer that reaches an update stands in its record with its name, and the
read-out travels as one message under a cap of 1 MiB. Sixteen answers in names of 131,000 bytes
held a read-out above that cap for good (issue 65), and any party that reaches the server could
send them. No holder of a duty that this build carries has a longer name, so no such answer can
count there. The name is left out
and not cut: a cut name could read as another's. What bounds the count of the answers is another
change's, issue 186's.

A stored answer in a longer name is judged anew on replay as in nobody's name. Where the duty's
history replays on this build, that answer was refused before as well, so its entry reads
otherwise and no command of the workflow changes. A duty that v0.1.0 resolved to a longer name
does not replay on this build, by the rule on a resolved pair and ahead of any answer
(`docs/UPGRADING.md`). A checkpoint that an earlier build wrote with such an answer does not read
in; an export under this build writes the set anew where the duty's history replays on it and the
duty stands at a safe pause.

**What would change it:** a holder's name that the request's reader lets be longer.
