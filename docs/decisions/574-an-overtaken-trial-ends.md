## 2027-01-01: A trial that a later release has overtaken ends by itself

**Decision:** `advance` ends the trial of a release once each host of its stage has a later release on trial in use. The head loses its row, and no
`stop` is written. The signed record of the release says which one overtook it, as the last words of `from`. A `stop` of the later one reads that record
and names the ended release as one that can be the cause.

The trial stays where a host or a way back can still need it. [The README](../../kit-store/README.md#several-releases-on-trial) has the list. Three of its
lines are choices:

- **The stage counts, and the hosts of the later stages do not.** None of those has the release, and each takes the later one or what stands.
- **A campaign with a change of its own keeps the trial.** The campaign changed a file while it ran the earlier release, and the tree that it ran ahead of both
  has no word of that. Behind the end of the earlier trial, a `stop` of the later release then takes the change away, or it leaves the campaign on the
  stopped release. Both were seen in made campaigns, and a `stop` of the earlier trial by hand does the same today. An edit from before both trials does no
  harm, and no report tells the two apart.
- **A kit that two channels have on trial keeps each trial.** A shipment is judged by the hosts of both, so an end in one of them leaves the other one
  waiting for a word that no host gives.

**Reason:** on 1 January the room in the head was gone with 25 trials, and no release went out for 40 minutes. No host ran eight of them any more. A hand
ended each by a `stop`.

The program writes no `stop` in its place. A `stop` refuses each candidate that was handed in ahead of it, so the end that makes room would refuse what
waits for that room. It also takes its tree for a bad one: where the release that stands has the same tree, nothing leads back to that.

The mark is text in a field that each build has. An earlier publisher signs no head over a field that it does not know. So that one can take over at any
time.

**What it costs:** a good release that was overtaken does not come back where the later one is stopped. Its tree has to be shipped again. The end of a
trial with one later release takes five calls of the bucket, and one more for each number in between. A `stop` takes one more where the head does not name
the last number ahead of it.

**What would change it:** hosts that carry a campaign's revision over two trials, and say so in their report. The guard on changes can go for them. A
second kit in two channels would ask for a rule of its own.
