# Migration

A checkpoint is a directory of plain files that holds one duty's record; `export` writes it at a
safe pause, and `next` checks it and
reads it with no engine. This document grows by one section with each change of the
checkpoint's milestone (M3). Each sentence names the case that shows it; a case named by its
function stands in `tests/checkpoint.rs` unless another file is named.

## What a checkpoint carries and what it does not carry

### The layout

A checkpoint is one directory that holds two entries, `record.json` and `manifest.json`, and
`files/` as a third where its record names a file
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`):

- `record.json`: the duty's record as `record` writes it, byte for byte, one JSON object of
  `version` 0 whose fields the README's section "The record" lists.
- `files/`: a copy of each file the record names, each path once: the file of each entry of
  `instructions`, then the evidence of each entry of `actions` that states one. A checkpoint
  whose record names no file needs no `files/`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`).
- `manifest.json`: one JSON object with the fields `version`, `record` and `files` and no
  other, of `version` 0. `record` holds the `bytes` and the `sha256` of `record.json`; `files`
  holds one entry for each copy, in the order in which the record names the paths, with `path`
  (as the record names it), `copy` (one file name under `files/`, with no separator), `bytes`
  and `sha256` (64 lower-case hex digits).

A set is whole where, checked in this order, the manifest reads, `record.json` has the length
and the digest the manifest states and reads in as a record, the paths the record names are the
manifest's paths, once each and in the record's order, and each copy has its entry's length and
digest; else it is refused in one line that names the first file that fails
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`), with each control
character of a path or of a file's text escaped
(`a_refusal_is_one_line_with_each_control_character_escaped`). Each entry is a plain file: a
link, a named pipe, a device, a socket or a directory is refused by name ahead of its open
(`an_entry_that_is_no_plain_file_is_refused_by_name_ahead_of_its_open`), and the length of
`record.json` and of each copy is compared with the manifest's ahead of its read
(`a_record_longer_than_the_manifest_states_is_refused_by_its_length_ahead_of_its_read`);
`manifest.json` states no length of its own and is read whole. The record names each file once
by its path as text, and a record that names one file under two spellings, such as `a//b` and
`a/b`, is refused with both named: spellings that compare equal as paths, component by
component; it resolves no `..` and no link, since the reader does not see the host that wrote the
record
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

A text reads in as a record only where the record it builds reads out equal to that text byte
for byte (`a_text_that_no_record_reads_out_as_is_refused`). Beside that comparison the read-in
holds each entry to the others, and refuses a text by the field where one does not hold:

- `versions`: the first is the one of the request's pair at the acceptance or, for a request
  that names no pair, the one its address resolved to, at or behind the acceptance, with a
  `successor` beside it under the pair's rules; each later one takes the next number, by a
  transfer to another name than the holder before, one that a transfer takes (an id of at most
  200 bytes), or by the duty's deadline to the successor,
  once and at or behind that deadline, each at no moment ahead of the one before and none behind
  the request's deadline. The holder is the last version's
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`).
- `instructions`: each stands under a version that its name held at the instruction's moment,
  at or behind the step that took that version and at or ahead of the next one's, so a
  successor's instruction ahead of the transfer or the deadline that gave it the duty is
  refused; and its `file` is the request's instruction for its name
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`).
- `answers`: one answer counts at most, in the name of a version that stood at its moment,
  naming that version or none where it is the first its name holds, behind any version by the
  duty's deadline and none behind the request's deadline
  (`a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`).
- `actions`: an application stands where an answer counted, at that answer's moment and in its
  name, and a counted answer has one, so a duty closed over an application names it; a
  verification stands behind a passed application alone, at its end, and a passed application
  has one; each action stands under a version that stood at its start, in that version's
  holder's name, the application under the version the answer counted under and a verification
  under that one or a later one, and a counted answer stands under no version below a version by
  the deadline
  (`an_answer_and_its_actions_hold_one_line_of_versions_where_two_stand_at_a_moment`); an open
  action names no evidence and no revision, a completed one names its evidence, and a held
  duty's last action is open; a revision stands on a verification beside its evidence alone;
  and each action states an end moment exactly where its outcome is an end, at or behind its
  start and none behind the request's deadline. A moment of that deadline's own millisecond
  reads in, since the form cannot tell it from one just ahead of a deadline inside that
  millisecond (`a_history_inside_the_deadlines_millisecond_reads_back_in`). A duty that the
  request's deadline closed over an open application or an open verification reads in
  (`a_records_actions_are_held_to_the_counted_answer_and_to_each_other`).
