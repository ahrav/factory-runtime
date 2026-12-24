## 2026-12-24: A landed entry's file is a guarded record from its landing to its append

**Decision:** this entry changes "What the owner's word lifts, and a change of
a record that an entry reads". It takes nothing from that entry and only
narrows what an agent may do under it.

Each landed file under `docs/decisions/` stands in that entry's list of
records, beside the seven it names, from the file's landing on `main` to its
append: a change of such a file that takes from what an entry asks of an
agent at one of the four acts has no force without the owner's word, as that
entry says of the seven. The read of histories that that entry asks at one of
the four acts covers the history of `docs/decisions/` on `main`, and so each
file that landed there, also one that stands there no longer. The append that
the opening of `docs/DECISIONS.md` asks, which lays the file's bytes as they
stood on `main` at the append's parent and removes the file, is no such
change; a removal or a move of such a file with no such append, and an append
in other bytes, are changes of the file, read as this paragraph's first
sentence reads one. In that entry "an entry of this file" reads as an entry
of `docs/DECISIONS.md` or of a landed file under `docs/decisions/`.

**Reason:** issue 82, the two rows at medium on that entry. A landed entry
stands in a file of its own until its append; the list named none of these
files, and "this file", read in an entry's own file, named that one entry. A
change that took a sentence out of a landed entry, or altered it in the
commit of its append, stood in no history that an agent read.

**What would change it:** the owner's word.
