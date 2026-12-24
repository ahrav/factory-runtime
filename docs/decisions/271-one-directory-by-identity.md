## 2026-12-24: The result's directory is told in a path by its identity, and by its folded names until it stands

**Decision:** one judgment, `Request::tree_of`, says whether a path lies in
`assignments`, `runs` or `holds` beside a request's result, and the check of a
request's `target`, `record --out` and `export --to` all ask it. The deepest
part of the result's directory that stands is told by its device and inode in
each directory above the path. The names behind that part, which do not stand
yet, compare byte for byte where the host tells that the part does not fold
case, and else by `Request::one_name` as folded names, also where its rule is
not told. The tree's own name is told in any ASCII letter case. The refusals
keep their words and statuses.

Issue #149 has two landed entries, which stay as written: "A result is read
inside a bound and by its type, and the open rows on the files and their syncs
each have an end", and "The laying's second look is bounded, and the runtime's
directories are told in any letter case". This entry changes two statements of
the second: that the directories above the three names "compare as they
resolve", and that the refusal of `record --out` in one of the three trees
"keeps its comparison by the resolved path".

No workflow code asks the check and no command, timer or signal changes, so
each history replays under either build. How an update left open across the two
builds ends changes, in the three cases that `docs/UPGRADING.md` states under
"Two builds serve one queue"; such an update ends on the earlier build first.

These limits remain. Where the host does not tell the rule, as on XFS, a path
under a second spelling of a result's directory that does not stand yet is
refused, though the directory may keep the two apart; once it stands, the path
is taken, but for a true other name of the directory, which stays refused.
A name of a directory that does not stand yet which the directory's
own folding joins and `str::to_lowercase` does not is not told, nor is a letter
outside ASCII or an ignored code point in a tree's own name, a link to a
directory that does not stand yet (issue #12), a second mount of the result's
directory that shows another device, as a network file system mounted twice can,
or a second mount of one tree alone.

**Reason:** on a directory that folds case a request could spell its result's
directory twice and name a `target` inside the runtime's own trees, which the
check took (the review of pull request #207, C2). Two paths of one directory
share its identity whatever their spelling, so no folding rule is read for what
stands. What does not stand has no identity, and only the names and the rule of
the directory above them are left; a rule that is not told refuses, since the
other answer lets the target into a tree, and the refusal costs the caller one
spelling of its own.

**What would change it:** a call that tells whether a directory joins two
names; a caller that needs, on a host that does not tell the rule, a target
beside its result under a directory whose name differs by case alone; or a
request that reaches a worker from a party the host does not trust.
