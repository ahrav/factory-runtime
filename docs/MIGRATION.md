# Migration

A checkpoint is a directory of plain files that holds one duty's record; `export` writes it at a
safe pause, `next` checks it and reads it with no engine, and `resume` starts its duty on another
installation, a Temporal server with its databases and the workers on it. This document grows by one section with each change of the
checkpoint's milestone (M3). Each sentence names the case that shows it; a case named by its
function stands in `tests/checkpoint.rs` unless another file is named, and one named with
`resume::` ahead of it in `tests/checkpoint/resume.rs`.

## What a checkpoint carries and what it does not carry

### The layout

A checkpoint is one directory that holds two entries, `record.json` and `manifest.json`, and
`files/` as a third where its record names a file
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`):

- `record.json`: the duty's record as `record` writes it, byte for byte, one JSON object of
  `version` 0 whose fields the README's section "The record" lists.
- `files/`: a copy of each file the record names, each path once, at the place where the record
  names it first (`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`): the
  file of each entry of `instructions` that reads `laid`, then the evidence of each entry of
  `actions` that states one; a `failed` entry's file has no copy: the record saw no file laid by
  the task that listed the entry, and what stands at that path can be another's, nothing, or what
  an attempt of such a laying, in flight there, wrote later
  (`a_duty_behind_a_failed_laying_exports_with_no_copy_of_the_file_it_did_not_lay`). The request's
  file and the result's have no copy, since `record.json` holds the request's text and the
  result. A checkpoint whose record names no file needs no `files/`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`), and what else
  stands in `files/` is not read.
- `manifest.json`: one JSON object with the fields `version`, `record` and `files` and no
  other, of `version` 0. `record` holds the `bytes` and the `sha256` of `record.json`; `files`
  holds one entry for each copy, in the order in which the record names the paths, with `path`
  (as the record names it), `copy` (one file name under `files/`, with no separator; each entry
  names a copy of its own), `bytes` (a number) and `sha256` (64 lower-case hex digits). A field
  of an entry is refused by its place, as ``field `files[2].bytes` ``, and a digest in another
  form by its field (`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

A `<dir>` at which no directory stands, that is no directory or that holds no `manifest.json` is
refused in one line that names it as given and says that it is no checkpoint and where `export`
writes one (`a_refusal_is_one_line_with_each_control_character_escaped`).
A set is whole where, checked in this order, the manifest reads, `record.json` has the length
and the digest the manifest states and reads in as a record, the paths the record names are the
manifest's paths, once each and in the record's order, and each copy has its entry's length and
digest; else it is refused in one line that names the first file that fails, and where the
paths differ the first entry that differs and, for a path given twice, the entry that gives it
already
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`), with each control
character of a path or of a file's text escaped
(`a_refusal_is_one_line_with_each_control_character_escaped`). Each entry is a plain file: a
link, a named pipe, a device, a socket or a directory is refused by name ahead of its open
(`an_entry_that_is_no_plain_file_is_refused_by_name_ahead_of_its_open`); a `files` that is a link
or no directory is refused by name ahead of the first copy
(`a_set_whose_files_directory_is_a_link_is_refused_with_it_named`); and the length of
`record.json` and of each copy is compared with the manifest's ahead of its read
(`a_record_longer_than_the_manifest_states_is_refused_by_its_length_ahead_of_its_read`);
`manifest.json` states no length of its own and is read whole. The record names each file once
by its path as text, and a record that names one file under two spellings, such as `a//b` and
`a/b`, is refused with both named: spellings that compare equal as paths, component by
component; it resolves no `..` and no link, since the reader does not see the host that wrote the
record
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

A text reads in as a record only where the record it builds reads out equal to that text byte
for byte (`a_text_that_no_record_reads_out_as_is_refused`). A read-out that leaves entries out
under its cap, which its member `left_out` states, is refused by that member ahead of any other,
since a checkpoint needs the whole record. `export` of such a record ends with those words, and
`next` and `resume` refuse with them a set that holds one, `resume` ahead of any connection and
with nothing started
(`the_read_in_refuses_a_read_out_that_leaves_entries_out` of `tests/read_out.rs`;
`resume::a_resume_refuses_by_the_callers_files_ahead_of_any_connection`, by `resume`; no case runs
`export` or `next` over one). Beside that comparison the read-in
holds each entry to the others, and refuses a text by the field where one does not hold:

- `versions`: the first is the one of the request's pair at the acceptance or, for a request
  that names no pair, the one its address resolved to, at or behind the acceptance, with a
  `successor` beside it under the pair's rules; each later one takes the next number, by a
  transfer to another name than the holder before, one that a transfer takes (an id of at most
  200 bytes), or by the duty's deadline to the successor,
  once and at or behind that deadline, in the first task at or behind it that found the duty
  held, so that no entry of a later millisecond than the deadline's stands ahead of it, but for
  those of the time in which the version a resume raised waited for its install's return
  (that version's cause is `resume`, `deadline` or `close`, by the rule of `actions` below;
  `a_handoff_stands_behind_no_task_that_read_the_duty_deadline_ahead_of_it`,
  `resume::the_duty_deadlines_handoff_waits_for_the_return_of_an_install_behind_the_resume`), and no transfer
  ahead of it in the line of versions stands at a later millisecond, though it ties the
  handoff's (`a_claimed_handoff_stands_behind_no_transfer_behind_the_duty_deadlines_millisecond`),
  each at no moment ahead of the one before and none behind
  the request's deadline; a version by the cause `resume` keeps the holder of the one before it,
  and a version by any other cause never does (`resume::the_read_in_holds_what_a_resume_writes`);
  last, the close may take the next number with no holder, at the
  moment the duty ended (issue 30), and no version follows it
  (`each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`). The holder is the last
  version's, none under the close's. The first version states no
  `installed_at`; a later one states it where its install returned, at or behind its own step,
  none behind the request's deadline but the close's or, with the close at that same moment, that
  of the version a resume raised, and at or ahead of the next version's
  step (issue 29)
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`).
- `state`: `closing` stands exactly where the close's version stands and the duty is not
  `closed` (`each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`).
- `instructions`: each laying's entry stands under a version that its name held at the
  instruction's moment,
  at or behind the step that took that version, and behind the return of its install where it is
  a later one, and at or ahead of the next one's, so a
  successor's instruction ahead of the transfer or the deadline that gave it the duty, or ahead
  of its install's return, is refused; and its `file` is the request's instruction for its name
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`). An entry with
  neither `to` nor `file` is a resolution's: it reads `failed`, under version 1 of a request
  with no pair whose read-out holds no `versions`. A `failed` entry holds a `reason` of at most
  1,024 bytes, and a `laid` one holds none
  (`a_failed_entry_reads_in_as_a_history_writes_it_and_each_other_form_is_refused`). The read-in
  refuses a failed entry with no reason or with a longer one, a laid one with a reason, and a
  resolution's beside a holder, under another version or as `laid`. It holds neither the count
  of a laying's or a resolution's failed entries nor their place against what the record keeps
  open: a resolution's failed entry twice on a closed record, or on a duty still unassigned with
  its resolution open, a failed entry for the laying that `open` names, and one laying's failed
  entry twice each read in, and no history writes them (no case shows these).
- `answers`: no answer is in a name of more than 200 bytes, which the record keeps with no name
  (in `tests/transitions.rs`,
  `an_answer_in_a_longer_name_than_a_holders_is_in_nobodys_name`); no more than the last 3 refused
  answers of one group are listed, an entry's group being its name's own where a version that names
  it stands at an earlier millisecond than the entry, or is the first of the request's pair, and
  else the one of all others, as the record's own step tells it
  (`a_fourth_listed_refused_answer_of_a_group_is_refused`,
  `counts_of_refused_answers_read_in_as_the_record_kept_them`,
  `an_answer_in_the_millisecond_of_its_names_version_reads_in`); each counted answer is in the
  name of a version that stood at its moment, behind
  the return of that version's install where it is a later one, naming that version or none
  where it is the first its name holds, and none behind the request's deadline; a later counted
  answer stands under a later version than the one before, since only a further version gives
  the stage back to the assignment; and the duty's deadline's handoff stands ahead of each one
  behind that deadline's millisecond, which can hold an answer ahead of the deadline, and at
  it where the duty's deadline is 0 seconds, the acceptance itself
  (`a_duty_of_zero_seconds_holds_no_count_ahead_of_its_handoff`), and ahead
  of one that no transfer between them gave back to the assignment
  (`a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`,
  `an_answer_and_its_reset_inside_the_duty_deadlines_millisecond_read_in`).
- `refused`: each count stands once and beside the last 3 refused answers of its group, and a group
  with no count holds as many as it lists
  (`a_fourth_listed_refused_answer_of_a_group_is_refused`).
