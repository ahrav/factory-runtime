## 2026-12-24: What "follows no link" means of a holder's place in the workshop adapter's entry

**Decision:** in the entry "A workshop adapter in the shell, pinned to v0.1.0 by a release's name and
a binary's sum", "follows no link there" means that `adapter/workshop.sh` opens nothing in a holder's
place through a link, for a read or for a write. Its tests of a name's kind and its change into a
place look up what a link names before they refuse it, and read no byte through it.

**Reason:** the shell's `[ -f ]` and `cd -P` follow a link, so one to a file system that does not
answer holds that run. The program stays as it is; its header and `docs/TRUST.md` say the same.

**What would change it:** a run that such a link held, which asks for a look-up that follows none.
