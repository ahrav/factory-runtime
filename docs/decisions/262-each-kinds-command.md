## 2026-12-24: Each kind of a release's evidence has a command of its own

**Decision:** each of the five kinds whose records this repository writes is
made by one command that ends by that kind's own cases, as `docs/RELEASING.md`
states them under "Each kind's command". The kinds rollback and rollback
rehearsal each run `./check.sh` with one case as its given command and the
earlier release named in `FACTORY_RUNTIME_REPLAY_BASE`. For that a command
given gets the earlier build where the variable names its commit; where it
names none the command gets none, and the word `stack` and `./bench.sh` build
none in any case. The step of the ignored tests runs every test binary, also
behind one that failed (cargo's `--no-fail-fast`), and still ends above 0; the
command's status stays that of its first failed step, so the outage's step
does not start behind it.

The records of rollback and of rollback rehearsal of a release name the
release before it as their base, also where a break of replay is declared
between the two: each then states its case's failure at its status with the
break named.

This changes two entries, which stay as written. Of "The pair of builds to
hold between two releases" it changes the command, the whole of `./check.sh`
over the pair; that entry's choice of builds and its rule that every open
update ends under the build that started it stand. Of "The benchmark's command
and the seam of `./check.sh`" it changes what a command given is handed, which
now holds `FACTORY_RUNTIME_REPLAY_PROGRAM` where a commit is named.

**Reason:** the whole of `./check.sh` over a pair decided two kinds by one
status, and cargo stopped at the first failed test binary, so a failed case of
one kind hid the cases of the binaries behind it and left a record's counts
short. A kind's record is to read no worse and no better than its own case. A
base chosen for its pass would show a crossing of two releases that no
installation makes.

**What would change it:** a kind that no one case or line decides; or a record
whose counts a reader cannot make whole from the command's output, which would
bring the outage's step behind a failed step of the ignored tests.
