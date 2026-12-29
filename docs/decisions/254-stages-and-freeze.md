## 2026-12-24: A release moves through stages behind a signed head, and one command freezes the channel

**Decision:** the publisher signs one object of the channel, `head.json`. It
names each kit's release that stands, the release on trial with its stages, and
each freeze. `ship` starts a release at one host. A communication component goes by
[a road of its own](493-a-direct-release.md).
`advance` moves it on where every host of its stages so far has used it as many
times as the publisher asked, or has kept its files for the time that he named.
`advance` stops it at the first fault that a host reports, and the hosts that ran
it go back to the release before it. A kit's first release has none before it and
stays until the next one or a `leave`. A `stop` by hand also ends a release
that passed its last stage (`493-a-stop-of-a-release-that-stands.md`).

The head has a serial and ends 72 hours behind its signing. `advance` signs it
anew each hour. A host keeps the greatest serial that it has seen and takes
nothing below it, and `setup` gives a new host the least serial that it may take.
`freeze` and `lift` change the head. A freeze covers the kits that it names, or
all. It holds each new release, also an urgent one, and lets a campaign's own
revisions and the way back pass.

**Reason:** every host read the channel each minute and took the newest release,
so a release that passed its checks and failed in use reached the whole fleet at
once. A signed description never ended, so an old one passed for the newest. One
signed object answers both, and a host needs one key and one read for it.

**The price:** a channel whose publisher signs nothing for 72 hours brings no
release until he signs again, and each host goes on with what it runs. The
reports by which a release moves on are unsigned, so the stages limit a mistake
and no hostile host.

**What would change it:** hosts that do not trust each other, which asks for
signed reports.
