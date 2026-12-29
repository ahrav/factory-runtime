## 2026-12-29: A new link of a changed join leads to the release in use, also where that one does not fit

**Decision:** a join whose `contract` changed takes each of its links as before. The next pass leads a new one to the release in use, as it does the
standing ones, while the launchers start the campaign's own programs until the last release that passed its checks fits the join. A release that
has passed its checks is laid into the directory of a `tree` behind such a change too. `kit-store/README.md` says both, and two cases hold them.

**Reason:** all links of a join lead to one tree. What a campaign has in that time is of the former contract: the tree behind its standing links, or
the files in its directory. A new link that is absent until then gives the campaign nothing. One that led to a tree of the campaign's own leads to
the release from then on, as behind a first join, and `leave` gives it back. `status` names the release that does not fit.

**Not taken.** Three forms of a hold were built, and each took something from a campaign:

- The pass keeps the waiting files out of the directory. A stopped release then stayed there for good, a release that waited behind a revision
  did not arrive, and a go that the campaign had given was lost.
- The pass leaves a link alone whose target is not the store's. A link with a relative target, or one whose release was gone, counted as the
  campaign's own, and it led nowhere once that release was deleted.
- The pass leaves a link alone that has the target which the join noted ahead of the store. That note says what `leave` brings back. It does not
  say whether the store has led the link since, so a link that somebody had set back to that target led nowhere later.

**What would change it:** a campaign that such a link harms. The record of a join then has to say of each link whether the store has led it.