- `open`: an open assignment keeps the duty's timer exactly until a task has read the duty's
  deadline, which leaves the duty with the successor or a later holder: the timer stands beside
  no version by the deadline and no entry behind the deadline, and it is gone only beside a
  version by the deadline or where the successor held the duty at the deadline
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`).

The walk holds the comparison at every record the transitions reach, a duty that a transfer
gave to another name among them (in `tests/transitions.rs`,
`every_order_of_events_holds_the_rules`). Beyond these rules the read-in holds no entry to the
history that wrote it: five known kinds of text that no history of the record writes read in,
an action's `number` other than its place, a counted answer that states a `reason`, a refused
answer that the record would have counted at its moment, an instruction listed twice under one
version, and an instruction whose laying ended behind the counted answer
(`the_read_in_takes_five_kinds_of_text_that_no_history_writes`). Each stands at a safe pause
and makes `next` print the lines it prints for the text it was edited from, and what holds a
record against such an edit is the manifest's digest
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`). Every moment reads
back to the millisecond, the one form the record writes, so a moment that the workflow held
finer reads in up to one millisecond earlier, and so does each deadline counted from
`accepted_at`; this is not repaired, since the form states no finer moment (in
`tests/read_out.rs`, `a_moment_reads_as_rfc_3339_in_utc_to_the_millisecond`). The digest is
SHA-256 (`the_digest_is_nists_for_abc_and_sha256sums_for_a_long_file`).

A checkpoint directory is the one its caller names, trusted as [TRUST.md](TRUST.md) states.
Its digests catch an accident, and no party that can write the directory; a checkpoint is not
signed (`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

### What it carries, field by field

Each item that a checkpoint carries stands in `record.json`, in the fields below:

- The request: `request`, the request file's path and its whole text, which names the target by
  its path, the change, the address (`scope` and `responsibility`), the owner and the successor
  together where it names its pair, both deadlines and the result's path; the holder and the
  successor that an address resolved to stand in `versions` and `successor`
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).
- The target's revision: `target_revision`, the one the latest verification read; a duty that no
  verification has read holds none
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`,
  `an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).
- The owner and the authority version: `holder`, `authority_version` and `versions`, one entry
  for the first holder, who is the owner of the request's pair or the one the request's address
  resolved to, and one for each transfer and for the deadline's handoff, the last of which
  names the holder
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).
- The successor: `successor`, the request's own or the one its address resolved to
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).
- The original deadlines: `accepted_at` with the request's `duty_deadline_seconds` and
  `deadline_seconds`, and the due moment of each timer in `open`, so a reader counts them from
  the acceptance and never from its own start
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).
- The outstanding actions and callbacks: `open`, with the awaited answer in the holder's name,
  and `actions`, each with its `outcome`
  (`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`).
- The retries: inside the one entry of `actions` that stands for an activity with the engine's
  retries inside it, so a duty holds one application and one verification at most (in
  `tests/transitions.rs`, `every_order_of_events_holds_the_rules`).
- The results: `result` once the reply wrote it, and the item `reply` of `open` while a fixed
  result waits for its reply
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`,
  `a_pending_reply_and_a_spent_one_are_each_read_in_as_what_they_are`).
- The evidence: the `evidence` of each entry of `actions`, with its copy under `files/`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`).

Carried, and so bound to their places: the paths the record names; a checkpoint holds each path
as the record names it, and a copy beside it, and moves no file to another place
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

Not carried: the target and the version stored beside it, the engine's history, a signature,
and, at this base, each attempt of an action as an entry of its own, which issue 30 brings; the
reader reads the directory with no server standing and both connection variables unset, and a
record or a manifest with a field of another name, such as `signed`, is refused
(`a_text_that_no_record_reads_out_as_is_refused`,
`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

### Checking a copy by hand

`sha256sum` checks `record.json` and each copy against the manifest, from the checkpoint's
directory, with `jq` to write its list; it prints `OK` for each file whose digest holds, and ends
above status 0 where one does not
(`the_documents_hand_check_passes_a_whole_set_and_fails_a_changed_copy`):

    jq -r '"\(.record.sha256)  record.json", (.files[] | "\(.sha256)  files/\(.copy)")' manifest.json | sha256sum -c