- `actions`: each entry's `number` is its place, and one entry is open at a time, so each opens
  at or behind the end of the one before (`each_counted_answer_has_an_application_of_its_own`);
  each action stands under a version that stood at its start, in that version's holder's name,
  in none under the close's. Each later version has its install at its step, but for one that the
  task which took it ended or closed by a cancel request, and a retry at
  the end of an install of unknown end, or, behind a failed one, in the first task at or behind
  its due moment, 1 second behind the first failed end of an install under the version and 2
  seconds behind the second (issue 135), so that no entry of a later millisecond than the due
  moment's stands ahead of it
  (`a_retry_behind_a_failed_install_stands_at_its_due_moment_and_its_wait_is_no_safe_pause`),
  three under a version at most and one
  under the close's (issue 30's D5); a version's `installed_at` is the end of its one
  completed install
  (`an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit`,
  `each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`). An application stands
  under the answer that counted under its version, in that answer's name, as the version's
  first at that answer's moment or behind a read that found the change absent; an answer whose
  task gave the stage back ahead of the driver's step has none
  (`each_counted_answer_has_an_application_of_its_own`,
  `an_answer_and_its_actions_hold_one_line_of_versions_where_two_stand_at_a_moment`). A
  further application behind one of failed or unknown end stands only where a read found the
  change absent on it and, behind one of unknown end, a later version's install fences it, and
  a version takes three applications at most
  (`each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`). One application is no
  attempt and stands under no answer: the one a resume enters for the installation that the duty
  left, `unknown` for the reason `the installation that the duty left may have run it`, which
  ends at its own start, the resumed workflow's, and is followed by the install of the next
  version, which that workflow's first task took by the cause `resume`, `deadline` or `close`;
  a text that marks an application so ahead of a version by another cause, and that the rules of
  `versions` take, is refused at this field
  (`a_resumes_mark_ahead_of_a_transfers_version_is_refused` of `tests/transitions.rs`).
  That start is no task's, so no rule on the deadlines reads it. A read behind it that
  found the change present, with no answer counted, lets an application start all the same,
  which finds the change standing (`resume::the_read_in_holds_what_a_resume_writes`,
  `resume::each_record_a_resume_builds_is_the_one_written_by_hand`,
  `resume::a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody`). A read stands behind an
  application, at the end of the entry before it, and the close's behind its install's return;
  a read behind a failed read that its version counts, and an application behind a read that
  found the change absent, each stand at the end of the entry before them where that end
  stands behind their due moment, and else in the first task at or behind that moment, which
  the latest failed end of their kind under the version gives as an install's is given, an
  application's from the failed application's end and not from the read behind it
  (`a_read_and_an_application_behind_a_failed_one_stand_at_their_due_moments`);
  an application that ended by its runner's report, or with none, is read at its end; a version
  takes three reads behind the latest application at most; and a verification that a transfer
  leaves open reads again under the next version once its install returned
  (`each_passed_application_has_a_verification_of_its_own`). A counted answer stands against a
  version by the deadline as the rule of `answers` above holds it
  (`a_count_below_the_handoffs_version_and_an_unknown_verification_read_in`). An open action
  names no evidence, no revision and no finding, and stands last, under the present version;
  one that reads `unknown` names neither evidence nor revision and states its `reason`: the duty
  moved while it was open, at the next version's step, the duty ended while it was open, at the
  close's step or, where no application started, as the assignment failed, or its runner's
  (`a_count_below_the_handoffs_version_and_an_unknown_verification_read_in`); one the record read
  ended ahead of the next version's step; a completed one names its evidence, and evidence that
  is no absolute path is refused in every action
  (`resume::a_set_whose_action_names_a_relative_evidence_path_is_refused_at_that_evidence`);
  a verification is
  never `refused`; a read's `found` states `present` on a pass and `absent` on a failure beside
  its evidence, and an application's is the last that a read behind it stated; a refusal at the
  target under a running version is followed by the close's entries alone, and the close's
  last end fixes the result; a revision stands on a read beside its evidence alone; and each
  action states an end moment exactly where its outcome is an end, at or behind its start and
  none behind the request's deadline but with the duty's end, under the close's version or on an
  install of the version a resume raised, whose end that deadline waits for
  (`resume::the_request_deadlines_close_waits_for_the_end_of_the_install_behind_the_resume`). A
  stage that runs keeps an entry open, or waits for its next attempt behind a failed one, with
  that attempt's timer in `open`
  (`a_read_and_an_application_behind_a_failed_one_stand_at_their_due_moments`): the application
  an application or a read, the
  verification a read or a later version's install, which may spend its attempts and leave the
  duty moving, and the close its own; a closed duty keeps none, since the duty's end ends each
  open entry `unknown`
  (`a_records_actions_are_held_to_the_counted_answer_and_to_each_other`). A moment of that
  deadline's own millisecond reads in, since the form cannot tell it from one just ahead of a
  deadline inside that millisecond
  (`a_history_inside_the_deadlines_millisecond_reads_back_in`). The writer's `fail` takes the
  stage first: where no application started under an open assignment, `stage == Assignment`
  wins over an entry open at the request's deadline, so a transfer before any application that
  leaves its install open through the request's deadline ends that install `unknown` and fails
  the assignment, with no close; at any other stage a duty that the request's deadline came over
  is `closing` and reads in, and so does its close, where an entry was open, where an install,
  an application or a read ended `unknown` with no read behind it that stated the change present
  or absent, or where an application ended `unknown` that no later version's install fences,
  which requires the close even behind a read that stated the change absent
  (`a_records_actions_are_held_to_the_counted_answer_and_to_each_other`,
  `each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`). A transfer during an
  application ends its entry `unknown` and gives the stage back to the assignment, and an
  install or an application that the target refused fails the duty at its stage; each reads in
  as its history writes it (`each_kind_of_issue_29s_entries_reads_in_as_its_history_writes_it`).
- `open`: an open assignment keeps the duty's timer exactly until a task has read the duty's
  deadline, which leaves the duty with the successor or a later holder: the timer stands beside
  no version by the deadline and no entry behind the deadline, but for a duty whose version a
  resume raised and whose install has not returned, which reads no deadline, and it is gone only
  beside a
  version by the deadline, where the successor held the duty at the deadline, or behind a
  counted answer whose stage a later version gave back to the assignment at or behind that
  deadline, since that version's task reads the deadline over the stage with no handoff
  (`a_text_that_no_record_reads_out_as_is_refused`,
  `a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds`,
  `a_counted_answer_excuses_a_missing_duty_timer_only_where_its_stage_ran_to_the_deadline`). The
  `reason` of an open laying is of at most 1,024 bytes
  (`a_failed_entry_reads_in_as_a_history_writes_it_and_each_other_form_is_refused`).

