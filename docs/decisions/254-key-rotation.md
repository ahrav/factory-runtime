## 2026-12-25: The old key vouches for the new one, and a stolen key is replaced outside the channel

**Decision:** `kit-store rotate CHANNEL.json KEY NEW-KEY` changes the publisher's
key. It lays one object in the channel, `keys/OLD-PUBLIC-KEY.json`, which names the
channel's source and both public keys and is signed by both. A host looks there at
each pass under the key in its own `config.json`, saves the new key, and looks
again under that one. So each host has one key at a time, and a host that was away
follows each change in turn.

The object goes first. A channel that refuses it keeps everything as it was. Then
each release that the head names, the newest release and the head are signed again,
and the publisher's own file changes last. Each step finds what an earlier call
did, so the same call finishes one that was killed. A host that passes between the
object and the head runs on with what it has until the next pass.

`rotate` refuses while a report shows a host that would not follow, and `--gone`
names the hosts to go on without. The other commands of the publisher refuse a key
that has a successor in the channel, so an old timer lays nothing over what the new
key signed.

For a stolen key, `rotate --stolen` signs the channel anew and lays no such object.
It takes no head from the channel that the old key signed, only its serial, and
prints each release that it signs. `setup` then replaces the key on each host.

**Reason:** the holder of the key runs code as the login of each host, and there
was no tested way to change it. The signed head refuses unknown fields on earlier
builds, so the change has an object of its own. A thief of the key can sign
everything that the publisher can, so the channel cannot tell them apart.

**What would change it:** a second publisher at work at the same time, which needs
more than one key on a host; or a key that signs nothing but changes of the key and
lies apart from the one that `advance` uses each hour, which would let the channel
answer a theft of the latter.