It checks the digests alone; `next` checks the set whole
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

### The next safe action

    factory-runtime next --from <dir> [--at <time>]

`next` checks the set, reads the record in, and refuses a record outside a safe pause with the
open item named: a record that keeps open anything but its timers and the awaited answer, the
resolution of an unassigned duty's address among them, or
holds an action that reads `open`
(`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`). Of what the transfer
brings, the laying of the new holder's instruction under the raised version is such an item,
from the transfer or the handoff until that instruction stands: `next` refuses it with `lay`,
the name and the file named. A transfer opens nothing else, and a refused one adds no version and
no entry of its own, though the deadlines its task reaches still change the record ahead of it;
behind the laying a duty that changed hands is at a safe pause, and `next` prints the
awaited answer in the name of the holder that stands under the version that stands, with both
deadlines as the record reckons them, the duty's deadline handing it to the successor from
whoever holds it under the next version
(`a_duty_behind_a_transfer_prints_the_answer_under_the_holder_and_version_that_stand`). It
holds no timer: it
takes each deadline that is due at `--at` as the workflow takes a timer whose due moment its
task's time has reached. `--at` is a time of the record's form, `YYYY-MM-DDTHH:MM:SS.mmmZ`, and
the present moment where none is given, read behind the check of the set, so a deadline that
falls due during the check counts (`the_present_moment_is_read_behind_the_check_of_the_set`).
A moment ahead of the last one the record shows it reached is refused in one line that names
both, since `next` answers from the record as it stands and not as it stood earlier
(`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`). That moment
is the latest of `accepted_at`, each version's, instruction's and answer's `at`, and each
action's `started_at` and `ended_at`, and the duty's deadline where a held assignment's `open`
holds no duty's timer: a task read that deadline, which raises no version where the successor
holds the duty, and `next` then prints the successor's answer under the version that stands. A
timer that stands counts for nothing, and a moment the record does not state, such as a
reply's end, bounds nothing
(`a_duty_behind_a_transfer_prints_the_answer_under_the_holder_and_version_that_stand`). It
prints:

- one line `next: ` with the next safe action: `answer` with the holder's name and the
  authority version; `lay` with the successor's name, the instruction's file and the authority
  version the handoff takes, where the
  duty's deadline is due; `reply` with the result's path and the failed stage, where the
  request's deadline is due
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`); or `none`
  with the result's path, for a closed duty
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`);
- one line `revision: ` with the target's revision, or `none read`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`);
- one line `open: ` for each item the record keeps open, in the order the workflow starts them
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).

`none` speaks of the read-out, which is what a checkpoint holds, and never of the disk: where a
closed duty's reply spent its attempts, the read-out holds no `result`, and the line says so
also where a file stands at the result's path, since the writer publishes ahead of the
acknowledgement that failed; the operator reads the result's path
(`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`).

`next` ends at status 0 where it printed, at status 1 with one line on the error stream and
nothing on the output where it refuses, and at status 2 with the usage
(`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`,
`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`). It calls no
connection and changes no file
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`), and starts no
runtime: its usage error keeps status 2 under any setting of the runtime's threads
(`next_starts_no_runtime`).

## A safe pause

In this section a case named by its function stands in `tests/checkpoint.rs`, and the case
`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application` stands in
`tests/stack/export.rs` and runs on the stack of `./check.sh`.

### The predicate

A record is at a safe pause where what it keeps open names its timers and the awaited answer and
nothing else, no laying, application, verification or reply, and no entry of `actions` reads
`open` (`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`, for a laying and
an application, by `next`;
`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`, for a
laying, an application, a verification and a reply, by the export's function). The export and
`next` judge a record by this one predicate, `record::safe_pause`, and never by `state` alone: a
duty that the request's deadline closed over its application reads `closed` and keeps that
entry `open`, and both refuse it with the entry named
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`;
`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`, by `next`). At this
base two states pass it:

