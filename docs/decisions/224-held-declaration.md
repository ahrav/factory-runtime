## 2026-12-24: The kept line's declaration is held to the walks of two builds

**Decision:** this adds to the entry "The kept line of the replay walk is how a
pull request declares a break of replay", which left the declared kinds unheld.
The stage of `./check.sh` that builds the earlier commit now has
`tests/replay_walk/two_builds.sh` replay the walks of that commit and of `HEAD`
under each other, and ends the command where the kinds found are not exactly
those that the head's kept line declares, or where two equal kept lines stand
over a difference. The rule, its report under a base named by hand or an earlier
commit with no kept line, and what the walks leave open stand in
`docs/VERIFICATION.md` under "The walks of the two builds, and the kept line".

Each tree is played by its own walk. The model of the driver's step stands in
the walk's file and not in the build, and a change of the step brings the model
along, so one walk for both builds reads them equal where their drivers differ.
Where the earlier commit holds no walk, the head's plays both, and a line says
so. A kind that a walk's own form gives is found and declared like a build's,
and the pull request's body says which kinds are the walk's own. This changes
two things that the earlier entry says: that one walk plays both builds, and
"A change of the walk itself moves the digest and declares `none`". Such a change
declares what the script finds, `none` where it finds nothing.

Each replay counts, ahead of any compare, the lines that it does not compare. A
line whose inputs the replaying walk does not take, a line whose end that build
does not know, and each line behind one that is not compared are one kind of
their own, `walk`, the last in the kept line's order. It is held like the
others, so a line of `none` says that every line was compared. A line from a
state that no line ahead of it reaches, and a
trace short of the count that its writer states, are refused under any base. A
line behind a difference of commands, of a timer or of an end is not among
those: every break of commands has such lines, and its kind is held. The walk
that stands on `main` since pull request 239 alone writes no such count; for its
replay the holding says so and neither asks for `walk` nor refuses it. On the one
pair that this serves, that walk replays the head's trace and reads no stated
count, so nothing refuses a head's trace that was cut at a line's end: the count
of tasks in that replay's report, beside the one that the head's writer printed,
alone shows it. A replay that states some of the counts and not all is no such
walk's and is refused. Behind this change's landing no default pair meets that
walk.

The walk's model of the driver follows `start_named`, `begin` and the first task
of `run` for an update that starts from a request. A timer whose due moment has
come is an item for which the driver starts nothing, as one at its bound is, and
the model says so in the same words; no task of the walk names one, so the
digest did not move. An update that `resume` started from a record is not
reached: the walk plays two requests from their acceptance.

A break of replay outside what the walk reaches is declared by its row of
`docs/REPLAY-BREAKS.md` and leaves `tests/replay_walk/kept` as it stands. The
word `none` in the kept line says that the last move of the walk's digest
declared no kind, and nothing of a break outside the walk's reach. The earlier
entry's clause "a break that lands with an unchanged kept line", under what
would change it, means a break inside that reach. The first such rows are the
two of issue 185, unit c: a cancel request, and a resumed duty. A change that
declares a kind owes its row there as well.

Both walks are built in the earlier build's own target directory. In the head's,
a laid tree's artifacts would stand in for the work tree's own. The script holds
each laid file's bytes to the commit's, which a clone's own `info/attributes`
can rewrite. `diff` is a prerequisite of `./check.sh`: it shows where two
read-outs differ, and it ships with `cmp`, which the command already asks for.

**Reason:** a declaration that nothing compares with the two builds is a
sentence: a change could declare `record` and change a command. The two builds
stand beside each other in this stage alone.

**What would change it:** a break that passes the stage undeclared; a driver's
step that the walk can call itself; or a walk that reads its lines in another
form often enough that the lines not compared hide a break.
