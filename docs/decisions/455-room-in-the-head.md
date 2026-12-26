## 2026-12-26: `ship` keeps room in the head for every stop and one freeze

**Decision:** a reason takes at most 500 bytes of the signed head, counted as they stand in the file. `ship` works out
how long the head would be with a stop of each release on trial and one freeze that names every kit, each with such a reason. Where
that is more than the 65,536 bytes that a host reads, it refuses ahead of its upload to that channel. `sign` does the same for a new kit. It counts on no place that an ended trial
leaves, and it keeps 2,048 bytes for longer numbers.

Each signing cuts the reasons in a head that is too long: first the earlier stops to 80 bytes, then the last stops and the
freeze, and then all to none. So a stop and a freeze go through where an earlier build has filled the head. The head leaves out
the fields of a kit that hold nothing, which every build reads as absent.

A publisher reads up to 2,000 reports, in pages of 1,000. A page that says no end and no next page, or that holds fewer objects
than it counts, is an error.

**Reason:** at the limit no head could be signed, so the command that halts a bad release was the first to fail. With 59 kits
the head had 19,092 bytes. A longer limit does not help now, since each host with an earlier build refuses a longer head whole.
A count of characters is no bound, since one character can take seven bytes.

**What would change it:** a fleet with some 200 kits, or one where `ship` is refused in ordinary work. The limit of a host then
goes up one build ahead of the publisher's.
