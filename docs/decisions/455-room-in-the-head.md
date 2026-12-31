## 2026-12-26: `ship` keeps room in the head for every stop and one freeze

**Decision:** a reason takes at most 500 bytes of the signed head, counted as they stand in the file. `ship` works out
how long the head can become with a stop of each release on trial and one freeze that names every kit, each with 80 bytes of its reason. Where
that is more than the 65,536 bytes that a host reads, it refuses ahead of its upload to that channel. `sign` does the same for a new kit. It keeps
2,048 bytes for longer numbers.

A stop takes the place of its trial and is no longer than that one, whose digest alone has 64 bytes. So the reserve is the freeze and those 2,048 bytes, and
a trial counts as it stands. The reserve holds no more than 80 bytes of a reason since 31 December 2026. Until then it held 500 for each trial.

Each signing cuts the reasons in a head that is too long: first the earlier stops to 80 bytes, then the last stops and the
freeze, and then all to none. Behind a `ship` of this build no stop of a trial and no freeze needs that last cut. It is there for a head that an earlier
build filled. The head leaves out the fields of a kit that hold nothing, which every build reads as absent.

A lapse adds the name of one more host to a trial, which no `ship` counted. Where the head has no room for that name beside the reserve, the trial waits, and
`advance` says so.

A publisher reads up to 2,000 reports, in pages of 1,000. A page that says no end and no next page, or that holds fewer objects
than it counts, is an error.

**Reason:** at the limit no head could be signed, so the command that halts a bad release was the first to fail. With 59 kits
the head had 19,092 bytes. A longer limit does not help now, since each host with an earlier build refuses a longer head whole.
A count of characters is no bound, since one character can take seven bytes.

On 31 December 2026 the head had 34,538 bytes with 33 releases on trial. The reserve took 31,085 more, so `ship` refused each release, those that end a fault
among them. Two thirds of that reserve was for reasons which the signing cuts anyway. On a made head of 100 kits with the same length and the same number of trials,
70 trials have room now.

**Why 80 bytes and not none:** the first 16 of them say that a stop ended a release which stood. A later `stop` finds its way back by that, and the head has no other
mark of it.

**What it does not count:** a `stop` of a release that stands, where that leads back to an earlier one. It adds some 200 bytes to the kit, or some 100
with no reason, and goes into the part for the freeze. With 100 kits that part has some 8,900 bytes.

**What would change it:** a fleet with some 200 kits, or one where `ship` is refused in ordinary work. The limit of a host then
goes up one build ahead of the publisher's.
