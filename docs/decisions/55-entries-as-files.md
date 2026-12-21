## 2026-12-21: A pull request carries its decision as a file until it lands

**Decision:** a pull request does not edit `docs/DECISIONS.md`. It adds its
entry as a file of its own under `docs/decisions/`, named by its issue's
number and a short subject (`<number>-<subject>.md`), with the heading the
entry will carry and its three parts. Behind the pull request's landing a
change on `main` that does nothing else appends the entry to
`docs/DECISIONS.md`, byte for byte behind one empty line, in the order of
landing, and removes the file. Until then a reader of the record reads the
files under `docs/decisions/` as entries that follow its last entry, in the
order of their landing. An entry of a file is bound by everything that binds
an entry of `docs/DECISIONS.md`.

**Reason:** each pull request appended its entry at the end of the one file,
and two appends at one end do not merge. Measured on this repository on 21
December at the last landing: 8 of 14 open pull requests conflicted with
their base, 7 of them in `docs/DECISIONS.md`, 1 in that file alone and 6 in
other files as well. Each conflict costs its pull request a merge of `main`,
its checks again and a new head for every reader. A file of its own meets no
other pull request's lines, and the record keeps its one file, its order of
landing and the bars its entries carry. A pull request that conflicts in
another file as well keeps that conflict.

**What would change it:** a review host that settles appended lines of one
file by itself, or a record that few pull requests touch at once.
