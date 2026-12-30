## 2026-12-30: A release that a join refused comes again as a later release alone

**Decision:** Where a pass finds nothing new for a join, and the delivery that the join refused fits it now, the pass asks its ordinary question once
more, from the last release that passed. Where the answer is that same release, as shipped and as a later one, the pass takes the mark `incompatible` from
the delivery. Its checks then run like those of each release that waits. The mark stays, and `status` says so, in each of these cases:

- The delivery is a way back from a stop.
- A word of the campaign holds the release.
- The campaign has a revision of its own that the release does not hold, or what `after` built waits to become one.
- The channel names another tree, contract, time or list of checks under that number.
- The copy of the release in the store is not whole. The pass then reports a fault, and `join` and `status` end at 1.

**Reason:** A publisher ships a release for a new contract, and a campaign changes its join behind that. Or the first `join` of a campaign has a
mistake that is put right. The campaign then started its own program, `status` said that the release takes its turn, and it never did.

**What it costs:**

- A way back that a join refused, and a release that was joined to the campaign's own changes, stay out until a later release comes, as before. A
  campaign can go on with a stopped release until then.
- The retry changes nothing of what the store knows of earlier releases. A later stop or `go-back` leads where it leads without the retry.
- Once the mark is gone, no pass asks the channel again ahead of the checks. That holds for each release that waits.

**Not taken:**

- The forms of the closed pull requests #514 and #533, which had rules of their own for a refused release.
- To publish the marked delivery again, also for ways back and joined releases. It noted the releases that ran here anew while the mark still stood, so a
  kill or a read that failed could lose the campaign's way back. A host could begin with a way back that does harm, and a way back that was signed again
  with another tree counted as the refused one.

**What would change it:** a campaign that a refused way back keeps from its work while nobody can ship that tree again.
