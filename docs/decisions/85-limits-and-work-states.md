## 2026-12-21: A factory's limits stand in one plain file, and an open duty has one of four work states

**Decision:** a factory's limits are read from one plain JSON file of
`version` 0 by the request's reading rules: `version` first, then every other
fault refused by its field's name, a field of an entry as `limits[<n>].<field>`,
an entry that is no object as `limits[<n>]`, and a key that stands a second
time by the later entry's `limits[<n>].responsibility`; a text that is no JSON
object is refused with no field named. The file holds `instructions`, a
directory read against the file's directory, and `limits`, a list of entries
of `scope`, `responsibility`, `leads_at_most`, `held_at_most` and
`spare_seconds`, all required. `scope` and `responsibility` are ids by the
rule of a request's own, with no bound of bytes; the two bounds are whole
numbers of 1 or more; `spare_seconds` is whole seconds, 0 among them, and at
most the 100 years of a request's `deadline_seconds`. An empty list is taken
and rules no key. Two limits are equal where `instructions`, as the path the
reader gives with `.` parts dropped and nothing read from the file system, and
the entries, as a set by key, are equal; a `..` is not folded. The reader
reads the file's absolute path and its text alone. The limits stand in the
module `src/allocation/`.

An open duty's record has one work state, the first that holds of what it
keeps open: an application or a verification, `active`; a laying or the
resolution of the address, `queued`; the holder's answer, `idle`; timers
alone, `blocked`. A closed record has none, also while its reply is open. A
record whose assignment keeps the resolution open has no holder yet and reads
`queued`: the runtime's own step stands ahead of any holder's turn, as a laying
does. `may_move` holds where the record is held, no answer counted in its
present assignment and no task read the duty's own deadline. A duty's summary
is made from its record and the count of its tells alone; it reads the address
from the record's request.

An open install, the kind the transfer of authority added, reads `active`: an
install is an action on the target. A record in the state `moving` whose
install's attempts are spent keeps timers alone and reads `blocked`.
`may_move` is false in the state `moving`: a moving duty is not held. A duty
that a transfer took over an open application is assigned anew, so it may
move again once its install returns, where no task read its deadline.

A close's install and a close's read, which the read ahead of a retry added,
read `active`: each is an action on the target. The state `closing` reads its
own word, ahead of `unassigned`, `moving` and `held`, and `may_move` is false
in it: a closing duty is not held. An application or a verification that an
answer made due, while the driver's step of its task has not started it,
keeps the request's timer alone and reads `blocked`, as the first sentence
that holds names it. The answer that counted ahead of a transfer over an open
application stays named for the result, so `may_move` reads the open
assignment rather than that name.

**Reason:** the file is the one input of the budget, read by the one set of
rules every file of the runtime is read by, and the four words are what the
counts of the allocation read. The resolution comes ahead of any holder's
answer, so `blocked`, which says a timer alone moves the duty, and `idle`,
which says a person's answer is awaited, would each misstate it.

**What would change it:** a further kind of open item or state, which takes an
arm of the work state, or a ruling that names another word for a record that
keeps the resolution open.
