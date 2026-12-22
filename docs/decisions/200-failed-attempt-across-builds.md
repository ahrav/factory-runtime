## 2026-12-22: The two-build stage passes over the wait between two attempts by the builds' own runs

**Decision:** the second case of the two-build stage, whose schedule holds a
failed install and a failed read, passes over its two crossings and the
comparison of the two builds where the earlier build's own run holds no timer
of an attempt and the head's own run holds both, one behind each failed end,
and says so in one line. Each of the two own runs must have ended well and
read as a list; else the case fails. On every other pair the crossings must
pass. This changes the entry "Replay is held between a head and its base"
(`docs/decisions/38-replay-across-two-builds.md`) for that one break, which
`docs/VERIFICATION.md` states under "The wait between two attempts"; the rest
of that entry stands as written.

**Reason:** the wait landed ahead of the case, and a build ahead of it replays
no such history of a build behind it, nor the other way round. The two own
runs tell on which side of the wait a build stands: the record stamps a failed
end with its task's time (`Record::ending` in `src/update/record.rs`) and
names the next attempt's due moment from it, so the timer's start-to-fire time
is the wait itself. A commit's id, a variable or a line of `check.sh` would
hold for a pair by its name and not by what its builds do, and an earlier
build that holds the wait would pass over a new break unseen.

**What would change it:** a stage that no longer takes an earlier build from
ahead of the wait, where the pass-over goes; or another declared break that
the case's schedule reaches, which brings a test of its own.
