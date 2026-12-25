## 2026-12-24: A line at status 1 opens with one of six words, and the first word is the contract's

**Decision:** each line at status 1 of `request`, `answer`, `transfer` and
`record` that names a request reads
`request <id>: <word>: <what stands>; <the next step>`, with one of the words
`stale`, `early`, `same`, `ended`, `unknown` and `invalid`, working values. The
first word is the contract's (its part 6); the words behind it stay outside
(part 7). A line at status 3 takes none, and so do two at status 1 of which
none of the six is true: an `answer` whose call failed by another status than
a not-found or a refusal of its arguments, which the server can have taken but
where that status states a refusal, and an `answer` or a `transfer` behind whose
not-found the engine gave no word of the update.

The command writes the word from what the outcome, the engine's answer and the
record carry. No payload and no command of a workflow task changes: the class
of a refused transfer is read from the record's own reason, whose forms one
case holds against the record's own steps. The step of `early` for a duty with
no holder is a record that reads a holder, since such a record reads version 1.
A transfer that a resume's install holds back is `early` too.

Behind the refusal that the call's own holder has the duty, and behind no
other, `transfer` reads the record once. Where that version's installs are
spent the call is `invalid`, and the line names the way on: a transfer to
another name and one from that name back. No transfer takes a further version
for the same holder.

`export` ends at status 3 with `record`'s line where no record came of its
query, and takes that query's answer by the function that `record` uses, so
the refusal of a read-out by its size has one spelling. `answer` refuses ahead
of its connection a name that no holder can have and the version 0.

This entry changes one sentence of the entry of 2026-12-23, "What a laid file
tells its holder, and the notice a former holder is left". That entry has the
line of `answer` and its usage say that status 0 is the server's taking and not
the record's counting, and name the command that shows the verdict. The usage's
paragraph on `answer` says so still and names that command. The line itself
says what must hold for the answer to count, and names no command; the status
stays.

**Reason:** issue 153, unit (c). A script read status 1 as one end where six
different steps follow, and the rest of the line promised it nothing. A
wrong word would send a script the wrong way, so a line whose end the command
does not know says that much and takes none. A class of its own in the
outcome was not taken: it changes what a history holds, and an update that an
earlier build began would not replay.

**What would change it:** a seventh step that none of the six names, an
outcome that carries its class for another reason, or `answer` ending by the
record's verdict (the issue's unit (d)).
