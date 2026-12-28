## 2026-12-28: The drill of a lost publisher runs each day, and one date says whether it holds

**Decision:** `kit-store/drill.sh setup` lays a unit and a timer of the login on a second machine. Each day it takes the
build that the store there runs through `rehearse-loss.sh` and `rehearse-rotation.sh`. It writes `outcome.json`, and a reader compares
its `good_until` with the present time.

- **One date covers three cases.** A drill that passed sets `good_until` two weeks ahead, and one that failed sets it to its own end. A
  timer that stopped lets the date run out. A missing file fails the same comparison. An `OnFailure=` would tell of the first case alone.
- **The reader's line answers on empty input too.** `jq -e` of version 1.6 ends with 0 where it prints nothing, so an absent file and a
  silent host would count as good. With `-s` the empty input is an empty list, and the answer is `false`. A case runs the README's own line.
- **A drill at work cuts the date to an hour.** It says `running` and keeps the earlier of two dates: the one that stood there and one an hour
  ahead. A file that went away at the start would call a person each day for the two minutes of a drill. An hour covers the time limit. A
  failure stays one through the next drill, since no drill extends a date before it has passed.
- **`end` begins by removing the outcome,** so a kill there leaves none. A write that fails, as on a full disk, leaves none either.
- **The file stands on the machine of the drill.** The made hosts are in no real channel, so `fleet` has nothing to say of them. The
  publisher's watch reads the file by ssh.
- **The timer is daily.** That covers a weekly drill and a new build of the store with one rule. A drill took about 105 s and 51 s of
  processor time.
- **The build is a link that each drill follows.** The default is `program` of the login's own store. A build that the store refused
  is never drilled, since no host runs it.
- **The rehearsal of a rotation runs too.** It takes one minute, and a stolen key has the same pressure as a lost one.
- **The rehearsal runs the README's own command lines.** `by_hand` in `rehearse-loss.sh` takes a line as the README has it and puts the
  made paths in. A case in `tests/drill.rs` compares the two sets of commands, so a change of one alone fails the tests.
- **The drill has a user manager of systemd for itself.** It is a child of the unit, with a `HOME` and an `XDG_RUNTIME_DIR` below the drill's
  own directory. In the login's manager the two rehearsals reloaded 88 times, which armed the timers of other work anew: a pass of a store
  came each 23 s in the place of 60. With its own manager a drill reloads the login's not once, and a job that the login had set for 30 s ran after
  30. No name of a made host can meet a name of the login. The cleanup is one directory, and the login's systemd ends each process of
  the unit. The manager gets an empty `basic.target`, so the timers of the distribution stay out of it.
- **Priority comes from `background.slice` and `Nice=19`.** A weight on the unit itself would turn on a controller for all units beside it.

**What remains:**

- The drill uses one machine, so it tries neither the ssh to each host nor the rights in the real channel. Decision 468 asks the keeper of the
  channel to try both ahead of a loss, and a second role to read what they printed.
- `setup` copies the scripts. A build whose commands changed on purpose fails the drill until `setup` runs again.
- A rehearsal by hand still reloads the login's own systemd.

**Reason:** a build that broke the way back was found only by a person who thought of the rehearsal.

**What would change it:** a second publisher that stands ready. The way back is then its takeover.
