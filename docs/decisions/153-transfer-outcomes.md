## 2026-12-22: A transfer's outcome carries its call's token, and a refusal ahead of its version is sent once more under one further id

**Decision:** the input of `transfer` carries a token of the call that sent
it, and each outcome of the handler carries that token back: a taken one with
the stage open behind it, a refusal by value with the version it was judged
at. An outcome with another call's token is replayed, and `transfer` prints
its line in the past tense behind the mark `replayed`; the taken line says
whether an instruction is laid for the new holder or the holder is asked
nothing; a taken outcome of another holder or version than the call's is
none of this transfer's, at status 3. Behind a replayed refusal judged at a
version below `--expect`, the command reads the record's
`authority_version` once, within `record`'s bound; only where it shows
`--expect` does it send the transfer once more, under the further id
`transfer-again-<n>-<name>`, the one for that `--expect` and name, and end
with that outcome; where it shows a later version, the command asks once for
the outcome that stands under the further id, by a poll that starts no
update, and ends with it behind `replayed`, or with the first refusal where
none stands. A call sends
again at most once. The change is a declared break of replay: the update's
input and its outcomes change form, with no path for the earlier form, and
an update that an earlier build began is not carried across.

No id is freed. The server keeps an update's outcome under
its id for the life of the execution, so a refusal by value stays its id's
outcome and the same id returns it to every later call. The further id is
the one way past it: one more id for an `--expect` and a name, sent only
behind such a refusal judged below the version that now stands, so a
transfer spends at most two of the server's ids for an `--expect` and a name.
Once the further id holds a refusal of its own, nothing frees it either: what
remains is the record and a move at the version that stands, or a transfer
to another name under the standing version and then one from that name.

**Reason:** issue 153, unit (b), and the readers' ruling that a refused
transfer judged at a version below the one that stands is sent once more,
under one further id for that expected version and name. A token in the
update is the one mark a caller can tell its own outcome by, since the server
returns the first outcome under an id whatever input a later call carries
(issue 90, #43's C26); the further id travels in the engine's update like the
first, so no store, timer or queue of the runtime's holds it. On the local
stack with the server's bound of updates lowered to 3 in a scratch copy of
`stack/dynamic.yaml`, a refusal by value in the handler counted as one update
toward that bound and a refusal at the door counted for none.

**What would change it:** a server that lets an id's outcome be removed, a
refusal that a repeat of the first id would cure, or a caller that needs more
than one second sending for an `--expect` and a name.