The walk holds the comparison at every record the transitions reach, a duty that a transfer
gave to another name among them (in `tests/transitions.rs`,
`every_order_of_events_holds_the_rules`). Beyond these rules the read-in holds no entry to the
history that wrote it: four known kinds of text that no history of the record writes read in,
a counted answer that states a `reason`, a refused
answer that the record would have counted at its moment, an instruction listed twice under one
version, and an instruction whose laying ended behind the counted answer
(`the_read_in_takes_four_kinds_of_text_that_no_history_writes`), and a reading of the rules for
the merged record found further kinds of such text that read in, which issue 119 lists. A set
whose third spent install reads `refused` is a further one: the writer ends a duty at a refused
install, and `resume` takes the set while what the resumed duty then writes does not read in,
until the read-in runs the record's writer over the tasks that a set states (issue 193; no case
shows it). Each
stands at a safe pause
and makes `next` print the lines it prints for the text it was edited from, and what holds a
record against such an edit is the manifest's digest
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`). Every moment reads
back to the millisecond, the one form the record writes, so a moment that the workflow held
finer reads in up to one millisecond earlier, and so does each deadline counted from
`accepted_at` and the due moment of a next attempt's timer, counted from an entry's end; this
is not repaired, since the form states no finer moment (in
`tests/read_out.rs`, `a_moment_reads_as_rfc_3339_in_utc_to_the_millisecond`). The digest is
SHA-256 (`the_digest_is_nists_for_abc_and_sha256sums_for_a_long_file`).

A checkpoint written ahead of the wait between two attempts (issue 135), whose record holds a
retry, is not read in by a build with the wait. That build started a retry behind a failed
install or read at the failed end, and one behind a failed application at the end of the read
that found the change absent; the read-in holds each to its due moment and takes no second
form, so it refuses the record with one line that names `actions`
(`a_checkpoint_written_ahead_of_the_wait_whose_record_holds_a_retry_is_refused`). An
application's retry reads in where the read behind it ended at or behind the due moment
(`a_read_and_an_application_behind_a_failed_one_stand_at_their_due_moments`). No
released build wrote a checkpoint.

A checkpoint written ahead of the `outcome` of an instruction's entry (issue 154), whose record
holds an instruction, is not read in by a build with it. That build wrote each entry of
`instructions` with `to`, `version`, `file` and `at` alone; the read-in takes no second form, so
`next` and `resume` refuse the record with one line that reads ``field `instructions`: missing field
`outcome` `` and the place in the list
(`a_checkpoint_whose_instruction_states_no_outcome_is_refused`;
`resume::a_resume_refuses_by_the_callers_files_ahead_of_any_connection`, by `resume`, ahead of any
connection and with nothing started), and `export` refuses in the same
words a read-out that a worker of that build gives (no case shows the export). The way on is to
export again once the command and the worker run this build, while the installation that holds the
duty still answers: where it is lost, no build with the `outcome` resumes the duty from that set.
No released build wrote a checkpoint.

A checkpoint written ahead of the bound of an answer's name (issue 182), whose record holds an
answer in a name of more than 200 bytes, is not read in by a build with it: `next` and `resume`
refuse the record with one line that names `answers`, and `export` refuses so a read-out that a
worker of that build gives (no case shows any of the three commands; the read-in's refusal is
shown in
`tests/transitions.rs`, `an_answer_in_a_longer_name_than_a_holders_is_in_nobodys_name`). The way on
is to export again once the command and the worker run this build, where the duty's history replays
on it and the duty stands at a safe pause. That needs the installation that wrote the set: where it
is lost, no build with the bound resumes the duty from that set. No released build wrote a
checkpoint.

A checkpoint written ahead of the counts of refused answers (issue 233), whose record lists more
than 3 refused answers of one group, is not read in by a build with them: `next` and `resume` refuse
the record at status 1 with one line that names `answers` and says to export the update again under
this build, and `export` refuses so a read-out that a worker of that build gives, with nothing
written (`a_fourth_listed_refused_answer_of_a_group_is_refused`, by `next` and by the export; no case
shows `resume`, which holds a set by the same check). A build ahead of the counts
refuses a set whose record states one, by the field `refused` that it does not know. The way on is
to export again under the build that reads the set. A set whose update is gone from the engine, or
stands at no safe pause again, or whose history does not replay on that build, as one that holds a
cancel request can ([REPLAY-BREAKS.md](REPLAY-BREAKS.md)), reads in, for `next` and for `resume`,
under the build that wrote it alone. No released build
wrote a checkpoint.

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
- The target's revision: `target_revision`, the one the latest read that stated one read; a
  duty that no read has stated one for holds none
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
- The retries: each install, application and read of the verifier is one entry of `actions`
  and at most one engine attempt, none where a later step of the same task ended the entry, as a
  further version does an install's, and none for the application that a resume enters; three of each kind under a version at most, a read counted behind the
  latest application, and one install and one read under the close's version (issue 30's D5;
  in `tests/transitions.rs`, `every_order_of_the_ends_behind_the_counted_answer_holds_the_rules`;
  `each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it`); behind a failed one the
  next of its kind waits, and `open` names its due moment as the timer `attempt` (issue 135;
  `a_retry_behind_a_failed_install_stands_at_its_due_moment_and_its_wait_is_no_safe_pause`).
- The results: `result` once the reply wrote it, with the effect a read stated of the target
  where the application or the verification failed, and the item `reply` of `open` while a
  fixed result waits for its reply
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`,
  `a_pending_reply_and_a_spent_one_are_each_read_in_as_what_they_are`).
- The answers: `answers`, each that counted and the last 3 refused ones of each group, and
  `refused`, how many were refused in each group above 3
  (`counts_of_refused_answers_read_in_as_the_record_kept_them`).
- The evidence: the `evidence` of each entry of `actions`, with its copy under `files/`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`).

Carried, and so bound to their places: the paths the record names; a checkpoint holds each path
as the record names it, and a copy beside it, and moves no file to another place
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

Not carried: the target and the version stored beside it, the engine's history and a
signature; the
reader reads the directory with no server standing and both connection variables unset, and a
record or a manifest with a field of another name, such as `signed`, is refused
(`a_text_that_no_record_reads_out_as_is_refused`,
`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`).

### Checking a copy by hand

`sha256sum` checks `record.json` and each copy against the manifest, from the checkpoint's
directory, with `jq` to write its list; it prints `OK` for each file whose digest holds, and ends
above status 0 where one does not and, with no file checked, where `jq` fails
(`the_documents_hand_check_passes_a_whole_set_and_fails_a_changed_copy`):

    list=$(jq -r '"\(.record.sha256)  record.json", (.files[] | "\(.sha256)  files/\(.copy)")' manifest.json) && printf '%s\n' "$list" | sha256sum --strict -c

It checks the digests alone; `next` checks the set whole
(`a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named`). It reads one name a
line: where a copy's name holds a line feed, it looks for a file of the name up to that line feed.
Where none stands there, as in a set the export wrote, it ends above status 0 though the set is
whole; where one stands with the stated digest, it can end at status 0 with the copy unchecked.
`next` takes such a name and checks the copy; the runtime's own files have none (no case shows it).

### The next safe action

    factory-runtime next --from <dir> [--at <time>] [--trees]

`next` checks the set, reads the record in, and refuses a record outside a safe pause with the
open item named: a duty that is `closing`, whose close is to fix the result, a record
that keeps open anything but its deadlines' timers and the awaited answer, the resolution of
an unassigned
duty's address, an install and a read among them, and the timer of a next attempt behind a
failed one, at any `--at`
(`a_retry_behind_a_failed_install_stands_at_its_due_moment_and_its_wait_is_no_safe_pause`), or
one that holds an action that reads `open`, or, while the duty is open, one that reads `unknown`
with something still owed on it. An attempt of unknown end holds a pause only while the duty is
open: a closed duty whose reply has ended keeps nothing open and owes nothing on an earlier
attempt, so `next` prints `none` for it and `export` writes it
(`a_completed_duty_over_an_install_attempt_of_unknown_end_prints_none`,
`a_failed_duty_over_an_application_of_unknown_end_is_read_and_exported`). For an open duty the
parent's D4 passes an `unknown` end
behind a later read of its effect, and the rule takes the writer's own test of that, the one by
which a duty that ends over the entry does not close (`Record::owed` in
`src/update/record.rs`): an entry of unknown end owes nothing where a later read stated the
change present or absent and, for an application, a later version's install fences it. So an open
duty's pause stays refused over an install, an application or a read of unknown end that no read
behind it stated, and over an application of unknown end that no later install fences
(`a_completed_duty_over_an_install_attempt_of_unknown_end_prints_none`, for an install, while that
duty is open). The refusal holds at every
moment, so its line says that no `--at` changes it and that the way on is a new record from the
installation once the open item has ended; where no installation stands, the set states no next
action (`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`, for the line). Of
what the transfer
brings, the install of the raised version and then the laying of the new holder's instruction
under it are such items, from the transfer or the handoff until that instruction stands: `next`
refuses the first with `install` and its directory named, and the second with `lay`, the name
and the file named. A transfer during an application leaves that application's entry
`unknown`, and behind the install's return the read of the target that it owes stays open, and
`next` refuses the record with `verify` named; once that read found the change absent the
record is at a safe pause, and `next` prints the awaited answer. A transfer opens nothing else,
and a refused one adds no version and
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
both and whose the moment is, `--at`'s or this host's clock's, since `next` answers from the
record as it stands and not as it stood earlier
(`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`). So `next` with
no `--at` refuses where this host's clock reads a moment earlier than that last one, and its line
names `--at` and the clock as the two ways on
(`the_present_moment_is_read_behind_the_check_of_the_set`). It compares the clock with nothing
else: a clock that reads earlier than the writing host's passes where it reads that last moment
or a later one. `next` then takes no deadline that is due by the writing host's clock and not by
this one: it states the action ahead of that deadline and prints its timer, with its due moment,
under `open:` (no case shows it). The last moment the record shows
is the latest of `accepted_at`, each version's, instruction's and answer's `at`, and each
action's `started_at` and `ended_at`, and the duty's deadline where a held assignment's `open`
holds no duty's timer: a task read that deadline, which raises no version where the successor
holds the duty, and `next` then prints the successor's answer under the version that stands. A
timer that stands counts for nothing, and a moment the record does not state, such as a
reply's end, bounds nothing
(`a_duty_behind_a_transfer_prints_the_answer_under_the_holder_and_version_that_stand`). It
prints:

- one line `request: ` with the request's id
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`);
- one line `next: ` with the next safe action: `answer` with the holder's name and the
  authority version, which the holder takes; `install` with the name the handoff gives the duty
  to, the install's directory and the authority version the handoff takes, where the duty's
  deadline is due, since the successor's install comes ahead of
  its laying (issue 29); `lay` with the name, the instruction's file and the authority version,
  where a due deadline leaves a laying first, which at this base no deadline does; `reply` with
  the result's path and the failed stage, where the
  request's deadline is due, each of the three a worker's task
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`); or `none`
  with how the duty ended, `completed` or `failed at <stage>` where the record holds a result, and
  the result's path, for a closed duty, which nobody takes
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`). A duty that
  moves to a version whose installs are spent and each failed, and none of whose earlier entries
  owes anything, is at a safe pause and has no action to
  take: the line reads `moving to` with the holder's name and that version, the failed installs
  by their numbers in `actions`, and what moves the duty on, a transfer to another name or a
  deadline with its due moment, the duty's where it hands the duty to the successor, else the
  request's (`a_duty_whose_installs_are_spent_is_exported_and_next_says_what_moves_it_on`);
