## 2026-12-27: An approval names its tree by the digest, and the path says where it is

**Decision:** `APPROVED` takes a third form, `DIGEST:/absolute/path`. The digest is what is approved. The path is where the gate
finds the tree. A digest alone and a path alone keep their meaning.

- **`owed` leaves the path unread.** Each row gets its state from the digest, also where the path is gone or has another tree.
- **The gate reads the path as it hands the tree in.** `hand_in` compares the digest there with the approved one. Where they differ,
  or the path does not read, the inbox stays as it is and the pass fails. The fault has the kit, the approved digest, the path, and
  the digest or the error found there.
- **An ended candidate stays until the path has shown the tree.** An owed tree that was refused is tried again behind an hour. Its
  record says why it was refused, so it goes only as the new candidate takes its place. The two directories change places in one
  step, so a kill leaves a whole candidate.
- **Behind the hand-in the path has no say.** The candidate is a copy with the approved digest. The gate reads the path of a
  path-only row again ahead of the signature, since that row approves what stands there now. A change of the file counts for each form.
- **Two forms of one digest approve one tree.** They are no rivals, also where one campaign has two lines, one with the digest alone and
  one with its path. A doubled line stays a fault of the file. Two paths for one campaign are a doubt, since they can part later, and so are
  the two forms with one path. The row is then `unknown`. The gate tries each path that the file has for the digest, in the order of
  their names, and also that of a row whose own state is unknown.
- **The first colon ends the digest,** so a path can have colons and spaces. A digest in upper case is the same digest, as in a row
  with the digest alone. A short digest and a relative path each get a fault that names the wrong half, and the row is `unknown`.

An earlier build says of the third form that it is no digest of a tree and no absolute path. Its list is incomplete, its pass fails,
and an approved tree that waits in the inbox stays there. This was tried with the build before this change.

**Reason:** a path alone approves whatever stands there later, and each pass reads every such tree. A digest alone gives the gate no
tree to hand in.

**What would change it:** a store of approved trees that finds a tree by its digest. The path is then of no use.
