## 2026-12-23: A duty's record keeps each counted answer, and of the refused ones a count and the last three of each group

**Decision:** the record keeps each answer that counted, whole. A refused answer joins one group
when the record reads it: its name's own, where a version that names it as holder stands at an
earlier millisecond than the answer, or is the first of the request's pair; else, for a name that
held nothing then and for an answer in no name, the one group of all
others. It stays there, also where a later move gives its name the duty. Each group keeps the count
of its refused answers and the last 3 of them, a working value, each as the entry it always was.
The read-out lists the kept ones in `answers`, in the order of their reading, and states in
`refused` each count above 3: `held` by name, in the order of the first version that names each as
holder, and `others`. A name's first refused answer gives no order: a text that lists the last 3 of
a name does not say when its first came, and the versions do.
The read-in takes the counts back and refuses a text that lists a fourth refused answer of one
group, which a build ahead of this one wrote. A record read in goes on from its counts, so a count
stops at the largest value that it holds and means there at least so many; the answer still takes
its place among the last 3. This changes the sentence "Every answer read is
kept" of the entry "The record's read-out at version 0, and the verifier's two items". It narrows as
well the entry "An answer's name in a duty's record holds at most a holder's bytes": the record
"keeps its entry `refused`" for an answer in a longer name while that entry is among the last 3 of
all others', and counts it from there on.

The entry "A read-out above its cap leaves out the oldest entries of its lists and counts them"
(`docs/decisions/186-read-out-under-its-cap.md`) stands beside this one, over the lists as this one
keeps them. An entry of `answers` that the cap leaves out is counted in `left_out`, and a refused
answer that the record keeps no longer is not; the counts in `refused` are no list and stay whole,
so a trimmed read-out can state a count beside fewer than its group's last 3, or beside none. Two
sentences of that entry's reason change: many thousand answers no longer bring a record to the cap,
and the number of the kept answers has a bound, the one below, which the duty's moves set. The
list of the answers still gives way as the others do, since the names that held a duty can make it
the longest.

A duty resumed from its checkpoint, as the entry "A duty is resumed from its checkpoint by one
workflow that raises the version once, installs it and reads the target first"
(`docs/decisions/52-resume.md`) decides, keeps the counts with the entries that the set lists and
goes on from them: a refused answer behind the resume joins its group by the same rule, and the
version that the resume raises is one of the record's versions as any other.

The rule is the record's own step and reads the record alone: which answer counts, each reason,
the result, every command and every message stay, so a history written before replays, as far as this
change goes, to the bounded read-out. One does not: that of an update that `resume` started from a
record which lists a fourth refused answer of one group, since the read-in refuses the workflow's
input (`docs/REPLAY-BREAKS.md`, the row of issue 233). A step reads no name above 200 bytes, which the answer's decoder holds, and no
reason beyond the record's own words and the decoder's for an answer in no name, each short, so
nothing is cut.

**Reason:** any client of the namespace can send an answer in any name, and some 5,200 refused
ones put a record's read-out past its cap of 1,048,576 bytes for good, so that no command read the
update (issue 221). A count for every name would leave that way open to a flood over many names;
one count for all would let a stranger's flood drop the owner's own refused answer.

In bytes as the query's answer carries them, worked by hand from the form: a name adds at most
2,097, three entries of at most 609 and its count of 270; all others add at most 5,460; an answer
that counted adds 341, one a version. A duty that no transfer moves so holds at most 10,359 bytes
of answers, whatever is sent, while a group's count has at most five digits and the standing version
at most four. Both are the engine's bounds and none of the rule's: the pinned server, v1.32.4, takes
10,000 signals to one update, answers among them, and refuses each further one, and it takes 2,000
updates on one duty. A resume starts the duty as a further update with both bounds anew, so a count
of a duty resumed again and again can pass five digits, and each digit more is one byte.

A duty's moves bound the names, and that bound times three entries is not under the cap: the engine
takes some 2,000 moves. The stated count is 50 moves, a working value and no promise, since each
figure holds for the shape it is worked for: a request at the reader's bound, and a duty moved among
names of 200 bytes, each version's answer counted and its application open at the move, and every
group at its three beside a count of five digits.

- Where the refused answers came behind the last version's counted one, 50 moves read out at
  1,015,802 bytes, and 57 such moves are the most under the cap.
- Where each entry of a former holder has its longest reason, 50 moves read out at 1,044,884 bytes,
  3,692 under the cap, and are the most. `tests/read_out.rs` works that size and holds it.
- Where each read of that record also states a revision of 64 characters, as the example's verifier
  does, 50 moves read out at 1,049,528 bytes, 952 above the cap, and 49 such moves are the most.

Longer paths and further attempts add to each figure; the rule bounds what answers add and nothing
else. Another count stands beside this one: the validator of `transfer` refuses a move behind which
the history's bytes would not hold the reply. It binds under large requests, at 49 moves with no
application for a request at the reader's bound and at about half where each version leaves a counted
answer and an open application, so `transfer` brings no such duty to 50 moves; the read-out's cap
binds under small requests, where the validator takes moves up to the engine's 2,000 updates.

Past the cap the read-out leaves out the oldest entries of its lists, as it does for a duty moved
173 times under such a request and among such names with no answer kept.

The read-out prints a moment to the millisecond, and nothing tells the order of two tasks in one,
nor of a task and of what a read in a pass of its own hands the workflow at that task's time. So the
step reads the millisecond as well: an answer in the very millisecond of the version that first gives
its name the duty is of all others', also where the task read it behind that version, unless that
version is the first of the request's pair, whose holder's answers are its own from that millisecond
on. The read-in tells each group by the same rule, so it takes back every whole read-out that the
record writes.

The rate of answers stays a limit that the README states, with the server's
`frontend.namespaceRPS` as the operator's bound.

**What would change it:** a factory that needs a dropped answer's own entry, a duty moved more
often than the stated count among as long names, or a read-out in parts.