- one line `revision: ` with the target's revision, or `none read`
  (`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`);
- one line `open: ` for each item the record keeps open, in the order the workflow starts them
  (`an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`).

A set is read by the build that wrote it, until a release states more.

`none` speaks of the read-out, which is what a checkpoint holds, and never of the disk. A closed
record with no `result` has three meanings, which its entries tell apart, and the line says which.
Where the target refused an install of a resumed duty before any install behind that resume had
returned, the duty ended with no reply: the line names the refused version, and says that the
record holds no result and that none follows from that installation
(`resume::a_refused_install_of_the_raised_version_closes_with_no_reply_and_next_says_which`).
Where no install behind the resume had returned by the request's deadline, and none was refused,
the duty ended so as well, and the line says that, and that the target is read ahead of any
further request, since no read of it stands behind the resume
(`resume::a_resume_whose_installs_all_failed_takes_no_further_version_and_ends_with_no_reply`;
`resume::a_resumed_duty_that_ended_with_no_reply_is_exported_and_next_reads_its_set_back`, for
both ends behind an export).
Else the reply ended without a result: the line says that the record holds none, since the reply
ended without one, and names no cause. It says so also where a file stands at the result's
path, since a reply can publish its file and end with no acknowledgement of it; the operator
reads the result's path
(`a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision`). Where the duty
failed with its effect `unread`, the line says so, and that the target is read ahead of any
further request: such a result says nothing of the target, which can still change while an
applier runs (`none_over_an_unread_effect_says_that_the_target_is_read_first`).

`next` ends at status 0 where it printed, at status 1 with one line on the error stream and
nothing on the output where it refuses, at status 1 with one line where its lines cannot be
written (`lines_that_cannot_be_written_end_next_at_status_1`), and at status 2 with the usage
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

A record is at a safe pause where what it keeps open names its deadlines' timers, the
request's and the duty's, and the awaited answer and
nothing else, no laying, application, verification or reply, no entry of `actions` reads
`open`, and, while the duty is open, no entry of unknown end has something still owed on it, as
"The next safe action" states it
(`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`, for a laying and
an application, by `next`;
`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`, for a
laying, an application, a verification and a reply, by the export's function). The export and
`next` judge a record by this one predicate, `record::safe_pause`, and never by `state` alone: a
duty that the request's deadline ends over its application reads `closing` until its close's read
fixes the result, or its close's install ends without returning, which fixes `unread` with no read;
the duty is then `closed`, and at a safe pause once its reply has ended
(`none_over_an_unread_effect_says_that_the_target_is_read_first`). For a resumed duty the line tells
that second end by the record: where no install behind the resume has returned it ends the duty with
no result and no reply, and else, where the duty closes at the assignment, it fixes the failed
assignment with nothing stated of the target
(`resume::a_resumed_duty_that_closes_is_refused_with_what_its_closes_install_can_still_end_in`).
Both refuse a closing duty with
the close named
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`;
`a_record_outside_a_safe_pause_is_refused_with_the_open_item_named`, by `next`). A record that
waits for its next attempt behind a failed one (issue 135) keeps that attempt's timer open and
no action. A safe pause's timers are the request's deadline and the duty's deadline alone. The
timer of a next attempt on the target is no deadline's: a record that keeps it open stands at no
safe pause, and the refusal names that timer, the attempt's kind and its due moment. The kind
reads `install`, `apply` or
`verify`; the wait lasts a second or two, and the caller's second call is the retry
(`a_retry_behind_a_failed_install_stands_at_its_due_moment_and_its_wait_is_no_safe_pause`, by
`next`;
`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`, by the
export's function; `a_wait_for_the_next_attempt_is_no_safe_pause_and_a_spent_install_is_one` in
`tests/transitions.rs`, for each kind). A laying whose tries the engine ended at their bound, as
over a directory that refuses writes, is still named with its last error until the deadline that
bounds it has come, the duty's where that deadline hands the duty on and else the request's, or
until an answer, a transfer or a read stops naming it: until then its record stands at no safe
pause, and `export`, `next` and `resume` refuse it with that laying named
(`resume::a_laying_that_outlasts_its_bound_behind_a_resume_stays_named_to_the_duty_deadline`, by the
predicate; `resume::a_resume_refuses_by_the_callers_files_ahead_of_any_connection`, by `resume`; no
case shows `export` or `next` there). A duty whose installs are spent, each `failed`, waits for
nothing and stays at a safe pause, as the last case holds. One of them that ended `unknown`, or an
earlier entry that did, keeps the duty off one while it owes a fence, which is named first, or a read
(`a_spent_install_is_no_safe_pause_over_an_unknown_end_and_the_line_says_what_it_owes`). So does the
application that a resume entered, where that resume's own installs are spent, and its line names
the fence
(`resume::a_duty_whose_installs_are_spent_is_resumed_under_the_next_version_with_installs_of_its_own`).
Beside it, at this
base two states pass it:

- an instruction stands and its answer is awaited, with the duty's deadline due or not
  (`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, ahead
  of the handoff; `an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due`,
  behind it, by `next`);
