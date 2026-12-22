## 2026-12-22: A closed duty's record says why it failed, and a laying's end at its bound reaches the record

**Decision:** the record says why a closed duty failed by entries of `instructions`, with no
field for a cause. Every entry reads `laid` or `failed`, and a failed one carries its `reason`,
the last error of the laying's tries or of the resolution. A laying that fails for good, a
laying whose tries the engine ended at the bound that the record names, and a resolution that
found no holder each leave a failed entry; a laying's entry names its holder and its file, a
resolution's names neither. This changes the entry "An update rides out refused writes" of
issue 71, which says that where the engine ends the tries at the bound, the driver hands the
record no end: for a laying the driver now hands that end on, as one at its bound, with the last
try's error. It fails nothing: the bound's deadline still ends the stage or the holder's turn.
While the record still names the laying, its entry of `open` carries that error as its `reason`,
so the read-out holds what the record keeps of such a laying, and a record read in from it lists
the laying as the record it was read from does. Two parts of a record cross no read-in: the
laying that the record stopped naming in its last task, which serves that laying's end in the
same task alone, and the moments of a closing record's own stage ends. The task that stops naming
the laying, by that deadline, a transfer, an answer or a read that ends the duty, lists it as
failed with that error, and a
task that reads the deadline over a laying with no such end lists it with the reason that the
deadline came ahead of its end. The resolution's end at its
bound stays held back, so an address still unresolved at the request's deadline leaves no
entry. A reason is cut to 1,024 bytes at a character's boundary, a working value: it holds the
runtime's own errors, a path and an error's sentence, whole in the common case, and keeps a record
of many failed layings far below the read-out's cap of 1,048,576 encoded bytes.

**Reason:** a program that reads the record of a duty that failed at `assignment` could not
tell a laying refused to its deadline from a holder who never answered, nor an address that no
holder names from a worker that came late; the result reads the same for each, and the record
is the place that holds the course.

**What would change it:** a release that states a cause in the result file itself, or a read-out
under its cap that keeps fewer entries.
