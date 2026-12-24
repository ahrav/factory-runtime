## 2026-12-21: Replay is held between a head and its base

**Decision:** from this entry's landing, `./check.sh` builds the head's merge
base with `refs/remotes/origin/main`, else `HEAD^1`, or the commit that `FACTORY_RUNTIME_REPLAY_BASE`
names, beside the head, and runs one case that carries an update across the
two builds both ways: each build's worker carries to its result an update that
the other build's worker started, with its history replayed, and the four
histories of the case read equal as lists (`docs/VERIFICATION.md`, "Replay
across two builds"). This takes the place of issue 13's line "Within M2 a
history is replayable by the build that wrote it and by no other", under which
issues 22 and 28 to 31 landed. A pull request that must break replay declares
it by its row of `docs/REPLAY-BREAKS.md`, in the same change, with one word:
`refused` where this case, or the second that
`docs/decisions/200-failed-attempt-across-builds.md` names, fails on the pull
request's pair by that change, and `unseen` where both pass. A change of the
kind, the name or the order of the commands that either case's schedule
reaches, also behind the SDK's `patched`, is refused, but for the one break
that the second case passes over; a refused pair comes to the maintainers with
the stage's output.

**Reason:** the requirement asks for replay across an upgrade and a rollback,
and at a landing the head's pair is the base branch and the combined commit:
the upgrade one way and the rollback the other. At a landing the default
gives `HEAD^1` only where the merge base of the landing and the local
`refs/remotes/origin/main` is the landing or its first parent, or the ref
does not resolve, and
`FACTORY_RUNTIME_REPLAY_BASE=HEAD^1` names the landing's exact pair. The case reads "replayed"
from the history, its first task behind the stop on the workflow's own queue
and no failed task, and not from a passing result. The price: a second build
in the command's cache, about 2 GB, and its first build's time.

**What would change it:** a release that promises replay across builds, whose
upgrade and rollback instructions name the builds to hold.