- the duty is closed, its reply has ended and no entry reads `open`
  (`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`), or the
  duty ended with no install behind its resume returned, refused or not, over whose entry of
  unknown end nothing is owed any more
  (`resume::a_refused_install_of_the_raised_version_closes_with_no_reply_and_next_says_which`,
  `resume::a_resume_whose_installs_all_failed_takes_no_further_version_and_ends_with_no_reply`).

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
`a_destination_is_resolved_against_the_working_directory`); the export's function binds its
destination and its staging path so at its entry, and refuses a relative one where the working
directory has no absolute name (`an_export_keeps_to_its_paths_as_bound_at_its_entry`). It takes a
staging path in `<dir>`'s directory alone, however that is spelled, under another plain file name,
one of the form below, since a failed export removes that directory
(`an_export_at_a_staging_name_of_another_form_is_refused_with_nothing_made`,
`an_export_to_a_path_the_duty_needs_is_refused_ahead_of_any_staging`).
The directory of both is the one their parent resolved to at that entry, whatever link changes later
(`an_export_keeps_to_the_directory_a_link_gave_at_its_entry`); one renamed or replaced is not held.
One that stands then and does not resolve to a path is refused ahead of the first read
(`an_export_keeps_to_its_paths_as_bound_at_its_entry`), and so is a `<dir>` inside another export's
staging directory, told by the form of its name below in any ASCII letter case, since that export
removes the directory where it fails
(`an_export_into_a_staging_directory_is_refused_ahead_of_any_read`).
The path is the caller's to choose outside the duty's own paths: once the record is read, and
ahead of the staging directory, the export refuses at status 1 with one line a `<dir>` that is
the request's result, or that lies in one of the three trees the runtime writes beside it,
`assignments`, `runs` and `holds`, by the two readings that `record --out` refuses its output by,
and one that it cannot compare with them; its function holds the staging path to the same
(`an_export_to_a_path_the_duty_needs_is_refused_ahead_of_any_staging`; on the stack, at the
result's path ahead of the reply,
`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`). The trees
are told as part 2 of [the contract's document](contract/v0.md) has it of a request's `target`: the
result's directory by its identity, whatever its spelling, and a tree's name in any ASCII letter
case; a second mount of one tree alone is not told, and the caller keeps off it. It
takes the record by the query that `record` uses, twice, each within a call timeout of its own of
15 seconds
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, with
the duty's worker stopped, for the first read), and a worker of the namespace answers each of the
two, also for a closed update, so one runs while the export does (the same case, for a closed
update; no case stops a worker between the two). A read that brings the record of another request
is refused with both ids named (in `src/main.rs`, `an_export_refuses_the_record_of_another_request`,
by the command's look at what it read; no case runs a worker that gives such a record). `record.json` is that
read-out byte for byte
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
export ends at status 1 with its error, as `Invalid argument (os error 22)`. Where the directory
above a `<dir>` outside the three trees does not stand at the export's entry, it ends at status 1
with a line that names that directory and says that none stood there at that entry and that the
export creates none, so one that the export's first read creates comes too late
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`). Each copy takes its file's
access bits and, where the caller may give it, its group, by the function `record --out` gives its
file by; a group it cannot give has no more access than others, and the users of the file's own
group are others to the copy then; no ACL is carried (`a_copy_takes_its_file_s_access_bits`; in `src/checkpoint.rs`,
`a_copy_gives_another_group_no_more_than_others`, by hand, since no run here makes a directory of a
second group). Where a file carries an extended access ACL, its copy has its owner's bits alone, so
that of a file of mode 644 has 600 (`a_copy_of_a_file_with_an_acl_takes_its_owner_s_bits_alone` in
`src/checkpoint.rs`), as has the file `record --out` writes in place of such a file. The copy's group
has no more access than others (`a_copy_of_a_file_with_an_acl_gives_its_group_no_more_than_others`,
passed over where the file system takes no ACL, and by hand in `src/checkpoint.rs`). Where no
`/proc` is mounted, no ACL can be asked for, and each copy has its owner's bits alone (there,
`a_file_whose_acl_cannot_be_asked_for_lends_its_owner_s_bits_alone`). Where the
directory above a copy holds a default ACL, the copy holds none of it: the entries it took from
that ACL are taken off ahead of its bits, which would be their mask
(`a_copy_under_a_default_acl_holds_no_entry_of_it`, passed over where the file system takes no
ACL); the file `record --out` writes in place of another takes its bits by the same function (no
case shows it there). On a file
system that keeps no access bits, the mount's mask decides a copy's bits
where it takes the change; the export reads the copy's bits back from its handle ahead of its
first byte and, where the copy holds a bit outside the ones it asked for, ends ahead of the
rename with a line that names the copy and says the file system gave it wider access bits than
the export asked for, and removes its staging directory, while a copy made narrower stands (in
`src/checkpoint.rs`, `an_export_refuses_a_copy_read_wider_than_asked_ahead_of_its_first_byte`,
with the reading handed in, since no host of the checks has such a mount, and
`a_copy_whose_bits_read_wider_than_asked_is_refused_and_a_narrower_one_stands`); where it
refuses the change, the export ends with its error (no case shows it). `record.json`
and the manifest are created at the file mode, and the set's directory and `files/` at the directory
mode, that the request file named in the record lends for the record's text, 600 and 700 less the
umask where none does (`a_set_s_own_entries_take_the_bits_that_the_request_file_lends` in
`src/checkpoint.rs`); a default ACL of the directory above can narrow them further
(`a_copy_under_a_default_acl_holds_no_entry_of_it` shows `record.json` holding such an ACL's
entries). Where the file system grants group or others a bit beyond those modes, a file's execute
bit apart, the export ends with a line that names the entry while it is empty, and removes its staging directory
(`an_export_refuses_an_entry_of_its_own_read_wider_than_asked_while_it_is_empty` in
`src/checkpoint.rs`, with the reading handed in, since no host of the checks has such a mount).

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

`export` ends at status 0 with one line that names `<dir>`, each control character of it
shown escaped, as the refusals and the lines over the staging path show it (in
`src/checkpoint.rs`, `a_failed_sync_s_line_shows_the_staging_path_escaped`), and so does its line
where that one cannot be written
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`; in
`src/main.rs`, `a_success_line_that_cannot_be_written_says_the_set_stands`). It
ends at status 1 with one line on the error stream where `<dir>` stands (in `tests/command.rs`,
`an_export_to_a_directory_that_stands_is_refused_ahead_of_any_connection`), and with one line
where the record is outside a safe pause and where the server knows no update of that id. Where no
worker answers the query within the call timeout it ends as `record` does, at status 3 with the
same line, which says that a running worker of the namespace returns the record
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, which
reads the export's two streams from their own logs, for the three; in `src/main.rs`,
`an_export_with_no_record_ends_as_record_does_where_no_worker_answers`). The line of a record
outside a safe pause shows each control character
of the open item's path escaped, as `next` shows it
(`an_export_s_refusal_outside_a_safe_pause_is_one_line`, by the export's function). The
export's function refuses, with the line the command prints, a staging name that stands
(`an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was`), a file the record names
that is missing, does not read or is no plain file, a named pipe or a link among them
(`an_export_refuses_an_evidence_path_that_holds_no_plain_file_at_once`), two read-outs that
differ, and a second read that fails
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`); the
command ends at status 1 on each, but at 3 where no worker answers that second read
(no case runs the command on these). It ends at status 2 with the usage for other arguments (in
`tests/command.rs`, `an_unknown_subcommand_prints_the_usage_and_ends_at_status_2`).

### One moment, whole or absent

A set is the record at one moment, the moment of its read-out, and no promise about the next:
the duty goes on behind the export, and a later export of it holds a later moment
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`). The
export reads the record twice, ahead of its copies and behind its manifest, and refuses the set
where the two read-outs differ byte for byte, also at an equal length, or where the second read
fails, so its record is one read-out
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`), and it
names the first place where the two differ, the line and what each holds there
(`two_read_outs_that_differ_by_a_field_are_refused_with_the_place_named`). A worker reads a duty
out in the form of its own build, and the export reads the first read-out in by its own. So while
workers of two builds whose forms differ serve the namespace, the export of a duty that nothing
changes passes only where both reads come in the form of the command's own build, and is refused
else, until that build alone serves; and two sets of one closed duty taken under two builds can
differ in `record.json` (no case runs two builds here). The
second read comes behind its check of the set as well
(`an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing`, where a
copy that does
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
operator removes a staging directory left by a stopped export, and names no such directory to
`next` or `resume`: it can read as whole though the export never held it to its second read (no
case shows it).

The export reads a record and copies files: it changes nothing in the duty it read, sends no
signal and no update, and grants no use of the runtime
(`an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application`, where
the duty completes behind two exports and two refused ones, at its result's path and over its
application).

## What must finish ahead of a migration

In this section a case named with `resume::` ahead of it stands in `tests/checkpoint/resume.rs`,
and one with `damaged::` in `tests/checkpoint/damaged.rs`;
`three_duties_move_between_two_installations` and the cases behind it stand in
`tests/stack/checkpoint.rs` and run on the stack of `./check.sh`; and
`a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else` stands in
`tests/transitions.rs`.

### The rule

The workers of the installation that a duty leaves are stopped ahead of its resume, and one
checkpoint is resumed once. The rule is the operator's to keep: no mechanism holds it (no case
shows a break of it). In order:

1. Export the duty at a safe pause, and wait for the export's status 0.
2. Stop every worker of the installation that is left. An action that runs at that moment ends
   first: a stopped worker waits for its commands.
3. See that the target, the version stored beside it, the result's path and the files that the
   record names stand where they stood: a resume lays and restores none. Both installations
   address one target, one store of versions and one result path.
   Of a file that a carry between two hosts cut short, `resume` tells three ahead of any start,
   each by one line that names the file: the present holder's instruction and the hold of the
   result's path ("The resume" below), and an attempt's instruction under `runs/<id>/`
   ("A set that is behind"), also where the carry brought the attempt's directory and not the
   file. Every other file that the record names stays this step's: a former
   holder's file or an attempt's evidence that differs from its copy in the set starts a resume
   all the same
   (`damaged::a_resume_takes_each_state_of_the_two_files_that_the_worker_takes_and_refuses_each_other`),
   so compare each with its copy, whose name `manifest.json` gives beside the file's path.
   See as well that the new installation's worker can open each directory it can make a name in,
   from the result's up to the first in which it can make none: one that it cannot open there
   refuses each start of an install or an application, each take of the hold and each laying below
   it (`a_directory_that_takes_a_name_and_cannot_be_opened_refuses_the_start` in
   `src/workflow/activities/order.rs`), as the README's section "What a killed process and a loss of
   power leave" states.
4. Resume on an installation that knows no update of the duty's id, with a worker there.
5. Give each holder of the duty the new installation's `TEMPORAL_ADDRESS` and
   `TEMPORAL_NAMESPACE`. An answer counts under those two alone: one sent to the installation that
   was left, while its update stands open there, is taken by its server and read by no worker
   while the rule is kept, so `answer` ends at status 3 behind its 15 seconds, with a line
   that names that server and
   its namespace. The
   instruction that the resume lays names neither value, so a holder reads them from the operator,
   or from the line that the worker that laid the file wrote at its start, which names the
   namespace and the server that it serves.

Where the duty's request holds `tell`, the limits are sent by `allocate` on the new installation
ahead of step 4. The resumed duty tells that namespace's allocation from its first task on: its
first tell states the version it raised, by the cause `resume` where neither deadline raised it
(`resume::a_resumed_duty_that_tells_counts_every_entry_against_the_count_of_a_telling_request`, for
what it states), and a tell that finds no allocation is not sent again. The allocation of the
installation that was left keeps the duty's last summary until the request's deadline, and drops
it at the first task behind that deadline that brings it a change or a tell (no case shows it). A
resumed duty that ends with no result and no reply, where the target refused the resume's install
or where the request's deadline, or a cancel request, which is taken as that deadline is, came with
no install returned, closes its workflow once the outcome
of its closing tell has come. So where the engine did not refuse that tell, the allocation that
stands on the new installation has taken it by the duty's close, and counts the duty no more
(`three_duties_move_between_two_installations`, for the refused install; no case shows the
deadline's end). The engine keeps no order between two tells: an earlier one that a later task of
the allocation reads behind the closing one puts the duty back into the count, until the first task
behind the request's deadline that brings a change or a tell (in `tests/allocation.rs`,
`a_tell_read_behind_the_closing_one_stands_until_closes_by`, for the allocation's record). And the
wait has no bound of its own: while the engine tries the closing tell again and records no outcome,
as where it cannot reach the allocation's part of its own store, the workflow stays open over a
closed record, also past the request's deadline, and where no outcome comes a termination ends it
(no case shows it).

The installation that was left must not take the duty up again: its workers stay stopped, or its
server and databases go. That is a rule and no mechanism, since that server still holds the open
update. A later version of the runtime may make the export end the duty where it leaves. Between
the export and the stop of the workers the duty can move on, and the set does not show it; that
window stays open, and "A set that is behind" below says what a resume finds of it.

The `request` that waits at the installation that a duty leaves does not end by the resumed duty's
reply: it waits on, with no further line, for the update that its own server holds. The caller ends
its wait and reads the result at its path, or the record by `record` at the new installation. The
server that was left lists the duty as one open update for as long as it stands: `updates` there
counts it, a further `request` of the same file ends at status 3 and says that the update of this
id is open, and a later move of that installation meets it at step 2 of "The order of a move" in
[docs/UPGRADING.md](UPGRADING.md). So where the server that was left stands on, the operator ends
the left update there by a termination (README, "Operating a worker", item 7) once `resume` has
ended at status 0. The call names the address and the namespace of the installation that was left:
the resumed duty bears the same id, and the same call at the new installation ends that duty. A
`request` that still waits at the installation that was left then ends at status 3. Where the
resumed
duty's result stands, its line is
``factory-runtime: request <id>: ended, and the result of this id at <result> is not taken as this run's; the engine ended this update with no reply (terminated); a result need not stand there, and `factory-runtime record --request <id> --out <file>` shows what the update did``;
where none stands yet, the line begins `factory-runtime: request <id>: ended with no result: nothing stands at <result>`
and goes on alike. The `record` that the line names needs a worker at the installation that was
left, which the rule keeps stopped, so the record is read at the new installation (no case shows
it).

A duty whose working directory is lost, its instructions and its evidence, is not resumed by this
release of the command.

### The resume

    factory-runtime resume --from <dir>

`resume` starts the one duty that `<dir>` names, under the request's id, and grants no use of the
runtime. The duty is one workflow in Temporal that holds every wait. It keeps its request, its
acceptance, its successor and each entry of its record, goes on from the counts of refused answers
that the set states (`a_resumed_duty_goes_on_from_the_counts_of_refused_answers_that_its_set_states`),
and both deadlines count from the first
acceptance (`three_duties_move_between_two_installations`,
`a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else`). Its record gains one
application of unknown end at the workflow's start, for what the installation that was left may
have done since the export, and then one authority version, by the time of its first task: behind
the request's deadline the close's, with no holder; behind the duty's deadline, where no task had
read it and another than the successor holds the duty, the handoff's; else its own, with the
holder kept and the cause `resume` (`resume::each_record_a_resume_builds_is_the_one_written_by_hand`).
The install of that version runs ahead of anything else, and the read of the target behind it;
until that read states the change present or absent nothing is applied, no instruction is laid and
no answer counts. An answer then counts only where it names the raised version, or names none
where that version is the first its name holds, as behind the handoff
(`a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else`,
`resume::the_successor_of_a_resumed_handoff_answers_with_no_version_named`).

The laying behind that read can fail for good, as over a file in words that this build does not take
for its own, or over an instruction of a higher version or a notice of the raised version or a
higher one, which the installation that was left can lay behind the check of the trees
([contract](contract/v0.md), part 4): the duty then fails at once, at `assignment` with nothing said
of the target, or at `application` where an answer had counted in the record read in, and the
laying's entry in `instructions` gives the reason
(`resume::a_laying_that_fails_for_good_behind_a_resume_lists_its_entry_and_fails_the_update`).
A deadline that comes while that read is owed lists no laying, since none was named
(`resume::a_deadline_over_the_settling_read_lists_no_laying`). A failed entry that the set holds
stays ahead of what the resumed duty adds, and the set needs no copy of its file
(`resume::a_set_with_a_failed_laying_is_resumed_and_its_entries_stand_first`).

A duty that moves to a version whose three installs ended `failed`, and none of whose entries
owes anything, keeps nothing but its timers
open and stands at a safe pause. `resume` takes its set as any other in the assignment: it raises
the next version, ahead of both deadlines for the same holder, and that version has three installs of its own
(`resume::a_duty_whose_installs_are_spent_is_resumed_under_the_next_version_with_installs_of_its_own`,
`a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else`). Where they end with no
return as well, the duty is at no safe pause, since the read of what the installation that was left
may have run is owed, and it ends as "What the raise fences" says. Such a duty can stand in the
verification, where a transfer came inside the wait between two of its reads. `export` writes that
set and `next` reads it, and `resume` refuses it, since a resume takes a duty up at its assignment
(`resume::a_duty_paused_in_the_verification_is_read_by_next_and_not_resumed`).

`resume` refuses by the caller's own files first, at status 1 with one line and nothing started:
a set that is not whole, a record outside a safe pause, one that stands in the verification, a
result that stands at the result's path and that the set's record lacks, over an open record or a
closed one, and, for an open record, a set that the duty's own trees show to be behind, with one
line for each file, a file at the present holder's instruction or at the hold of the result's
path that the worker would refuse behind the start, and a host whose clock is
behind the record's last moment. Behind the pause and ahead of the result it holds an open
record's request to the check that a laying makes of its paths, and refuses with that check's line
a path that leads through a link into the runtime's own trees on this host, one whose links do not
end, and one that a failed lookup leaves untold, as in a directory that gives no search right: the
id is not spent,
and a second resume over a corrected tree passes this check. A closed record starts nothing and
ends at
status 0 with a line that says how the update ended
(`resume::a_resume_refuses_by_the_callers_files_ahead_of_any_connection`). Then it ends at status
1 where the installation still holds an update of the id, where the update refused its own start,
and where it saw the target's refusal of the install, or the record closed with no result since no
install had returned; and at status 3 with no outcome, where the 15 seconds that bound the start
and the query, counted from behind the connection, pass,
or where the start's call ended with none: the update may have started, and `record` settles it
once a worker answers (`three_duties_move_between_two_installations`,
`a_resume_with_no_worker_ends_at_3_and_record_settles_a_late_duty`; no case shows a start's call
with no outcome). The request's deadline is no status by itself: an install that is open at that
deadline can return behind it, and a resume that sees that return ends at status 0 (no case shows
the command there). It ends at status 2 with the usage (in `tests/command.rs`,
`a_misuse_is_named_on_the_last_line_behind_the_usage`).

The two looks that the worker makes behind a start, `resume` makes ahead of it for an open record,
behind the trees, and writes nothing. The file at the present holder's instruction is judged as
the laying of the raised version judges it: nothing there, the request's own instruction of that
version, and its own file of a lower one, an instruction or a notice, pass, and every other entry,
a file cut short among them, is refused by `<file>: it is not the request's own file for the
holder <name> under version <n> or a lower one, whole as the runtime laid it; a laying for <name>
behind a resume would fail for good over it`. The hold of the result's path is read as the take
reads it: nothing there and the one line of the request's id pass, and every other entry is refused
by `<hold>: an entry that is no hold of this request stands there; the resumed update would lay,
apply and write nothing over it`, or by the id of the request whose line it is. The id stays free.
The request's own file of a higher version at the holder's path, as the notice that a raise
behind the export lays there, is refused by `<file>: it is the request's own file of version <n>,
above the set's <v>, as a raise behind the export leaves it; the set can be behind`, and "A set
that is behind" says what follows: lay nothing over it. Over any other refused file, rule out a
raise first, by the file on the host that the duty left. Where that file stands whole there, carry
it again; where the carry cut it and `manifest.json` lists its path, the set's copy is that file.
A copy holds the bytes that stood at the export, so it does not help over a file that was no
instruction of the request then, for which the contract's part 4 gives the way. A link at
`assignments`, at the holder's directory or at `holds` is refused by its name, as the laying and
the take refuse it. The set holds no
copy of the hold,
whose one line is the request's id (`damaged::a_resume_refuses_a_holders_instruction_that_stands_cut_short_at_its_path`,
`damaged::a_resume_takes_each_state_of_the_two_files_that_the_worker_takes_and_refuses_each_other`,
`damaged::a_resume_refuses_a_hold_that_stands_cut_short_at_its_path`, and on the stack
`a_resume_refuses_a_duty_whose_instruction_the_carry_cut_short` and
`a_resume_refuses_a_duty_whose_hold_the_carry_left_empty`). Where the duty's deadline is due in
the resume's first task, the laying is the successor's, or none behind the request's deadline:
the present holder's file was judged all the same, and the successor's was not (no case shows it).

