## 2026-12-24: A landed entry's file is a guarded record from its landing to its append

**Decision:** this entry changes "What the owner's word lifts, and a change of
a record that an entry reads". It takes nothing from that entry and only
narrows what an agent may do under it.

Each landed file under `docs/decisions/` stands in that entry's list of
records, beside the seven it names, from the file's landing on `main` to its
append: a change of such a file that takes from what an entry asks of an
agent at one of the four acts has no force without the owner's word, as that
entry says of the seven. The read of histories that that entry asks at one of
the four acts covers each such file over that time, and it reads the entry
that the append lays into `docs/DECISIONS.md` against the file's bytes as
they landed: an append in other bytes that takes from what the entry asks is
such a change. The append that the opening of `docs/DECISIONS.md` asks, in
the bytes that landed and with the file's removal, is none. In that entry "an
entry of this file" reads as an entry of `docs/DECISIONS.md` or of a landed
file under `docs/decisions/`.

**Reason:** issue 82, the two rows at medium on that entry. A landed entry
stands in a file of its own until its append; the list named none of these
files, and "this file", read in an entry's own file, named that one entry. A
change that took a sentence out of a landed entry, or altered it in the
commit of its append, stood in no history that an agent read.

**What would change it:** the owner's word.
