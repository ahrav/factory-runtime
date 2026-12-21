## 2026-12-21: `record` refuses an output at the result of the request it reads

**Decision:** this entry changes "The record's read-out at version 0, and the
verifier's two items": `record --request <id> --out <file>` writes the
read-out at every destination but one. Ahead of staging it reads the request
that the read-out carries by the request's one reader, and where the
destination's parent directory and the result's resolve to one directory and
the final names are equal, it ends at status 1, writes nothing and names a
separate output file as the next step. Neither entry need stand, and a link
at the destination is not followed, since the writer replaces the link
itself. The workflow, the result's writer and the formats stay as they are.
Every other file of the update's directories, a rename by another party
between the comparison and the write, and an output on another file system
stay open.

**Reason:** the reply lays the result once and replaces no file, while
`record` links its text where nothing stands and renames it over a file that
stands (issue 78). At the result's entry a read ahead of the reply took the
reply's place, and `request` ended at status 1 with no reply over a changed
target; a read behind the reply replaced the published result. The caller
spells the destination, so the comparison is of resolved parents and names,
as `check_paths` compares the runtime's directories: a comparison of text
passes every other spelling of the result's path.

**What would change it:** a result's writer that replaces, a read-out that
carries no request, or a file system that folds two names of a directory
into one entry, where names compared as bytes pass the guard.
