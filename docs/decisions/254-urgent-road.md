## 2026-12-25: An urgent release goes to every host at once, and each use is logged ahead of it

**Decision:** `ship --urgent "WHY"` puts a release on trial at every host at
once, behind [the check by two roles](493-the-two-role-check.md) of its exact tree. For a kit that more than one host has, any other release begins at
exactly one host, and `--stages "*"` is refused there. A [direct release](493-a-direct-release.md) alone does not. A failure at one host
stops an urgent release like any other on trial.

Each use has an entry in a file beside the key and a signed object in the
channel. Both are written once the release has its number and ahead of the head
that names it. Where either cannot be written, no host gets the release. An
entry can therefore stand without a release, and its reader says so. The reason
also stands in the signed description of the release, from which a host's
`status` takes it. The head gets no field, since earlier builds refuse a head
with one that they do not know.

A freeze holds this road as well. In a channel without a head the first release
of a kit goes to every host as before, and a later one for several hosts needs
the head or `--urgent`.

**Reason:** the owner asks for one host, then a few, then all, and for a quick
and logged way to every host. A way to every host that asks for no reason would
be taken in its place. The check costs the road some minutes, and a `stop` of what is on trial waits for none. The file stays where no writer of the channel reaches it,
and the object is seen by everyone who reads the channel. A channel without a
head keeps `--urgent` because a fleet of builds that read no head has no other
way to its next build.

The log is no defense against the holder of the key, who can sign a release
without this program.

**What would change it:** a second publisher, whose uses one file beside one key
does not hold, or a need to prove who shipped. Both ask for a log that the
holder of the key cannot write alone.
