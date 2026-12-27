## 2026-12-27: The gate asks the publisher's own check

**Decision:** `gate --check PROGRAM` asks a program of the publisher about each candidate that would ship, an owed one too. It asks
once ahead of the upload and once more behind the upload to each channel. Status 0 goes on, 1 refuses, and any other end waits.

- **The check reads a copy, and that copy ships.** The pass copies the candidate from the inbox into its own scratch directory,
  gives that copy to the check and packs it. A change in the inbox reaches neither. `ship` compares the digest of the tree that it
  packs with the one of the candidate, so a tree that the check changed waits. That comparison holds without `--check` too: before,
  a tree that changed between the two reads of the gate shipped as it was then.
- **There are two calls.** The first one keeps a forbidden file out of the channel, which every host reads. The second one counts
  a word that the publisher changed while a large archive went up. With one call that gap is as long as the upload. What is left
  is the wait for the key's turn and the reads in it. A `freeze` counts there.
- **Both calls lie outside the key's turn,** so `stop`, `freeze` and `advance` go through meanwhile. The gate reads the head again
  behind them.
- **The calls for one candidate have 120 seconds in equal parts,** and `--within` sets another number. A check that hangs in one
  kit holds the others up for that time at most. A check that is too slow ends at its first call, ahead of the upload. An archive
  that went from the channel goes up again, up to three times, and each upload brings a call of its own.
- **Status 1 alone refuses.** A refusal is the last word on a candidate, and a check that crashed said nothing about the tree.
- **A check that does not start fails the pass at once.** It holds every candidate back, so its caller learns of it now and not
  behind an hour.
- **A refusal behind the upload takes the archive out of the channel again.** The candidate waits until each delete went well,
  since the archive can hold the file that may not ship.
- **The check gets `HOME`, `PATH`, `TMPDIR` and one directory.** The words and the variables of the gate can name the key. Under one
  login the check can still find it, as each program there can (docs/TRUST.md).
- **An owed tree that the check refuses follows the rule for each refused owed tree.** The gate tries it again behind an hour, and
  each pass fails until then. That is right here as well. The approval and the check are two words of the publisher that disagree,
  and nobody handed the tree in, so the failed pass is what tells him. Behind a repair of the check the tree ships by itself.
- **The code that runs a campaign's own tests runs the check.** It has the limit, the kill of the process group and the bound on the
  output already. A child that leaves the process group goes on, as with those tests.

**Reason:** the publisher's rules stood in a script around the gate. `--expected` hands trees in inside the pass, and they went past
that script.

**What would change it:** a check that needs minutes. Two calls then cost more than the gap that the second one closes.
