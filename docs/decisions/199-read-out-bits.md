## 2026-12-22: What a replaced or copied file lends the new one, and the staging names that `--out` refuses

**Decision:** this entry changes the entry of 2026-12-21, "How `record --out`
publishes the read-out, as the code has it" (`58-record-out-publication.md`),
where that says that the command renames over a file that stands there,
"carrying that file's access bits"; on every other point that entry stays as
written. Three things hold:

- A file that `record --out` or `allocation --out` replaces, or that a
  checkpoint copies, lends its access bits from one open handle of that file,
  with its group, where the caller may give it, and the state of its access
  list.
- Where that file carries an extended access list, or the list cannot be asked
  for, as where no `/proc` is mounted, the new file takes the owner's bits of
  that file's mode alone: a file of mode 644 comes back 600.
- `record --out` and `allocation --out` refuse, ahead of any connection, an
  `--out` whose final name ends in `.<digits>-<digits>.tmp`, in any ASCII
  case, the form of a read-out's staging name, whether or not a command runs.

**Reason:** two lookups by a path can join one file's mode to another file's
list where a second command replaces the file between them, and the group then
gets bits that its list denied; one handle is one file. The new file carries
no list, and to it a user or a group that the list denied is one of the
others, whose bits would open it to them. A denial that is lost cannot be
taken back, and a narrower mode can, so a list that cannot be asked for counts
as one that stands. A second command whose `--out` was the first one's staging
name wrote over that file, and the first then published the second's bytes.

**What would change it:** for the handle and the owner's bits, a new file that
carries the list itself, for a caller whose readers the list admits; for a
host with no `/proc`, another way to ask an open file for its list; for the
refused names, a staging file that no `--out` can name.
