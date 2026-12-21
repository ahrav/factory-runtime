# Migration

A checkpoint is a directory of plain files that holds one duty's record; `next` checks it and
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
  once and at or behind that deadline, in the first task at or behind it that found the duty
  held, so that no entry of a later millisecond than the deadline's stands ahead of it
  (`a_handoff_stands_behind_no_task_that_read_the_duty_deadline_ahead_of_it`),
  each at no moment ahead of the one before and none behind
  the request's deadline. The holder is the last version's. The first version states no
  `installed_at`; a later one states it where its install returned, at or behind its own step,
  none behind the request's deadline, and at or ahead of the next version's step (issue 29)
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`).
- `instructions`: each stands under a version that its name held at the instruction's moment,
  at or behind the step that took that version, and behind the return of its install where it is
  a later one, and at or ahead of the next one's, so a
  successor's instruction ahead of the transfer or the deadline that gave it the duty, or ahead
  of its install's return, is refused; and its `file` is the request's instruction for its name
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`).
- `answers`: each counted answer is in the name of a version that stood at its moment, behind
  the return of that version's install where it is a later one, naming that version or none
  where it is the first its name holds, and none behind the request's deadline; a later counted
  answer stands under a later version than the one before, since only a further version gives
  the stage back to the assignment; and the duty's deadline's handoff stands ahead of each one
  behind that deadline's millisecond, which can hold an answer ahead of the deadline, and ahead
  of one that no transfer between them gave back to the assignment
  (`a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`,
  `an_answer_and_its_reset_inside_the_duty_deadlines_millisecond_read_in`).
- `actions`: each entry's `number` is its place; each later version has one install, at its
  step and in its holder's name; an application stands where an answer counted, at that
  answer's moment and in its name, and each counted answer has one of its own, under the version
  it counted under, so a duty closed over an application names it
  (`each_counted_answer_has_an_application_of_its_own`); a
  verification stands behind a passed application alone, at its end, and each passed
  application has one of its own, under its version and in its name
  (`each_passed_application_has_a_verification_of_its_own`); the entries stand in the order they
  opened; each action stands under a version that
  stood at its start, in that version's
  holder's name, the application under the version the answer counted under and its
  verification under the same, and a counted answer stands against a version by the deadline as
  the rule of `answers` above holds it
  (`an_answer_and_its_actions_hold_one_line_of_versions_where_two_stand_at_a_moment`,
  `a_count_below_the_handoffs_version_and_an_unknown_verification_read_in`); an open
  action names no evidence and no revision and stands under the present version; one that reads
  `unknown` names neither and ended at the next version's step; one the record read ended ahead
  of that step; a completed one names its evidence, and an install completed exactly where its
  version states its return, at that entry's end; a verification is never `refused`; an entry
  that closed the duty (a refused install, a refused or failed application, a completed or
  failed verification) is its last; and a held
  duty's open application or verification is its last of that kind; a revision stands on a
  verification beside its evidence alone;
  and each action states an end moment exactly where its outcome is an end, at or behind its
  start and none behind the request's deadline. A moment of that deadline's own millisecond
  reads in, since the form cannot tell it from one just ahead of a deadline inside that
  millisecond (`a_history_inside_the_deadlines_millisecond_reads_back_in`). A duty that the
  request's deadline closed over an open application or an open verification reads in
  (`a_records_actions_are_held_to_the_counted_answer_and_to_each_other`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`). A transfer
  during an application ends its entry `unknown` and gives the stage back to the assignment, and
  an install or an application that the target refused closes the duty at its stage; each reads
  in as its history writes it
  (`each_kind_of_issue_29s_entries_reads_in_as_its_history_writes_it`).
- `open`: an open assignment keeps the duty's timer exactly until a task has read the duty's
  deadline, which leaves the duty with the successor or a later holder: the timer stands beside
  no version by the deadline and no entry behind the deadline, and it is gone only beside a
  version by the deadline, where the successor held the duty at the deadline, or behind a
  counted answer whose stage a later version gave back to the assignment at or behind that
  deadline, since that version's task reads the deadline over the stage with no handoff
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `a_counted_answer_excuses_a_missing_duty_timer_only_where_its_stage_ran_to_the_deadline`).

The walk holds the comparison at every record the transitions reach, a duty that a transfer
gave to another name among them (in `tests/transitions.rs`,
`every_order_of_events_holds_the_rules`). Beyond these rules the read-in holds no entry to the
history that wrote it: four known kinds of text that no history of the record writes read in,
a counted answer that states a `reason`, a refused
answer that the record would have counted at its moment, an instruction listed twice under one
version, and an instruction whose laying ended behind the counted answer
(`the_read_in_takes_four_kinds_of_text_that_no_history_writes`). Each stands at a safe pause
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
  retries inside it, so a duty holds one application and one verification at most under each
  version, and one install of each later version (in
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
resolution of an unassigned duty's address and an install among them, or
holds an action that reads `open`, or `unknown`: the parent's D4 passes an `unknown` end only
behind a later read of its effect, and no such read stands at this base, so the rule opens for
such an end when issue 30's read lands
(`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`,
`a_moving_duty_and_an_unknown_end_print_what_the_record_keeps_open`). Of what the transfer
brings, the install of the raised version and then the laying of the new holder's instruction
under it are such items, from the transfer or the handoff until that instruction stands: `next`
refuses the first with `install` and its directory named, and the second with `lay`, the name
and the file named. A transfer during an application leaves that application's entry `unknown`,
and `next` refuses the record with that entry named. A transfer opens nothing else, and a
refused one adds no version and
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
  authority version; `install` with the name the handoff gives the duty to, the install's
  directory and the authority version the handoff takes, where the duty's deadline is due,
  since the successor's install comes ahead of
  its laying (issue 29); `lay` with the name, the instruction's file and the authority version,
  where a due deadline leaves a laying first, which at this base no deadline does; `reply` with
  the result's path and the failed stage, where the
  request's deadline is due
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`); or `none`
  with the result's path, for a closed duty
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`). A duty that
  moves to a version whose install spent its attempts keeps nothing but its timers open; no line
  states it, and `next` refuses it, naming the version, until a due deadline changes it
  (`a_moving_duty_and_an_unknown_end_print_what_the_record_keeps_open`);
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
