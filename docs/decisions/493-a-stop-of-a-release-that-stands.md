## 2026-12-28: `stop` also ends a release that stands, and names each host that stays

**Decision:** `stop` with the number of a release that passed its last stage puts the release that stood ahead of it in force again, in one
signed head. Each host goes back at its next pass. It waits for nothing but the turn of the key.

- **The channel knows the way back.** `advance` signs what stood ahead of a release in `KIT/stood/N.json` when that release comes to stand. A
  planned `rotate` signs each of these words anew.
- **No stop leads to a tree that a stop ended, under any number.** The word keeps the digest of each stopped release, since the head forgets a
  stop once a later release stands. `stop` passes over such a release, over the tree that it stops itself and over one whose archive is gone, and
  names each with the reason. A tree that was shipped again behind its stop and then stood is a way back, and `stop` names that earlier stop. The
  head keeps nine stops. The record of each way back names the others, so a tenth trial that fails behind one release hides none.
- **Where nothing is left, `stop` freezes the kit, ends at status 1 and names the next acts.** No new host takes the release then. This holds without
  the word too, and `way-back` writes that. The freeze marks the release beside its kit, where no full head cuts it. A `lift` leaves such a kit frozen
  until the release stands no more or a hand names the kit, and says so each time. That hand frees the kit for a cure, and the mark stays: where the
  last cure is stopped, the kit is frozen again. A cure that has passed its trial needs no hand: the next `advance` frees the kit and moves it on. A
  `stop` that finds its way back later ends the freeze too. A freeze that a hand made for the same kit stays, and the mark tells the two apart.
- **No later `stop` leads back to the harm.** The mark goes as the cure comes into force, and the word on the cure keeps the release among the
  stopped ones, with the reason. A small fault of the cure led every host back to the harm before, at status 0. Such a `stop` now freezes the kit,
  or goes on to an earlier release. Where the word on that one is missing, `way-back` writes it behind the release that is passed over.
- **No host begins with a release that has the mark.** The kit is free as its cure leaves the first stage, and a host that joined then took the
  harm, and later the cure. The rule is in the host's own program, so one with an earlier build begins with it still. A host that runs the release
  goes on with it. By this a plain `lift` of the kit takes no stop back any more. `lift ... KIT --right WHY` does, with its reason.
- **The tree that does harm is no cure of itself.** `stop` ends a trial of it, and `ship` takes it no more while the mark stands. Its trial would
  pass at each host that shows no harm, and end the mark.
- **The end of a freeze of every kit freezes a harmful kit again** where no cure is on trial by then. A cure can be stopped under that freeze.
- **An offer that lapses frees the kit for the next host.** No host has shown the cure then, and `advance` says so. Under the freeze the next host
  could not take it, and the harm would stay for good.
- **That freeze takes nothing from one that stands for other kits:** its reason, its time and the hour in it stay.
- **A number is that of a trial first, in every channel of the call.** It is one of a release that stands only where no channel has a trial
  under it, or had one that was stopped. Then the same kind is taken in each other channel by the tree. What the call leaves is named, at
  status 1. A second call with the same number ends what the first one could not reach, and nothing else. Where nothing is left it says so first and
  ends with 0. A release of a [communication
  component](493-a-direct-release.md) that waits for its `activate`, or waited until a `stop`, is no trial, so the same call ends it in one
  channel and the active one with its tree in the other.
- **The reason in the head begins with "after it stood: ".** By that a later call tells such a stop from the one of a trial. The head gets no
  new field, so an earlier build of the publisher signs over it and each host reads it. A head that is full cuts the reasons first. A later
  call then ends nothing in the other channel and names what stands there.
- **`stop` names each campaign that is known to stay, with the reason,** by the last report of its host. `advance` and `fleet` name each one that
  still has the release until none has it, also behind each later release that stands or is stopped.
- **`advance` finishes a stop that reached one channel alone,** as it does for a trial: it ends the release with the same tree in each other channel
  of its call, with the same reason and the time of the first stop. So a tree that went out again behind that is another shipment in every channel. It
  does so too where the first `stop` ended a release that only waited for its `activate`. `fleet` names it until then. Where nothing is left there,
  `advance` names it and does not freeze the kit, since it would take each `lift` back at its next run.
- **`stop` says first that it is in force,** and reads the reports of the hosts behind that.
- **`stop` names each host that goes back to an earlier release of its own first,** and says so where that one was stopped. A host prefers what
  its campaign ran ahead of the stopped release, and takes the one in force at the pass behind that.
- **`way-back` writes the word for what stands today.** One call for each channel takes all kits. It refuses a tree that was stopped under this
  or a later number, the tree that stands and one whose archive is gone. It replaces no word of `advance`.

**Reason:** a fault that shows only at real work outlasted every stop. `freeze` left each host on the bad release, and the earlier tree
by the urgent road needs that tree at hand.

A stop that is meant for a trial must not end a healthy release. The first form of this change did that: with one tree on trial and standing,
the same call twice ended both, and over two channels one call ended the release that stands in the second one and left its trial. So the
kind is settled over all channels ahead of the first write.

A stop that sends the hosts to a tree which was itself stopped changes one harm for another, at every host and without a word. The head names a
stopped release by its number alone, and one tree can have several numbers. So the digest decides.

"Each host goes back" is false for a campaign that holds, that changed the file, or whose timer rests. Each of these holds is right to hold. The
publisher has to know whom the harm still reaches, and for how long.

**Not taken:** a stop that guesses the way back from the numbers in the channel. An earlier number can be a release that was stopped for its
own harm, or one that a later release overtook on trial. The channel tells the first case and not the second.

**Not taken:** a head that ends the release and puts none in force, where nothing is left. The hosts would keep it all the same, a wrong stop
could not be taken back, and `way-back` would come too late.

**Not taken:** a freeze of a harmful release that ends by an hour. The hour of a freeze says when a wait of others is over. It says nothing about
the harm, and behind it each new host took the release again with no word from anybody.

**Not taken:** a kit that stays frozen until the cure stands. The freeze holds the cure at each later host too.

**The price:** a tree whose last trial failed for a reason of one host is passed over too, so a stop can lead one release further back than it
had to. A `stop` moves every host at once, and nothing tries the earlier release at one of them first. It ran there before. State
that the stopped release wrote stays as it is. A wrong word by `way-back` shows only at the next `stop`.

**Still open, each in a change behind this one:** the host's own program passes over a stopped release on its way back. An old call for two channels
can end a healthy release in one of them, where the head of the other one forgot the stopped trial. `way-back` takes the check by two roles; until
then two sessions look at each call. `go-back` says that it goes also where the earlier release has another contract. `withdraw` of the release
that is the way back says nothing of that. `rotate` signs the words ahead of the head, and holds the key for that time. A second publishing
machine whose copy of a silent channel is old can take a trial there for no trial.

**What would change it:** a release that can say whether it reads what the later one wrote. Then `stop` asks that first.
