## 2026-12-22: A comparison is read from whole lines alone and built from a tree that equals its commit

**Decision:** the harness holds the last line of each run to the form that
every run writes, as it reads it: the workload's identifier and the scenario
are text, the parameters an object, each count a whole number of 0 or more
with the four that every line writes among them, each figure empty or a
number of 0 or more, and the names of its counts and figures those of the
command's first line. Any other line is no line of a run, and the command
ends with the run and the reason named and no figure. The check reads the
line as it stands; no typed record of it is made. A figure's row says how
many of an arm's runs hold a value where a run holds none. A recovery in
which the result of an update open at the kill appeared ahead of the kill by
more than a tick of the files' clock, 10 ms, is invalid; one ahead by no
more reads as at the kill. `./bench.sh
--against` compares a cached tree with its commit's archive ahead of every
build and behind every laying, by the files' content and by the names, and
passes over modes, owners and times; a tree that differs goes with its build
and is laid again, and one that differs behind its laying ends the command.
The workload's identifier stays `dashboard-update-2`.

**Reason:** a line that lacks a count or holds a negative figure gave a
reading, and a tree edited behind its laying ran under its commit's name. The
reader keeps one table of names for every scenario, in `rules.rs`, and a
typed record would add a second. The names are the first line's, since a
union of every line's names would print a row over fewer runs than it seems
to stand on. No figure is negative, for each is a time, a rate or a size, and
the parser refuses a number out of a float's range. The kill is read on the
clock itself and a file's change time on the kernel's coarse clock, which can
stand a tick ahead of it, so a check with no allowance could refuse a result of
the kill's own moment. A laid file takes its owner from the user who lays it
and its mode through that user's umask, so either can differ from the
archive's in a tree that nobody changed. Each of the repairs refuses a line,
a run or a tree, or states a count, and none moves a figure of a run that the
earlier harness took, so arms on both sides of this change compare; a run
whose latest open result stands inside the tick ahead of the kill, which that
harness refused as reversed times, now reads 0 s to its last result.

**What would change it:** a scenario whose figure can be negative, or whose
runs hold different figures by design; a kernel whose tick is longer than
10 ms; or a base arm whose build depends on a file's mode.
