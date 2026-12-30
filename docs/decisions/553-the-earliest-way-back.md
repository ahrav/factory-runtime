## 2026-12-30: A join names the first release that its campaign goes back to

**Decision:** the field `earliest` of a join is the number of a release. No way back leads that campaign to an earlier one. A `stop` of the publisher, a
line `back:` of the campaign and `go-back` by hand each leave it with what it has, and each says so. A way back that is under way ends at the next pass
once the join names a later release, and the next release takes its turn.

- The number bounds ways back alone. A first lay in a new join takes the release in force, and a later release comes as before.
- `stop`, `advance`, `fleet` and `status` name the campaign that stays, with the release that the way back leads to and the number. The kind of that wait
  is `publisher`, since a later release ends it.
- Where a `ready` refuses a way back and a later release waits behind it, `status` says since when, and names the field that ends the wait.

**Reason:** an earlier release can have a program that does harm which no check sees. In the case of #553 it sends a question out again that a provider has
stopped, so the campaign's `ready` refuses that release for good. The way back came ahead of each later release, so the cure stayed out, and the campaign
went on with the stopped one. `stop`, `freeze`, `lift`, `go-back` and `KIT-STORE-HARM` were each tried, and none of them ended that.

**What it costs:**

- A campaign with such a number keeps a stopped release until a later one comes, whatever that release does there.
- A build that does not know the field refuses a join with it, and leads a campaign back as if its join had no number.

**Not taken:**

- An end by time for a way back that `ready` refuses. A `ready` says `not now`, and no span tells that from `never`. A campaign in the middle of a run of
  some days would lose its way back to a release that is on trial.
- A number in the head, for all campaigns. The publisher chooses there what stands behind a `stop`. What one campaign may not run again is known to that
  campaign, and its own line `back:` never reaches the publisher.

**What would change it:** a `ready` that says `never` by a status of its own, or a second campaign that needs the same number for the same reason. The
number then belongs into the release.
