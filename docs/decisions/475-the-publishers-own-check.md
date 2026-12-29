## 2026-12-27: The gate asks the publisher's own check, and ships from a copy of its own

**Decision:** `gate --check PROGRAM` asks a program of the publisher about each candidate that would ship, an owed one too. It asks
once ahead of the upload and once more behind the upload to each channel. Status 0 goes on, 1 refuses, and any other end waits. With
a check or without one, each release is packed from a copy that the pass made for itself.

- **What ships is what was looked at.** The pass copies each candidate that would ship from its place into a directory of its
  own. The check reads that copy, and the archive is packed from it. A change of the candidate reaches neither. `ship` compares
  the digest of the copy with the one of the candidate, so a tree that changed during the copy waits. The gate takes that
  digest again behind each call of the check that ends with 0, so a tree that the check changed waits too, in each channel.
  Before, a change between the two reads of the gate shipped, and a change between the second read and `tar` gave an archive
  that each host refuses. The pass removes the copy behind each candidate, so it holds one at a time.
- **There are two calls.** The first one keeps a forbidden file out of the channel, which every host reads. The second one counts
  a word that the publisher changed while a large archive went up. With one call that gap is as long as the upload. What is left
  is the wait for the key's turn and the reads in it. A `freeze` counts there.
- **Both calls lie outside the key's turn,** so `stop`, `freeze` and `advance` go through meanwhile. The gate reads the head again
  behind them.
- **The calls for one candidate have 120 seconds in equal parts,** and `--within` sets another number. A check that hangs in one
  kit holds the others up for that time at most. A check that is too slow ends at its first call, ahead of the upload. An archive
  that went from the channel goes up again, up to three times, and each upload brings a call of its own.
- **A kit that still waits behind its check goes behind the other kits in the next pass.** `asked` in `outcome.json` holds the time of
  that call, and the kit that was asked longest ago comes first among those. The unit ends a pass at 20 minutes. Ten kits that hang
  at their first call take 10 of them, and twenty take all. Without this order each pass would begin at the same kits, and the ones
  behind them would never ship. The candidates of one kit keep their own order. The part of one call has to stay far below the time
  of the unit, since a pass that ends during a call notes nothing of it.
- **Status 1 alone refuses.** A refusal is the last word on a candidate, and a check that crashed said nothing about the tree.
- **A check that does not start fails the pass at once.** It holds every candidate back, so its caller learns of it now and not
  behind an hour.
- **A refusal behind the upload takes the archive out of the channel again.** The candidate waits until each delete went well,
  since the archive can hold the file that may not ship.
- **An archive that a release has stays, and the refusal names that release.** A pass that was killed between a release and the head
  leaves a release that no head names. `sign` can still bring it into force, so the gate neither deletes its archive nor withdraws
  it. A `withdraw` would also refuse the same approval for good. So `why` names the release and says that `withdraw` takes the archive
  out, which the keeper of the channel calls: no host was given that release, and its author can hand the tree in again. A release with an earlier
  number than the last one can have been in a head that the publisher replaced. It gets no such advice, since it can be a way back, and
  [its withdrawal takes the check by two roles](493-the-two-role-check.md). The text is written once, at the refusal, and tells what the gate found then. A channel that does not
  answer changes no refusal, and the text says that this is not known. The gate finds the release by the name of the candidate in it.
  A release without that name is another one's proper release and gets no advice. `owed` calls an approved tree `unknown` while such
  a release lies behind the last one, so the gate does not try it again there. Behind a repair of the check a `hand-in` by a call
  ships it.
- **A pass works in `.pass` of its inbox.** The lock of the inbox is held for the whole pass, so what stands there is a killed
  pass's, and the next one removes it. That needs no process number and no age, and it deletes nothing in a shared directory. A
  command that outlives its killed gate can still write there, so each pass has a new directory below `.pass`. A name with a dot
  ahead is no candidate, and no kit has one. The price is that the disk of the inbox holds the copy and its archive.
- **The check gets `HOME`, `PATH`, `TMPDIR` and one directory.** The words and the variables of the gate can name the key. Under one
  login the check can still find it, as each program there can (docs/TRUST.md).
- **An owed tree that the check refuses follows the rule for each refused owed tree.** The gate tries it again behind an hour, and
  each pass fails until then. That is right here as well. The approval and the check are two words of the publisher that disagree,
  and nobody handed the tree in, so the failed pass is what tells him. Behind a repair of the check the tree ships by itself, except
  where a killed pass left a release as above.
- **The code that runs a campaign's own tests runs the check.** It has the limit, the kill of the process group and the bound on the
  output already. A child that leaves the process group goes on, as with those tests.

**Reason:** the publisher's rules stood in a script around the gate. `--expected` hands trees in inside the pass, and they went past
that script.

**What would change it:** a check that needs minutes. Two calls then cost more than the gap that the second one closes.
