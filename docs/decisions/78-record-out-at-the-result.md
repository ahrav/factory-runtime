## 2026-12-21: `record` refuses an output at the result of the request it reads

**Decision:** this entry changes "The record's read-out at version 0, and the
verifier's two items": `record --request <id> --out <file>` refuses the result
of the request it reads as a destination, where it tells that entry. Ahead of
staging it reads the request that the read-out carries by the request's one
reader, and where the destination's parent directory, as the command reaches
it, is the result's directory by device and inode and the final names are one
entry there, it ends at status 1, writes nothing and names a separate output
file as the next step. The names are one where their bytes are equal; where
the directory carries the case-folding attribute (`FS_CASEFOLD_FL`, read by
`FS_IOC_GETFLAGS`) and the names are equal lowercased by Unicode's rule, which
a file system that answers the call as not supported never is; or where a look
at each name, no link followed, finds one file of one link, which tells a
result that stands whatever the attribute says. A file of more links is
another entry, and a link at the destination is not followed: the writer
replaces a link to a file, and a link that points to nothing it does not
replace, since its own link meets that name on each try and nothing is
written, at status 1. It writes nothing either, and ends at status 1 with
`<out>: not compared with the result: <error>`, where the names are one
without regard to case and a directory's lookup or the call fails, or a parent
is no directory, but for a
result's directory that plainly does not stand yet: its first component that
does not resolve is no entry at all, no link followed, with no `..` behind it,
while a dangling link or a `..` behind a missing component may come to resolve
to the destination's directory. It writes nothing where the read-out carries no
request that reads. The workflow, the result's writer and the formats stay as
they are. Open: every other file of the update's directories, a rename by
another party between the comparison and the write, an output on another file
system, a name that the file system's folding joins to a pending result's and
lowercasing does not (two normal forms of one letter), and the entry the
worker writes where its process reads the result's path to another directory
than the command's, as through a per-process link.

**Reason:** the reply lays the result once and replaces no file, while
`record` links its text where nothing stands and renames it over a file that
stands (issue 78). At the result's entry a read ahead of the reply took the
reply's place, and `request` ended at status 1 with no reply over a changed
target; a read behind the reply replaced the published result. The caller
spells the destination, and a directory has more paths than the one it
resolves to (a second mount, a `..` behind a removed working directory), so
the directories are compared as the file system tells them, never as text.
A directory that folds case joins names that differ in their bytes, and the
kernel offers no call that asks it whether two names are one, so the guard
reads the attribute, folds by its own rule, and asks the entry where it stands.

**What would change it:** a result's writer that replaces, a read-out that
carries no request, or a way to ask a directory whether two names are one.
