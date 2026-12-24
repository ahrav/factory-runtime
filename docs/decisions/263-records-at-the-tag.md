## 2026-12-24: A release's records are made at its tag's commit, behind the tag, and a check that cannot read its history gives no result

**Decision:** the pull request that cuts a release holds no record. Behind the
tag each kind's command runs at the commit that the tag names, from an
anonymous clone, and one change on `main` lays the five records, their table,
the release's row of `release/status.tsv` and the document of uses brought to
them. A kind's command that fails there gives a true record and the kind's
failure, and its repair is a new release. `docs/RELEASING.md` states the order.

This changes the entry "A release's evidence as records held to the release,
and the document of uses", which stays as written. What stands of it: the
records' form, their table and its test, and the document of uses. What goes:
the records as the cut's last commit, the second party's run that the cut
asked for at its head beside the project's conditions of a merge, which stand,
and the hold of paths ahead of the tag with the reader's copy of it. Of that
hold one part stays: the tag's commit stands in `main`'s history, which the
tag's step and the reader each ask. The
document's table of kinds is of the newest release whose records stand, which
`tests/release.rs` holds, and for an earlier release the reader's check is the
word.

It also changes the reader's check of the entry "What the project states of a
release today, as a table on `main` and a reader's check", which stays as
written too. `release/status.sh` counts a record as the release's where its
row's commit is the pinned commit, and by nothing else: one made at the commit
below the pin reads `mismatched`. Where git gives none of an instant that the
check prints, or cannot list a file's place at the view, as in a clone that lacks
a commit or a tree, the check ends at status 2 with one line that names what it
did not read, and prints no `result:`. A commit that states no date, or the first
second of 1970, which git prints for a time past its range, ends it there too,
also in a whole clone. It walks no other object, so a clone
whose commit graph outlived a removed commit can still be dated by that graph.

**Reason:** a record in the tagged tree names the commit below its own, so it
counted only while `main` stood still from the author's run to the landing, and
a landing in between turned each kind to `mismatched`. Made behind the tag, a
record names the commit that the tag names, and a landing on `main` under the
cut costs no kind a run. The check read `current` at status 0 over empty
instants in a clone with a hole in its history. That is a fault of the call and
not of the release, as a shallow clone is.

**What would change it:** a way for a tree to state a run at its own commit; or
a clone in which a read that fails cannot be told from one that reads without a
walk of the clone's objects.
