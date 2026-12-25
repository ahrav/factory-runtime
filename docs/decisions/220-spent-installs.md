## 2026-12-25: A transfer to the holder that stands takes the next version once that version's installs are spent

**Decision:** `transfer --to <name> --expect <n>` is taken where `<name>` holds
the duty at version `<n>`, the duty is `moving`, and the three installs of that
version have ended `failed` or `unknown`. It takes version `<n>` + 1 for that
holder with an install of its own, by the step that every transfer takes. In
every other state a transfer to the holder that stands is refused by the words
it had: ahead of the third install's end, in the wait for the next one, over a
`held` duty, and over a duty that a resume took up and none of whose installs
has returned, which takes no transfer for any name. The count of the duty's
moves holds for it as for any move.

This changes one sentence of "A line at status 1 opens with one of six words, and
the first word is the contract's" (2026-12-24): "No transfer takes a further
version for the same holder." Its line at `invalid`, which named a transfer to
another name and one back as the way on, goes with it. At the count of the
duty's moves the line of such a call is the refusal of that count, which says
what remains and names no transfer.

A refusal by the holder's name can stand as the kept outcome of a transfer's id,
where the transfer was judged in the handoff's own task. The command tells that
state by the record that it reads behind that refusal already: over spent
installs it sends once more, under the one further id of that version and name;
where the duty has moved on or no record was read, it asks for the outcome under
that id. A refusal at the door leaves no event and no outcome under the transfer's id, so
where the installs were spent between that refusal and the read, the command
sends once more under that first id. Under the further id the transfer would be
taken as well, but the same command again would go under the first id, meet the
door and read `stale` of a transfer that was taken; the contract has it return
the first outcome. The command tells the two refusals apart by what the engine
gives of the update under the first id, an outcome or an error with none, and by
no word of the line. It sends at most twice: a refusal of the second sending ends
it.

A checkpoint reads in with two versions in a row of one holder by a transfer only
over three such installs of the earlier one. No patch is taken: no handler of an
earlier build could reach this case, so every earlier history replays as
written. A history that holds such a transfer does not replay under an earlier
build, a declared break of replay.

**Reason:** a target that was away for some seconds spent the three installs, and
nothing started one again when it came back. The way on was a transfer to a third
name and one back: two versions, and an instruction laid for a name that was to
do nothing. The holder's name alone says nothing of whether a move is owed, and
the record holds what does.

**What would change it:** an install that starts again by itself where the target
answers, which would leave no spent version to move on.
