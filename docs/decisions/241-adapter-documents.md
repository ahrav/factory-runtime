## 2026-12-24: The workshop adapter's document states the script, and what the adapter does not check is written for the operator

**Decision:** `adapter/README.md` is the one document of the workshop adapter.
It states what `adapter/workshop.sh` and its cases do at the commit that holds
it, and a change of the script's statuses, fields, files or limits changes it
in the same change. What the script does not check stands there as the
operator's: a layout of a target around the places or the work directory, a
link of the factory's own that leads through the places, and a NUL byte in the
table or the holders' file, which a shell can drop, so that a holder's cell
reads as another name. `docs/ADOPTION.md` gives no use a new kind of evidence
for the adapter: its cases run with the runtime's, so local checks at a commit
that holds the adapter show both. The pin moves in the first step of a
release's cut.

**Reason:** a factory reads one text for what it writes and what it may rely
on. Both files are the factory's own and trusted, and that neither holds a NUL
byte is a condition it sees to, so a sentence meets the finding on it (C31 of
pull request 237) with no change of the program. No test holds the document's
words to the script.

**What would change it:** a statement of the document that turned false, which
brings a test that reads it; or a factory whose holders' file is written by a
party that it does not trust, which brings a refusal of a NUL byte into the
adapter.
