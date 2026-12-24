## 2026-12-24: A request's paths are judged at the place they reach once what is missing is made

**Decision:** the check of a request's paths resolves a path to the place that
it reaches once each directory missing on it is made. A path that stands whole
resolves as the file system has it. Else its names are read one at a time: a
link is followed also where nothing stands at its end, with 40 links at most; a
name that does not stand is a plain directory; and a `..` steps up from the
place reached, behind a name that does not stand as well. A `target`, and an
output of `record` or of an export, is held to the runtime's three directories
twice: as it resolves whole, and as its directory resolves with its last name as
given. Either in one of the three refuses it, in the present words.

Links that do not end are refused by the field. A look that the system refuses,
for whatever cause, reads as a name that does not stand, as before.

This changes one limit of the entry "The result's directory is told in a path by
its identity, and by its folded names until it stands": a link to a directory
that does not stand yet is told now. Its other limits stand. An output of
`record` that is itself a link to a file in one of the three was replaced by a
file before and is refused now.

No command, timer or signal of the workflow and no message's payload changes, so
each history replays under either build. `docs/UPGRADING.md` says how an open
update ends whose `target` an earlier build took in one of these forms.

**Reason:** the check took a path's longest part that stands and folded the rest
as text. Three kinds of `target` passed it and led a stage's command into the
runtime's own directories: `link/x` and `link/../runs/x`, with `link` laid to
`runs` or to a run's directory ahead of the request; a `target` that is itself a
link to a name that does not stand yet, an attempt's `output.log` among them;
and one that names a link inside `runs`, which a command that renames a file
over its target replaces. The first two need only what the runtime or the
command itself makes later, so the judgment has to be of the place and not of
the moment.

Two other ways were left. The rule that a `result` meets, that a path which
holds a `..` stands up to its last `..`, held to the `target`: it closes
`link/../runs/x` alone. And a second look at the paths behind the making of an
attempt's directory and ahead of its command, which was built first: it closes
the forms whose link that making brings to stand, and leaves a link to a name
that the command, the runner's next file, a laying or another request makes
later, however late the look comes. It also put a look inside an attempt's
allowance. With the paths judged by their place it holds nothing more, and it is
gone.

A failed look could be an error of its own instead. That was built and taken
back: the reply makes the same check and is tried with no bound, so where a
worker cannot search a directory of the `target`'s path its update would stay
open with no result, where it ends with one now. A cause that lasts fails the
look of a command of the same user as well, so it writes nothing through it.

**What would change it:** a target or an output that a caller needs through a
link into the three; a reply that no longer checks the `target`, which would let
a failed look be reported; or a call that opens a path and refuses each link
that leaves a given directory, for a command that takes a handle and not a path.