- an instruction stands and its answer is awaited, with the duty's deadline due or not
  (`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, ahead
  of the handoff; `an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`,
  behind it, by `next`);
- the duty is closed, its reply has ended and no entry reads `open`
  (`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`).

An export in the middle of an action is refused: the set would name the action as open with its
effect unread, and no reader could state a safe next action from it, since the record cannot
tell an action still to start from one that runs (no case shows the reason; the refusal
follows). While the application runs, `export` ends at status 1, names the application and
leaves nothing at its directory
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`;
`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`, by the
export's function). It
neither waits for a pause nor holds the duty at one: the caller's second call is the retry, and
the duty goes on as it would with no export (none of the cases shows the retry).

### The export

    factory-runtime export --request <id> --to <dir>

`export` writes the checkpoint of the duty of the request `<id>` at `<dir>`, in the layout that
`next` checks, and refuses a `<dir>` that stands, whatever it is, and leaves it as it is
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`; in `tests/command.rs`,
`an_export_to_a_directory_that_stands_is_refused_ahead_of_any_connection`, with no server).
Ahead of its first look at the path it refuses a `<dir>` spelled with a trailing `/` or `/.`,
which ends in no name it can create, at status 1 with one line
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`, by `checkpoint::staging`,
for a trailing `/` over a link to nothing and a trailing `/.`; no case runs the command on it).
It resolves a relative `<dir>` against the working directory once, at its start, and derives every
later path from that, so its error lines name the resolved path (in `src/checkpoint.rs`,
`a_destination_is_resolved_against_the_working_directory`).
The path is the caller's to choose outside the duty's own trees: an export to the duty's result
path, or below its `assignments` or `runs` trees, stands in the duty's way, and the export does
not refuse it (no case shows it). It
takes the record by the query that `record` uses, within the same call timeout of 15 seconds
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, with
the duty's worker stopped), and `record.json` is that read-out byte for byte
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`). In a
staging directory beside `<dir>`, `.<name>.export-<pid>-<nanoseconds>-<n>`, with `<name>` cut to
its first bytes where the whole would pass the 255 bytes of a file name
(`an_export_to_a_name_of_255_bytes_holds`;
`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`, for its directory and
the start of its name; no case shows the rest of the name), which it creates and
which it refuses where that name stands
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`), it writes `record.json`,
then under `files/` a copy of each file the record names, named by its place in the manifest's
list from 1, a hyphen and the path's file name, and then the manifest; it checks the set as
`next` does, and refuses a copy that does not hold
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`), takes
the record a second time, and renames the staging directory to `<dir>`
(`an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one`), by a rename that replaces
nothing: an entry that stands at `<dir>` at the rename, an empty directory among them, ends the
export with `<dir>` named, and the entry stays as it was (in `src/checkpoint.rs`,
`the_rename_replaces_no_empty_directory`); where the file system refuses the rename's flag, the
export ends with that error named and renames nothing (no case shows it). The cases, and the
export, need a file system that takes a rename which replaces nothing; on one that does not, the
export ends at status 1 with its error, as `Invalid argument (os error 22)`. Each copy takes its file's
access bits and, where the caller may give it, its group, by the function `record --out` gives its
file by; a group it cannot give has no more access than others, and the users of the file's own
group are others to the copy then; no ACL is carried (`a_copy_takes_its_file_s_access_bits`; in `src/checkpoint.rs`,
`a_copy_gives_another_group_no_more_than_others`, by hand, since no run here makes a directory of a
second group). Where a file carries an extended access ACL, its group bits are the ACL's mask,
and its copy's group has no more access than others, as has the group of the file `record --out`
writes in place of such a file (`a_copy_of_a_file_with_an_acl_gives_its_group_no_more_than_others`,
passed over where the file system takes no ACL, and by hand in `src/checkpoint.rs`). Where the
directory above a copy holds a default ACL, the copy holds none of it: the entries it took from
that ACL are taken off ahead of its bits, which would be their mask
(`a_copy_under_a_default_acl_holds_no_entry_of_it`, passed over where the file system takes no
ACL); the file `record --out` writes in place of another takes its bits by the same function (no
case shows it there). On a file
system that keeps no access bits, the mount's mask decides a copy's bits
where it takes the change, and the export reads no bits back; where it refuses the change, the
export ends with its error (no case shows either). `record.json`
and the manifest take the caller's umask, as a new file of `record --out` does, and where the
directory above holds a default ACL, that ACL decides in the umask's place
(`a_copy_under_a_default_acl_holds_no_entry_of_it` shows `record.json` holding such an ACL's
entries; no case shows the umask).

The export syncs each file as it writes it, `files/` and the staging directory ahead of the
manifest, the staging directory again ahead of the rename, and the directory of `<dir>`, which
it opens ahead of the rename, behind it, each by the runtime's one sync helper. In
`src/checkpoint.rs`, `the_export_syncs_its_copies_then_its_directories_then_the_manifest_then_its_name`
holds that order over the recorder that stands in for the sync, each file synced through the
handle that wrote it, and `a_sync_that_fails_ahead_of_the_rename_leaves_nothing` fails the
staging directory's second sync: the export ends with that sync's line, tries no later sync, and
leaves nothing at `<dir>` and no staging directory; the recorder shows calls, not a disk. An
export stopped behind its copies has written `record.json` and every
copy and no manifest (`an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one`).

`export` ends at status 0 with one line that names `<dir>`
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`). It
ends at status 1 with one line on the error stream where `<dir>` stands (in `tests/command.rs`,
`an_export_to_a_directory_that_stands_is_refused_ahead_of_any_connection`), and with one line
where the record is outside a safe pause, where the server knows no update of that id, and
where no worker answers the query within the call timeout, as `record` does
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, whose
log holds both streams). The line of a record outside a safe pause shows each control character
of the open item's path escaped, as `next` shows it
(`an_export_s_refusal_outside_a_safe_pause_is_one_line`, by the export's function). The
export's function refuses, with the line the command prints, a staging name that stands
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`), a file the record names
that is missing or does not read, two read-outs that differ, and a second read that fails
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`); the
command ends at status 1 on each
(no case runs the command on these). It ends at status 2 with the usage for other arguments (in
`tests/command.rs`, `an_unknown_subcommand_prints_the_usage_and_ends_at_status_2`).

