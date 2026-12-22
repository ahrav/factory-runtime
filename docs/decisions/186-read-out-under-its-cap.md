## 2026-12-22: A read-out above its cap leaves out the oldest entries of its lists and counts them

**Decision:** this entry changes "A read-out's answer is capped at 1,048,576
encoded bytes", whose cap stays, and one sentence of "What `record` and
`transfer` say of an update that the engine ended or the server does not hold":
"A read-out above the cap of 1,048,576 encoded bytes is refused by its size
whichever worker returned it" holds for an answer of an earlier build and for a
record that no trimming brings under the cap. Where the whole read-out's answer
would pass
the cap, the query gives a read-out whose lists `versions`, `instructions`,
`answers` and `actions` leave out their oldest entries, and the member
`left_out`, behind `authority_version`, names for each such list how many. The
entries go one at a time from the list whose kept entries hold the most bytes
of the answer, until it stands under the cap. A list may keep no entry, and
every other member is whole. At or below the cap a read-out is byte for byte
what it was. The handler's refusal stays for a record whose other members
alone pass the cap. The record's read-in, and so `export` and `next`, refuses
a text with `left_out` by that member: a checkpoint needs the whole record. The
trimming is a function of the record and the cap, made anew at each read; it
stores nothing, and the workflow's commands and messages stay as they are. The
allocation's read-out keeps its cap and its refusal.

**Reason:** issue 186, unit (b), and issue 127. A small request's duty moved
2,000 times, as often as the pinned server takes a transfer of one update,
could no longer be read out, and neither could one with a few answers in long
names, though the update went on; an operator then lost the one read of who
holds the duty, under which version, and what is open. The decision recorded
on issue 127 had each list name its own count and left answers whole; one
member keeps each list's entries of one form, and answers count since their
names have no bound. Taking from the longest list leaves the short ones whole:
an equal count from each would empty the versions of a duty whose answers are
long. A list that always kept its newest entry would let one long answer hold
the read-out above the cap.

**What would change it:** a read-out in parts, a bound on an answer's name
and count that keeps every record under the cap, or a checkpoint that carries
a record without its oldest entries.
