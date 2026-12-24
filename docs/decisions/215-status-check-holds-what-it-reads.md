## 2026-12-24: The check of a release's status holds what it reads to an id, a bound and a regular file

**Decision:** `release/status.sh` holds the text that it parses of a table or a record to the bytes of
the object that the view's tree names, by its id and with no NUL byte in it; each to 1048576 bytes, a
working value; and the clone's grafts path to a regular file or none. Where a hold fails, the check
ends at status 2 with one line. The entry "A release's records are made at its tag's commit, behind the
tag, and a check that cannot read its history gives no result" says that the check "walks no other
object", and stays as written: this holds the files that the check opens, and no commit or tree.

**Reason:** an adopter reads a release by this check, and a wrong read of it is a wrong word on a
release. Git gives the bytes that stand under an id unhashed and waits at a FIFO; a shell drops a NUL.

**What would change it:** a git that hashes what it reads, or a record that needs more bytes.
