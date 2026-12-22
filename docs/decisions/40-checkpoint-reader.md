## 2026-12-21: A checkpoint is a directory read with no engine, and its digest is SHA-256 by `aws-lc-rs`

**Decision:** a checkpoint is a directory of plain files (M3's D1):
`record.json`, the record's read-out byte for byte; `manifest.json`, one JSON
object of `version` 0 whose `record` and `files` give each file's length and
SHA-256; and `files/`, a copy of each file the record names, where it names
one. A set is
whole by one ordered check that refuses in one line with the first file that
fails (D2). The record gains a read-in, `Record::read_in`, with one rule: the
record it builds reads out equal to the text byte for byte, else the text is
refused with the line and the member where they first differ; it checks no
derived field by itself, and the moments of the stages' ends that no entry
states are left out (D3). It rebuilds the holder from the last version and the
open stage from the entries, and beside the comparison it holds what the
read-out writes back as read: `versions` to the first holding (the request's
pair at the acceptance, or its address's resolution beside the successor) and
then the next number by a transfer to another name or by the deadline to the
successor, each at a moment the other entries bear out; each instruction to a
version its name held at its moment and to the request's file for that name;
the counted answer to a version that stood at its moment; the actions to the
counted answer and to each other; the duty's timer of an open assignment to
whether a task read the duty's deadline; and each action's end moment to its
outcome and its start. A checkpoint whose record names one file under two
spellings is refused. A safe
pause is one predicate, `record::safe_pause`: the record keeps open its timers
and the awaited answer alone, and no action reads `open` (D4).
`factory-runtime next --from <dir> [--at <time>]` checks the set, refuses a
record outside a safe pause with the open item named, takes each deadline due
at `--at` by the transition function, the request's first, and prints the
lines `next: `, `revision: ` and `open: ` (D6); it calls no connection, starts
no runtime, reads the present moment behind the check of the set, and refuses
a moment ahead of the last one the record shows it reached. The
digest is SHA-256 by the crate `aws-lc-rs` 1.20.0, licensed
`ISC AND (Apache-2.0 OR ISC)`, which the build compiled already behind the
client's TLS, named by one line of `Cargo.toml` with its default features off;
one function of `src/checkpoint.rs` holds it and reads a file in pieces of
64 KiB. `docs/MIGRATION.md` holds the section on what a checkpoint carries.

**Reason:** the reader is the record's own two functions behind a command, so
a checkpoint is a reading of one authoritative record and nothing is stored
twice, and the one comparison of the read-in catches a member of the
read-out that the read-in leaves untaken or rebuilds otherwise; a field that
both sides derive alike needs a case of its own. Weighed for the digest:
`ring`, in the lock file and compiled by no build; a crate new to the build; a
digest by hand; and lengths alone, which miss a change of equal length. The
price: 982 changed production lines against the milestone's bound of 450
(insertions and deletions under `src/` and `Cargo.toml` against `main`),
most of them the read-in with its rules for the transfer's record, the
manifest's reader and their documentation; a
walk some 2 seconds longer; and `jq` among the programs `cargo test` needs,
since a case runs the document's hand check as written.

**What would change it:** a version of the client that stops compiling
`aws-lc-rs`, which this line then keeps compiling; or a checkpoint handed to
a worker by another party, which needs a signature.
