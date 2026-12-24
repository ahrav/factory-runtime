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

Each replay counts, ahead of any compare, the lines that it does not compare. A
line whose inputs the replaying walk does not take, a line whose end that build
does not know, and the lines behind them are printed and pass, since two walks
of different forms play the two builds where the head's does not compile against
the earlier commit. A line from a state that no line ahead of it reaches, and a
trace short of the count that its writer states, are refused under any base. A
line behind a difference of commands, of a timer or of an end is not among
those: every break of commands has such lines, and its kind is held.

The walk's model of the driver follows `start_named`, `begin` and the first task
of `run` for an update that starts from a request. A timer whose due moment has
come is an item for which the driver starts nothing, as one at its bound is, and
the model says so in the same words; no task of the walk names one, so the
digest did not move. A duty that a resume took up is not reached: the walk
starts from an acceptance and from no record's read-out.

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