### One moment, whole or absent

A set is the record at one moment, the moment of its read-out, and no promise about the next:
the duty goes on behind the export, and a later export of it holds a later moment
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`). The
export reads the record twice, ahead of its copies and behind its manifest, and refuses the set
where the two read-outs differ byte for byte, also at an equal length, or where the second read
fails, so its record is one read-out
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`); the
second read comes behind its check of the set as well (the same case, where a copy that does
not hold is refused with no second read-out to take). The
second read locks nothing: nothing holds the duty or a file between the two reads, and a file
that changes between them while the record does not is copied as the export read it (none of
the cases shows such a change). The copies are the bytes as the export read them, each under its
length and digest in the manifest, and each equals its file where nothing changed it
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`,
`an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one`).

Behind every refusal and every failed step ahead of the rename nothing new stands at `<dir>`,
and the staging
directory the export created is removed
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`); where
the removal fails, the line names the staging directory as well
(`a_staging_directory_that_does_not_go_is_named_in_the_line`, passed over where a directory's
mode does not hold its entries, as for root). Two steps
fail behind the rename. One is the sync of `<dir>`'s directory, where the line says that the set
stands whole at `<dir>` and its name is not shown durable, and the export touches the staging
name it gave up no more (in `src/checkpoint.rs`,
`a_sync_that_fails_behind_the_rename_leaves_the_set_whole`, which fails that sync by the
recorder, reads the set at `<dir>` whole by `check`, and finds a directory it laid at the
staging name behind the rename still standing at the end; and
`only_a_failure_ahead_of_the_rename_removes_the_staging_directory`). The other is the write of
the success line, as to a pipe whose reader has closed: the export ends at status 1 with a line
that says the set stands whole at `<dir>` and its line could not be written, with the write's
error, and removes nothing (`a_success_line_that_cannot_be_written_says_the_set_stands`, and the
export's stack case). An
export stopped ahead of the creation of its staging directory leaves nothing (none of the cases
stops one there; the refusals show the steps ahead of it leave nothing). One stopped behind it
and ahead of its rename leaves no `<dir>` and its staging directory, which no command reads
unless a caller names it, and which holds up no later export: a second export passes beside it
(`an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one`). One stopped behind its rename
leaves a whole set (`an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one`). The
operator removes a staging directory left by a stopped export (no case shows it).

The export reads a record and copies files: it changes nothing in the duty it read, sends no
signal and no update, and grants no use of the runtime
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, where
the duty completes behind two exports and a refused one).
