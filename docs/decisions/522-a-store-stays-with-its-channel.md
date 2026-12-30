## 2026-12-30: A store stays with its channel

**Decision:** `setup` refuses a channel file with another `source` where a store stands, and says to `remove` the store first. The settings, the joins
and the releases stay. To move a host, remove its store and set the host up anew. `setup` compares the text of `source` alone, so it takes a new key,
other `aws` words and another least serial.

**Reason:** the store keeps by number what it ran, tried, failed and stopped, and each channel numbers its releases by itself. A host that ran
release 1 of one channel, failed at its release 2 and moved to another channel called release 2 of that one failed. `advance` then stopped a
release for every host that had run nowhere. A host at release 3 of its former channel took none of the new one up to release 3. Beside release 3 of
the new channel `status` called the former one the newest. The head of a channel has a serial, which goes the same way.

A release and a head are signed for one `source`. A channel that was copied to another place does not read there, so another `source` always
means a count of its own. `remove` tries to tell the former channel that the host left. Behind a `setup` alone that channel kept the last report of a
host that had gone.

**What it costs:** a move by `setup` alone kept the host's name, the link `words` with each hold, the record of each go that was used, the record of
which files in a campaign's directory are the kit's, and the choice of a revision that a campaign had made. A new store has none of these. The
README says what to do about the first four.

**Not taken:**

- `setup` compares the digest of each release that the store has a word on with the new channel. The store does not keep a digest with each number,
  and the new channel can lack that number today and give it to another release tomorrow.
- The store ties what it keeps to the digest as well as to the number. That touches each of these records and what an earlier build reads in them.
- `setup` leaves and joins again by itself. A job that runs from a release can hold the end of `remove`, and one call would then have to say how far
  it came.

**What would change it:** hosts that move between channels often, or a campaign that cannot run its own program for the time of a move.
