## 2026-12-30: A release that a join refused is tried once a later form of the join fits it

**Decision:** a release that does not fit a campaign's join keeps its mark `incompatible` until it has passed its checks. A pass runs these checks where the
join fits the release now, and one of these holds in that pass:

- The channel offers the release to this host: on trial here, as the one that stands, or as the newest of a channel without a head. The number and the
  digest have to be the same. A release that was joined to the campaign's own changes has a tree of its own, so its number alone counts.
- It is the way back from a stop, no freeze holds the kit, and no stop covers it.

Until then `status` says what the release waits for. One write selects a release and records that its checks begin.

**Reason:** a publisher ships a release for a new contract, and the campaign changes its join behind that. This is the ordinary order of the two. The
campaign then started its own program, `status` said that the release takes its turn, and it never did. Somebody had to ship it again.

The channel is asked ahead of each try, since a release can end its trial while it waits. The mark stays during the checks for the same reason. A form that
took it away ahead of them let a disk error end the mark alone, and the release started later without the question. The one write closes the same gap: a
release that was selected with no check on record went on like one whose checks were cut.

**Why the number and the digest are enough:** a store stays with its channel (`522-a-store-stays-with-its-channel.md`), and a channel gives each number
once. A store that moved to another channel ahead of that rule still has numbers of the former one. The digest tells those releases apart, except for one
that was joined to the campaign's own changes.

**Not taken:** the nine forms of pull request #514. Issue #513 lists them with the fault of each. This one starts from the fifth.

**What would change it:** a store that takes releases of two channels. The mark then has to name the channel.
