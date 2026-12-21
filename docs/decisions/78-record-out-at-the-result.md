## 2026-12-21: `record` refuses an output at the result of the request it reads

**Decision:** this entry changes "The record's read-out at version 0, and the
verifier's two items": `record --request <id> --out <file>` refuses the result
of the request it reads as a destination, where it tells that entry. Ahead of
staging it reads the request that the read-out carries by the request's one
reader, and where the final names are equal and the destination's parent
directory, as the command reaches it, is the result's directory by device and
inode, it ends at status 1, writes nothing and names a separate output file as
the next step. The result need not stand, and a link at the destination is
not followed, since the writer replaces the link itself. It writes nothing
either where the names are equal and a directory's lookup fails, but for a
result's directory that does not stand yet, or where the read-out carries no
request that reads. The workflow, the result's writer and the formats stay as
they are. Open: every other file of the update's directories, a rename by
another party between the comparison and the write, an output on another file
system, a name that the directory folds onto the result's, and the entry the
worker writes where its process reads the result's path to another directory
than the command's.

**Reason:** the reply lays the result once and replaces no file, while
`record` links its text where nothing stands and renames it over a file that
stands (issue 78). At the result's entry a read ahead of the reply took the
reply's place, and `request` ended at status 1 with no reply over a changed
target; a read behind the reply replaced the published result. The caller
spells the destination, and a directory has more paths than the one it
resolves to (a second mount, a `..` behind a removed working directory), so
the directories are compared as the file system tells them, never as text.

**What would change it:** a result's writer that replaces, a read-out that
carries no request, or a way to ask a directory which names it folds.
