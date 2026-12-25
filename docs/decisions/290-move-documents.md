## 2026-12-25: What the documents of a move and of a migration say, and what they leave unpromised

**Decision:** four things, for `docs/UPGRADING.md` and `docs/MIGRATION.md` as
they stand on `main` behind the tag `v0.2.1`, in no release (issue 290).

The PostgreSQL major across a move: the section that the cut of `v0.2.0` wrote,
"From v0.1.0 to v0.2.0 and back" of `docs/UPGRADING.md`, says how an
installation's cluster moves, and the order of a move says nothing else of it.
Step 4 adds the lines that the checks and the programs of the other major
print, and that the checks hold 19, the pin, on a cluster that `./check.sh`
makes for one run, and move none. The documents name no cluster that stays on
17, and say nowhere that an installation on 17 is supported.

The entry "The PostgreSQL major is the newest stable one" stays as written. Its
sentence "The cluster of `./check.sh` is made for one run and removed behind
it, so no stored data moves from one major to the next" speaks of the checks'
cluster alone. It leaves out an installation's own cluster, which is stored
data and which a move between the two majors meets.

The update that a duty leaves: where the server that was left stands on, the
migration's documents name a termination for the update that it still holds,
once `resume` has ended at status 0. They name no way back into the namespace
that was left inside its retention; the way back inside it is another namespace
or another server.

A laid instruction keeps its words. It names neither the server nor the
namespace of the installation whose worker laid it, and the documents say where
a holder reads the two.

**Reason:** a reader who took the two documents as a first-time operator, from
the tag `v0.1.0` to `main`, met each of these with no sentence for it. The two
trees pin two majors, and the programs of one refuse a cluster that the other
made, so "on the same database" in the order of a move needed its limits said.
The cut's section names the way for a cluster, and a second word on it in the
order of a move would say two things of one step: that reader's cluster stayed
on 17, of which this tree holds no record. The server that a
duty leaves lists its update as open for as long as it stands, the caller's
`request` there waits on, and a later move of that installation meets the
update: a termination ends all three, and `export` does not end the duty where
it leaves. `resume` refuses an id whose update the namespace holds, open or
ended, so no order of the documented commands leads back into that namespace
inside its retention. An instruction's words are part of the contract's
document, and the README's rule keeps the namespace out of each file that an
update lays.

**What would change it:** a record of this tree's checks on 17, or a run that
brings a cluster from one major to the next in place, which would let the
documents state a supported path; an `export` that ends the duty where it
leaves, which would take the termination's place; a `resume` that takes an id
whose earlier update has ended, which beside an ended left update would open
the way back; a version of the contract whose instruction names its
installation.
