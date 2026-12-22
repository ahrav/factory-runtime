## 2026-12-22: The laying's second look is bounded, and the runtime's directories are told in any letter case

**Decision:** where the publication refuses the entry at an instruction's
path, the laying's look for this request's earlier instruction goes through
the publication's own check of a file that stands, so it reads no further than
one byte above that check's bound, 262,144 bytes: a longer file is no earlier
instruction and stays. This ends what the entry "A result is read inside a
bound and by its type, and the open rows on the files and their syncs each have
an end" left to this change.

The check of a request's paths tells the runtime's directories beside the
result, `assignments`, `runs` and `holds`, in any ASCII letter case: a `result`
so named, a `result` in a directory so named as `holds`, and a `target` at or
below one so named are refused by the field, in words that say "in any letter
case". It is so in every directory, one that tells case apart among them, as
for the staging prefix. The names are the runtime's own three; the directories
above them compare as they resolve.

This is a declared break of replay across two builds: a request that an earlier
build took is refused now where its `result` or `target` takes one of these
names in another letter case or its `result` stands in a directory so named as
`holds`. `request` refuses it, and so does each activity that this build runs
but the resolution of an address; no path for the earlier check stays. The
workflow's reader takes it as
before, so its history replays with the outcomes it recorded; an update open
across the change of build is then refused at its next activity and at its
reply, and ends with no result, with what an application changed at the target
and the hold it took left standing. Such an update ends on the earlier build
first. v0.1.0 promises replay only on the build that wrote the history.

The refusal of `record --out` in one of the three trees keeps its comparison
by the resolved path, whose limit on a directory that folds case the
contract's part 6 states under `record`.

**Reason:** the second look read a file of any length whole where the first
stopped at its bound. In a directory that folds case, a result named `Runs`
passed the check and then met the runtime's own `runs`. Asking the directory
whether it folds would give one request two answers on two hosts, and the
staging prefix beside these names is told with no such look.

**What would change it:** a caller that needs a result or a target named as
one of the three in another letter case; or a request met in use that the check
does not tell, as the contract's part 2 states: a directory that folds case on
ext4 or f2fs joins `ſ` to `s` today and can drop an ignorable code point, and
the result's own directory has a second spelling there.