One declared break of replay stands with this change, beside the break of the engine's names
(`docs/UPGRADING.md`, `docs/decisions/general-update-name.md`): a history on the task queue
`factory-runtime-target-update` whose start another client than `request` wrote as a sequence of
the path and the text, or as an object that holds a field twice, ran under a build that holds the
change of the names and not yet this one, whose converter took both forms, and fails every task
under this build, whose reader refuses each
(`resume::an_update_starts_from_one_of_two_objects_and_nothing_else`, for the refusals). An update
that a build of the earlier names started reaches no worker of this build.

A record whose answer would hold more than 1,048,576 bytes reads out with its oldest entries left
out, and `resume` takes the whole record alone. Where a checkpoint stands so near that bound that
what the resume writes passes it, the install returns and `resume` ends at status 3, while the
duty itself goes on. `record` then writes the record with `left_out`, and its newest entries say
whether that install returned. `export` refuses that duty from then on, so it has no further
checkpoint (`resume::a_read_out_with_no_outcome_of_the_raise_is_no_refusal`, for the read-out that
`resume` passes over; no case shows the rest).

Status 0 of an open duty means that the record's read-out showed the version this resume raised,
by its number, with its install returned, for a late duty the close's. It is an observation and no
barrier: the duty has gone on since. The line gives the start time that the engine recorded
(`three_duties_move_between_two_installations`).

