## 2026-12-24: A request's target is checked once more ahead of each stage command's start

**Decision:** each run of an install, an application or a verification holds the
request's paths to the runtime's three directories once more, by
`Request::check_paths`, behind the making of its attempt's directory and ahead of
its files and its command. The one place is the runner's making of an attempt,
through which every stage's command starts. A refusal starts no command and ends
the attempt as a failure that the engine does not try again, with the check's own
line; the update counts it as any failed attempt of the stage. The attempt's
directory stays, empty. Each later activity's own check refuses the request as
before, the reply's among them, so the update ends with no result. A look of
the check that the system refuses is a refused making, which the attempt rides
out as it does one on its files.

The check at an activity's start stays. It alone let two forms of a `target`
through, each with a link that the requester laid ahead of the request and that
leads to nothing until the runtime makes `runs/<id>/<stage>` beside the result:

- `link/x`, where `link` names `runs` beside the result. At the start the link
  resolves to nothing and the path reads as `link/x`, outside the three; behind
  the making it leads to `runs/x`.
- `link/../runs/x`, with the same link. At the start `link/..` folds as text;
  behind the making the file system reads it as the result's directory, and the
  path lies in `runs`.

The command then wrote inside the runtime's directory, and only the next
activity's check refused the request.

Not taken: the rule that a `result` meets, that a path which holds a `..` stands
up to its last `..`, held to the `target` as well. It closes the second form
alone, since the first holds no `..`, and it refuses a target that stays outside
the three.

This limit remains, as the first check has it: a `target` that is itself a link
whose last name does not stand when the attempt's directory does, as one to
`runs/x` or to a file that the attempt is still to get. The check reads such a
link as a name of its own, and the command that writes there makes the file
behind it. What another party changes between the check and the command's start
is outside the trust boundary, as `docs/TRUST.md` has it.

No command, timer or signal of the workflow and no message's payload changes, so
each history replays under either build.

**Reason:** the change that opened the way is the runtime's own making, so the
judgment that counts is the one behind it. One call at the one place where a
command starts covers each stage and leaves the check itself with one owner.

**What would change it:** a stage's command that starts by another way than the
runner; a need to tell a link whose last name does not stand, which is a change
of how a path resolves in the check and reaches each caller of it; or a target
handed to a command as the handle that the check judged.
