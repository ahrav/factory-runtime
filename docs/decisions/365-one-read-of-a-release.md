## 2026-12-30: A campaign takes a release from another campaign of its host

**Decision:** Where a campaign lacks the tree of a release, a pass looks for it in the stores of the host's other campaigns ahead of the channel. It
takes a copy there whose digest is the signed one.

**Reason:** Four campaigns of one kit read the same archive four times from the channel, and in a bucket each read is a download (issue #365). The store
of the first campaign keeps the tree behind its lay, and the signed digest says whether that copy is whole. So a campaign that joins days later reads no
archive either.

**What it costs:**

- A campaign with changes of its own keeps only the tree that was joined with them. Where it is the first in a pass, the next campaign reads the archive
  once more.
- Ahead of taking such a copy, a pass reads the record of the release from the channel. A `withdraw` can come in between two campaigns, and one that
  lacks the release then has to wait. So a further campaign costs as many reads as before, and each is one of a small record in place of an archive.

**Not taken:** an archive that stays in the working directory of the pass for the next campaign, with the record in memory. A release that was withdrawn
between two campaigns then still reached the second one, and the archives of several kits filled a small disk that had room before.

**What would change it:** hosts on which most campaigns have changes of their own.