### The clocks

A workflow started from a record compares its start time, as the engine recorded it, with the last
moment that the record shows, ahead of its raise and of every activity: an earlier start fails the
workflow with both moments named, and an equal one passes
(`resume::a_start_ahead_of_the_sets_last_moment_is_refused_and_one_at_it_is_taken`,
`a_start_ahead_of_the_sets_last_moment_fails_the_update`). `resume` makes the same comparison by
its host's clock ahead of the start, and its refusal leaves the id free; the workflow's own failure
spends the id on that installation. The comparison is a floor and no bound: both deadlines run by
the clock of the installation that the duty is resumed on, and the offset between the two
installations' clocks is the operator's to bound (no case shows two clocks). A resumed duty holds
each deadline as the checkpoint states it, to the millisecond, so up to one millisecond ahead of
the deadline of the duty that was exported.

### A set that is behind

A set is behind once the duty was raised after its export, by a transfer, by its deadline's
handoff, by a close or by a resume. Such a raise installs its version first, on an instruction
under `runs/<id>/install/`; a holder's instruction under `assignments/` follows only behind that
install's return, and an application's under `runs/<id>/apply/` behind the answer. Ahead of any
start `resume` reads these two trees beside the result, and refuses an open set at status 1 where
an instruction there states a version above the set's. It prints one line for each such file: its
path, the version it states, the set's version, the file's last writing beside the set's
`accepted_at`, and the holder where the file is a holder's. One other sign refuses, in the next
paragraph, and no count of
attempts does (`resume::a_set_that_the_dutys_own_trees_show_to_be_behind_is_refused_with_each_file_named`).
A former holder's notice states its version in another item and gives no line: the instruction that
was laid ahead of it, or a later one, gives its own.
A second resume of one set is refused so once the first one's install reached the trees
(`three_duties_move_between_two_installations`).
An instruction there that is a link, no plain file or longer than 262,144 bytes is refused at once
with that file named, by `next --from <dir> --trees` as well
(`an_instruction_of_the_trees_that_is_a_pipe_or_too_long_is_refused_at_once`, by `next`).
An instruction whose `- request:` item names another id is passed over, since on a directory that
folds case it can be that id's; the check by hand below lists it all the same
(`resume::a_file_of_the_trees_that_names_another_request_is_no_sign_of_the_duty`).

An attempt's instruction that is not whole refuses as well. Each one that the runtime lays
under `runs/<id>/install/` or `runs/<id>/apply/` ends with its one line `- authority: <n>` and a
line feed, in this build, in v0.2.0 and in v0.1.0, and a copy cut short can state a lower version
than the file was laid under, or none. So a file at such a path that does not end so gives the
line ``<file>: it does not end with its one line `- authority: <n>` and a line feed, as each
instruction that the runtime lays for an attempt does; the version it was laid under is not read
from it, so the set can be behind``
(`damaged::a_resume_refuses_a_raises_instruction_that_stands_cut_short_in_the_dutys_trees`,
`damaged::a_resume_takes_a_whole_instruction_of_an_attempt_as_each_release_laid_it`, and on the
stack `a_resume_refuses_a_duty_whose_transfers_instruction_the_carry_cut_short`). An attempt's
directory that stands with no `instruction.md` gives a line of the same kind, ``<file>: it does
not stand, while its attempt's directory does; the version that the attempt was made under is not
read, so the set can be behind``
(`damaged::a_resume_refuses_an_attempts_directory_that_the_carry_brought_with_no_instruction`),
and is judged as a short file is, on both hosts. Neither line names
a version: carry the file again from the host that the duty left. One that stands short there as
well, or does not stand there, was left by a worker that ended while it wrote the file or between
making the directory and writing it, or by a loss of power under an
earlier build ("What stays open"). A further export does not end the refusal, since each set of
the duty meets the same file. Such a file is moved out of the tree with its attempt's directory,
and kept with its printed
line, only where a record outside the two trees shows that no raise stands behind the export;
where none shows it, the set counts as stale (no case shows these steps). A holder's file
that states no version gives no line.

The lines state what the files hold. They do not say who holds the duty or that a transfer
completed: a file can be an earlier duty's of the same id, or a resume's own install behind a
resume that did not end. `next --from <dir> --trees` prints the same lines behind its own; without
`--trees` it speaks of the set alone. By hand, from the result's directory
(`resume::a_set_that_the_dutys_own_trees_show_to_be_behind_is_refused_with_each_file_named`):

    grep -H '^- authority: ' assignments/*/<id>.md runs/<id>/install/attempt-*/instruction.md runs/<id>/apply/attempt-*/instruction.md
    jq .authority_version <dir>/record.json

At a refusal, rule out a resume's own install first. The lines name no installation, so where an
earlier resume of this set may have started, run `record` against the server and the namespace of
that resume; a query with no answer settles nothing. Where the file is a resume's own, the way on is
`record` and an export from the installation that holds the workflow. A file is foreign only where a
record outside the two trees shows that an earlier duty of the same id wrote it. Its path, holder,
version and time of last writing do not show that, since each cause writes the same text and a copy
can set the time. An operator who has judged each named file foreign by such a record moves it out
of both trees, an attempt's with its directory, keeps it with its printed line and a note of both
paths, and resumes again. A wrong
move takes away the one sign that this check reads. Where the target stores the very version that
the resume then raises, it admits the install as equal, and the duty can go back to the holder that
the raise removed; where it stores a higher one, it refuses the install. Else, and where a file's
origin cannot be shown, the set counts as stale: move nothing and export again, which works only
while the installation that wrote the set still answers (the case above resumes behind the files
moved away; no case shows the other steps).

What stays open (no case shows these):

- A duty that was raised behind its export, where the raise reached the trees, has no resume from
  that set. Where the installation that wrote the set is lost, nothing exports again until a later
  change of the runtime resumes from the place the trees give.
