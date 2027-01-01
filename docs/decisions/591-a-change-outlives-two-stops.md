## 2027-01-01: A way back takes along what the campaign changed on each trial that it passes over

**Decision:** a host that goes back over several releases compares each file of the campaign with the text that stood there ahead of the campaign's
first change, and not with the tree that the last trial began with.

- **The record was there.** A host notes two trees of each trial that a later release overtakes: the one that the trial began with and the one that it
  ended with. What differs between the two is the campaign's change of that time. A way back now reads these trees, the last trial first.
- **The last text of the campaign counts.** A change that it took out again stays out, also where its tree then reads as the release was shipped. An
  earlier trial only tells what stood ahead of a change. It gives its own text to no file that the campaign changed again on a later one.
- **The look back ends at the text of the release that is led to.** A change that was made from this text fits there, whatever an earlier trial had in
  the file. Without this end the campaign stays on a stopped release for a conflict that is none, and no later release ends that.
- **A change that gave way to a later release stays out.** Such a release has the text from ahead of the change, and the store lays it once the
  campaign took the change out. What a release behind that one has in the file is the publisher's text, and it does not go along. A file that reads
  as it did ahead of its last change keeps that text.
- **Where the release that is led to has another text of that file, the campaign stays** and the file is named, as behind one `stop`.
- **A file that the campaign set by hand to what the way back would lay holds nothing up,** also where no revision has that. The bad release would go on
  there, and the campaign has no reason to act. The host looks at the campaign's files ahead of each judgement of a way back. A later release still
  waits for a `revise` in such a case, since it does no harm to wait.
- **The lay judges the file again.** It can come hours behind the judgement. Where the campaign has its change there again, or a third text, the lay
  refuses and names the file. The record of the lay notes the file as the campaign's own for this, in the field that it has for that.
- **A file that a later release wrote over holds nothing up.** It goes along where it fits, since the campaign's text stands in no directory then.
- **These trees stay behind a release that came to stand,** where the campaign changed a file on one of them, until the next release comes. A `stop` of a
  release that stands leads behind them. A `go-back` without a number does not choose one of them, since the head has forgotten which of them was
  stopped.
- **Where the trials tell nothing of a change, the record of the lay does.** It has each file that is the campaign's own beside the release, so such a
  change goes along or is named. A host that comes from an earlier build needs this.

- **A tree that does not read now holds the way back, and the fault names its path.** The next pass tries again. A way back that went on would lose
  a change that this tree alone tells. Only a trial in which the campaign changed something
  waits for its trees, and only while both are there, since one tells nothing without the other.
- **A trial without a change holds nothing by its tree.** Its two digests are one. That tree still tells which earlier change its release wrote over, so
  the host reads it where it can, or takes it from the channel where the release ran as it was shipped. Without it the earlier change counts as one
  that stands, so the file is named and nothing is lost.
- **A refused way back is remembered for ten minutes at most, whatever its cause.** It rests on the campaign's files and on each tree that it reads. A
  list of all that can change there needs one more entry with each cause that somebody finds, and the reviews found three, one at a time.
  A refusal that outlasts its cause leaves a campaign on a stopped release, so the time ends it. A later release that was refused is judged by its key
  alone, as before.
- **The tree of the release in use can come from the channel.** Where no copy here reads as it was, and the campaign made no revision, the
  channel has the very tree.
- **A tree that is gone for good holds nothing.** That is one of which each copy was removed or has other bytes: no later pass finds it, and the
  campaign would stay on a stopped release for that alone. The way back goes on with the other trees and the record of the lay. `status` names the
  release of that trial for as long as it shows the stop, so the campaign looks at its files. Whoever removes a tree that never reads frees the way
  back in the same way.

**Reason:** the trial of release 3 begins with a tree that holds the campaign's change of release 2 already. So that change counted as none. Behind a
`stop` of both the host went back to the tree from ahead of release 2, and the change was gone without a word. Where the lay saw it in time, it
refused the way back, and the campaign stayed on the stopped release.

**What it costs:** the trees of the trials ahead of a release that stands, two for each trial, for a campaign with a change of its own there. A way back
reads each of them once more. While `status` shows a stop, each pass reads the trees of the trials with a change, to say which of them are gone.
A refused way back is judged again every ten minutes. On a made host with 2,000 files of 8 KiB that took 0.6 s for one trial in between and 0.9 s for
three.

**Not taken:**

- The text of the release as it was shipped as the one to compare with. A change that the campaign had made ahead of both trials, and then again on
  one of them, would count as a conflict, and a change that a release took in would count as none.
- A join of two texts of one file. The store cannot judge such a text.
- A longer record, for a repair that a release took in and that stood since. #525 has that case with what its cure needs. #559 had two forms of it, and
  each was worse than before in other cases.

**What would change it:** a record of the lay that carries the text ahead of the campaign's first change on, also where a release takes the change in.
Then no tree of a trial is needed for this.
