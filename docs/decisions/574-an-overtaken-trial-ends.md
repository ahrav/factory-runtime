## 2027-01-01: A trial that a later release has overtaken ends by itself

**Decision:** `advance` ends the trial of a release once each host of its stage has a later release on trial in use. The head loses its row, and no
`stop` is written. The signed record of the release says which one overtook it, as the last words of `from`. A `stop` of the later one looks for these
words in the records that the head does not name, eight at most, and names the ended release as one that can be the cause.

**The note goes ahead of the head.** Nothing in the head could tell it later. A call that is cut off in between leaves the trial open, and the next one finds
the note and signs the head. The words say that the release was overtaken at each of its hosts, which is true of a trial that goes on too. A trial whose note
the channel does not take stays.

**The publisher turns it on,** by `KIT_STORE_OVERTAKEN=ends` in the environment of `advance`. Where a release of the store is taken back, the earlier program
signs the channels again. One ahead of 0.3.310 reads no note: by a run, its `stop` of two channels by the number of an ended trial ended the release that stood in
the other one. So the word goes in once the release that stands and the one behind it both read the note. This is the step on the live channel that
[the rule on holds](463-a-hold-on-a-merge.md) asks for, and an issue with the label `live-step` keeps it.

The trial stays where a host or a way back can still need it. [The README](../../kit-store/README.md#several-releases-on-trial) has the list. Six
points of it are choices:

- **The stage counts, and the hosts of the later stages do not.** None of those has the release, and each takes the later one or what stands.
- **A campaign with a change of its own keeps the trial.** The host keeps the trees of each trial by its own record, so the end of one takes none of them
  away. Since 0.3.301 a way back takes along what the campaign changed on each trial that it passes over ([#591](591-a-change-outlives-two-stops.md)). That
  fails where the ended release had another text of the file than the one that stands: the campaign then stays on the stopped release until a hand joins the
  two, and the way back to the earlier trial would have gone through. A report does not tell the two apart, and an edit from before both trials reads the
  same. The report does name the release that the campaign ran ahead of the present one. Where that was a revision of its own, a later release that took the
  change in and names no revision keeps the trial too.
- **A change that no report shows does not hold the trial.** That is so for a revision that the next release took in and named none of, once one more release is
  in use. The end is accepted there since the host keeps the trees of the ended trial: a `stop` of the later release then takes the change along, or leaves
  the campaign where it is with its change and names the file, as behind a `stop` of both. An edit that never became a revision and that the next release has
  word for word goes with a `stop` of that one, whether the earlier trial goes on or has ended.
- **Each host of the stage has a store from 0.3.301 on,** or the very version of the publisher. An earlier one loses the change, or stays for a wrong reason.
  A host that is updated while the later release is in use there has both trees of the earlier trial and keeps the change.
- **A host whose report is gone counts at `*`.** The list of the channel does not name it any more, and it can come back with the ended release. The publisher
  has a copy of the last report of each host that it read, and the time of the first such look, so this needs no new record. A report that somebody deleted
  holds each such trial until the host reports again. `forget` cannot name such a host, so a `stop` ends the trial by hand.
- **A kit that two channels have on trial keeps each trial.** A shipment is judged by the hosts of both, so an end in one of them leaves the other one
  waiting for a word that no host gives.
- **The number of an ended trial keeps its meaning.** Each channel counts its releases by itself, and the head names an ended trial no more. So a `stop` of two
  channels by that number looks at the record of the release too. Where the other channel has another tree under the number, it ends nothing and asks for one
  channel at a time.

**Reason:** on 1 January the room in the head was gone with 25 trials, and no release went out for 40 minutes. No host ran eight of them any more. A hand
ended each by a `stop`.

The program writes no `stop` in its place. A `stop` refuses each candidate that was handed in ahead of it, so the end that makes room would refuse what
waits for that room. It also takes its tree for a bad one: where the release that stands has the same tree, nothing leads back to that.

The mark is text in a field that each build has. An earlier publisher signs no head over a field that it does not know. So that one can take over and
signs, and only the meaning of an ended number is lost to it.

**What it costs:** a good release that was overtaken does not come back where the later one is stopped. Its tree has to be shipped again. The end of a
trial with one later release takes five calls of the bucket, and one more for each number in between. A `stop` of a trial takes one more for each number behind
the release that stands which the head does not name, down to the one that it looks for and eight at most. It asks no further where the channel gives no answer.

One state stays open. A host gets a new store under its name, with no campaign, and that store reports. The trial ends by this report. Then the host's
former store comes back, and a `stop` of the later release leads it to the release that stands, as it does behind a `stop` of both by hand. With the trial
still there it would lead to the ended release. No record of the publisher tells such a host from one that never had the kit.

**What would change it:** a report that says of each change whether the release that stands has the file as the trial had it. The guard on changes can go for
those. A second kit in two channels would ask for a rule of its own.