- A raise that no activity had acted on stands on no disk, so neither the command nor the check by
  hand shows it, and an empty list does not say that nothing happened. Nor does an empty list on a
  host whose trees were not carried over.
- A raise whose install reached the target can be missing from the trees after a loss of power
  where an earlier build started that install: a build without the syncs ahead of a start left the
  instruction unsynced, so that file can be empty or gone while the target stores the version. This
  build starts an install and an application behind the syncs of the instruction and of each
  directory above it for as long as the worker can make a name in the next one
  (`an_acting_command_starts_behind_the_syncs_of_its_instruction` in
  `src/workflow/activities/order.rs`, for the order of the calls); a name of the path above that
  walk's end is its maker's to have synced, and no case cuts power. The check by hand shows no
  raise that such a loss took, and the command shows one only where the file stands empty or short,
  or is gone from a directory that stands.
- An attempt's directory that a carry did not bring at all leaves no sign in the trees, and a later
  holder's file that a carry cut inside its item `- authority: <n>` reads as one that states no
  version: neither gives a line.
- A close has no holder and lays nothing under `assignments/`: only its install shows it.
- The window between the export and the stop of the workers stays open.

### What the raise fences

Behind the resume's install the target refuses an action under the checkpoint's version and stays
as it was, and a change made under it ahead of the install is found by the read
(`three_duties_move_between_two_installations`). A target that stores a higher version refuses the
install: the set is behind, the resumed duty ends with a closed record and no result, and nothing
is tried again (`three_duties_move_between_two_installations`).

The fence spares the target and not the duty. Where a worker of the installation that was left
still runs, against step 2 of "The rule", an answer that it counts behind the resume fails that
update at `application`, by the target's refusal, and its failed result takes the result's path,
which both installations address, where none stands there yet. The resumed duty then applies nothing and reads the target no
more, since an entry stands at the result's path: behind an answer that counts there it fails at
`application` in that answer's name, and it writes no result of its own. Its reply takes the file
that stands for written where the two read alike, as where one name answered at both
installations, and the update then ends by its reply; where they differ the reply fails, and the
engine ends the update with no reply. So a break of step 2 costs the duty where it spares the
target: the result that stands at the path is the left update's, whose application the target
refused, and the resumed duty's own end is read from its record at the new installation. Neither
says what the target holds, since an application of the resumed duty can have run ahead of that
result: the operator reads the target once no applier of either update can write, and the way on
is then the change under a new `id` and a result's path of its own (no case shows it).

Until one install behind the resume has returned, nothing shows that the target admits the
resumed duty, so the duty takes no further version, writes no result and makes no reply. A
transfer is refused with the install named, the open one or, inside the wait for a retry and
behind spent installs, the one that ended last, or in the first task with the version the duty
resumes from, so a transfer of a duty that was just resumed is sent again once that install has
returned: the same command is then judged anew, since such a transfer is rejected ahead of the
update's acceptance (`resume::a_transfer_waits_for_the_return_of_an_install_behind_the_resume`,
`resume::a_transfer_in_a_resumes_first_task_is_rejected_at_the_door`,
`a_transfer_that_a_resumes_first_task_rejects_is_taken_when_it_is_sent_again`). A refusal by value,
as of a transfer that expects the version a due handoff would take, stays its update id's outcome
on a resumed duty as on any: the same command again prints it behind `replayed`, and where it was
judged at a version below the one `--expect` names and the record now shows that version, the
command sends the transfer once more under one further id and ends with the second outcome
([contract](contract/v0.md), part 6, "The second sending"). The handoff that the
duty's deadline makes is held to the task that reads that return
(`resume::the_duty_deadlines_handoff_waits_for_the_return_of_an_install_behind_the_resume`,
`a_resumes_install_outlasts_the_duty_deadline_and_the_driver_does_not_spin`). At
the request's deadline an install that is open runs to its own end, 60 seconds from its start at
most: behind its return the close takes its version, reads the target and fixes the failed result;
behind any other end the duty ends with a closed record and no result
(`resume::the_request_deadlines_close_waits_for_the_end_of_the_install_behind_the_resume`). A
failed install waits for its retry, at least a second and then two, and the refusal of a transfer
and the
held handoff stand in that wait as well; a request's deadline that falls inside it finds no
install open and ends the duty at once with a closed record and no result, with no further attempt
(`resume::the_request_deadline_inside_a_resumed_installs_wait_ends_the_duty_with_no_further_attempt`).
Where the three installs of the raised version end with no return, as where the target cannot be
reached, the duty keeps its timers alone and ends so at the request's deadline; a duty resumed
behind that deadline, whose close has one install, ends so at that install's end
(`resume::a_resume_whose_installs_all_failed_takes_no_further_version_and_ends_with_no_reply`,
`resume::a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody`). This
installation then wrote no result file and sent no reply, and `record` says why. Once one install
has returned, a refusal closes the
duty as it closes any other.

A cancel request that a client of the server sends is taken on a resumed duty as the request's
deadline is ([contract](contract/v0.md), part 6): it waits for the end of an install that is open,
ends the duty with a closed record and no result where none has returned and none is open, and in the
first task has the close take the version that the resume would have raised
(`a_cancel_request_over_a_resumes_open_install_closes_the_duty_at_its_return` of
`tests/stack/cancel.rs`; `a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else`).
The record names no cancel request there, so the line that `resume` and `next` print for a duty that
ended with no install returned names the request's deadline for it too.

Two ways are not fenced, since a target admits a version equal to the one it stores: a raise that
the installation that was left makes itself behind the export, by its handoff, a transfer or a
close; and a second resume of one checkpoint on another installation. In each the change still
stands in the target at most once, since the applier looks for the request's change under its lock
(in `tests/processes.rs`, `appliers_at_once_leave_each_requests_line_once`), and at most one result
is written, since the writer replaces none (in `tests/formats.rs`,
`a_different_result_leaves_the_first_in_place`); which of the two duties wrote it is not said, and
no case runs two.

The way back to the installation that was left is the same way: a fresh checkpoint of the resumed
duty, resumed there under a higher version, once that installation knows no update of the id. A
resumed duty whose answer is awaited is at a safe pause
(`resume::a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody`; no case moves a
duty back). That installation still holds the update of the id: open, and behind its end there,
ended. `resume` there refuses for each, at status 1 with nothing started: its line says that the
namespace holds an open update of this id, or one of this id that has ended, and that an id serves
one update. The id is free there only behind the namespace's retention of a closed update, 86,400
seconds as `check.sh` registers `default`, while the duty's own deadlines pass. So inside the
retention the way back is another namespace or another server, and this release has no way back
into the namespace that was left inside it. And the left update is ended, by a termination, ahead
of any worker there: a worker started there first serves the left update under the first
checkpoint's version, against "The rule".

### What a result says behind a resume

`answered_by` names the name whose answer counted last, in the resumed run or in the record read
in, and never a holder who did not answer. Where an answer had counted in the record read in, a
read that finds the change completes the update in that name with no application. Where none had,
the update stands at the assignment, and the holder's answer opens an application that finds the
change standing and a verification that completes the update
(`resume::a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody`,
`three_duties_move_between_two_installations`). Where that answer counts and the duty ends ahead
of the application's start, by a cancel request in the answer's own task or by the request's
deadline behind a transfer in that task, the result is `failed` at `application`, in that answer's
name. Its `effect` is the one that the resume's read stated where the duty ends with no close: no
action is open at that end, and none of unknown end lacks a later read that stated the change.
Else the update closes, and the close's read gives the `effect`, or `unread`. The record reads in
with that result, also while its reply is open, and `export` writes its set once the reply has
ended (`a_resumed_duty_that_a_cancel_request_ends_in_its_answers_task_reads_in` of
`tests/resumed_walk.rs`; both cases of `tests/stack/resumed_answer.rs`, on the stack of
`./check.sh`).
Where no answer had counted in the record read in
and none counts by the request's deadline, also where the duty is resumed behind it, the result is
`failed` at `assignment`, with no `answered_by` and
no `effect`, also where the read found the change: this one result is silent on a changed target,
and the record's `actions` hold what the read found
(`resume::each_record_a_resume_builds_is_the_one_written_by_hand`). Where one had counted there, a
duty resumed behind that deadline ends `failed` at `application`, in that name, with the `effect`
that the close's read gives
(`resume::a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody`). Each of these
results stands behind an install that returned: with none, the duty ends with no result.

### What a set is trusted for

A `record.json` that no history of the runtime writes, laid with a manifest made to match, is
read in where none of the rules above names it, and a resume acts on what it states. That is the
read-in's limit; the kinds of such text given above are not the whole list. The directory is
trusted as [TRUST.md](TRUST.md) states.
