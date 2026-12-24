## 2026-12-24: The check of a release's status holds what it reads to an id, a bound and a regular file

**Decision:** `release/status.sh` ends at status 2, with one line, where the bytes of a table or a
record do not hash to the id that the view's tree names, where one is above 1048576 bytes, a working
value, or holds a NUL byte, and where the clone's grafts path names what is no regular file. The entry
"A release's records are made at its tag's commit, behind the tag, and a check that cannot read its
history gives no result" says that the check "walks no other object", and stays as written: this holds
the files that the check opens, and no commit or tree.

**Reason:** an adopter reads a release by this check, and a wrong read of it is a wrong word on a
release. Git gives the bytes that stand under an id unhashed, and waits at a FIFO; a shell drops a NUL.

**What would change it:** a git that hashes what it reads, or a record that needs more bytes.
