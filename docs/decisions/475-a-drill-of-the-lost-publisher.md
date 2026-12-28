## 2026-12-28: The drill of a lost publisher runs each day, and one date says whether it holds

**Decision:** `kit-store/drill.sh setup` lays a unit and a timer of the login on a second machine. Each day it takes the
build that the store there runs through `rehearse-loss.sh` and `rehearse-rotation.sh`. It writes `outcome.json`, and a reader compares
its `good_until` with the present time.

- **One date covers three cases.** A drill that passed sets `good_until` two weeks ahead, and one that failed sets it to its own end. A
  timer that stopped lets the date run out. A missing file fails the same comparison. An `OnFailure=` would tell of the first case alone.
- **The file stands on the machine of the drill.** The made hosts are in no real channel, so `fleet` has nothing to say of them. The
  publisher's watch reads the file by ssh.
- **The timer is daily.** That covers a weekly drill and a new build of the store with one rule. A drill took 99 to 110 s and 26 to 44 s
  of processor time, and it reloads the login's systemd about 90 times.
- **The build is a link that each drill follows.** The default is `program` of the login's own store. A build that the store refused
  is never drilled, since no host runs it.
- **The rehearsal of a rotation runs too.** It takes one minute, and a stolen key has the same pressure as a lost one.
- **The rehearsal runs the README's own command lines.** `by_hand` in `rehearse-loss.sh` takes a line as the README has it and puts the
  made paths in. A case in `tests/drill.rs` compares the two sets of commands, so a change of one alone fails the tests.
- **Every made thing has the prefix `kit-drill-`.** A rehearsal by hand has a process number in its names, so the cleanup leaves it alone.
  systemd runs the cleanup as `ExecStopPost`, also behind a kill and the time limit. A drill begins with the same cleanup, for the case that
  the machine went down.
- **An outcome that cannot be written removes the earlier one.** A full disk would otherwise leave an older `passed` in place.
- **Priority comes from `background.slice` and `Nice=19`.** A weight on the unit itself would turn on a controller for all units beside it.

**What remains:**

- The drill uses one machine, so it tries neither the ssh to each host nor the rights in the real channel. Decision 468 asks a person to
  try both ahead of a loss.
- Where the machine goes down during a drill, the earlier outcome holds until the next one ends.
- `setup` copies the scripts. A build whose commands changed on purpose fails the drill until `setup` runs again.

**Reason:** a build that broke the way back was found only by a person who thought of the rehearsal.

**What would change it:** a second publisher that stands ready. The way back is then its takeover.
