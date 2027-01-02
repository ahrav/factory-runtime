## 2026-12-27: A closed mode keeps a tree out of the channel

**Decision:** `hand-in` and `ship` refuse a tree with a file that other logins may not read, or with a directory below `TREE` that they
may not read or enter. The refusal names the first five entries, their number and the cure. `--open-closed-files` takes the tree as it is.

- **Each host opens what it lays.** A lay gives a new file 644 or 755 and a new directory 755, and the copy in the inbox has those modes for
  its files. A publisher closes a file that must stay with him, and that mark was lost in the copy.
- **`ship` has the same rule.** A file that goes out by `ship` lies open at the same hosts, with `--urgent` at all of them at once, and
  no later call takes it back from a host. The refusal costs the caller one `chmod` or one word.
- **An approved tree that the gate hands in has the same rule and no option.** Nobody looks at that tree again. The passes fail for
  [a day at most](579-the-waits-that-were-left.md), until the agent that made the tree opens the mode or approves another tree. Behind the day each pass
  names the refusal and is good. The approval holds meanwhile, since the digest counts names, bytes and programs alone.
- **The mode of `TREE` itself and of what lies above it does not count.** The call names that directory, which is the word that it leaves.
  `mktemp -d` makes it at 700, and most homes are closed.
- **An approved tree that is tried again keeps its last try** while an entry of it is closed. Where the file has another path of the same
  digest that is open, the gate takes that one.
- **A tree made at umask 077 is refused.** Its modes look the same as marks. The cure is `chmod -R o+rX TREE`, which makes no file a
  program, so the digest stays.
- **The modes are read behind the digest.** An entry that came during the `hand-in` is in the digest and is looked at, or it is in the
  copy alone and the copy is refused. `ship` looks for the private key first, so nobody is told to open a tree that holds it.
- **Mode bits decide.** An access list that opens a closed file to some login does not count.

**What would change it:** a store whose lays keep the mode of each file.

## 2026-12-27: The head of another publisher stops each call that signs

**Decision:** each signed object names the public key of its signer in its envelope. A call that would sign a head or a release ends with a
fault ahead of any write where the channel shows a head by another key. `rotate` notes beside the new key which keys it replaced, and a
head by one of those gives way as before.

- **The signature shows whose head it is.** The name lies outside the signed text, so it counts only where the signature verifies by that
  key and the text is for this channel. A write that was cut off, changed bytes and a false name prove nothing. The publisher's own copy
  repairs them, so `stop` and `freeze` go through.
- **The note tells the two publishers apart.** The channel holds nothing that leads from a lost key to the new one. A serial is no proof:
  the lost machine counts on for each `freeze` whose write failed, so its copy can have the greater one. The clocks of two machines are
  none either. The machine that ran `rotate` knows the old key, so the call writes `KEY.before.*` ahead of its first signature. A planned
  change hands the earlier notes on.
- **The check stands in `head::current`,** which each of these calls reads ahead of its first write. `ship` and `gate` look at the head
  earlier and give the same fault. The delete of an archive behind a failed upload asks again under the turn of the key. Without that a
  recovery at that moment cost the archive of the release in use. `rotate` signs the releases ahead of the head, so that delete looks at the
  signer of each release too.
- **A call by hand goes over the head of one named key.** Somebody can sign a test head into the wrong channel, and then the call that
  matters in an emergency fails. `stop` and `freeze` take `--over-head-of OTHER-KEY`, and the fault prints that word with the first
  letters of the key, so one more call does it. The word names the key, since a plain flag can stand in a script or in a watch that
  freezes by itself. On a machine that was replaced such a flag would write over each later publisher. The key of a head that does not
  exist yet is known to nobody. `sign` takes the word behind [the check by two roles](493-the-two-role-check.md) and lays the publisher's own
  head again. Behind a `stop` or a `freeze` with that word every kit is frozen, and the `lift` takes the same check. `advance`, `gate`, `ship` and
  `withdraw` do not take it, since each of them can wait for that.
- **`rotate` keeps its rules.** It is a call by hand that is meant to change the key.

**What the name costs with older builds:** the builds 0.3.0, 0.3.13 and the one ahead of this were tried as host and as publisher. They
skip the name and take the head. What they sign has no name. It takes 73 bytes, and a text that fills the limit goes without it, so no
head and no release grows too long.

**What remains:**

- A head by another key without a name gives way as before. An earlier build signed it, or the head was within 73 bytes of the limit.
- A lost machine with an earlier build has no such check. It fights with the new one until its timers stop.
- A writer of the channel can make a key and sign a head with it. No rule in the channel tells that head from the one behind a
  `rotate --lost`, so the calls wait for a `sign --over-head-of` behind the check by two roles. He could hold a freeze and a stop back from the hosts before this rule as well.
- A call by hand at a machine that was replaced can name the present key. Its timers then write until the next `advance` of the present publisher,
  and stop again behind that.
- A new key that an earlier build put in place has no note, and neither has one that was moved without its files. A head by the old key then
  stops it, with the same way on.
- Two machines with one key are not told apart.
- A `rotate --lost` back to a key that signed this channel before leaves two keys that each count as replaced by the other. The README asks
  for a new key each time, and hosts refuse the head of one that they left.
- A `freeze` over the head between two runs of one `rotate` can be lost in the second. The fault and the README say to repeat it.
- `rotate` by hand on the machine that came back still goes on from its own copy.

**What would change it:** a signing service that holds the one key.
