## 2026-12-22: A result is read inside a bound and by its type, and the open rows on the files and their syncs each have an end

**Decision:** a result's text holds at most 65,536 bytes (64 KiB), a working
value and one constant of the result's module: the reader opens the path
with no wait on a writer, follows a link to a regular file, refuses any other
entry by its path, and reads one byte above the bound; the parser refuses a
longer text by `text` with both sizes; the writer lays no longer text, since
it publishes only what the parser accepts; and each look of `request` at a
result, at one that stands ahead of its start and at one behind an update's
end, reads it through `UpdateResult::read`, the library's public reader. The
look behind an end prints the bound in its line, so the constant is the one
public name this adds. The writer's check of a file that
stands at its path reads at most 262,144 bytes (256 KiB), a second working
value, and a longer file stands as another's. A constant assertion holds that
bound above the request's text bound, 196,608 bytes, by a room of 5,120 bytes,
4,096 for the directory of the result's path, which an instruction states
whole, and 1,024 for its own lines, and above the result's bound. Measured at
the head: a request at its text's bound, with an id of 200 bytes, the result
`r` and the largest authority version, lays an owner's instruction of 197,355
bytes and the result's whole path for a holder's name of 200 bytes, the
longest that a holders file or a request may name, and of 197,410 bytes and
that path for one of 255 bytes, which both refuse. The longest directory whose
instruction the system still opens makes each 201,035 bytes, 4,427 above the
text's bound and 61,109 below the check's. A result the runtime lays stays
under 26 KiB, since a holder's name holds at most 200 bytes.

A name is a staging name where it begins with `.result-staging-` in any ASCII
letter case, in every directory; the reader, the writer and a request's
`result` refuse it. A request's path that, as spelled, ends with `/` or `/.`
is refused ahead of being made absolute. A refusal shows a refused value by
its first 64 characters, through one cut: a decoded string escaped as a
field's name is, and a value's JSON text with its control characters alone
escaped, so that it stands as the file spells it.
A failed open of a path to sync says that the open failed.

Two limits stay, stated here:

- The reader keeps each field's raw text as a copy of what it could borrow
  (issue 17, round 2's C18): its memory stays linear in a text that is now
  bounded, 196,608 bytes for a request and 65,536 for a result.
- The recorder of the crate's tests notes each call and then syncs for real
  on every call it does not fail (issue 70, C13): the order tests cost the
  host's syncs, and what a disk keeps behind them is no test's.

Each of these shapes and sentences stays as it is:

- Issue 17, round 1, C14: `FormatError` and `RunError` stay exhaustive; the
  library's Rust items stand outside the contract (part 7).
- Issue 17, round 1, C15: `FormatError` gives no source chain; `Display`
  prints the inner error once.
- Issue 17, round 1, C18: `UpdateResult` keeps its public fields; the reader
  and, through it, the writer hold the rules of their combinations.
- Issue 17, round 1, C19: `UpdateResult::parse` stays one flat sequence of
  the field rules.
- Issue 17, round 1, C75: the format tests edit the hand-written files by
  their text, and `edited` asserts that the replaced text stands.
- Issue 17, round 2, C24: `Request::read` and `sync_directory` keep the
  path they name in their errors.
- Issue 17, round 2, C25: `holds_result` and `stage` keep their names; the
  doc of each says what it does.
- Issue 17, round 2, C29: `UpdateResult`'s `==` stays the type's; the
  writer's equality compares the evidence path as written.
- Issue 17, round 2, C39: the two tests of a late publication keep their
  own checks.
- Issue 17, round 2, C71: the runner's case of an empty directory needs no
  working directory of its own, since `std::path::absolute` refuses the
  empty path ahead of any write.
- Issue 70, C5: the helper's error keeps the kind and the words of the
  system's error and not its number.
- Issue 70, C12: the recorder notes a call behind the open; the open's own
  failure is held by its words.
- Issue 70, C14: the order tests write out each sequence of syncs they
  expect.
- Issue 70, C15: `assign` and the lookup of the deepest directory that
  stands keep their shape.
- Issue 70, C25: the fixtures of the order tests keep their own loop for a
  fresh directory.
- Issue 70, C26: the entry on the syncs' cost stays as written, as every
  entry does.
- Issue 70, C27: that entry's figure stays as measured; it names the build
  and the file system, and no count of syncs.
- Issue 70, C28: `Durable` stays an enum of the two things one call syncs.
- Issue 70, C30: `write_result` keeps its `Option::filter`.
- Issue 70, C37: a fault armed in the recorder ends with its thread, and
  each case starts a recorder of its own.
- Issue 70, the read of the three merges: `request_in` and
  `Fixture::request` each keep their copy of a request's text.

**Reason:** a result is a small file the runtime lays itself, and a reader
with no bound and no check of its type waited on a FIFO or read a large file
whole where a caller named one (issues 17 and 33). The bound is the one that
`request` already held for its look, so the look and the reader now read
alike, and it stands above every result the runtime lays. The writer's
check reads the instructions as well as the results, and an instruction
holds the request's `change`, so its bound follows the request's text and
not the result's. The laying's own second read of a standing instruction,
behind the check's refusal, is another read, which this change does not
bound; it waits for this issue's second change, behind pull requests 89 and
103. A directory that
folds case would join a staging name in
another letter case to the writer's own, and a request's path spelled as a
directory read the file under it once made absolute. A refusal that printed
a value whole could break its line or run on without end.

**What would change it:** a result that holds more than the runtime lays
now, such as a list of evidence; an instruction that holds more than the
request's text and its own lines; or a file system whose folding joins a
letter outside ASCII to the prefix, such as `ſ` to `s`, which the reader
does not tell.
