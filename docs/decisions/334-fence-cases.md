## 2026-12-25: A party holds its applier and verifier to the target's fence by eight cases

**Decision:** `docs/contract/v0/fence/cases.sh` runs any applier and its
verifier through eight cases of part 4's rules of the target's side, and
`tests/fence_cases.rs` runs it against the shipped example, against that
applier less its lock, against appliers that each break one case's sentence
and against verifiers whose evidence reads another way,
as one that states no `absent`. The script stands among the contract's
fixtures, so each release cut behind it holds it, and `v0.2.0` and `v0.2.1` do
not; the manifest stays as it is. A case that lacks an item of the verifier's
evidence reads `not judged`, and never `ok`: part 4 lets a read state no
finding and no revision. A value of nothing but Unicode's white space states
nothing, by the worker's own set of characters and not the shell's. A line of
an item counts up to 256 bytes with its end, all of them its own where the
evidence ends there with no line feed.
The script ends at status 3 where a case reads so and
none failed. A read that states no finding and ends above status 0 behind a
completed application fails its case, also over a side of the target that lags.

A clock places the moments at which cases 5 and 6 stop an application: they are
spread evenly over one and a half times one measured run, and no state of the
applier is read. An earlier word on this check had asked for moments placed by
a state that the cases read. It is kept so: no test asserts anything of an
applier whose fault has a narrow window; the counted runs that show the shipped
example passing are runs of the whole test file; and the one known pass of an
applier that releases its lock behind the store is stated with its placement,
moments a fixed step apart, which this script does not use. The documents say
that a pass of the two cases is no proof.

The script signals no process that has a command's number and, by `/proc`,
another start. The shell reads a command's end as soon as it ends, and case 6 holds
an ended application's number across an install and a read, so the kernel can
give the number to another process in between. The look leaves two gaps open:
the moment between it and the signal, and a group that such a process made and
left. A process of the script's own that keeps each group's number would close
both, at the cost of one more process for each command.

**Reason:** the contract asks the fence of every target, and the repository's
tests held it at the shipped one alone. Each case's expectation is a sentence
of the contract. The cases still ask more of a pair than the contract does,
such as a revision that moves with the target alone, and the fixtures' README
lists where a pair that keeps part 4 fails one. A state that the cases could
read would have to be written by each party's applier, which the contract does
not ask. A second directory under `examples/` would have read as a second
example.

**What would change it:** a pair that keeps part 4 and fails a case at a place
that the README does not list; a wrong applier found at a party's target that
passes all eight at every count of moments; or a sentence of part 4 that
changes.
