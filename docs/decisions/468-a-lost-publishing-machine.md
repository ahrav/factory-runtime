## 2026-12-26: The channel alone brings a lost publisher back

**Decision:** `rotate CHANNEL.json NEW-KEY --lost` goes on from the head that the channel shows by the old public key. It signs that
head and the releases with a new key. Nothing in the channel leads a host to that key, so `setup` brings it, as behind a theft.

The call changes nothing where a host has reported a later head than the channel shows. A stop or a freeze could end there
unseen. `--gone HOST --why WHY` goes on without that host once [the two-role check](493-the-two-role-check.md) passed it.

**What the channel does not hold, and the smallest cure for each:**

| Lost with the machine | Cure |
|---|---|
| the private key | a new one. No copy of a key is kept anywhere |
| `KEY.urgent.jsonl`, the log of urgent releases | the channel has the same entries, signed by the old key. A copy of the old `channel.json` holds the public key, and `fleet` with it reads them |
| `KEY.checks.jsonl`, the results of each two-role check | an entry of an urgent release names its check by the sum alone. Copy the file with `EXPECTED` |
| the inbox of the gate with the candidates that wait | the helpers hand in again each one that had not shipped. `candidate` in `releases/N.json` names those that had |
| `EXPECTED`, the list of the campaigns and the approved trees | a copy on a second machine, behind each change. It holds no secret |
| a stop or a freeze whose call failed at the channel | it stood beside the key alone, so repeat it |
| the right to write in the channel, and the way to log in to each host | the account that grants them. Try both from a second machine ahead of a loss |

**Reason:** `rotate --stolen` starts from the publisher's own copy of the head, since a thief can have signed the one in the channel.
A loss takes that copy too.

**What would change it:** a publisher whose key stands in a separate signing service, so a machine holds none.
