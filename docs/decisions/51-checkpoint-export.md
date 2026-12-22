## 2026-12-21: A checkpoint is written by a command of its own, at a safe pause, from two reads, durable ahead of its rename

**Decision:** `factory-runtime export --request <id> --to <dir>` writes a
duty's checkpoint (M3's D5), and `record --out` stays as it is, in every
state and as one file. The export refuses a `<dir>` that stands, and refuses
a record outside a safe pause by `record::safe_pause` with the open item or
entry named; it neither waits for a pause nor holds the duty at one. It
takes the record by the one function `record` takes it by, inside the same
call timeout of 15 seconds, a working value; once ahead of its copies and
once behind its check of the set, and refuses where the two read-outs differ
byte for byte. It writes in a staging directory beside `<dir>`, new for each
export and refused where its name stands: `record.json`, then the copies,
each copied in pieces and synced, then `files/` and the staging directory,
then the manifest, and the staging directory is synced again ahead of the
one rename, which replaces nothing (`RENAME_NOREPLACE` by the crate `rustix`
the build holds, with its `fs` feature), that puts it at `<dir>`, with
`<dir>`'s directory, opened ahead
of the rename, synced behind it. A refusal or a failed step ahead of the
rename removes the staging directory it made; behind the rename, a failed
sync leaves the set whole at `<dir>` and removes nothing; an export stopped
behind its staging directory's creation and ahead of its rename leaves that
directory and no `<dir>`, one stopped behind the rename a whole set, and a
later export takes another name.

**Reason:** a second form of `record --out` would change a contract that
issue 22 published for every state, and a directory is no file. A refusal
needs no bound and no second outcome, where a wait needs both, and a hold
would change the record's form; the caller's second call is the retry. The
second read is what makes a set of one moment: a set whose record changed
while its copies were made is refused, where one read alone would pass it.
The durable order keeps a manifest from naming a copy that a crash lost, and
the rename keeps `<dir>` whole or absent. The price: two queries an export,
a staging directory that a stopped export leaves for its operator to remove,
and one failure, of the sync behind the rename, that ends at status 1 with
the set standing whole at `<dir>`, which its line says.

**What would change it:** a target whose actions outlast the time an
operator can wait, which asks for an export that holds a duty at a safe
pause.
