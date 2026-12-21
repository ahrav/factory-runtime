## 2026-12-21: How `record --out` publishes the read-out, as the code has it

**Decision:** this entry corrects one sentence of the entry headed `2026-12-20:
The record's read-out at version 0, and the verifier's two items`, which stays
as written. Its sentence that `record --request <id> --out <file>` "writes it
through a new file and a rename, with a call timeout of 15 seconds, the
parent's call timeout of `transfer`" reads, from "A query named":

`record` returns the read-out, and `record --request <id> --out <file>`
writes it to a new file beside `<file>`, which it links at `<file>` where no
file stands there, with 3 lookups at most where an entry came to stand, and
renames over a file that stands there, carrying that file's access bits and
neither set-ID bits, nor the sticky bit, nor an ACL; its call timeout is 15
seconds, the parent's call timeout of `transfer`.

**Reason:** the command publishes as the corrected sentence says (`replace`
and `publish` in `src/main.rs`), and the README's section on the record says
the same; the earlier sentence names a rename alone, which is the command's
way only where a file stands at `<file>`. The review of issue 22 asked the
sentence as the code has it.

**What would change it:** a `record --out` that publishes its read-out another
way.
