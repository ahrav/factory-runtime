//! The checkpoint and its reader, with no server standing. Every record text here is written by
//! hand from issue 13's table of the read-out and issue 28's rules of the authority version, and
//! every expected value is a literal: a line of
//! that table's form, the digest of NIST's worked example of SHA-256, or what `sha256sum`
//! prints. A checkpoint's manifest takes its digests from `sha256sum`.
//!
//! Group 1, the read-in (P1): a pending reply and a spent one, whose read-outs differ by one item
//! of `open`, are each read in as what they are, and each read-in reads out as its text; a state
//! `closed` over an open stage, an `authority_version` that no entry of `versions` gives, the
//! awaited answer taken out of `open`, an unknown field and a time with an offset in place of `Z`
//! are each refused, and so are two members in another order, other blank space, another
//! `successor` than the request's, an awaited answer whose entries give another stage, a holder
//! other than the last version's, versions that the first holding and the next numbers do not
//! make, a successor that the resolution could not have returned,
//! an instruction under a version its name did not hold at its moment or of another file than the
//! request's for its name, the duty's timer of an open assignment
//! against its versions, an action whose end
//! and end moment disagree, and an action that reads `unknown` with no later version. Rejects a
//! read-in that takes a
//! derived field on trust, and a comparison that is not byte for byte. A duty that a transfer gave
//! to another name reads out as its history writes it and reads in as itself, and each refusal
//! holds in the form that the transfer's record gives it; a record's actions are held to the
//! counted answer, to each other and to one line of versions, and a history inside the request's
//! deadline's millisecond reads back in. Issue 29's entries are held: an install's return to its
//! version's step and the next one's, an instruction and a counted answer to that return, and an
//! install, an `unknown` end and a verification's outcome to the versions and to each other; a
//! moving duty whose install failed reads in, and so do a transfer during an application and a
//! refusal at the target of an install and of an application, each as its history writes it.
//! Issue 154's entries, a failed laying's and a resolution's, read in as a history writes them,
//! and each other form of them is refused.
//! Issue 233's counts of refused answers read in as the record kept them, and a list that holds a
//! fourth refused answer of one group is refused; a duty resumed from such a record goes on from
//! its counts.
//! Four known kinds of text that no history writes are
//! read in today, and the case lists them. The walk of
//! `tests/transitions.rs` holds the round trip at every record it reaches.
//!
//! Group 2, whole or refused (P2): a whole set passes, and `next` changes none of its files; a
//! copy removed, a copy of another revision in its place (once at another length, once at an
//! equal one), a copy cut short, `record.json` changed in one byte, a manifest of another
//! `version`, with an unknown or a missing field at its top, in `record` or in an entry, a named
//! path with no entry, a path in another spelling, an entry the record does not name, entries in
//! another order, a digest in upper case, a `copy` with a separator, two entries on one copy
//! and a path that the record names twice given at each naming are each refused at status
//! 1 with the file named and nothing on the output; a set with its record and a copy damaged
//! names the record. The record names a file once where two entries state it. A refusal is one
//! line with each control character escaped, whether a manifest's value, a path of the manifest
//! or of the record, or the directory's own name holds it. The digest's
//! function gives NIST's value for `abc` and `sha256sum`'s for a file longer than its piece.
//! A named pipe at `record.json` and a link at a copy are refused at once by name, and a
//! `record.json` longer than the manifest states by both counts, ahead of its read.
//! Rejects a check of names or lengths alone, one in another order than D2's, and a refusal that
//! prints a path or a file's text as it is.
//!
//! Group 3, the next safe action state by state (P3): by the built binary with both connection
//! variables unset. An awaited answer prints `answer` with the holder and version 1; behind the
//! duty's deadline `install` of the successor's version 2, since issue 29 installs a version
//! ahead of its laying, and of version 3 where a transfer gave the duty to another name first, or
//! for the successor that the request's address resolved to; behind the request's deadline `reply`, failed at
//! `assignment`, also at the present moment where no `--at` is given; a closed duty whose reply
//! ended prints `none` with the result's path, and the revision its verification read, also one
//! that failed, or that none was read; a spent reply says that the record holds no result; a
//! closed duty that names no file reads the same with no `files/` directory. The resolution of
//! an unassigned duty's address, an instruction not
//! yet laid, an application that reads `open`, and a closed duty with an entry that reads `open`
//! are each refused at status 1 with that item named, and so are a transfer's open install and an
//! application that a transfer left `unknown`; a moving duty whose installs are spent prints the
//! failed installs and what moves it on, and `--at` with no time behind it prints
//! the usage at status 2. Rejects a reader that needs a connection, one that counts a deadline
//! from its own start, and one that names an action over an unseen end. A duty behind a
//! transfer prints its holder's answer under the version that stands, a transfer's laying is
//! refused and a refused transfer changes nothing; `next` starts no runtime, reads the present
//! moment behind the check of the set, and refuses a moment ahead of the last one the record
//! states.
//!
//! Group 4, one moment, whole or absent (P5), and the refusal outside a safe pause (P4): the
//! export's function over a scripted query and a made directory of the files the record names.
//! Two read-outs that differ by one answer, or at an equal length by that answer's moment, a
//! second read that fails, a record that keeps open a laying, an application, a verification or
//! a reply, a duty that the request's deadline closed over an application whose entry reads
//! `open`, an instruction file that is missing or does not read, and a copy changed behind its
//! write are each refused with nothing new beside `<dir>`; a `<dir>` that stands, a staging
//! name that stands and a `<dir>` below a directory that does not stand are each refused and
//! stay as they were. A `<dir>` that the duty needs, its result or a place in a tree beside it, is
//! refused ahead of any staging, and an export keeps to its paths as bound at its entry. The
//! refusal outside a safe pause is one line where the open item's path holds control characters. A
//! duty whose owner's laying failed exports at its successor's awaited answer, with no copy of the
//! file that no laying laid (issue 154). Stopped behind
//! the copies, the staging directory holds the record and every copy and no manifest; stopped
//! ahead of the rename, no `<dir>` stands and a second export passes; stopped behind it, `<dir>`
//! is whole by the reader's check. The syncs' order and its failed syncs are held in
//! `src/checkpoint.rs`, over the recorder. Rejects a set copied across a
//! transition, a directory filled in place, a manifest written ahead of a copy it names, a copy
//! cut short under its own digest, and an export that judges the pause by `state` alone.
//!
//! Group 5, the resume with no server, in `checkpoint/resume.rs`: the texts that a resume writes,
//! its results, its refusals by the caller's files, and the two forms of an update's input.

mod common;
#[path = "checkpoint/resume.rs"]
mod resume;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::TempDir;
use factory_runtime::checkpoint;
use factory_runtime::update::record::{
    self, Acted, Event, Laying, Open, Read, Reading, Record, Stated,
};
use factory_runtime::update::{parse_rfc3339, Holding, Stage};

const REQUEST: &str = r#"  "request": {
    "path": "/updates/request.json",
    "text": "{\"version\": 0, \"id\": \"form-1\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
  }"#;
/// The same request with no pair: its address alone names who holds the duty.
const NO_PAIR: &str = r#"  "request": {
    "path": "/updates/request.json",
    "text": "{\"version\": 0, \"id\": \"form-1\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
  }"#;
/// The version of a duty whose address resolved to `noor` at 3 s.
const RESOLVED: &str = r#"  "versions": [
    {
      "version": 1,
      "holder": "noor",
      "cause": "accepted",
      "at": "2026-01-01T00:00:03.000Z"
    }
  ]"#;
const RESOLVE: &str = r#"    {
      "kind": "resolve"
    }"#;
const NOOR_LAID: &str = r#"    {
      "to": "noor",
      "version": 1,
      "file": "/updates/assignments/noor/form-1.md",
      "at": "2026-01-01T00:00:04.000Z",
      "outcome": "laid"
    }"#;
const VERSIONS: &str = r#"  "versions": [
    {
      "version": 1,
      "holder": "ada",
      "cause": "accepted",
      "at": "2026-01-01T00:00:00.000Z"
    }
  ]"#;
/// The versions behind the duty's deadline, which handed the duty to the successor at 20 s, whose
/// install returned at 20.25 s.
const HANDED: &str = r#"  "versions": [
    {
      "version": 1,
      "holder": "ada",
      "cause": "accepted",
      "at": "2026-01-01T00:00:00.000Z"
    },
    {
      "version": 2,
      "holder": "lin",
      "cause": "deadline",
      "at": "2026-01-01T00:00:20.000Z",
      "installed_at": "2026-01-01T00:00:20.250Z"
    }
  ]"#;
/// The versions behind a transfer to `kai` at 5 s, whose install returned at 5.25 s.
const TRANSFERRED: &str = r#"  "versions": [
    {
      "version": 1,
      "holder": "ada",
      "cause": "accepted",
      "at": "2026-01-01T00:00:00.000Z"
    },
    {
      "version": 2,
      "holder": "kai",
      "cause": "transfer",
      "at": "2026-01-01T00:00:05.000Z",
      "installed_at": "2026-01-01T00:00:05.250Z"
    }
  ]"#;
/// The install of version 2 for the successor at the duty's deadline, returned at 20.25 s.
const LIN_INSTALLED: &str = r#"    {
      "number": 1,
      "kind": "install",
      "holder": "lin",
      "version": 2,
      "started_at": "2026-01-01T00:00:20.000Z",
      "ended_at": "2026-01-01T00:00:20.250Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/install/attempt-1/evidence.md"
    }"#;
/// The install of version 2 for `kai` at the transfer, returned at 5.25 s.
const KAI_INSTALLED: &str = r#"    {
      "number": 1,
      "kind": "install",
      "holder": "kai",
      "version": 2,
      "started_at": "2026-01-01T00:00:05.000Z",
      "ended_at": "2026-01-01T00:00:05.250Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/install/attempt-1/evidence.md"
    }"#;
const REQUEST_TIMER: &str = r#"    {
      "kind": "timer",
      "deadline": "request",
      "due": "2026-01-01T00:02:00.000Z"
    }"#;
const DUTY_TIMER: &str = r#"    {
      "kind": "timer",
      "deadline": "duty",
      "due": "2026-01-01T00:00:20.000Z"
    }"#;
const AWAITED: &str = r#"    {
      "kind": "answer",
      "name": "ada"
    }"#;
const LAY: &str = r#"    {
      "kind": "lay",
      "name": "ada",
      "evidence": "/updates/assignments/ada/form-1.md"
    }"#;
const APPLY: &str = r#"    {
      "kind": "apply",
      "evidence": "/updates/runs/form-1/apply"
    }"#;
const VERIFY: &str = r#"    {
      "kind": "verify",
      "evidence": "/updates/runs/form-1/verify"
    }"#;
const REPLY: &str = r#"    {
      "kind": "reply",
      "evidence": "/updates/result.json"
    }"#;
const ADA_LAID: &str = r#"    {
      "to": "ada",
      "version": 1,
      "file": "/updates/assignments/ada/form-1.md",
      "at": "2026-01-01T00:00:01.000Z",
      "outcome": "laid"
    }"#;
const LIN_LAID: &str = r#"    {
      "to": "lin",
      "version": 2,
      "file": "/updates/assignments/lin/form-1.md",
      "at": "2026-01-01T00:00:21.000Z",
      "outcome": "laid"
    }"#;
const KAI_LAID: &str = r#"    {
      "to": "kai",
      "version": 2,
      "file": "/updates/assignments/kai/form-1.md",
      "at": "2026-01-01T00:00:06.000Z",
      "outcome": "laid"
    }"#;
const ADA_COUNTED: &str = r#"  "answers": [
    {
      "name": "ada",
      "at": "2026-01-01T00:00:02.000Z",
      "verdict": "counted"
    }
  ]"#;
const APPLY_OPEN: &str = r#"    {
      "number": 1,
      "kind": "apply",
      "holder": "ada",
      "version": 1,
      "started_at": "2026-01-01T00:00:02.000Z",
      "outcome": "open"
    }"#;
const APPLIED: &str = r#"    {
      "number": 1,
      "kind": "apply",
      "holder": "ada",
      "version": 1,
      "started_at": "2026-01-01T00:00:02.000Z",
      "ended_at": "2026-01-01T00:00:03.000Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/apply/attempt-1/evidence.md"
    }"#;
const VERIFIED: &str = r#"    {
      "number": 2,
      "kind": "verify",
      "holder": "ada",
      "version": 1,
      "started_at": "2026-01-01T00:00:03.000Z",
      "ended_at": "2026-01-01T00:00:04.250Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/verify/attempt-1/evidence.md",
      "revision": "4f2c"
    }"#;
const VERIFY_OPEN: &str = r#"    {
      "number": 2,
      "kind": "verify",
      "holder": "ada",
      "version": 1,
      "started_at": "2026-01-01T00:00:03.000Z",
      "outcome": "open"
    }"#;
const COMPLETED: &str = r#"  "result": {
    "version": 0,
    "id": "form-1",
    "outcome": "completed",
    "answered_by": "ada",
    "evidence": "/updates/runs/form-1/verify/attempt-1/evidence.md",
    "live_adoption": "pending"
  }"#;
const FAILED_APPLICATION: &str = r#"  "result": {
    "version": 0,
    "id": "form-1",
    "outcome": "failed",
    "failed_stage": "application",
    "answered_by": "ada",
    "effect": "unread",
    "live_adoption": "pending"
  }"#;
const FAILED_ASSIGNMENT: &str = r#"  "result": {
    "version": 0,
    "id": "form-1",
    "outcome": "failed",
    "failed_stage": "assignment",
    "live_adoption": "pending"
  }"#;
/// `kai`'s answer, which names no version, counted at 7 s under version 2, the first `kai` holds.
const KAI_COUNTED: &str = r#"  "answers": [
    {
      "name": "kai",
      "at": "2026-01-01T00:00:07.000Z",
      "verdict": "counted"
    }
  ]"#;
const KAI_APPLIED: &str = r#"    {
      "number": 2,
      "kind": "apply",
      "holder": "kai",
      "version": 2,
      "started_at": "2026-01-01T00:00:07.000Z",
      "ended_at": "2026-01-01T00:00:08.000Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/apply/attempt-1/evidence.md",
      "found": "present"
    }"#;
const KAI_VERIFIED: &str = r#"    {
      "number": 3,
      "kind": "verify",
      "holder": "kai",
      "version": 2,
      "started_at": "2026-01-01T00:00:08.000Z",
      "ended_at": "2026-01-01T00:00:09.250Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/verify/attempt-1/evidence.md",
      "found": "present",
      "revision": "4f2c"
    }"#;

/// A list member `name` of the read-out that holds `entries`.
fn list(name: &str, entries: &[&str]) -> String {
    format!("  \"{name}\": [\n{}\n  ]", entries.join(",\n"))
}

/// The text of a record of the request `form-1`, accepted at 2026-01-01T00:00:00.000Z, in
/// `state`, with the members `rest` behind `state`, as the read-out writes them.
fn whole(request: &str, state: &str, rest: &[String]) -> String {
    let mut members = vec![
        "  \"version\": 0".to_owned(),
        request.to_owned(),
        "  \"accepted_at\": \"2026-01-01T00:00:00.000Z\"".to_owned(),
        format!("  \"state\": \"{state}\""),
    ];
    members.extend(rest.iter().cloned());
    format!("{{\n{}\n}}\n", members.join(",\n"))
}

/// The text of a record in `state` with `holder`, and with the members `rest` behind
/// `successor`. The owner `ada` of the request's pair holds the duty under version 1; the
/// successor `lin` under version 2, by the duty's deadline at 20 s; and `kai` under version 2,
/// by a transfer at 5 s. `noor` holds it under version 1 with the successor `sol`, by the
/// resolution at 3 s of the address of the request that names no pair.
fn text(state: &str, holder: &str, rest: &[String]) -> String {
    let (request, number, versions, successor) = match holder {
        "ada" => (REQUEST, 1, VERSIONS, "lin"),
        "lin" => (REQUEST, 2, HANDED, "lin"),
        "noor" => (NO_PAIR, 1, RESOLVED, "sol"),
        _ => (REQUEST, 2, TRANSFERRED, "lin"),
    };
    let held = [
        format!("  \"holder\": \"{holder}\""),
        format!("  \"authority_version\": {number}"),
        versions.to_owned(),
        format!("  \"successor\": \"{successor}\""),
    ];
    whole(request, state, &[&held[..], rest].concat())
}

/// The text of a record whose request names no pair and whose address no resolution has
/// returned: it states no holder, no version beside `authority_version` 1 and no successor.
fn unassigned(state: &str, rest: &[String]) -> String {
    let number = "  \"authority_version\": 1".to_owned();
    whole(NO_PAIR, state, &[&[number][..], rest].concat())
}

/// The address resolved to `noor` at 3 s, whose instruction stands since 4 s, and whose answer
/// is awaited.
fn resolved() -> String {
    let awaited = AWAITED.replace("ada", "noor");
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER, &awaited]);
    text("held", "noor", &[open, list("instructions", &[NOOR_LAID])])
}

/// The owner's instruction stands since 1 s, and the owner's answer is awaited.
fn awaiting() -> String {
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER, AWAITED]);
    text("held", "ada", &[open, list("instructions", &[ADA_LAID])])
}

/// The duty passed to the successor at 20 s under version 2, whose install returned at 20.25 s,
/// whose instruction stands since 21 s, and whose answer is awaited.
fn handed() -> String {
    let awaited = AWAITED.replace("ada", "lin");
    let open = list("open", &[REQUEST_TIMER, &awaited]);
    let instructions = list("instructions", &[ADA_LAID, LIN_LAID]);
    let actions = list("actions", &[LIN_INSTALLED]);
    text("held", "lin", &[open, instructions, actions])
}

/// A transfer gave the duty to `kai` at 5 s under version 2, whose install returned at 5.25 s,
/// whose instruction stands since 6 s, and whose answer is awaited; no task has read the duty's
/// deadline.
fn transferred() -> String {
    let awaited = AWAITED.replace("ada", "kai");
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER, &awaited]);
    let instructions = list("instructions", &[ADA_LAID, KAI_LAID]);
    let actions = list("actions", &[KAI_INSTALLED]);
    text("held", "kai", &[open, instructions, actions])
}

/// The owner's instruction is not laid yet.
fn unlaid() -> String {
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER, LAY, AWAITED]);
    text("held", "ada", &[open])
}

/// The owner's answer counted at 2 s, and the application reads `open`.
fn applying() -> String {
    let open = list("open", &[REQUEST_TIMER, APPLY]);
    let actions = list("actions", &[APPLY_OPEN]);
    let instructions = list("instructions", &[ADA_LAID]);
    text(
        "held",
        "ada",
        &[open, instructions, ADA_COUNTED.into(), actions],
    )
}

/// The application ended at 3 s, and the verification reads `open`.
fn verifying() -> String {
    let open = list("open", &[REQUEST_TIMER, VERIFY]);
    let actions = list("actions", &[APPLIED, VERIFY_OPEN]);
    let instructions = list("instructions", &[ADA_LAID]);
    text(
        "held",
        "ada",
        &[open, instructions, ADA_COUNTED.into(), actions],
    )
}

/// The duty that a transfer gave to `kai` closed: `kai`'s answer counted at 7 s, the application
/// passed at 8 s, the verification at 9.25 s with the revision `4f2c`, and the reply wrote the
/// result in `kai`'s name.
fn transferred_verified() -> String {
    let rest = [
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("instructions", &[ADA_LAID, KAI_LAID]),
        KAI_COUNTED.into(),
        list("actions", &[KAI_INSTALLED, KAI_APPLIED, KAI_VERIFIED]),
        COMPLETED.replace("\"ada\"", "\"kai\""),
    ];
    text("closed", "kai", &rest)
}

/// The verification passed at 4.25 s with the revision `4f2c`, and the reply wrote the result.
fn verified() -> String {
    let rest = [
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("instructions", &[ADA_LAID]),
        ADA_COUNTED.into(),
        list("actions", &[APPLIED, VERIFIED]),
        COMPLETED.into(),
    ];
    text("closed", "ada", &rest)
}

/// The verifications failed three times, at 4.25 s with evidence that states the revision
/// `4f2c` and no finding, and at 6.25 s and 9.25 s with none, the second opened 1 second behind
/// the first's end and the third 2 seconds behind the second's (issue 135), so the application's
/// version
/// spent its reads (issue 30's D5): the reply wrote the result, failed at `verification` with the
/// effect `unread`, since no read stated the change present or absent.
fn failed_verification() -> String {
    let failed = "\"failed\",\n    \"failed_stage\": \"verification\"";
    let verify = VERIFIED.replace("completed", "failed");
    let again = |n: u64, from: &str, to: &str| {
        format!(
            "    {{\n      \"number\": {n},\n      \"kind\": \"verify\",\n      \
            \"holder\": \"ada\",\n      \"version\": 1,\n      \
            \"started_at\": \"2026-01-01T00:00:0{from}Z\",\n      \
            \"ended_at\": \"2026-01-01T00:00:0{to}Z\",\n      \"outcome\": \"failed\"\n    }}"
        )
    };
    let reads = format!(
        "{verify},\n{},\n{}",
        again(3, "5.250", "6.250"),
        again(4, "8.250", "9.250")
    );
    let unread = ",\n    \"effect\": \"unread\",\n    \"live_adoption\"";
    let result = COMPLETED
        .replace("\"completed\"", failed)
        .replace(
            ",\n    \"evidence\": \"/updates/runs/form-1/verify/attempt-1/evidence.md\",\n    \"live_adoption\"",
            unread,
        );
    verified()
        .replace(VERIFIED, &reads)
        .replace(COMPLETED, &result)
}

/// The request's deadline came over the owner's open application at 120 s (issue 30): the
/// application's entry ended `unknown` with the duty, and the close took version 2, which names
/// no holder, with its install open; the duty is closing at the application.
fn closing_over_the_application() -> String {
    let close = "\n    },\n    {\n      \"version\": 2,\n      \"cause\": \"close\",\n      \
        \"at\": \"2026-01-01T00:02:00.000Z\"\n    }\n  ]";
    let ended = APPLY_OPEN.replace(
        "\"outcome\": \"open\"",
        "\"ended_at\": \"2026-01-01T00:02:00.000Z\",\n      \"outcome\": \"unknown\",\n      \
         \"reason\": \"the duty ended while it was open\"",
    );
    let install = "    {\n      \"number\": 2,\n      \"kind\": \"install\",\n      \
        \"version\": 2,\n      \"started_at\": \"2026-01-01T00:02:00.000Z\",\n      \
        \"outcome\": \"open\"\n    }";
    let opened = "    {\n      \"kind\": \"install\",\n      \
        \"evidence\": \"/updates/runs/form-1/install\"\n    }";
    let rest = [
        "  \"authority_version\": 2".to_owned(),
        VERSIONS.replace("\n    }\n  ]", close),
        "  \"successor\": \"lin\"".to_owned(),
        list("open", &[opened]),
        list("instructions", &[ADA_LAID]),
        ADA_COUNTED.into(),
        list("actions", &[&ended, install]),
    ];
    whole(REQUEST, "closing", &rest)
}

/// The duty passed to the successor at 20 s, whose instruction stands since 21 s, and the
/// request's deadline closed the assignment: the reply is `open` with the item `reply`, or ended
/// with the member `result` where it wrote one, or with neither where it ended without one.
fn closed_in_the_assignment(reply: Option<&str>) -> String {
    let instructions = list("instructions", &[ADA_LAID, LIN_LAID]);
    let actions = list("actions", &[LIN_INSTALLED]);
    let rest = match reply {
        Some("open") => vec![list("open", &[REPLY]), instructions, actions],
        Some(result) => vec![instructions, actions, result.to_owned()],
        None => vec![instructions, actions],
    };
    text("closed", "lin", &rest)
}

/// The copies of the files the records name: the path as the record names it, the copy's name
/// and its text.
const ADA_MD: (&str, &str, &str) = (
    "/updates/assignments/ada/form-1.md",
    "ada.md",
    "# Assignment\n\nThe instruction of ada.\n",
);
const LIN_MD: (&str, &str, &str) = (
    "/updates/assignments/lin/form-1.md",
    "lin.md",
    "# Assignment\n\nThe instruction of lin.\n",
);
const KAI_MD: (&str, &str, &str) = (
    "/updates/assignments/kai/form-1.md",
    "kai.md",
    "# Assignment\n\nThe instruction of kai.\n",
);
const INSTALLED_MD: (&str, &str, &str) = (
    "/updates/runs/form-1/install/attempt-1/evidence.md",
    "install.md",
    "Installed version 2.\n",
);
const NOOR_MD: (&str, &str, &str) = (
    "/updates/assignments/noor/form-1.md",
    "noor.md",
    "# Assignment\n\nThe instruction of noor.\n",
);
const APPLIED_MD: (&str, &str, &str) = (
    "/updates/runs/form-1/apply/attempt-1/evidence.md",
    "apply.md",
    "Added the row.\n",
);
const VERIFIED_MD: (&str, &str, &str) = (
    "/updates/runs/form-1/verify/attempt-1/evidence.md",
    "verify.md",
    "- revision: 4f2c\n- found: present\n",
);

/// What `sha256sum` prints for the file at `path`: its digest, as 64 lower-case hex digits.
fn sha256sum(path: &Path) -> String {
    let output = Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("run sha256sum");
    assert!(output.status.success(), "sha256sum {}", path.display());
    let printed = String::from_utf8(output.stdout).expect("UTF-8 text");
    printed
        .split_whitespace()
        .next()
        .expect("a digest")
        .to_owned()
}

/// A whole checkpoint of the record `record` with the copies `copies`, in that order, its
/// manifest's lengths read from the files and its digests from `sha256sum`.
fn checkpoint(record: &str, copies: &[(&str, &str, &str)]) -> TempDir {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("files")).expect("lay files/");
    let record = dir.write("record.json", record);
    let stated = |path: &Path| {
        let bytes = fs::metadata(path).expect("a written file").len();
        (bytes, sha256sum(path))
    };
    let mut files = Vec::new();
    for (path, copy, text) in copies {
        let (bytes, sha256) = stated(&dir.write(&format!("files/{copy}"), text));
        let entry = serde_json::json!({
            "path": path, "copy": copy, "bytes": bytes, "sha256": sha256,
        });
        files.push(entry);
    }
    let (bytes, sha256) = stated(&record);
    let manifest = serde_json::json!({
        "version": 0,
        "record": { "bytes": bytes, "sha256": sha256 },
        "files": files,
    });
    dir.write("manifest.json", &format!("{manifest:#}\n"));
    dir
}

/// Runs `next` on `dir` with the arguments `at`, with both connection variables unset.
fn next(dir: &Path, at: &[&str]) -> Output {
    let bin = env!("CARGO_BIN_EXE_factory-runtime");
    Command::new("timeout")
        .args(["10", bin, "next", "--from"])
        .arg(dir)
        .args(at)
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE")
        .output()
        .expect("run the binary under timeout")
}

/// `next` printed `lines` at status 0, with nothing on the error stream.
#[track_caller]
fn printed(output: &Output, lines: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), lines);
    assert_eq!(stderr, "");
}

/// `next` refused at status 1 with the one line `line` and nothing on the output.
#[track_caller]
fn refused(output: &Output, line: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr, format!("factory-runtime: {line}\n"));
}

/// `next` refused a set taken outside a safe pause: `line`, and then the way on, which no moment
/// changes.
#[track_caller]
fn outside(output: &Output, line: &str) {
    let way =
        "; no --at changes this, and the way on is a new record from the installation once the \
               open item has ended";
    refused(output, &format!("{line}{way}"));
}

/// Group 3: the awaited answer, the install of the successor's version behind the duty's
/// deadline, and the
/// reply behind the request's deadline, from one directory; the present moment is behind both.
/// Rejects a reader that counts a deadline from its own start, which would print the answer
/// three times.
#[test]
fn an_awaited_answer_prints_answer_then_lay_then_reply_as_the_deadlines_fall_due() {
    let dir = checkpoint(&awaiting(), &[ADA_MD]);
    let at = |moment| ["--at", moment];
    let answer = "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:19.999Z")), answer);
    // Under issue 29 the handoff opens the install of the successor's version ahead of its
    // laying, so the next safe action is that install, in the successor's name; ahead of issue
    // 29 this line was `lay` for the successor.
    let install = "request: form-1\nnext: install lin /updates/runs/form-1/install version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), install);
    let reply = "request: form-1\nnext: reply /updates/result.json failed at assignment\nrevision: none read\n\
        open: reply /updates/result.json\n";
    printed(&next(dir.path(), &at("2026-01-01T00:02:00.000Z")), reply);
    printed(&next(dir.path(), &[]), reply);
    let usage = next(dir.path(), &["--at"]);
    assert_eq!(usage.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&usage.stdout), "");
    assert!(String::from_utf8_lossy(&usage.stderr).starts_with("usage:"));
    let offset = "2026-01-01T00:00:20.000+00:00";
    let line =
        format!("--at: expected a time of the form YYYY-MM-DDTHH:MM:SS.mmmZ, found {offset:?}");
    refused(&next(dir.path(), &["--at", offset]), &line);
    // A moment ahead of the last one the record states (the further run's C2) is refused with
    // both named, since `next` answers from the record as it stands; that last moment prints.
    let line = format!(
        "{}/record.json: the moment 2026-01-01T00:00:00.500Z of --at is ahead of \
         2026-01-01T00:00:01.000Z, the last moment the record shows reached",
        dir.path().display()
    );
    refused(&next(dir.path(), &at("2026-01-01T00:00:00.500Z")), &line);
    printed(&next(dir.path(), &at("2026-01-01T00:00:01.000Z")), answer);
    let dir = checkpoint(&handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let answer = "request: form-1\nnext: answer lin version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\nopen: answer lin\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:30.000Z")), answer);
    // A duty that a transfer gave to another name: its answer under version 2 ahead of the
    // duty's deadline, and behind it the successor's install of version 3, since the
    // deadline hands the duty over from whoever holds it. Rejects a reader that takes the
    // deadline for the owner's alone, and one that hands the duty over under the same version.
    let dir = checkpoint(&transferred(), &[ADA_MD, KAI_MD, INSTALLED_MD]);
    let answer = "request: form-1\nnext: answer kai version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer kai\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:19.999Z")), answer);
    let install = "request: form-1\nnext: install lin /updates/runs/form-1/install version 3\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), install);
    // A duty whose address resolved to a holder and a successor that the request does not name:
    // the answer in that holder's name, and behind the duty's deadline the install of that
    // successor's version. Rejects a reader that takes the successor from the request alone.
    let dir = checkpoint(&resolved(), &[NOOR_MD]);
    let answer = "request: form-1\nnext: answer noor version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer noor\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:19.999Z")), answer);
    let install = "request: form-1\nnext: install sol /updates/runs/form-1/install version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), install);
}

/// `next` whose lines cannot be written, its output on `/dev/full`, ends at status 1 with one line
/// on the error stream (the panel round's C13). Rejects a print that panics at status 101.
#[test]
fn lines_that_cannot_be_written_end_next_at_status_1() {
    let dir = checkpoint(&awaiting(), &[ADA_MD]);
    let full = fs::OpenOptions::new().write(true).open("/dev/full");
    let output = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["next", "--from"])
        .arg(dir.path())
        .args(["--at", "2026-01-01T00:00:19.999Z"])
        .stdout(full.expect("open /dev/full"))
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let line =
        "factory-runtime: the lines could not be written: No space left on device (os error 28)\n";
    assert_eq!(String::from_utf8_lossy(&output.stderr), line);
}

/// `next` starts no runtime (round 1's C39): with the runtime's worker threads set to 0, which
/// stops a runtime at its start, the usage error of `next` ends at status 2 with the usage, and the
/// awaited answer prints. Rejects a `next` dispatched on the runtime.
#[test]
fn next_starts_no_runtime() {
    let dir = checkpoint(&awaiting(), &[ADA_MD]);
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory-runtime"));
        command.args(["next", "--from"]).arg(dir.path()).args(args);
        command.env("TOKIO_WORKER_THREADS", "0");
        command
            .env_remove("TEMPORAL_ADDRESS")
            .env_remove("TEMPORAL_NAMESPACE");
        command.output().expect("run the binary")
    };
    let usage = run(&["--at"]);
    assert_eq!(usage.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&usage.stdout), "");
    assert!(String::from_utf8_lossy(&usage.stderr).starts_with("usage:"));
    let answer = "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n";
    printed(&run(&["--at", "2026-01-01T00:00:19.999Z"]), answer);
}

/// Without `--at`, the present moment is read behind the check of the set (round 1's C2), so a
/// deadline that falls due during the check counts. The clock given to `checkpoint::next` here
/// removes the manifest as it is read and gives the duty's deadline, and the successor's install
/// prints: the check ran ahead of the clock. Rejects a reader that reads its moment ahead of the
/// check, which then finds no manifest. A clock behind the record is refused as the clock's, with
/// `--at` and the clock named: rejects a refusal that gives that moment as the caller's own.
#[test]
fn the_present_moment_is_read_behind_the_check_of_the_set() {
    let dir = checkpoint(&awaiting(), &[ADA_MD]);
    let clock = || {
        fs::remove_file(dir.path().join("manifest.json")).expect("remove the manifest");
        moment("2026-01-01T00:00:20.000Z")
    };
    let lines =
        checkpoint::next(dir.path(), None, clock).expect("the check ran ahead of the clock");
    // Under issue 29 the handoff opens the install of the successor's version ahead of its
    // laying, so the next safe action is that install, in the successor's name.
    let install = "request: form-1\nnext: install lin /updates/runs/form-1/install version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    assert_eq!(lines, install);
    // A clock behind the record's last moment, as on a host whose clock is behind the writing
    // host's: the refusal says the moment is the clock's and names `--at` and the clock.
    let dir = checkpoint(&awaiting(), &[ADA_MD]);
    let behind = || moment("2026-01-01T00:00:00.500Z");
    let line = format!(
        "{}/record.json: the moment 2026-01-01T00:00:00.500Z of this host's clock is ahead of \
         2026-01-01T00:00:01.000Z, the last moment the record shows reached: give --at a moment at \
         or behind it, or set the clock",
        dir.path().display()
    );
    assert_eq!(checkpoint::next(dir.path(), None, behind), Err(line));
}

/// Group 3, the transfer's record by the built binary: the duty that a transfer gave to `kai`
/// once, its text built here by the transition function, prints `kai`'s awaited answer under
/// version 2 with both deadlines open, and behind the duty's deadline the successor's install
/// of version 3; the same duty ahead of its install's return keeps that install open, and ahead
/// of `kai`'s laying that laying, and each is refused with it named; and a transfer that expects another version leaves the owner's answer under
/// version 1. Rejects a reader that prints the request's owner or the first version for a duty
/// that changed hands, one that takes a transfer's laying for a safe pause, and one that counts a
/// refused transfer.
#[test]
fn a_duty_behind_a_transfer_prints_the_answer_under_the_holder_and_version_that_stand() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let transfer = |record: &Record, expect| {
        let event = Event::Transfer {
            to: "kai".to_owned(),
            expect,
        };
        record::transition(record.clone(), &event, moment("2026-01-01T00:00:05.000Z"))
    };
    let laid = Event::Laid {
        name: "kai".to_owned(),
        version: 2,
        ended: Laying::Laid,
    };
    // The install of version 2 returned at 5.25 s (issue 29), ahead of `kai`'s laying.
    let installed = Event::Installed {
        number: 1,
        ended: Acted::Completed("/updates/runs/form-1/install/attempt-1/evidence.md".into()),
    };
    let moving = transfer(&start, 1);
    let unlaid = record::transition(
        moving.clone(),
        &installed,
        moment("2026-01-01T00:00:05.250Z"),
    );
    let moved = record::transition(unlaid.clone(), &laid, moment("2026-01-01T00:00:06.000Z"));
    let at = |moment| ["--at", moment];
    let dir = checkpoint(&moved.read_out(), &[ADA_MD, KAI_MD, INSTALLED_MD]);
    let answer = "request: form-1\nnext: answer kai version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer kai\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:06.000Z")), answer);
    let install = "request: form-1\nnext: install lin /updates/runs/form-1/install version 3\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), install);
    let dir = checkpoint(&moving.read_out(), &[ADA_MD]);
    let line = format!(
        "{}/record.json: the record keeps open: install /updates/runs/form-1/install",
        dir.path().display()
    );
    outside(&next(dir.path(), &at("2026-01-01T00:00:05.000Z")), &line);
    let dir = checkpoint(&unlaid.read_out(), &[ADA_MD, INSTALLED_MD]);
    let line = format!(
        "{}/record.json: the record keeps open: lay kai /updates/assignments/kai/form-1.md",
        dir.path().display()
    );
    outside(&next(dir.path(), &at("2026-01-01T00:00:05.250Z")), &line);
    let dir = checkpoint(&transfer(&start, 2).read_out(), &[ADA_MD]);
    let answer = "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:05.000Z")), answer);
    // A transfer to the successor at 5 s, its laying at 6 s and a task at 20 s, which reads the
    // duty's deadline and raises no version, since the successor holds the duty (the panel
    // round's C14): a moment ahead of that deadline is refused with it named, though no entry
    // states it, and at the deadline `next` prints the successor's answer under version 2.
    let to_lin = Event::Transfer {
        to: "lin".to_owned(),
        expect: 1,
    };
    let lin_laid = Event::Laid {
        name: "lin".to_owned(),
        version: 2,
        ended: Laying::Laid,
    };
    let history = [
        (to_lin, "2026-01-01T00:00:05.000Z"),
        (installed, "2026-01-01T00:00:05.250Z"),
        (lin_laid, "2026-01-01T00:00:06.000Z"),
        (
            Event::Due(record::Deadline::Duty),
            "2026-01-01T00:00:20.000Z",
        ),
    ];
    let read = history.iter().fold(start, |r, (event, t)| {
        record::transition(r, event, moment(t))
    });
    assert_eq!(read.version(), 2);
    let dir = checkpoint(&read.read_out(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let line = format!(
        "{}/record.json: the moment 2026-01-01T00:00:19.999Z of --at is ahead of \
         2026-01-01T00:00:20.000Z, the last moment the record shows reached",
        dir.path().display()
    );
    refused(&next(dir.path(), &at("2026-01-01T00:00:19.999Z")), &line);
    let answer = "request: form-1\nnext: answer lin version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\nopen: answer lin\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), answer);
}

/// Group 3: a closed duty whose reply wrote the result prints `none` with the result's path and
/// the revision its verification read, a passed one and a failed one alike; one that the
/// request's deadline closed ahead of any verification prints that no revision was read; and one
/// whose reply ended with no result, failed or completed, says that the record holds none, with no
/// cause and nothing of the disk. Rejects a line that names a cause the record does not hold, and
/// one that says how the duty ended for a failed duty alone.
/// A revision that holds a line feed and an escape prints both escaped: rejects a raw print.
#[test]
fn a_closed_duty_whose_reply_ended_prints_none_with_the_result_and_the_revision() {
    let copies = [ADA_MD, APPLIED_MD, VERIFIED_MD];
    let dir = checkpoint(&verified(), &copies);
    printed(
        &next(dir.path(), &[]),
        "request: form-1\nnext: none completed /updates/result.json\nrevision: 4f2c\n",
    );
    // A revision that holds a line feed and an escape prints on its one line with both escaped.
    let forged = verified().replace("\"4f2c\"", "\"4f2c\\nopen: x\\u001b[31m\"");
    let lines = "request: form-1\nnext: none completed /updates/result.json\nrevision: 4f2c\\nopen: x\\u{1b}[31m\n";
    printed(&next(checkpoint(&forged, &copies).path(), &[]), lines);
    // A verification that failed with evidence: the revision is the one it read, and its
    // evidence is a file the record names. Rejects a revision of a passed verification alone.
    let dir = checkpoint(&failed_verification(), &copies);
    printed(
        &next(dir.path(), &[]),
        "request: form-1\nnext: none failed at verification /updates/result.json; the effect is \
         unread, which says nothing of the target: read the target ahead of any further request\n\
         revision: 4f2c\n",
    );
    // A duty whose laying failed names no file: its checkpoint holds no copy, and reads the same
    // with no `files/` directory.
    let unlaid_closed = text("closed", "ada", &[FAILED_ASSIGNMENT.into()]);
    let dir = checkpoint(&unlaid_closed, &[]);
    fs::remove_dir(dir.path().join("files")).expect("remove files/");
    printed(
        &next(dir.path(), &[]),
        "request: form-1\nnext: none failed at assignment /updates/result.json\nrevision: none read\n",
    );
    let dir = checkpoint(
        &closed_in_the_assignment(Some(FAILED_ASSIGNMENT)),
        &[ADA_MD, LIN_MD, INSTALLED_MD],
    );
    printed(
        &next(dir.path(), &[]),
        "request: form-1\nnext: none failed at assignment /updates/result.json\nrevision: none read\n",
    );
    let dir = checkpoint(
        &closed_in_the_assignment(None),
        &[ADA_MD, LIN_MD, INSTALLED_MD],
    );
    let spent =
        "request: form-1\nnext: none failed at assignment /updates/result.json; the record \
        holds no result, since the reply ended without one\nrevision: none read\n";
    printed(&next(dir.path(), &[]), spent);
    // The completed duty, its reply ended with no result: the read-out holds no member `result`.
    let unwritten = edited(&verified(), &format!(",\n{COMPLETED}"), "");
    let dir = checkpoint(&unwritten, &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    printed(
        &next(dir.path(), &[]),
        "request: form-1\nnext: none completed /updates/result.json; the record holds no result, \
         since the reply ended without one\nrevision: 4f2c\n",
    );
    // The spent reply of the failed duty with its request in a directory of the test, where a file
    // stands at the result's path: the line is the read-out's, and the same.
    let place = TempDir::new();
    let root = format!("{}/updates/", place.path().display());
    fs::create_dir(place.path().join("updates")).expect("lay updates/");
    place.write("updates/result.json", "a result that a reply published\n");
    let moved = |text: &str| text.replace("/updates/", &root);
    let copies = [ADA_MD, LIN_MD, INSTALLED_MD].map(|(path, copy, text)| (moved(path), copy, text));
    let copies: Vec<(&str, &str, &str)> = copies
        .iter()
        .map(|(p, c, t)| (p.as_str(), *c, *t))
        .collect();
    let dir = checkpoint(&moved(&closed_in_the_assignment(None)), &copies);
    printed(&next(dir.path(), &[]), &moved(spent));
}

/// Group 3: a duty closed over its open application. Where the close's install did not return, the
/// line says that the effect is unread and that the target is read first, whether the reply wrote
/// the result or ended without one; where the close's read found the change absent, it does not.
/// Rejects a line that reads as leave to ask for the change again, one that says it for a written
/// result alone, and one that says it for every failed duty.
#[test]
fn none_over_an_unread_effect_says_that_the_target_is_read_first() {
    let at = moment("2026-01-01T00:02:00.000Z");
    let installed = |ended| Event::Installed { number: 2, ended };
    let lost = || installed(Acted::Unknown("it missed its heartbeat".to_owned()));
    let absent = Read::Failed(Some(Reading {
        evidence: VERIFIED_MD.0.into(),
        revision: None,
        found: Some("absent".to_owned()),
    }));
    let returned = installed(Acted::Completed(INSTALLED_MD.0.into()));
    let read = Event::Verified {
        number: 3,
        ended: absent,
    };
    let unread = "; the effect is unread, which says nothing of the target: read the target \
                  ahead of any further request";
    let unwritten = "; the record holds no result, since the reply ended without one";
    for (close, ok, words) in [
        (vec![lost()], true, unread.to_owned()),
        (vec![lost()], false, format!("{unwritten}{unread}")),
        (vec![returned, read], true, String::new()),
    ] {
        let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        let answered = Event::answer_of(br#"{"name": "ada"}"#);
        let start = record::task(start, vec![answered], moment("2026-01-01T00:00:02.000Z"));
        let deadline = [Event::Due(record::Deadline::Request)].into_iter();
        let events = deadline.chain(close).chain([Event::Replied { ok }]);
        let built = events.fold(start, |record, event| record::task(record, vec![event], at));
        let copies = [ADA_MD, INSTALLED_MD, VERIFIED_MD];
        let dir = checkpoint(&built.read_out(), &copies[..built.files().len()]);
        let line = format!("next: none failed at application /updates/result.json{words}");
        let lines = format!("request: form-1\n{line}\nrevision: none read\n");
        printed(&next(dir.path(), &[]), &lines);
    }
}

/// Group 3: a record outside a safe pause is refused with the open item named: the resolution
/// of an unassigned duty's address, the owner's
/// instruction not yet laid, the application that reads `open`, and a duty that the request's
/// deadline closes over its open application, whose close's read is to come (issue 30).
/// Each line says that no `--at` changes it and what the way on is, also at a moment behind the
/// request's deadline. Rejects a reader that names an action over an unseen end, one that takes an
/// unassigned duty for a safe pause, one that takes a due deadline ahead of the pause, and a
/// refusal that leaves its reader to try another moment.
#[test]
fn a_record_outside_a_safe_pause_is_refused_with_the_open_item_named() {
    let cases = [
        (
            unassigned("unassigned", &[list("open", &[REQUEST_TIMER, RESOLVE])]),
            vec![],
            "the record keeps open: resolve",
        ),
        (
            unlaid(),
            vec![],
            "the record keeps open: lay ada /updates/assignments/ada/form-1.md",
        ),
        (
            applying(),
            vec![ADA_MD],
            "the record keeps open: apply /updates/runs/form-1/apply",
        ),
        (
            closing_over_the_application(),
            vec![ADA_MD],
            "the duty closes at the application: its close's read fixes the result, or its close's \
             install ends without returning, which fixes `unread` with no read",
        ),
    ];
    for (record, copies, item) in cases {
        let dir = checkpoint(&record, &copies);
        let line = format!("{}: {item}", dir.path().join("record.json").display());
        // The second moment is behind the request's deadline, 120 s behind the acceptance.
        for at in ["2026-01-01T00:00:10.000Z", "2026-01-01T00:02:01.000Z"] {
            outside(&next(dir.path(), &["--at", at]), &line);
        }
    }
}

/// The digest of the three letters `abc` in NIST's worked example of SHA-256.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// Group 2: the digest's function gives NIST's value for `abc`, and for a file longer than the
/// piece it reads in the value that `sha256sum` prints. Rejects a digest of the first piece
/// alone, and one of another function.
#[test]
fn the_digest_is_nists_for_abc_and_sha256sums_for_a_long_file() {
    assert_eq!(
        checkpoint::sha256(b"abc".as_slice()).unwrap(),
        (3, ABC.to_owned())
    );
    let dir = TempDir::new();
    let text: String = (0..20_000).map(|n| format!("line {n:05}\n")).collect();
    let long = dir.write("long.txt", &text);
    let file = fs::File::open(&long).expect("open the long file");
    let (bytes, digest) = checkpoint::sha256(file).expect("a digest");
    assert_eq!(bytes, 220_000);
    assert_eq!(digest, sha256sum(&long));
}

/// The hand check that `docs/MIGRATION.md` gives, as its section "Checking a copy by hand" holds
/// it on one line.
const BY_HAND: &str = r#"list=$(jq -r '"\(.record.sha256)  record.json", (.files[] | "\(.sha256)  files/\(.copy)")' manifest.json) && printf '%s\n' "$list" | sha256sum --strict -c"#;

/// Group 2: the document's hand check prints `OK` for each file of a whole set and ends above
/// status 0 where a copy is changed, where `jq` fails behind its first line, which `sha256sum`
/// passes, and where an entry states no digest. Rejects a document whose command names a field of
/// another name than the manifest's, or reads no copy, and one that ends as `sha256sum` does over
/// what `jq` printed ahead of its failure.
#[test]
fn the_documents_hand_check_passes_a_whole_set_and_fails_a_changed_copy() {
    let document = include_str!("../docs/MIGRATION.md");
    assert!(
        document.contains(&format!("\n    {BY_HAND}\n")),
        "the document holds it"
    );
    let dir = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    let by_hand = || {
        let mut command = Command::new("sh");
        // `sha256sum -c` translates its `OK`, so the child runs in the C locale on every host.
        let command = command.args(["-c", BY_HAND]).current_dir(dir.path());
        command.env("LC_ALL", "C").output().expect("run sh")
    };
    let whole = by_hand();
    assert_eq!(whole.status.code(), Some(0));
    let oks = "record.json: OK\nfiles/ada.md: OK\nfiles/apply.md: OK\nfiles/verify.md: OK\n";
    assert_eq!(String::from_utf8_lossy(&whole.stdout), oks);
    let changed = "- revision: 9e01\n- found: present\n";
    fs::write(dir.path().join("files/verify.md"), changed).expect("change a copy");
    assert_eq!(by_hand().status.code(), Some(1));
    fs::write(dir.path().join("files/verify.md"), VERIFIED_MD.2).expect("restore the copy");
    manifest(dir.path(), |m| m["files"][2] = 3.into());
    assert_ne!(by_hand().status.code(), Some(0));
    manifest(dir.path(), |m| {
        m["files"][2] = serde_json::json!({ "copy": "verify.md" })
    });
    assert_ne!(by_hand().status.code(), Some(0));
}

/// The checkpoint of the closed duty with three copies, behind `damage`, refused with `line`,
/// in which `{dir}` stands for the checkpoint's directory.
#[track_caller]
fn damaged(damage: impl FnOnce(&Path), line: &str) {
    let dir = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    damage(dir.path());
    let line = line.replace("{dir}", &dir.path().display().to_string());
    refused(&next(dir.path(), &[]), &line);
}

/// As [`damaged`], for a manifest behind `change` whose refusal is one line that names the
/// manifest and begins with `start`; the JSON reader's own words end it.
#[track_caller]
fn misread(change: impl FnOnce(&mut serde_json::Value), start: &str) {
    let dir = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    manifest(dir.path(), change);
    let output = next(dir.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!("factory-runtime: {}/manifest.json: ", dir.path().display());
    assert!(stderr.starts_with(&format!("{named}{start}")), "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
}

/// The manifest of `dir` behind `change`, written back.
fn manifest(dir: &Path, change: impl FnOnce(&mut serde_json::Value)) {
    let path = dir.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read the manifest")).unwrap();
    change(&mut manifest);
    fs::write(&path, format!("{manifest:#}\n")).expect("write the manifest");
}

type Contents = Vec<(String, Option<Vec<u8>>)>;
/// Each entry under `dir`, a file with its bytes and a directory with none, in the order of their
/// paths.
fn contents(dir: &Path) -> Contents {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).expect("list the directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            entries.push((path.display().to_string(), None));
            entries.extend(contents(&path));
        } else {
            let bytes = fs::read(&path).expect("a file");
            entries.push((path.display().to_string(), Some(bytes)));
        }
    }
    entries.sort();
    entries
}

/// Group 2: a whole set passes, and each damaged one is refused with the file named. The copy
/// of another revision at an equal length and the record changed in one byte pass every check
/// of names and lengths. A set with its record and a copy damaged names the record, which D2's
/// order reads first, by its digest and ahead of its read-in. An unknown key that holds an escape
/// and a line feed is refused in one line, both escaped.
#[test]
fn a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named() {
    let whole = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    let before = contents(whole.path());
    assert_eq!(next(whole.path(), &[]).status.code(), Some(0));
    assert_eq!(contents(whole.path()), before, "next changed no file");
    // An application and a verification that state one evidence file: the record names that
    // path once, and the set with its one copy is whole.
    let shared = verified().replace(APPLIED_MD.0, VERIFIED_MD.0);
    let once = checkpoint(&shared, &[ADA_MD, VERIFIED_MD]);
    assert_eq!(next(once.path(), &[]).status.code(), Some(0));
    // Two evidence files with one copy between them: refused by the second entry's `copy`.
    // Rejects a check that takes one copy for two entries because their bytes agree.
    let shared = (VERIFIED_MD.0, APPLIED_MD.1, APPLIED_MD.2);
    let one_copy = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, shared]);
    let line = format!(
        "{}/manifest.json: field `files[2].copy`: expected a copy of its own, found \
         \"apply.md\", which files[1] names",
        one_copy.path().display()
    );
    refused(&next(one_copy.path(), &[]), &line);
    // One file under two spellings, the application's evidence and the verification's, with an
    // entry for the first spelling: refused with the record named, ahead of the entries. Rejects
    // a list of the record's paths that takes two spellings for one path.
    let spelled = "/updates/runs/form-1//verify/attempt-1/evidence.md";
    let twice = checkpoint(
        &verified().replace(APPLIED_MD.0, spelled),
        &[ADA_MD, (spelled, VERIFIED_MD.1, VERIFIED_MD.2)],
    );
    let line = format!(
        "{}/record.json: it names one file under two spellings, {spelled} and {}",
        twice.path().display(),
        VERIFIED_MD.0
    );
    refused(&next(twice.path(), &[]), &line);
    // A duty that came back to `ada`: transfers to `kai` at 5 s and back at 7 s, each install
    // returned and each holder's instruction laid, so the record names `ada`'s instruction twice.
    // Its set holds the path once, at its first place; one with an entry for each naming is
    // refused by the entry that gives the path again. Rejects a check that takes a path twice.
    let installed = |number| Event::Installed {
        number,
        ended: Acted::Completed(INSTALLED_MD.0.into()),
    };
    let laid = |name: &str, version| Event::Laid {
        name: name.to_owned(),
        version,
        ended: Laying::Laid,
    };
    let transfer = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let history = [
        (transfer("kai", 1), "05.000"),
        (installed(1), "05.250"),
        (laid("kai", 2), "06.000"),
        (transfer("ada", 2), "07.000"),
        (installed(2), "07.250"),
        (laid("ada", 3), "08.000"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let back = history.iter().fold(start, |r, (event, t)| {
        record::transition(r, event, moment(&format!("2026-01-01T00:00:{t}Z")))
    });
    let back = back.read_out();
    let came_back = checkpoint(&back, &[ADA_MD, KAI_MD, INSTALLED_MD]);
    assert_eq!(next(came_back.path(), &[]).status.code(), Some(0));
    let again = (ADA_MD.0, "ada-again.md", ADA_MD.2);
    let each = checkpoint(&back, &[ADA_MD, KAI_MD, again, INSTALLED_MD]);
    let line = format!(
        "{}/manifest.json: entry files[2] gives /updates/assignments/ada/form-1.md, which files[0] \
         gives already",
        each.path().display()
    );
    refused(&next(each.path(), &[]), &line);
    let write = |name: &'static str, text: &'static str| {
        move |dir: &Path| fs::write(dir.join(name), text).expect("write over a file")
    };
    damaged(
        |dir| fs::remove_file(dir.join("files/apply.md")).expect("remove a copy"),
        "{dir}/files/apply.md: No such file or directory (os error 2)",
    );
    damaged(
        write("files/verify.md", "- revision: 9e01\n- found: present\n"),
        "{dir}/files/verify.md: its SHA-256 is not the one the manifest states",
    );
    damaged(
        write("files/verify.md", "- revision: 9e01\n"),
        "{dir}/files/verify.md: 17 bytes, where the manifest states 34",
    );
    damaged(
        write("files/ada.md", "# Assignment\n"),
        "{dir}/files/ada.md: 13 bytes, where the manifest states 38",
    );
    damaged(
        |dir| {
            // An instruction laid a millisecond later: a record the read-in takes, which the
            // digest alone refuses.
            let text = verified().replacen("T00:00:01.000Z", "T00:00:01.001Z", 1);
            fs::write(dir.join("record.json"), text).expect("change the record")
        },
        "{dir}/record.json: its SHA-256 is not the one the manifest states",
    );
    damaged(
        |dir| {
            // Two files damaged, the record into a text of equal length that is no read-out:
            // the check holds the record to the manifest ahead of its read-in and of any copy.
            let text = verified().replace("\"state\": \"closed\"", "\"state\": \"opened\"");
            fs::write(dir.join("record.json"), text).expect("change the record");
            fs::remove_file(dir.join("files/apply.md")).expect("remove a copy")
        },
        "{dir}/record.json: its SHA-256 is not the one the manifest states",
    );
    damaged(
        |dir| {
            manifest(dir, |m| {
                let digest = m["files"][2]["sha256"].as_str().unwrap().to_uppercase();
                assert_ne!(m["files"][2]["sha256"], digest, "the digest holds a letter");
                m["files"][2]["sha256"] = digest.into();
            })
        },
        // `sha256sum` prints 3597de9c...4a83 for the copy; the manifest states it in upper case.
        "{dir}/manifest.json: field `files[2].sha256`: expected 64 digits of 0-9a-f, found \
         \"3597DE9CDFB53827025FF3D4FFF80AD1FFD48A61425D6B60FF08AD79BFE64A83\"",
    );
    misread(
        |m| {
            let stated = m["record"]["sha256"].as_str().unwrap().to_owned();
            m["record"]["sha256"] = format!("sha256:{stated}").into();
        },
        "field `record.sha256`: expected 64 digits of 0-9a-f, found \"sha256:",
    );
    damaged(
        |dir| manifest(dir, |m| m["version"] = 1.into()),
        "{dir}/manifest.json: field `version`: expected 0, found 1",
    );
    damaged(
        |dir| manifest(dir, |m| m["signed"] = true.into()),
        "{dir}/manifest.json: field `signed`: unknown field",
    );
    damaged(
        |dir| manifest(dir, |m| _ = m.as_object_mut().unwrap().remove("files")),
        "{dir}/manifest.json: field `files`: missing",
    );
    damaged(
        |dir| manifest(dir, |m| _ = m.as_object_mut().unwrap().remove("record")),
        "{dir}/manifest.json: field `record`: missing",
    );
    misread(
        |m| m["record"]["signed"] = true.into(),
        "field `record`: unknown field `signed`",
    );
    misread(
        |m| m["record"]["\u{1b}[2J\nfactory-runtime: ok"] = 1.into(),
        "field `record`: unknown field `\\u{1b}[2J\\nfactory-runtime: ok`",
    );
    damaged(
        |dir| manifest(dir, |m| m["files"][0]["signed"] = true.into()),
        "{dir}/manifest.json: field `files[0].signed`: unknown field",
    );
    damaged(
        |dir| {
            manifest(dir, |m| {
                _ = m["files"][1].as_object_mut().unwrap().remove("bytes")
            })
        },
        "{dir}/manifest.json: field `files[1].bytes`: missing",
    );
    damaged(
        |dir| manifest(dir, |m| m["files"][2]["bytes"] = "34".into()),
        "{dir}/manifest.json: field `files[2].bytes`: expected a whole number, found \"34\"",
    );
    damaged(
        |dir| {
            // Another spelling of the first path: the paths are compared as the record names them.
            let spelled = "/updates/assignments/ada//form-1.md";
            manifest(dir, |m| m["files"][0]["path"] = spelled.into())
        },
        "/updates/assignments/ada/form-1.md: the record names it, and no entry of the manifest \
         gives it",
    );
    damaged(
        |dir| manifest(dir, |m| _ = m["files"].as_array_mut().unwrap().remove(1)),
        "/updates/runs/form-1/apply/attempt-1/evidence.md: the record names it, and no entry of \
         the manifest gives it",
    );
    damaged(
        |dir| manifest(dir, |m| m["files"].as_array_mut().unwrap().swap(1, 2)),
        "{dir}/manifest.json: entry files[1] gives /updates/runs/form-1/verify/attempt-1/evidence.md, \
         where the record names /updates/runs/form-1/apply/attempt-1/evidence.md at that place",
    );
    damaged(
        |dir| {
            manifest(dir, |m| {
                let extra = m["files"][0].clone();
                m["files"].as_array_mut().unwrap().push(extra);
                m["files"][3]["path"] = "/updates/result.json".into();
                m["files"][3]["copy"] = "result.json".into();
            })
        },
        "{dir}/manifest.json: an entry gives /updates/result.json, which is no instruction's file \
         and no evidence of the record",
    );
    damaged(
        |dir| manifest(dir, |m| m["files"][0]["copy"] = "../ada.md".into()),
        "{dir}/manifest.json: field `files[0].copy`: expected a copy that is one file name with \
         no separator, found \"../ada.md\"",
    );
}

/// The checkpoint of the closed duty with three copies, behind `damage`, refused with `line` by
/// `next` within ten seconds, in which `{dir}` stands for the checkpoint's directory.
#[track_caller]
fn refused_at_once(damage: impl FnOnce(&Path), line: &str) {
    let dir = checkpoint(&verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    damage(dir.path());
    let line = line.replace("{dir}", &dir.path().display().to_string());
    refused(&next(dir.path(), &[]), &line);
}

/// Group 2: an entry that is no plain file is refused by name ahead of its open. A named pipe at
/// `record.json`, which an open would wait on for a writer without end, is refused at once, and
/// a link at a copy whose target holds the copy's bytes is refused. Rejects a check that opens
/// an entry with no look at its kind, or follows a link.
#[test]
fn an_entry_that_is_no_plain_file_is_refused_by_name_ahead_of_its_open() {
    refused_at_once(
        |dir| {
            fs::remove_file(dir.join("record.json")).expect("remove the record");
            let made = Command::new("mkfifo").arg(dir.join("record.json")).status();
            assert!(made.expect("run mkfifo").success(), "a named pipe");
        },
        "{dir}/record.json: expected a plain file, found a named pipe",
    );
    refused_at_once(
        |dir| {
            fs::rename(dir.join("files/ada.md"), dir.join("ada.md")).expect("move a copy");
            std::os::unix::fs::symlink("../ada.md", dir.join("files/ada.md")).expect("a link");
        },
        "{dir}/files/ada.md: expected a plain file, found a link",
    );
}

/// Group 2: a set whose `files` is a link to a directory that holds every copy whole, which was
/// moved out of the set, is refused with `files` named. Rejects a check that holds each copy and
/// not the directory that holds them, which takes the copies from outside the set.
#[test]
fn a_set_whose_files_directory_is_a_link_is_refused_with_it_named() {
    let outside = TempDir::new();
    let moved = outside.path().join("moved");
    refused_at_once(
        |dir| {
            fs::rename(dir.join("files"), &moved).expect("move the copies out");
            std::os::unix::fs::symlink(&moved, dir.join("files")).expect("a link");
        },
        "{dir}/files: expected a directory that is no link",
    );
}

/// Group 2: a `record.json` longer than the manifest states is refused with both counts ahead of
/// its read. It is a sparse file of a tebibyte, which a read of it whole would ask memory for:
/// rejects a check that reads a file whole ahead of comparing its length.
#[test]
fn a_record_longer_than_the_manifest_states_is_refused_by_its_length_ahead_of_its_read() {
    let tebibyte: u64 = 1 << 40;
    let line = format!(
        "{{dir}}/record.json: {tebibyte} bytes, where the manifest states {}",
        verified().len()
    );
    let grow = |dir: &Path| {
        let record = fs::OpenOptions::new()
            .write(true)
            .open(dir.join("record.json"));
        record
            .and_then(|file| file.set_len(tebibyte))
            .expect("grow the record");
    };
    refused_at_once(grow, &line);
}

/// Group 2: the scan of the duty's trees opens an instruction with no wait and reads a bounded
/// one. By hand: a named pipe with no writer at a holder's instruction, and a file of 262,145
/// bytes there, each end `next --trees` at status 1 with the file named and nothing on the output,
/// inside the ten seconds that `next` is run for; one of 262,144 bytes that states version 2 is
/// told, and a link to it is refused. Rejects a scan that opens by path and waits for a writer, one
/// that reads a file of any length whole, and one that follows a link.
#[test]
fn an_instruction_of_the_trees_that_is_a_pipe_or_too_long_is_refused_at_once() {
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let ada = work.path().join("assignments/ada/form-1.md");
    let dir = checkpoint(&text, &[(ada.to_str().unwrap(), ADA_MD.1, ADA_MD.2)]);
    let kai = work.path().join("assignments/kai/form-1.md");
    fs::create_dir(kai.parent().unwrap()).expect("lay a directory");
    let trees = ["--at", "2026-01-01T00:00:10.000Z", "--trees"];
    let line = |problem: &str| format!("{}: {problem}", kai.display());

    let made = Command::new("mkfifo").arg(&kai).status();
    assert!(made.expect("run mkfifo").success(), "a named pipe");
    refused(&next(dir.path(), &trees), &line("expected a plain file"));

    fs::remove_file(&kai).expect("remove the pipe");
    let long = format!("- authority: 2\n{}", "a".repeat(262_130));
    fs::write(&kai, &long).expect("lay a long file");
    let problem = "expected at most 262144 bytes, found more";
    refused(&next(dir.path(), &trees), &line(problem));

    fs::write(&kai, &long[..262_144]).expect("lay the longest file");
    let told = next(dir.path(), &trees);
    let printed = String::from_utf8_lossy(&told.stdout);
    let states = line("it states authority version 2, for the holder kai");
    assert!(printed.contains(&states), "{told:?}");

    fs::rename(&kai, work.path().join("kept.md")).expect("move the file");
    std::os::unix::fs::symlink(work.path().join("kept.md"), &kai).expect("a link");
    let problem = "Too many levels of symbolic links (os error 40)";
    refused(&next(dir.path(), &trees), &line(problem));
}

/// Group 2: a refusal is one line whatever the set and its directory's name hold. A manifest
/// whose `version` is an array over three lines, an entry's path and a path of the record that
/// hold an escape and a line feed, and a directory whose own name holds both are each refused in
/// one line, every control character escaped. Rejects a reader that escapes the JSON reader's
/// message alone, and one that escapes what is wrong and prints the path as it is.
#[test]
fn a_refusal_is_one_line_with_each_control_character_escaped() {
    damaged(
        |dir| {
            let path = dir.join("manifest.json");
            let text = fs::read_to_string(&path).expect("read the manifest");
            let spread = text.replacen("\"version\": 0", "\"version\": [\n0\n]", 1);
            assert_ne!(spread, text, "the manifest states its version");
            fs::write(&path, spread).expect("write the manifest")
        },
        "{dir}/manifest.json: field `version`: expected 0, found [\\n0\\n]",
    );
    damaged(
        |dir| {
            manifest(dir, |m| {
                let extra = m["files"][0].clone();
                m["files"].as_array_mut().unwrap().push(extra);
                m["files"][3]["path"] = "/updates/\u{1b}[2J\nnotes.md".into();
                m["files"][3]["copy"] = "notes.md".into();
            })
        },
        "{dir}/manifest.json: an entry gives /updates/\\u{1b}[2J\\nnotes.md, which is no \
         instruction's file and no evidence of the record",
    );
    // The record names its application's evidence with an escape and a line feed, as JSON
    // writes them, and the manifest holds no entry for it.
    let named = "/updates/runs/form-1/apply/\\u001b[2J\\nevidence.md";
    let dir = checkpoint(
        &verified().replace(APPLIED_MD.0, named),
        &[ADA_MD, VERIFIED_MD],
    );
    refused(
        &next(dir.path(), &[]),
        "/updates/runs/form-1/apply/\\u{1b}[2J\\nevidence.md: the record names it, and no entry of \
         the manifest gives it",
    );
    // A directory that holds no manifest, under a name with an escape and a line feed: the line
    // names the directory that the caller gave and says that it is no checkpoint, and so do the
    // lines for a name at which nothing stands and for a file. Rejects a line that names
    // `manifest.json` inside each with the system's words, a path the caller did not give.
    let parent = TempDir::new();
    let dir = parent.path().join("\u{1b}[2J\nset");
    fs::create_dir(&dir).expect("lay the directory");
    let wrote = "`export` writes a set at the directory that its --to names";
    let line = format!(
        "{}/\\u{{1b}}[2J\\nset: it holds no manifest.json, so it is no checkpoint; {wrote}",
        parent.path().display()
    );
    refused(&next(&dir, &[]), &line);
    let file = parent.path().join("request.json");
    fs::write(&file, "{}\n").expect("lay a file");
    for absent in [parent.path().join("chekpoint"), file.join("set")] {
        let line = format!(
            "{}: no directory stands there, so it is no checkpoint; {wrote}",
            absent.display()
        );
        refused(&next(&absent, &[]), &line);
    }
    let line = format!(
        "{}: it is no directory, so it is no checkpoint; {wrote}",
        file.display()
    );
    refused(&next(&file, &[]), &line);
}

/// Group 1: the read-outs of a pending reply and of a spent one differ by the one item `reply`
/// of `open`, and each is read in as what it is: the pending one keeps the reply of the failed
/// assignment open, and the spent one keeps nothing open and holds that its reply ended unwritten.
/// Each reads out as its text.
#[test]
fn a_pending_reply_and_a_spent_one_are_each_read_in_as_what_they_are() {
    let pending = closed_in_the_assignment(Some("open"));
    let spent = closed_in_the_assignment(None);
    let read = Record::read_in(&pending).expect("the pending reply reads in");
    assert_eq!(read.read_out(), pending);
    assert_eq!(read.replied(), None);
    assert_eq!(read.result(), Some(&Err((Stage::Assignment, None))));
    assert!(matches!(
        &record::open(&read)[..],
        [Open::Reply {
            answered_by: None,
            ..
        }]
    ));
    let read = Record::read_in(&spent).expect("the spent reply reads in");
    assert_eq!(read.read_out(), spent);
    assert_eq!(read.replied(), Some(false));
    assert_eq!(record::open(&read), []);
}

/// Group 1: the read-out of a duty whose request holds `tell` reads in as itself, and the record
/// read in tells the allocation as the request says, while the same text without the field reads
/// in as a duty that tells nothing (issue 106). Rejects a read-in that refuses the field or drops
/// it.
#[test]
fn a_read_out_whose_request_tells_the_allocation_reads_in_as_itself() {
    let last = r#"\"result\": \"result.json\"}"#;
    let with = r#"\"result\": \"result.json\", \"tell\": \"allocation\"}"#;
    for (text, tells) in [(awaiting(), false), (edited(&awaiting(), last, with), true)] {
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
        assert_eq!(read.request().tells(), tells, "{text}");
    }
}

/// Group 1: a text that no record reads out as is refused, with the field where it differs:
/// `closed` over an open stage, an `authority_version` that no entry of `versions` gives, the
/// awaited answer taken out of `open`, an unknown field, and a time with an offset in place of
/// `Z`; and an awaited answer with no instruction to the holder, beside an answer that counted,
/// or beside an action.
/// Rejects a read-in that takes `state`, `authority_version`, `open` or the stage on trust.
/// `versions` whose acceptance took version 2, that hold no entry, whose second entry skips a
/// number, reads `accepted` again or states a cause of another word are refused at `versions`.
/// An ended action with no end moment, and an open one that states one, are refused at
/// `actions`. Two members in another order than the table's, and a member with other blank
/// space, are refused though the text is the same JSON value: rejects a comparison that is not
/// byte for byte. A `successor` other than the request's is refused: rejects a read-in that takes
/// it from the text. An action that reads `unknown` with no later version, whose step alone
/// ends an action so (issue 29), is refused. The handed duty's text with the owner made holder is refused at `holder`, which the
/// last version gives, and with the owner's open list as well at `open`; the same text with the
/// acceptance's one version is refused at `instructions`, by `next` at status 1, and so is an
/// instruction to the
/// owner under version 7: rejects a read-in that takes an instruction for a name ahead of the
/// step that hands it the duty, behind which `next` would print `lay` for the successor, whose
/// instruction the text says stands. In an open assignment the duty's timer beside a version by
/// the deadline, no duty's timer where the successor never held the duty, and a version by the
/// deadline in another name than the successor's are refused at `open`: rejects a read-in behind
/// which `next` hands the duty over a second time, or never.
/// For a request that names no pair: a version with no `successor` beside it is refused at
/// `versions`, as is a first version of the pair at another moment than the acceptance; a
/// `successor` with no version, one equal to the first holder and one that is no id are refused
/// at `successor`; and a state `held` where no version stands at `state`. Rejects a read-in that
/// takes a holding the resolution could not have returned.
#[test]
fn a_text_that_no_record_reads_out_as_is_refused() {
    let (state, holder) = ("  \"state\": \"held\"", "  \"holder\": \"ada\"");
    let swapped = format!("{holder},\n{state}");
    let completed = "\"outcome\": \"completed\"";
    let ended_at = "      \"ended_at\": \"2026-01-01T00:00:03.000Z\",\n";
    let outcome = "      \"outcome\": \"open\"";
    let second = awaiting().replace("\"authority_version\": 1", "\"authority_version\": 2");
    let second = second.replace(
        VERSIONS,
        &VERSIONS.replace("\"version\": 1", "\"version\": 2"),
    );
    let kais = "\"version\": 2,\n      \"holder\": \"kai\"";
    let skipped = edited(&transferred(), kais, &kais.replace('2', "3"));
    let deadline = "\"cause\": \"deadline\"";
    let stranger = handed().replace("\"lin\"", "\"zed\"");
    let stranger = edited(
        &stranger,
        "\"successor\": \"zed\"",
        "\"successor\": \"lin\"",
    );
    let unlaid_awaited =
        awaiting().replace(&format!(",\n{}", list("instructions", &[ADA_LAID])), "");
    let counted_awaited = awaiting().replace("\n}\n", &format!(",\n{ADA_COUNTED}\n}}\n"));
    let applied = format!(",\n{}\n}}\n", list("actions", &[APPLIED]));
    let applied_awaited = awaiting().replace("\n}\n", &applied);
    let owners = list("open", &[REQUEST_TIMER, DUTY_TIMER, AWAITED]);
    let successors = list("open", &[REQUEST_TIMER, &AWAITED.replace("ada", "lin")]);
    let both = list("instructions", &[ADA_LAID, LIN_LAID]);
    let renamed = edited(&handed(), "\"holder\": \"lin\"", "\"holder\": \"ada\"");
    let returned = edited(&renamed, &successors, &owners);
    let early = text("held", "ada", &[owners, both]);
    let timed = [REQUEST_TIMER, DUTY_TIMER, &AWAITED.replace("ada", "lin")];
    let resolving = list("open", &[REQUEST_TIMER, RESOLVE]);
    let sols = "\"successor\": \"sol\"";
    let first = "\"cause\": \"accepted\",\n      \"at\": \"2026-01-01T00:00:0";
    let cases = [
        (edited(&resolved(), &format!(",\n  {sols}"), ""), "versions"),
        (
            edited(&awaiting(), &format!("{first}0"), &format!("{first}1")),
            "versions",
        ),
        (
            unassigned("unassigned", &[format!("  {sols}"), resolving.clone()]),
            "successor",
        ),
        (
            edited(&resolved(), sols, "\"successor\": \"noor\""),
            "successor",
        ),
        (
            edited(&resolved(), sols, "\"successor\": \"../sol\""),
            "successor",
        ),
        (
            unassigned("held", std::slice::from_ref(&resolving)),
            "state",
        ),
        (renamed, "holder"),
        (returned, "open"),
        (early.clone(), "instructions"),
        // An instruction of another file than the request's for its name (the second round's
        // C8): the owner's, and the successor's, which counted as the laying ahead of the rule.
        (
            edited(
                &awaiting(),
                "\"file\": \"/updates/assignments/ada/",
                "\"file\": \"/elsewhere/ada/",
            ),
            "instructions",
        ),
        (
            edited(&handed(), "/updates/assignments/lin/", "/elsewhere/lin/"),
            "instructions",
        ),
        // The request's file in another spelling (the panel round's C5): compared as text.
        (
            edited(
                &awaiting(),
                "assignments/ada/form-1.md\",\n      \"at",
                "assignments/ada//form-1.md\",\n      \"at",
            ),
            "instructions",
        ),
        (
            edited(
                &awaiting(),
                "\"to\": \"ada\",\n      \"version\": 1",
                "\"to\": \"ada\",\n      \"version\": 7",
            ),
            "instructions",
        ),
        (
            edited(&handed(), &successors, &list("open", &timed)),
            "open",
        ),
        (edited(&awaiting(), &format!(",\n{DUTY_TIMER}"), ""), "open"),
        (
            awaiting().replace(&format!("{state},\n{holder}"), &swapped),
            "holder",
        ),
        (awaiting().replace(state, "  \"state\":  \"held\""), "state"),
        (
            awaiting().replace("\"successor\": \"lin\"", "\"successor\": \"zed\""),
            "successor",
        ),
        (
            verified().replacen(completed, "\"outcome\": \"unknown\"", 1),
            "actions",
        ),
        (unlaid_awaited, "open"),
        (counted_awaited, "actions"),
        (applied_awaited, "actions"),
        (second, "versions"),
        (skipped, "versions"),
        (
            edited(&handed(), deadline, "\"cause\": \"accepted\""),
            "versions",
        ),
        (
            edited(&handed(), deadline, "\"cause\": \"handoff\""),
            "versions",
        ),
        (stranger, "versions"),
        (verified().replacen(ended_at, "", 1), "actions"),
        (
            applying().replace(outcome, &format!("{ended_at}{outcome}")),
            "actions",
        ),
        (applying().replace("\"held\"", "\"closed\""), "actions"),
        (
            awaiting().replace("\"authority_version\": 1", "\"authority_version\": 2"),
            "authority_version",
        ),
        (awaiting().replace(&format!(",\n{AWAITED}"), ""), "open"),
        (
            awaiting().replace(VERSIONS, "  \"versions\": []"),
            "versions",
        ),
        (
            awaiting().replace("  \"successor\"", "  \"signed\": true,\n  \"successor\""),
            "signed",
        ),
        (
            awaiting().replacen("00:00:00.000Z", "00:00:00.000+00:00", 1),
            "accepted_at",
        ),
    ];
    for (text, field) in cases {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some(field), "{refusal}");
    }
    let dir = checkpoint(&early, &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let line = "record.json: field `instructions`: an instruction to \"lin\" under version 2, \
        which that name did not hold at its moment with its install returned";
    let at = ["--at", "2026-01-01T00:00:30.000Z"];
    let line = format!("{}/{line}", dir.path().display());
    refused(&next(dir.path(), &at), &line);
    // The owner's only instruction in another spelling, with an entry of that spelling, so no
    // check of two spellings stands in for the read-in's.
    let spelled = "/updates/assignments/ada//form-1.md";
    let respelled = edited(
        &awaiting(),
        "assignments/ada/form-1.md\",\n      \"at",
        "assignments/ada//form-1.md\",\n      \"at",
    );
    let dir = checkpoint(&respelled, &[(spelled, ADA_MD.1, ADA_MD.2)]);
    let line = format!(
        "{}/record.json: field `instructions`: an instruction to \"ada\" of the file {spelled}, \
         where the request's for that name is {}",
        dir.path().display(),
        ADA_MD.0
    );
    refused(
        &next(dir.path(), &["--at", "2026-01-01T00:00:10.000Z"]),
        &line,
    );
    // The successor took the duty by a transfer, and a task then read the duty's deadline, which
    // raised no version: the text holds no duty's timer and no version by the deadline.
    let taken = edited(&handed(), deadline, "\"cause\": \"transfer\"");
    // A transfer at 30 s gave the handed duty back to the owner under version 3, whose install
    // returned at 30.25 s: the owner's instruction of version 1 stands, and the one of version 3
    // is to lay. Rejects a read-in that takes an instruction to the holder under a former version
    // for the laying.
    let third = ",\n    {\n      \"version\": 3,\n      \"holder\": \"ada\",\n      \
        \"cause\": \"transfer\",\n      \"at\": \"2026-01-01T00:00:30.000Z\",\n      \
        \"installed_at\": \"2026-01-01T00:00:30.250Z\"\n    }\n  ]";
    let owners_install = LIN_INSTALLED
        .replace("\"number\": 1", "\"number\": 2")
        .replace("lin", "ada")
        .replace("\"version\": 2", "\"version\": 3")
        .replace("T00:00:20.", "T00:00:30.");
    let back = edited(&handed(), "\"holder\": \"lin\"", "\"holder\": \"ada\"");
    let back = edited(
        &back,
        "\"authority_version\": 2",
        "\"authority_version\": 3",
    );
    let back = edited(&back, "\n  ]", third);
    let back = edited(
        &back,
        LIN_INSTALLED,
        &format!("{LIN_INSTALLED},\n{owners_install}"),
    );
    let back = edited(
        &back,
        &successors,
        &list("open", &[REQUEST_TIMER, LAY, AWAITED]),
    );
    for text in [
        awaiting(),
        unlaid(),
        handed(),
        transferred(),
        taken,
        back,
        resolved(),
        unassigned("unassigned", &[resolving]),
        unassigned("closed", &[FAILED_ASSIGNMENT.into()]),
        applying(),
        verified(),
        closing_over_the_application(),
    ] {
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    }
}

/// A made working directory for an export: the record `text` with its paths moved from
/// `/updates` into the directory, and each file of `files` laid at its path there. Returns the
/// text so moved.
fn lay(work: &TempDir, text: &str, files: &[(&str, &str, &str)]) -> String {
    let root = work.path().to_str().expect("a UTF-8 path");
    for (path, _, body) in files {
        let path = Path::new(&path.replacen("/updates", root, 1)).to_owned();
        fs::create_dir_all(path.parent().expect("a directory")).expect("lay a directory");
        fs::write(&path, body).expect("lay a file");
    }
    text.replace("/updates", root)
}

/// The query of a case: it gives `texts` one at a time, and fails where it has none left.
fn scripted(texts: Vec<String>) -> impl AsyncFnMut() -> Result<String, String> {
    let mut texts = texts.into_iter();
    async move || texts.next().ok_or_else(|| "no read-out is left".to_owned())
}

/// Runs the export of the read-outs `texts` to `checkpoint` in `work`, at the staging name
/// `staging`, and stops it at `at` where given.
async fn run_export(
    work: &TempDir,
    staging: &Path,
    texts: Vec<String>,
    at: Option<checkpoint::Point>,
) -> Result<(), String> {
    let to = work.path().join("checkpoint");
    checkpoint::export(&to, staging, scripted(texts), |point| Some(point) == at).await
}

/// The awaited answer's record behind a transfer to `kai` at 5 s and `kai`'s install failed at
/// 5.25 s, by the driver's steps: it waits for the second install, due at 6.25 s (issue 135).
fn waiting_for_an_install() -> Record {
    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 1,
    };
    let failed = Event::Installed {
        number: 1,
        ended: Acted::Failed(None),
    };
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let moved = record::task(start, vec![transfer], moment("2026-01-01T00:00:05.000Z"));
    record::task(moved, vec![failed], moment("2026-01-01T00:00:05.250Z"))
}

/// An answer in `lin`'s name ahead of the handoff, refused, added to the awaited answer's record
/// behind its instruction.
fn awaiting_with_a_refused_answer() -> String {
    let answer = r#"  "answers": [
    {
      "name": "lin",
      "at": "2026-01-01T00:00:05.000Z",
      "verdict": "refused",
      "reason": "the duty is ada's"
    }
  ]"#;
    let laid = list("instructions", &[ADA_LAID]);
    awaiting().replace(&laid, &format!("{laid},\n{answer}"))
}

/// The refusal of a set over two read-outs, up to the place where they first differ.
const CHANGED: &str = "the record changed between the export's two reads; the set is refused; the \
                       read-outs first differ";

/// Group 4: each refusal leaves nothing new at the directory and nothing of the export beside
/// it. Two read-outs that differ, both at a safe pause, the second taken behind the manifest:
/// once by one refused answer, and once by that answer's moment alone, at an equal length. A
/// second read that fails, with the set whole. A record that keeps open a laying, an
/// application, a verification or a reply, one that waits for its next install behind a failed
/// one, and a duty that the request's deadline closed over an
/// application whose entry reads `open`. An instruction file that is missing, and a directory at
/// its path, which opens and does not read. A copy changed
/// behind its write, which the reader's check refuses ahead of the second read. Rejects a set
/// copied across a transition, a second read taken ahead of the copies or ahead of the check, a
/// comparison of the read-outs' lengths, a set published on one read where the second failed, an
/// export that judges the pause by `state` alone or lets one kind of open item pass, a copy of
/// what was read of a file that stopped reading, and an export with no check of what it wrote.
#[tokio::test]
async fn an_export_across_a_change_outside_a_safe_pause_or_of_a_missing_file_leaves_nothing() {
    let refused = awaiting_with_a_refused_answer();
    let later = edited(&refused, "00:00:05.000Z", "00:00:06.000Z");
    assert_eq!(later.len(), refused.len());
    // The line where the two first differ, counted by hand: the end of `instructions`, which the
    // answers follow in the second read-out alone, and the answer's moment.
    for (first, second, place) in [
        (awaiting(), refused.clone(), "line 44, in `instructions`"),
        (refused, later, "line 48, in `answers`"),
    ] {
        let work = TempDir::new();
        let first = lay(&work, &first, &[ADA_MD]);
        let second = lay(&work, &second, &[]);
        let read = Record::read_in(&second).expect("the second read-out reads in");
        assert_eq!(record::safe_pause(&read), Ok(()));
        let before = contents(work.path());
        let to = work.path().join("checkpoint");
        let staging = checkpoint::staging(&to).expect("a name");
        let mut reads = vec![first, second].into_iter();
        let query = async || {
            let read = reads.next().ok_or("no read-out is left")?;
            // The second read comes behind the copies and the manifest.
            if reads.len() == 0 {
                assert!(
                    staging.join("manifest.json").is_file(),
                    "read ahead of the set"
                );
            }
            Ok(read)
        };
        let refusal = checkpoint::export(&to, &staging, query, |_| false).await;
        assert_eq!(refusal, Err(format!("{CHANGED} at {place}")));
        assert_eq!(contents(work.path()), before);
    }

    // The query holds one read-out, and its second read fails behind a whole set.
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let before = contents(work.path());
    let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
    let refusal = run_export(&work, &staging, vec![text], None).await;
    assert_eq!(refusal, Err("no read-out is left".into()));
    assert_eq!(contents(work.path()), before);

    let outside = [
        (
            unlaid(),
            vec![],
            "no safe pause: the record keeps open: lay ada {dir}/assignments/ada/form-1.md",
        ),
        (
            applying(),
            vec![ADA_MD],
            "no safe pause: the record keeps open: apply {dir}/runs/form-1/apply",
        ),
        (
            verifying(),
            vec![ADA_MD, APPLIED_MD],
            "no safe pause: the record keeps open: verify {dir}/runs/form-1/verify",
        ),
        (
            closed_in_the_assignment(Some("open")),
            vec![ADA_MD, LIN_MD],
            "no safe pause: the record keeps open: reply {dir}/result.json",
        ),
        (
            waiting_for_an_install().read_out(),
            vec![ADA_MD],
            "no safe pause: the record keeps open: timer attempt 2026-01-01T00:00:06.250Z, the \
             wait for its next install",
        ),
        (
            closing_over_the_application(),
            vec![ADA_MD],
            "no safe pause: the duty closes at the application: its close's read fixes the result, or \
             its close's install ends without returning, which fixes `unread` with no read",
        ),
    ];
    for (record, files, line) in outside {
        let work = TempDir::new();
        let text = lay(&work, &record, &files);
        let before = contents(work.path());
        let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
        let refusal = run_export(&work, &staging, vec![text.clone(), text], None).await;
        let line = line.replace("{dir}", work.path().to_str().unwrap());
        assert_eq!(refusal, Err(line));
        assert_eq!(contents(work.path()), before);
    }

    // The instruction's file is missing, and then a directory stands at its path, which opens
    // and does not read.
    for (directory, problem) in [
        (false, "No such file or directory (os error 2)"),
        (true, "expected a plain file"),
    ] {
        let work = TempDir::new();
        let unlaid = lay(&work, &awaiting(), &[]);
        let file = work.path().join("assignments/ada/form-1.md");
        if directory {
            fs::create_dir_all(&file).expect("lay a directory");
        }
        let before = contents(work.path());
        let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
        let refusal = run_export(&work, &staging, vec![unlaid.clone(), unlaid], None).await;
        let line = format!(
            "{}: the record names it, and it does not read: {problem}",
            file.display()
        );
        assert_eq!(refusal, Err(line));
        assert_eq!(contents(work.path()), before);
    }

    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let before = contents(work.path());
    let to = work.path().join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let copy = staging.join("files/1-form-1.md");
    // A copy of equal length and other bytes, laid behind the copy's write.
    let change = |point| {
        if point == checkpoint::Point::Copied {
            fs::write(&copy, ADA_MD.2.replace("ada", "lin")).expect("change the copy");
        }
        false
    };
    // The query holds one read-out: the check refuses the set ahead of the second read.
    let reads = scripted(vec![text]);
    let refusal = checkpoint::export(&to, &staging, reads, change).await;
    let line = format!(
        "{}: its SHA-256 is not the one the manifest states",
        copy.display()
    );
    assert_eq!(refusal, Err(line));
    assert_eq!(contents(work.path()), before);
}

/// Group 4: a `<dir>` that stands, a directory with a file in it or a link to nothing, is refused
/// and stays as it was, and so is a staging name that stands, which is a hidden name beside
/// `<dir>`. Rejects an export that writes into what stands, and a staging directory in another
/// directory than `<dir>`'s.
#[tokio::test]
async fn an_export_to_a_name_that_stands_is_refused_and_leaves_it_as_it_was() {
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let to = work.path().join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    // The staging name stands beside `<dir>`, hidden, with `<dir>`'s name in it.
    assert_eq!(staging.parent(), Some(work.path()));
    let name = staging.file_name().expect("a name").to_string_lossy();
    assert!(name.starts_with(".checkpoint.export-"), "{name}");
    fs::create_dir(&to).expect("lay a directory");
    fs::write(to.join("kept.md"), "An earlier set.\n").expect("lay a file");
    let before = contents(work.path());
    let refusal = run_export(&work, &staging, vec![text.clone(), text.clone()], None).await;
    let line = format!(
        "{}: an entry stands there, and the export writes none over it",
        to.display()
    );
    assert_eq!(refusal, Err(line.clone()));
    assert_eq!(contents(work.path()), before);
    fs::remove_dir_all(&to).expect("remove the directory");
    std::os::unix::fs::symlink(work.path().join("nowhere"), &to).expect("lay a link");
    let refusal = run_export(&work, &staging, vec![text.clone(), text.clone()], None).await;
    assert_eq!(refusal, Err(line));
    let link = fs::read_link(&to).expect("the link stands");
    assert_eq!(link, work.path().join("nowhere"));
    // `--to` spelled with a trailing `/` or `/.` ends in no name, so `staging` refuses it.
    let no_name = |to: &Path| {
        Err(format!(
            "{}: the path ends in no name the export can create",
            to.display()
        ))
    };
    let slash = PathBuf::from(format!("{}/", to.display()));
    assert_eq!(checkpoint::staging(&slash), no_name(&slash));
    assert_eq!(fs::read_link(&to).expect("the link stands"), link);
    fs::remove_file(&to).expect("remove the link");
    let before = contents(work.path());
    let dot = PathBuf::from(format!("{}/.", to.display()));
    assert_eq!(checkpoint::staging(&dot), no_name(&dot));
    assert_eq!(contents(work.path()), before);

    // Below a directory that does not stand: refused by that directory's name, the one the
    // caller typed above `<dir>`, and not by the staging name; the export creates neither.
    let below = work.path().join("nowhere/checkpoint");
    let at_below = checkpoint::staging(&below).expect("a name");
    let reads = scripted(vec![text.clone(), text.clone()]);
    let refusal = checkpoint::export(&below, &at_below, reads, |_| false).await;
    let line = format!(
        "{}: no directory stood there at the export's entry, and the export creates none",
        work.path().join("nowhere").display()
    );
    assert_eq!(refusal, Err(line.clone()));
    assert_eq!(contents(work.path()), before);
    // So it is where the first read lays that directory: the paths were bound ahead of it.
    let laying = async || {
        fs::create_dir_all(work.path().join("nowhere")).expect("lay the directory");
        Ok::<_, String>(text.clone())
    };
    let refusal = checkpoint::export(&below, &at_below, laying, |_| false).await;
    assert_eq!(refusal, Err(line));
    // One that the first read removes did stand at the entry, and the line says no other.
    let removing = async || {
        fs::remove_dir(work.path().join("nowhere")).expect("the directory is empty");
        Ok::<_, String>(text.clone())
    };
    let refusal = checkpoint::export(&below, &at_below, removing, |_| false).await;
    let line =
        "not compared with the paths the runtime writes for request form-1: No such file or \
                directory (os error 2); no set was written";
    assert_eq!(refusal, Err(format!("{}: {line}", below.display())));

    fs::create_dir(&staging).expect("lay the staging name");
    fs::write(staging.join("kept.md"), "Another export's.\n").expect("lay a file");
    let before = contents(work.path());
    let refusal = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(
        refusal,
        Err(format!("{}: File exists (os error 17)", staging.display()))
    );
    assert_eq!(contents(work.path()), before);
}

/// The bytes of the file at `path`.
fn bytes(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Group 4, the three stops of a closed duty with three files, the application's evidence longer
/// than two of the digest's pieces. Behind the copies and ahead of the
/// manifest the staging directory holds `record.json` and every copy, each equal to its file, and
/// no manifest, and no `<dir>` stands. Just ahead of the rename no `<dir>` stands, and a second
/// export passes beside the staging directory left. Just behind it `<dir>` is whole by the
/// reader's check, its record the read-out and its copies the files, named by their places.
/// Rejects a directory filled in place, a manifest written ahead of a copy it names, and a copy
/// cut at a piece's end under a digest of what it holds.
#[tokio::test]
async fn an_export_stopped_at_each_point_leaves_no_set_or_a_whole_one() {
    let work = TempDir::new();
    let text = lay(&work, &verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
    let to = work.path().join("checkpoint");
    let paths: Vec<_> = [ADA_MD, APPLIED_MD, VERIFIED_MD]
        .iter()
        .map(|(path, _, _)| work.path().join(path.strip_prefix("/updates/").unwrap()))
        .collect();
    // 8,000 rows of 21 to 24 bytes: more than the 131,072 bytes of two pieces of 64 KiB.
    let rows: String = (1..=8_000)
        .map(|row| format!("- row {row}: added, read\n"))
        .collect();
    assert!(rows.len() > 2 * 64 * 1024);
    fs::write(&paths[1], rows).expect("lay the long evidence");
    let copies = ["1-form-1.md", "2-evidence.md", "3-evidence.md"];

    let staging = checkpoint::staging(&to).expect("a name");
    let stopped = run_export(
        &work,
        &staging,
        vec![text.clone()],
        Some(checkpoint::Point::Copied),
    );
    assert_eq!(stopped.await, Err("stopped at Copied".into()));
    assert!(!to.exists(), "a directory stands at --to");
    assert_eq!(bytes(&staging.join("record.json")), text.as_bytes());
    for (copy, path) in copies.iter().zip(&paths) {
        assert_eq!(
            bytes(&staging.join("files").join(copy)),
            bytes(path),
            "{copy}"
        );
    }
    let mut held: Vec<_> = fs::read_dir(&staging)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    held.sort();
    assert_eq!(
        held,
        ["files", "record.json"],
        "the manifest stands ahead of its copies"
    );
    assert_eq!(fs::read_dir(staging.join("files")).unwrap().count(), 3);

    let left = checkpoint::staging(&to).expect("a name");
    let twice = vec![text.clone(), text.clone()];
    let stopped = run_export(
        &work,
        &left,
        twice.clone(),
        Some(checkpoint::Point::Renaming),
    );
    assert_eq!(stopped.await, Err("stopped at Renaming".into()));
    assert!(!to.exists(), "a directory stands at --to");
    assert!(left.join("manifest.json").is_file());
    let again = checkpoint::staging(&to).expect("a name");
    assert_eq!(run_export(&work, &again, twice.clone(), None).await, Ok(()));
    checkpoint::check(&to).expect("the second export's set is whole");
    assert!(left.is_dir() && !again.exists());
    fs::remove_dir_all(&to).expect("remove the set");

    let renamed = checkpoint::staging(&to).expect("a name");
    let stopped = run_export(&work, &renamed, twice, Some(checkpoint::Point::Renamed));
    assert_eq!(stopped.await, Err("stopped at Renamed".into()));
    assert!(
        !renamed.exists(),
        "the staging name stands behind the rename"
    );
    checkpoint::check(&to).expect("the set is whole");
    assert_eq!(bytes(&to.join("record.json")), text.as_bytes());
    let manifest: serde_json::Value =
        serde_json::from_slice(&bytes(&to.join("manifest.json"))).expect("the manifest is JSON");
    let files = manifest["files"].as_array().expect("the entries");
    assert_eq!(files.len(), 3);
    for ((entry, copy), path) in files.iter().zip(copies).zip(&paths) {
        assert_eq!(entry["path"], path.to_str().unwrap());
        assert_eq!(entry["copy"], copy);
        assert_eq!(entry["sha256"], sha256sum(path));
        assert_eq!(bytes(&to.join("files").join(copy)), bytes(path), "{copy}");
    }
}

/// Group 4: where the staging directory's removal fails behind a failed step, the line names it
/// as not removed, and no `<dir>` stands. The case takes the write bit from `files/` behind the
/// copies and gives one read-out, so the second read fails and the copy cannot be removed; where
/// that mode does not bind, as for root, the case is passed over. The name of `<dir>` holds a line
/// feed, which the line shows escaped. Rejects an export that leaves its staging directory with no
/// word of it, and a line that prints the staging path as it stands.
#[tokio::test]
async fn a_staging_directory_that_does_not_go_is_named_in_the_line() {
    use std::os::unix::fs::PermissionsExt;
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let to = work.path().join("check\npoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let files = staging.join("files");
    let mode =
        |bits| fs::set_permissions(&files, fs::Permissions::from_mode(bits)).expect("set the mode");
    let hold = |point| {
        if point == checkpoint::Point::Copied {
            mode(0o500);
        }
        false
    };
    let refusal = checkpoint::export(&to, &staging, scripted(vec![text]), hold).await;
    let left = staging.is_dir();
    if left {
        mode(0o700);
    }
    assert!(!to.exists(), "a directory stands at --to");
    if !left {
        eprintln!("a file is removed from a directory of mode 500 here: case passed over");
        return;
    }
    let line = format!(
        "no read-out is left; {}: not removed: Permission denied (os error 13)",
        staging.display().to_string().replace('\n', "\\n")
    );
    assert_eq!(refusal, Err(line));
}

/// A copy takes its file's 0740, which no umask gives a new file of 0666: rejects a copy created
/// at the umask, under any umask (second round, C3).
#[tokio::test]
async fn a_copy_takes_its_file_s_access_bits() {
    use std::os::unix::fs::PermissionsExt;
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let file = work.path().join("assignments/ada/form-1.md");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o740)).expect("set the bits");
    let to = work.path().join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(exported, Ok(()));
    let copy = fs::metadata(to.join("files/1-form-1.md")).expect("the copy");
    assert_eq!(copy.permissions().mode() & 0o777, 0o740);
}

/// A file whose ACL reads `user::rw-, user:<the caller>:rw-, group::---, mask::rw-, other::---`
/// has the mode 0660, and its copy, which carries no ACL, gets 0600. Rejects a copy whose group
/// takes the ACL's mask. Passed over where the file system refuses the attribute.
#[tokio::test]
async fn a_copy_of_a_file_with_an_acl_gives_its_group_no_more_than_others() {
    use std::os::unix::fs::PermissionsExt;
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let file = work.path().join("assignments/ada/form-1.md");
    // The attribute's form: a version of 2, then each entry's tag and bits in one word, and its id.
    let user = rustix::process::getuid().as_raw();
    let words = [
        2, 0x6_0001, !0, 0x6_0002, user, 0x4, !0, 0x6_0010, !0, 0x20, !0,
    ];
    let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let flags = rustix::fs::XattrFlags::empty();
    if let Err(e) = rustix::fs::setxattr(&file, "system.posix_acl_access", &acl, flags) {
        eprintln!("passed over: the file system refuses an ACL here: {e}");
        return;
    }
    let mode = |path: &Path| fs::metadata(path).expect("a file").permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o660);
    let to = work.path().join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(exported, Ok(()));
    assert_eq!(mode(&to.join("files/1-form-1.md")), 0o600);
}

/// A destination whose directory's default ACL reads `user::rwx, user:<the caller>:r--,
/// group::---, mask::r--, other::---` gives each file made under it that named entry, and the
/// bits a file takes behind it set the entry's mask. The copy of a file of 0640 that carries no
/// ACL takes 0640 and holds no ACL, while `record.json`, which that ACL decides, holds one.
/// Rejects a copy that keeps its directory's entry under its file's group bits, which would let
/// the named user read what the file's own bits keep from it. Passed over where the file system
/// refuses the attribute.
#[tokio::test]
async fn a_copy_under_a_default_acl_holds_no_entry_of_it() {
    use std::os::unix::fs::PermissionsExt;
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let file = work.path().join("assignments/ada/form-1.md");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).expect("set the bits");
    let sets = work.path().join("sets");
    fs::create_dir(&sets).expect("lay the destination's directory");
    // The attribute's form: a version of 2, then each entry's tag and bits in one word, and its id.
    let user = rustix::process::getuid().as_raw();
    let words = [
        2, 0x7_0001, !0, 0x4_0002, user, 0x4, !0, 0x4_0010, !0, 0x20, !0,
    ];
    let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let flags = rustix::fs::XattrFlags::empty();
    if let Err(e) = rustix::fs::setxattr(&sets, "system.posix_acl_default", &acl, flags) {
        eprintln!("passed over: the file system refuses an ACL here: {e}");
        return;
    }
    let to = sets.join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let reads = scripted(vec![text.clone(), text]);
    let exported = checkpoint::export(&to, &staging, reads, |_| false).await;
    assert_eq!(exported, Ok(()));
    let held = |name: &str| rustix::fs::getxattr_query(to.join(name), "system.posix_acl_access");
    // The default ACL reaches the set: `record.json` holds its entries.
    assert!(held("record.json").is_ok());
    assert_eq!(held("files/1-form-1.md"), Err(rustix::io::Errno::NODATA));
    let copy = fs::metadata(to.join("files/1-form-1.md")).expect("the copy");
    assert_eq!(copy.permissions().mode() & 0o777, 0o640);
}

/// A named pipe with no writer at an evidence path, and a link there to a plain file, each end the
/// export inside 10 seconds with one line, no set at the destination and no staging directory left.
/// Rejects an open that waits for a writer, a copy of what is no plain file, and a followed link.
#[test]
fn an_export_refuses_an_evidence_path_that_holds_no_plain_file_at_once() {
    for (link, problem) in [
        (false, "expected a plain file"),
        (true, "Too many levels of symbolic links (os error 40)"),
    ] {
        let work = TempDir::new();
        let text = lay(&work, &verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
        let file = work.path().join("runs/form-1/verify/attempt-1/evidence.md");
        fs::rename(&file, work.path().join("kept.md")).expect("move the evidence");
        if link {
            std::os::unix::fs::symlink(work.path().join("kept.md"), &file).expect("a link");
        } else {
            let made = Command::new("mkfifo").arg(&file).status();
            assert!(made.expect("run mkfifo").success(), "a named pipe");
        }
        let to = work.path().join("checkpoint");
        let (ended, end) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let staging = checkpoint::staging(&to).expect("a name");
            let export =
                checkpoint::export(&to, &staging, scripted(vec![text.clone(), text]), |_| false);
            ended.send(futures::executor::block_on(export))
        });
        let end = end.recv_timeout(std::time::Duration::from_secs(10));
        let line = format!(
            "{}: the record names it, and it does not read: {problem}",
            file.display()
        );
        assert_eq!(end, Ok(Err(line)));
        let left = fs::read_dir(work.path()).expect("list the work").count();
        assert_eq!(left, 3, "the two trees and the kept file");
    }
}

/// Group 4: the refusal outside a safe pause is one line where the result's directory, and so the
/// open item's path, holds an escape and a vertical tab, as JSON writes them in the record: each
/// shows escaped, as `next` shows it. The input held a line feed where the vertical tab stands
/// until the request's reader refused a result's path that holds one (issue 77); over such a
/// record the export ends with that refusal of the field `result`, one line as well. Rejects an
/// export that returns the record's path as it stands.
#[tokio::test]
async fn an_export_s_refusal_outside_a_safe_pause_is_one_line() {
    let work = TempDir::new();
    let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
    let open =
        r"no safe pause: the record keeps open: apply /updates/\u{1b}[2J\u{b}set/runs/form-1/apply";
    let unread =
        "the record as read does not read in: field `request`: field `result`: expected a \
                  path that, read against the request's directory, is one line";
    for (control, line) in [(r"\u000b", open), (r"\n", unread)] {
        let result = format!(r#"\"\\u001b[2J\{control}set/result.json\""#);
        let set = format!(r"/updates/\u001b[2J{control}set");
        let text = edited(&applying(), r#"\"result.json\""#, &result)
            .replace("/updates/runs", &format!("{set}/runs"))
            .replace("/updates/assignments", &format!("{set}/assignments"));
        let refusal = run_export(&work, &staging, vec![text], None).await;
        assert_eq!(refusal, Err(line.to_owned()), "{control}");
    }
}

/// A destination whose name is 255 bytes exports, its staging name cut to fit beside it (second
/// round, C12). Rejects a staging name that grows with the destination's.
#[tokio::test]
async fn an_export_to_a_name_of_255_bytes_holds() {
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let to = work.path().join("n".repeat(255));
    let staging = checkpoint::staging(&to).expect("a name");
    let read = scripted(vec![text.clone(), text]);
    let exported = checkpoint::export(&to, &staging, read, |_| false).await;
    assert_eq!(exported, Ok(()));
    assert!(checkpoint::check(&to).is_ok());
}

/// The owner's laying of version 1, which the engine tried to the duty's deadline: the task at
/// 20 s lists it as failed with its last try's error, and no file stands at its name.
const ADA_FAILED: &str = r#"    {
      "to": "ada",
      "version": 1,
      "file": "/updates/assignments/ada/form-1.md",
      "at": "2026-01-01T00:00:20.000Z",
      "outcome": "failed",
      "reason": "/updates/assignments/ada: Permission denied (os error 13)"
    }"#;

/// Group 4, a failed laying (issue 154): the owner's laying failed to the duty's deadline, the
/// successor's instruction stands and its answer is awaited, which is a safe pause. The export
/// passes and the set is whole, with a copy of the successor's instruction and of the install's
/// evidence and none of the owner's file, which no laying laid and which does not stand. Rejects
/// a record that names a failed entry's file among its files, under which the export of such a
/// duty ends at a file that does not read.
#[tokio::test]
async fn a_duty_behind_a_failed_laying_exports_with_no_copy_of_the_file_it_did_not_lay() {
    let work = TempDir::new();
    let text = lay(
        &work,
        &handed().replace(ADA_LAID, ADA_FAILED),
        &[LIN_MD, INSTALLED_MD],
    );
    let to = work.path().join("checkpoint");
    let staging = checkpoint::staging(&to).expect("a name");
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(exported, Ok(()));
    assert!(checkpoint::check(&to).is_ok());
    let copies = fs::read_dir(to.join("files")).expect("the copies");
    let mut copies: Vec<_> = copies.map(|copy| copy.unwrap().file_name()).collect();
    copies.sort();
    assert_eq!(copies, ["1-form-1.md", "2-evidence.md"]);
}

/// The resolution of the address of the request with no pair, which found no holder at 3 s.
const UNRESOLVED: &str = r#"    {
      "version": 1,
      "at": "2026-01-01T00:00:03.000Z",
      "outcome": "failed",
      "reason": "the worker's holders file names no holder of scope reports and responsibility board"
    }"#;

/// Group 1, the entries of issue 154: the handed duty behind the owner's failed laying, the same
/// with a reason of exactly 1,024 bytes, the duty that a resolution with no holder closed, and the
/// duty whose open laying carries a reason of exactly 1,024 bytes each read in and read out byte
/// for byte. Each other form is refused, at `instructions`: a failed entry with no reason, a
/// laid one with a reason, a reason of 1,025 bytes, and a resolution's entry, with no `to` and
/// no `file`, beside a holder, under version 2, and as `laid`; and at `open`, the holder's
/// awaited answer behind its failed entry alone, which is no instruction that stands, and an open
/// laying's reason of 1,025 bytes. Rejects a read-in that takes an entry's `outcome`, its
/// `reason`, an open laying's `reason` or a resolution's place on trust. The read-in holds neither
/// the count of a laying's or a resolution's failed entries nor their place against what the
/// record keeps open, so an edit that lists one twice, or beside its laying or its resolution
/// still open, reads in; no case holds those.
#[test]
fn a_failed_entry_reads_in_as_a_history_writes_it_and_each_other_form_is_refused() {
    let reason = "/updates/assignments/ada: Permission denied (os error 13)";
    let owner_failed = handed().replace(ADA_LAID, ADA_FAILED);
    let at_the_bound = edited(&owner_failed, reason, &"x".repeat(1024));
    let unresolved = [
        list("instructions", &[UNRESOLVED]),
        FAILED_ASSIGNMENT.into(),
    ];
    let no_holder = unassigned("closed", &unresolved);
    let file = "\"evidence\": \"/updates/assignments/ada/form-1.md\"";
    let pending = |bytes| {
        let reason = "x".repeat(bytes);
        edited(
            &unlaid(),
            file,
            &format!("{file},\n      \"reason\": \"{reason}\""),
        )
    };
    for text in [&owner_failed, &at_the_bound, &no_holder, &pending(1024)] {
        let read = Record::read_in(text).unwrap_or_else(|refusal| panic!("{refusal}\n{text}"));
        assert_eq!(&read.read_out(), text);
    }
    let unreasoned = format!(",\n      \"reason\": \"{reason}\"");
    let laid = "\"outcome\": \"laid\"";
    let failed = UNRESOLVED.split_once("\"outcome\"").expect("an outcome").1;
    let instructions = [
        edited(&owner_failed, &unreasoned, ""),
        edited(&awaiting(), laid, &format!("{laid}{unreasoned}")),
        edited(&owner_failed, reason, &"x".repeat(1025)),
        edited(&awaiting(), ADA_LAID, &format!("{ADA_LAID},\n{UNRESOLVED}")),
        edited(
            &no_holder,
            "\"version\": 1,\n      \"at\"",
            "\"version\": 2,\n      \"at\"",
        ),
        edited(
            &no_holder,
            &format!("\"outcome\"{failed}"),
            &format!("{laid}\n    }}"),
        ),
    ];
    let instructions = instructions.map(|text| (text, "instructions"));
    let awaited = edited(&awaiting(), ADA_LAID, ADA_FAILED);
    let open = [awaited, pending(1025)].map(|text| (text, "open"));
    for (text, field) in instructions.into_iter().chain(open) {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some(field), "{refusal}\n{text}");
    }
}

/// Group 1: a history whose acceptance falls inside a millisecond reads back in, also where its
/// entries fall in the request's deadline's own millisecond ahead of that deadline: accepted at
/// 0.5 ms past the whole second, a task at 120.000 s and some microseconds hands the duty to the
/// successor by the duty's deadline and refuses a transfer to `kai`, and the successor's install,
/// its laying,
/// its answer and the application's end follow in that millisecond, ahead of the request's
/// deadline, which then comes over the open verification: the duty closes (issue 30), and the
/// close's version 3, its install and its read, which finds the change present, fix the result
/// in that millisecond too, failed at the verification with the change applied. Each event is a
/// task of its own. Rejects a read-in that refuses every moment at the deadline's millisecond.
#[test]
fn a_history_inside_the_deadlines_millisecond_reads_back_in() {
    let request = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let base = moment("2026-01-01T00:00:00.000Z");
    let micros = |n: u64| base + std::time::Duration::from_micros(n);
    let start =
        Record::accept(request.request().clone(), micros(500)).expect("the acceptance reads");
    let installed = |number| Event::Installed {
        number,
        ended: Acted::Completed("/updates/runs/form-1/install/attempt-1/evidence.md".into()),
    };
    let read = "/updates/runs/form-1/verify/attempt-1/evidence.md";
    let history = [
        (
            Event::Transfer {
                to: "kai".to_owned(),
                expect: 1,
            },
            micros(120_000_100),
        ),
        (installed(1), micros(120_000_150)),
        (
            Event::Laid {
                name: "lin".to_owned(),
                version: 2,
                ended: Laying::Laid,
            },
            micros(120_000_200),
        ),
        (Event::answer_of(br#"{"name": "lin"}"#), micros(120_000_300)),
        (
            Event::Applied {
                number: 2,
                ended: Acted::Completed("/updates/runs/form-1/apply/attempt-1/evidence.md".into()),
            },
            micros(120_000_400),
        ),
        (Event::Due(record::Deadline::Request), micros(120_000_600)),
        (installed(4), micros(120_000_700)),
        (
            Event::Verified {
                number: 5,
                ended: Read::Passed(Reading {
                    evidence: read.into(),
                    revision: None,
                    found: Some("present".to_owned()),
                }),
            },
            micros(120_000_800),
        ),
    ];
    let task = |r, (event, at): &(Event, _)| record::task(r, vec![event.clone()], *at);
    let closed = history.iter().fold(start, task);
    assert_eq!(closed.stage(), None, "the close's read fixed the result");
    assert_eq!(closed.version(), 3);
    assert_eq!(closed.answered_by(), Some("lin"));
    let applied = Stated::Applied(read.into());
    assert_eq!(
        closed.result(),
        Some(&Err((Stage::Verification, Some(applied))))
    );
    let text = closed.read_out();
    assert!(
        text.contains("\"started_at\": \"2026-01-01T00:02:00.000Z\""),
        "{text}"
    );
    let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(read.read_out(), text);
}

/// `text` with its first `from` made `to`; the text holds `from`, so the edit is no empty one.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the text holds {from:?}");
    text.replacen(from, to, 1)
}

/// The moment that `text` states, in the record's form.
fn moment(text: &str) -> std::time::SystemTime {
    parse_rfc3339(text).expect("a moment of the record's form")
}

/// Group 1, the read-in of the transfer's record: the texts of a duty that a transfer gave to
/// `kai` read out as the transition function writes them from the history the texts state, and
/// read in as themselves; a transfer that expects another version leaves the text as it was.
/// Each refusal holds in the form that the transfer's record gives it, each with a hand-written
/// text of that duty, by the field's name: the owner as holder where the version of `kai`
/// stands (`holder`); a transfer to the holder before, one at the request's deadline and one
/// ahead of the version before (`versions`); the owner's instruction laid behind the transfer,
/// and `kai`'s under the owner's version (`instructions`); `kai`'s counted answer that names the
/// owner's version, and the owner's answer counted behind the transfer (`answers`); an
/// application that ends ahead of its start (`actions`); and the owner as holder under the one
/// version beside `kai`'s instruction (`instructions`). A successor's instruction laid ahead of
/// the step that passed the duty to it, `kai`'s ahead of the transfer and `lin`'s ahead of the
/// duty's deadline, is refused at `instructions`. Rejects a read-in that takes the holder
/// from the request's pair, a version or an answer by its number alone, or an instruction by its
/// name alone.
#[test]
fn a_transferred_duty_reads_in_as_its_history_writes_it_and_each_refusal_holds() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let transfer = |expect| Event::Transfer {
        to: "kai".to_owned(),
        expect,
    };
    let installed = |number| Event::Installed {
        number,
        ended: Acted::Completed("/updates/runs/form-1/install/attempt-1/evidence.md".into()),
    };
    let refused = record::transition(
        start.clone(),
        &transfer(2),
        moment("2026-01-01T00:00:05.000Z"),
    );
    assert_eq!(refused.read_out(), awaiting());
    let history = [
        (transfer(1), "2026-01-01T00:00:05.000Z"),
        (installed(1), "2026-01-01T00:00:05.250Z"),
        (
            Event::Laid {
                name: "kai".to_owned(),
                version: 2,
                ended: Laying::Laid,
            },
            "2026-01-01T00:00:06.000Z",
        ),
    ];
    let step =
        |record, (event, at): &(Event, &str)| record::task(record, vec![event.clone()], moment(at));
    let moved = history.iter().fold(start, step);
    assert_eq!(moved.read_out(), transferred());
    let evidence = |stage: &str| format!("/updates/runs/form-1/{stage}/attempt-1/evidence.md");
    let ends = [
        (
            Event::answer_of(br#"{"name": "kai"}"#),
            "2026-01-01T00:00:07.000Z",
        ),
        (
            Event::Applied {
                number: 2,
                ended: Acted::Completed(evidence("apply").into()),
            },
            "2026-01-01T00:00:08.000Z",
        ),
        (
            Event::Verified {
                number: 3,
                ended: Read::Passed(Reading {
                    evidence: evidence("verify").into(),
                    revision: Some("4f2c".to_owned()),
                    found: Some("present".to_owned()),
                }),
            },
            "2026-01-01T00:00:09.250Z",
        ),
        (Event::Replied { ok: true }, "2026-01-01T00:00:09.250Z"),
    ];
    let closed = ends.iter().fold(moved, step);
    assert_eq!(closed.read_out(), transferred_verified());
    for text in [transferred(), transferred_verified()] {
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    }
    let kais = "\"version\": 2,\n      \"holder\": \"kai\"";
    let taken = "\"cause\": \"transfer\",\n      \"at\": \"2026-01-01T00:00:05.000Z\"";
    let kai_laid = "\"to\": \"kai\",\n      \"version\": 2";
    let owners = list("open", &[REQUEST_TIMER, DUTY_TIMER, AWAITED]);
    let cases = [
        (
            edited(&transferred(), "\"holder\": \"kai\"", "\"holder\": \"ada\""),
            "holder",
        ),
        (
            edited(&transferred(), kais, &kais.replace("kai", "ada")),
            "versions",
        ),
        (
            edited(
                &transferred(),
                taken,
                &taken.replace("00:00:05.000Z", "00:02:00.001Z"),
            ),
            "versions",
        ),
        (
            edited(
                &transferred(),
                taken,
                &taken.replace("2026-01-01", "2025-12-31"),
            ),
            "versions",
        ),
        (
            edited(&transferred(), "T00:00:01.000Z", "T00:00:05.500Z"),
            "instructions",
        ),
        (
            edited(&transferred(), kai_laid, &kai_laid.replace('2', "1")),
            "instructions",
        ),
        (
            edited(
                &transferred_verified(),
                "\"name\": \"kai\",\n      \"at\"",
                "\"name\": \"kai\",\n      \"version\": 1,\n      \"at\"",
            ),
            "answers",
        ),
        (
            edited(
                &transferred_verified(),
                "\"name\": \"kai\",\n      \"at\"",
                "\"name\": \"ada\",\n      \"at\"",
            ),
            "answers",
        ),
        (
            edited(
                &transferred_verified(),
                "\"ended_at\": \"2026-01-01T00:00:08.000Z\"",
                "\"ended_at\": \"2026-01-01T00:00:06.500Z\"",
            ),
            "actions",
        ),
        (
            text(
                "held",
                "ada",
                &[owners, list("instructions", &[ADA_LAID, KAI_LAID])],
            ),
            "instructions",
        ),
        // A successor's instruction whose moment lies ahead of the step that passed the duty to
        // it (the further run's C3): `kai`'s, ahead of the transfer, and the successor's, ahead
        // of the duty's deadline.
        (
            edited(&transferred(), "T00:00:06.000Z", "T00:00:04.000Z"),
            "instructions",
        ),
        (
            edited(&handed(), "T00:00:21.000Z", "T00:00:19.000Z"),
            "instructions",
        ),
        // Four kinds that the read-in took ahead of this rule, and that the list of the kinds no
        // history writes named: a transfer to the holder of the version before, a version by the
        // deadline ahead of that deadline, a counted answer that names another version than its
        // application's, and a counted answer ahead of the acceptance.
        (transferred().replace("\"kai\"", "\"ada\""), "versions"),
        (
            edited(&handed(), "T00:00:20.000Z", "T00:00:10.000Z"),
            "versions",
        ),
        (
            edited(
                &verified(),
                "\"name\": \"ada\",\n      \"at\"",
                "\"name\": \"ada\",\n      \"version\": 9,\n      \"at\"",
            ),
            "answers",
        ),
        (
            edited(
                &verified(),
                "\"at\": \"2026-01-01T00:00:02.000Z\",\n      \"verdict\"",
                "\"at\": \"2025-12-31T23:59:59.000Z\",\n      \"verdict\"",
            ),
            "answers",
        ),
    ];
    for (text, field) in cases {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some(field), "{refusal}\n{text}");
    }
    // A transfer's holder is a name that the live transfer takes (the panel round's C2): the
    // duty given to a name with a space, a path, the empty name or one of 201 bytes, each
    // written through the whole text, is refused at `versions`; one of 200 bytes reads in.
    let renamed = |name: &str| transferred().replace("kai", name);
    for name in ["k ai", "../kai", "", &"k".repeat(201)] {
        let refusal = Record::read_in(&renamed(name)).expect_err(name);
        assert_eq!(refusal.field(), Some("versions"), "{refusal}");
    }
    let long = renamed(&"k".repeat(200));
    let read = Record::read_in(&long).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.read_out(), long);
    // The duty's timer is held to the moments (the panel round's C3). Built by the transition
    // function: two transfers, to the successor at 5 s and on to `kai` at 8 s, and `kai`'s
    // laying at 9 s behind its install, which keep the duty's timer open; the same with a task
    // at 20 s between the
    // two transfers instead, which read the deadline while the successor held the duty and left
    // no timer. Both read in; the first with its timer taken out, and the transferred duty with
    // its transfer and laying moved behind the duty's deadline beside its timer, are refused at
    // `open`. Rejects a timer rule of names and causes alone.
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let event = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let kai_laid = Event::Laid {
        name: "kai".to_owned(),
        version: 3,
        ended: Laying::Laid,
    };
    let run = |history: &[(Event, &str)]| {
        let record = (history.iter()).fold(start.clone(), |r, (e, t)| {
            record::task(r, vec![e.clone()], moment(t))
        });
        let text = record.read_out();
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
        text
    };
    let unread = run(&[
        (event("lin", 1), "2026-01-01T00:00:05.000Z"),
        (event("kai", 2), "2026-01-01T00:00:08.000Z"),
        (installed(2), "2026-01-01T00:00:08.500Z"),
        (kai_laid.clone(), "2026-01-01T00:00:09.000Z"),
    ]);
    let read = run(&[
        (event("lin", 1), "2026-01-01T00:00:05.000Z"),
        (
            Event::Due(record::Deadline::Duty),
            "2026-01-01T00:00:20.000Z",
        ),
        (event("kai", 2), "2026-01-01T00:00:25.000Z"),
        (installed(2), "2026-01-01T00:00:25.500Z"),
        (kai_laid, "2026-01-01T00:00:26.000Z"),
    ]);
    assert!(!read.contains("\"deadline\": \"duty\""), "{read}");
    // The transfer, its install and the laying moved, each by 20 s.
    let late = transferred()
        .replace("T00:00:05.", "T00:00:25.")
        .replace("T00:00:06.000Z", "T00:00:26.000Z");
    for text in [edited(&unread, &format!(",\n{DUTY_TIMER}"), ""), late] {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("open"), "{refusal}\n{text}");
    }
}

/// Group 1: a record's actions are held to the counted answer and to each other (the second
/// round's C9 and C10, and the further run's C15 with its four texts). Refused at `actions`,
/// each: an open application with no action entry, one with no counted answer, and one whose entry
/// ended; a duty closed at assignment with an ended application, and one with an ended
/// verification, which printed its revision; a closed duty with a counted answer, a passed
/// application and no verification; two verifications and no application; an application that
/// states a revision; an action in another name than its version's, in none, and under a version
/// that `versions` does not give; and an action whose number is not its place. Each of the
/// twelve read in ahead of the rule, and the list of the kinds of text that no history writes
/// named it. Read in, each as itself: a duty that the request's deadline closes over an open
/// application, with the passed and the failed verification, the open application and the
/// transferred duty's close; a duty closed over an open verification, which the read-in took
/// ahead of issue 30, is refused at `actions`, since the duty's end ends each entry that is open
/// `unknown`. Rejects a read-in that takes an action by its own fields alone.
#[test]
fn a_records_actions_are_held_to_the_counted_answer_and_to_each_other() {
    let open = list("open", &[REQUEST_TIMER, APPLY]);
    let laid = list("instructions", &[ADA_LAID]);
    let actions = |entries: &[&str]| list("actions", entries);
    let held = |rest: &[String]| {
        text(
            "held",
            "ada",
            &[&[open.clone(), laid.clone()], rest].concat(),
        )
    };
    let closed = [laid.clone(), actions(&[APPLIED]), FAILED_ASSIGNMENT.into()];
    let verified = verified();
    let acting = "\"holder\": \"ada\",\n      \"version\": 1,\n      \"started_at\"";
    let evidence = "apply/attempt-1/evidence.md\"\n";
    let refused = [
        held(&[ADA_COUNTED.into()]),
        held(&[actions(&[APPLY_OPEN])]),
        held(&[ADA_COUNTED.into(), actions(&[APPLIED])]),
        text("closed", "ada", &closed),
        edited(&verified, &format!(",\n{ADA_COUNTED}"), "").replace(COMPLETED, FAILED_ASSIGNMENT),
        text(
            "closed",
            "ada",
            &[
                laid.clone(),
                ADA_COUNTED.into(),
                actions(&[APPLIED]),
                FAILED_APPLICATION.into(),
            ],
        ),
        edited(&verified, "\"kind\": \"apply\"", "\"kind\": \"verify\""),
        edited(
            &verified,
            evidence,
            "apply/attempt-1/evidence.md\",\n      \"revision\": \"77\"\n",
        ),
        edited(&verified, acting, &acting.replace("ada", "zed")),
        edited(&verified, acting, "\"version\": 1,\n      \"started_at\""),
        edited(&verified, acting, &acting.replace('1', "9")),
        edited(&verified, "\"number\": 1", "\"number\": 5"),
    ];
    for text in refused {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    }
    // Each action's outcome against what it wrote, and an open stage against its last action
    // (the panel round's C7): a completed verification with no evidence, beside the result it
    // would fix; a completed application with no evidence; an open application that names
    // evidence; and, in a held duty, a failed application and an ended verification as the open
    // stage's last action.
    let unread = |text: &str| {
        let text = edited(text, ",\n      \"evidence\": \"/updates/runs/form-1/verify/attempt-1/evidence.md\",\n      \"revision\": \"4f2c\"", "");
        let failed = FAILED_APPLICATION.replace("\"application\"", "\"verification\"");
        edited(&text, "  \"target_revision\": \"4f2c\",\n", "").replace(COMPLETED, &failed)
    };
    let failed = APPLY_OPEN.replace(
        "\"outcome\": \"open\"",
        "\"ended_at\": \"2026-01-01T00:00:03.000Z\",\n      \"outcome\": \"failed\"",
    );
    let verifying = [
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("open", &[REQUEST_TIMER, "    {\n      \"kind\": \"verify\",\n      \"evidence\": \"/updates/runs/form-1/verify\"\n    }"]),
        laid.clone(),
        ADA_COUNTED.into(),
        actions(&[APPLIED, VERIFIED]),
    ];
    let with_evidence = APPLY_OPEN.replace(
        "\"outcome\": \"open\"",
        "\"outcome\": \"open\",\n      \"evidence\": \"/updates/notes.md\"",
    );
    for text in [
        unread(&verified),
        edited(
            &verified,
            ",\n      \"evidence\": \"/updates/runs/form-1/apply/attempt-1/evidence.md\"",
            "",
        ),
        held(&[ADA_COUNTED.into(), actions(&[&with_evidence])]),
        held(&[ADA_COUNTED.into(), actions(&[&failed])]),
        text("held", "ada", &verifying),
    ] {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    }
    let verify_open = "    {\n      \"number\": 2,\n      \"kind\": \"verify\",\n      \
        \"holder\": \"ada\",\n      \"version\": 1,\n      \
        \"started_at\": \"2026-01-01T00:00:03.000Z\",\n      \"outcome\": \"open\"\n    }";
    let over_the_verification = [
        laid,
        ADA_COUNTED.into(),
        actions(&[APPLIED, verify_open]),
        FAILED_APPLICATION.replace("\"application\"", "\"verification\""),
    ];
    for text in [
        closing_over_the_application(),
        verified,
        failed_verification(),
        applying(),
        transferred_verified(),
    ] {
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    }
    let closed = self::text("closed", "ada", &over_the_verification);
    let refusal = Record::read_in(&closed).expect_err(&closed);
    assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{closed}");
}

/// Group 1: where three versions stand at one moment, the counted answer and the installs hold
/// one line of versions (the panel round's C6, under issue 29's installs). The owner's answer
/// that names version 1 at 2 s and two transfers in that task, to `kai` and back to the owner,
/// built by the driver's step: the transfers give the stage back ahead of that step, so the
/// answer has no application (issue 30), `kai`'s install of version 2 ends `unknown` at the
/// second transfer, and the owner's install of version 3 stays open; that text reads in.
/// `kai`'s install stated under version 3, and the owner's stated under version 2, are each
/// refused at `actions`. The owner's answer counted under version 1 at the moment of the
/// deadline's handoff to version 2 is refused at `answers`. Rejects a read-in that takes each
/// entry's version from the versions standing at its moment alone.
#[test]
fn an_answer_and_its_actions_hold_one_line_of_versions_where_two_stand_at_a_moment() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let transfer = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let task = vec![
        Event::answer_of(br#"{"name": "ada", "authority": 1}"#),
        transfer("kai", 1),
        transfer("ada", 2),
    ];
    let moved = record::task(start, task, moment("2026-01-01T00:00:02.000Z"));
    assert_eq!(moved.version(), 3);
    let genuine = moved.read_out();
    assert!(genuine.contains("\"outcome\": \"unknown\""), "{genuine}");
    let read = Record::read_in(&genuine).unwrap_or_else(|e| panic!("{e}\n{genuine}"));
    assert_eq!(read.read_out(), genuine);
    let kais_install = "\"kind\": \"install\",\n      \"holder\": \"kai\",\n      \"version\": 2";
    let owners_install = "\"kind\": \"install\",\n      \"holder\": \"ada\",\n      \"version\": 3";
    for text in [
        edited(&genuine, kais_install, &kais_install.replace('2', "3")),
        edited(&genuine, owners_install, &owners_install.replace('3', "2")),
    ] {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    }
    let answer = ADA_COUNTED
        .replace("T00:00:02.000Z", "T00:00:20.000Z")
        .replace("\"at\"", "\"version\": 1,\n      \"at\"");
    let held = text(
        "held",
        "lin",
        &[
            list("open", &[REQUEST_TIMER, APPLY]),
            list("instructions", &[ADA_LAID]),
            answer,
            list(
                "actions",
                &[&APPLY_OPEN.replace("T00:00:02.000Z", "T00:00:20.000Z")],
            ),
        ],
    );
    let refusal = Record::read_in(&held).expect_err(&held);
    assert_eq!(refusal.field(), Some("answers"), "{refusal}\n{held}");
}

/// Group 1, the limit of the read-in: four known kinds of text that no history of the transition
/// function writes are read in today, since the read-out writes each back as read and no rule of
/// the read-in holds it; what holds a record against such an edit is the manifest's digest. Each
/// stands at a safe pause, and `next` prints for it at 30 s the lines it prints for the text it
/// was edited from. A change that refuses one of these kinds takes it out of this list on
/// purpose; the eighteen that the earlier lists named and the read-in refuses now stand, each
/// with its field, in the cases of the transfer's record, of the instruction's file and of the
/// actions, an action's number other than its place among them. Of the four, the refused answer is the panel round's C64 and the two instructions
/// its C8.
#[test]
fn the_read_in_takes_four_kinds_of_text_that_no_history_writes() {
    let (verified, transferred) = (verified(), transferred());
    let refused_answer = list(
        "answers",
        &[
            "    {\n      \"name\": \"kai\",\n      \"version\": 2,\n      \
            \"at\": \"2026-01-01T00:00:07.000Z\",\n      \"verdict\": \"refused\",\n      \
            \"reason\": \"an answer counted already\"\n    }",
        ],
    );
    let kai_laid = format!("{KAI_LAID}\n  ]");
    let kinds = [
        (
            "a counted answer that states a reason",
            edited(
                &verified,
                "\"verdict\": \"counted\"",
                "\"verdict\": \"counted\",\n      \"reason\": \"why\"",
            ),
            &verified,
        ),
        (
            "a refused answer that the record would have counted at its moment",
            edited(
                &transferred,
                "  \"actions\"",
                &format!("{refused_answer},\n  \"actions\""),
            ),
            &transferred,
        ),
        (
            "an instruction listed twice under one version",
            edited(&transferred, &kai_laid, &format!("{KAI_LAID},\n{kai_laid}")),
            &transferred,
        ),
        (
            "an instruction whose laying ended behind the counted answer",
            edited(&verified, "T00:00:01.000Z", "T00:00:02.500Z"),
            &verified,
        ),
    ];
    let at = || moment("2026-01-01T00:00:30.000Z");
    for (kind, text, from) in kinds {
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("read in today: {kind}: {e}"));
        assert!(record::safe_pause(&read).is_ok(), "{kind}");
        let copies = [ADA_MD, KAI_MD, INSTALLED_MD, APPLIED_MD, VERIFIED_MD];
        let named = |text: &str| {
            let names: Vec<_> = copies
                .iter()
                .filter(|c| text.contains(c.0))
                .copied()
                .collect();
            checkpoint::next(checkpoint(text, &names).path(), None, at)
        };
        assert_eq!(named(&text), named(from), "{kind}");
    }
}

/// The duty that a transfer gave to `kai` at 5 s, whose install failed three times with no
/// evidence, at 5.25 s, 6.5 s and 8.75 s, the second opened 1 second behind the first's end
/// and the third 2 seconds behind the second's (issue 135): the duty
/// moves to version 2 with its installs spent (issue 30's D5), nothing of `kai`'s is laid, and
/// nothing but the timers stays open (issue 29).
fn install_failed() -> String {
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER]);
    let installed = ",\n      \"installed_at\": \"2026-01-01T00:00:05.250Z\"";
    let failed = KAI_INSTALLED.replace(
        "\"completed\",\n      \"evidence\": \"/updates/runs/form-1/install/attempt-1/evidence.md\"",
        "\"failed\"",
    );
    let again = |n: &str, from: &str, to: &str| {
        let moved = failed.replace("05.250Z", to).replace("05.000Z", from);
        moved.replace("\"number\": 1", n)
    };
    let second = again("\"number\": 2", "06.250Z", "06.500Z");
    let third = again("\"number\": 3", "08.500Z", "08.750Z");
    let actions = list("actions", &[&failed, &second, &third]);
    text(
        "moving",
        "kai",
        &[open, list("instructions", &[ADA_LAID]), actions],
    )
    .replace(installed, "")
}

/// Group 1, issue 29's entries in the read-in, on texts written by hand. The duty whose install
/// failed reads in as itself. Each refusal by its field, from the transferred duty, whose
/// version 2 `kai`'s install made admissible at 5.25 s, or from the failed install: an install's
/// return on the first version, one ahead of its version's step and one behind the next
/// version's step at `versions`; `kai`'s instruction laid ahead of the install's return at
/// `instructions`; `kai`'s answer counted ahead of it at `answers`; and, at `actions`, a failed
/// install whose version states its return, the install in another name than its version's, an
/// install ended `unknown` though no later version stands, and a verification that reads
/// `refused`. Rejects a read-in that takes an install, a return or an `unknown` end on its own
/// fields alone.
#[test]
fn an_install_and_its_return_are_held_to_the_versions_and_to_what_they_admit() {
    let failed = install_failed();
    let read = Record::read_in(&failed).unwrap_or_else(|e| panic!("{e}\n{failed}"));
    assert_eq!(read.read_out(), failed);
    let transferred = transferred();
    let returned = ",\n      \"installed_at\": \"2026-01-01T00:00:05.250Z\"";
    let first = "\"at\": \"2026-01-01T00:00:00.000Z\"\n    }";
    let third = "\n    },\n    {\n      \"version\": 3,\n      \"holder\": \"ada\",\n      \
        \"cause\": \"transfer\",\n      \"at\": \"2026-01-01T00:00:05.100Z\"\n    }\n  ]";
    let closed = transferred_verified();
    let kai_counted = "\"at\": \"2026-01-01T00:00:07.000Z\",\n      \"verdict\": \"counted\"";
    let install_ended =
        "\"outcome\": \"completed\",\n      \"evidence\": \"/updates/runs/form-1/install";
    let verify_ended =
        "\"outcome\": \"completed\",\n      \"evidence\": \"/updates/runs/form-1/verify";
    let kais_install = "\"kind\": \"install\",\n      \"holder\": \"kai\"";
    let cases = [
        (
            edited(
                &transferred,
                first,
                &first.replace("\n    }", &format!("{returned}\n    }}")),
            ),
            "versions",
        ),
        (
            edited(
                &transferred,
                returned,
                &returned.replace("05.250", "04.900"),
            ),
            "versions",
        ),
        (
            edited(
                &edited(&transferred, "\n    }\n  ]", third),
                "\"authority_version\": 2",
                "\"authority_version\": 3",
            ),
            "versions",
        ),
        (
            edited(&transferred, "T00:00:06.000Z", "T00:00:05.200Z"),
            "instructions",
        ),
        (
            edited(
                &closed,
                kai_counted,
                &kai_counted.replace("07.000", "05.200"),
            ),
            "answers",
        ),
        (
            edited(
                &transferred,
                install_ended,
                &install_ended.replace("completed", "failed"),
            ),
            "actions",
        ),
        (
            edited(
                &transferred,
                kais_install,
                &kais_install.replace("kai", "ada"),
            ),
            "actions",
        ),
        // The last install, behind which no retry stands, so the missing reason alone refuses it.
        (
            edited(
                &failed,
                "\"outcome\": \"failed\"\n    }\n  ]",
                "\"outcome\": \"unknown\"\n    }\n  ]",
            ),
            "actions",
        ),
        (
            edited(
                &closed,
                verify_ended,
                &verify_ended.replace("completed", "refused"),
            ),
            "actions",
        ),
    ];
    for (text, field) in cases {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some(field), "{refusal}\n{text}");
    }
}

/// Group 1, issue 135's wait in the read-in and at the pause, on histories built by the
/// driver's steps and on texts edited from them by hand. A transfer gives the duty to `kai` at
/// 5 s, and `kai`'s install fails at 5.25 s: the record waits for the second attempt with the
/// attempt's timer due at 6.25 s, 1 second behind that end, and no action open; that text reads
/// in as itself, and `next`, bounded at 10 seconds, refuses it with the wait, its kind and its due
/// moment named, behind the due moment, where a `next` that took the wait for a safe pause loops
/// over a due timer that no transition takes away, and ahead of it, since a record between two
/// attempts stands at no safe pause. The timer's task at 6.25 s
/// opens the second install, which fails at 6.5 s, and the timer's task at 8.5 s, 2 seconds
/// behind, the third; that text reads in. Refused at `actions`: the second install stated at
/// the first's end, where a retry stood ahead of issue 135; the third stated 1 second behind
/// the second's end; and the second stated at 7 s with a refused answer of 6.5 s ahead of it, a
/// task behind the due moment's millisecond that opened no attempt. Rejects a read-in that takes
/// a retry at any moment at or behind the failed end, one that counts every wait as the first,
/// and a pause between two attempts.
#[test]
fn a_retry_behind_a_failed_install_stands_at_its_due_moment_and_its_wait_is_no_safe_pause() {
    let failed = |number| Event::Installed {
        number,
        ended: Acted::Failed(None),
    };
    let timer = || Event::Due(record::Deadline::Attempt);
    let task = |r, (event, t): &(Event, &str)| record::task(r, vec![event.clone()], moment(t));
    let reads_in = |text: &str| {
        let read = Record::read_in(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    };
    let refused_at_actions = |text: &str| {
        let refusal = Record::read_in(text).expect_err(text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    };
    let waiting = waiting_for_an_install();
    let text = waiting.read_out();
    let wait = DUTY_TIMER
        .replace("duty", "attempt")
        .replace("00:00:20.000Z", "00:00:06.250Z");
    let open = list("open", &[REQUEST_TIMER, DUTY_TIMER, &wait]);
    assert!(text.contains(&open), "{text}");
    reads_in(&text);
    let dir = checkpoint(&text, &[ADA_MD]);
    let line = format!(
        "{}/record.json: the record keeps open: timer attempt 2026-01-01T00:00:06.250Z, the wait \
         for its next install",
        dir.path().display()
    );
    for at in ["2026-01-01T00:00:07.000Z", "2026-01-01T00:00:06.000Z"] {
        outside(&next(dir.path(), &["--at", at]), &line);
    }
    let twice = [
        (timer(), "2026-01-01T00:00:06.250Z"),
        (failed(2), "2026-01-01T00:00:06.500Z"),
        (timer(), "2026-01-01T00:00:08.500Z"),
    ];
    let text = twice.iter().fold(waiting.clone(), task).read_out();
    let started = |moment: &str| format!("\"started_at\": \"2026-01-01T00:00:{moment}Z\"");
    for moment in ["06.250", "08.500"] {
        assert!(text.contains(&started(moment)), "{moment}\n{text}");
    }
    reads_in(&text);
    refused_at_actions(&edited(&text, &started("06.250"), &started("05.250")));
    refused_at_actions(&edited(&text, &started("08.500"), &started("07.500")));
    // A refused answer's task at 6.5 s, behind the due moment, opens the second install.
    let answered = [(
        Event::answer_of(br#"{"name": "lin"}"#),
        "2026-01-01T00:00:06.500Z",
    )];
    let text = answered.iter().fold(waiting, task).read_out();
    reads_in(&text);
    refused_at_actions(&edited(&text, &started("06.500"), &started("07.000")));
}

/// Group 1, issue 135's wait of a read and of an application in the read-in. The failed
/// verification, whose second read opened 1 second behind the first's end, is refused at
/// `actions` with that read stated at the first's end. Built by the driver's steps: the owner's
/// application fails at 3 s and the read behind it, opened at once, finds the change absent at
/// 3.25 s, so the record waits for the second application with the attempt's timer due at 4 s,
/// 1 second behind the application's end, as the stage's one open item beside the request's
/// timer; that text reads in, and so does the one behind the timer's task at 4 s, which opens
/// the application, refused where it is stated at the read's end. Where the read ends at 4.5 s,
/// behind the due moment, its task opens the application, and that text is refused with the
/// application stated at 5 s. A laying that ends at 4.25 s, while that read runs, lists nothing
/// behind the counted answer, so nothing stands between, and that text reads in. An application
/// that failed at 3.0005 s is due at 4.0005 s: its read ends at 4.0002 s, ahead of that moment
/// inside one millisecond, the timer's task opens the application at 4.5 s, and that text reads
/// in. A read behind a completed application fails at 4.25 s, and a refused answer's task at 5.5 s,
/// behind the due moment, opens the next, refused where it is stated at 6 s. Rejects a read-in
/// that holds a stage to an open entry alone, one that counts an application's wait from the read
/// behind it, one that takes an entry at any moment behind its due moment where the end before it
/// stands later, one that takes an end of the due moment's own millisecond for a later one, and
/// one that takes a read's retry behind a task that would have opened it.
#[test]
fn a_read_and_an_application_behind_a_failed_one_stand_at_their_due_moments() {
    let refused_at_actions = |text: &str| {
        let refusal = Record::read_in(text).expect_err(text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    };
    let reads_in = |text: &str| {
        let read = Record::read_in(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    };
    let started = |moment: &str| format!("\"started_at\": \"2026-01-01T00:00:{moment}Z\"");
    let spent = failed_verification();
    reads_in(&spent);
    refused_at_actions(&edited(&spent, &started("05.250"), &started("04.250")));
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let task = |r, (event, t): &(Event, &str)| record::task(r, vec![event.clone()], moment(t));
    let absent = Event::Verified {
        number: 2,
        ended: Read::Failed(Some(Reading {
            evidence: VERIFIED_MD.0.into(),
            revision: None,
            found: Some("absent".to_owned()),
        })),
    };
    let failed = [
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (
            Event::Applied {
                number: 1,
                ended: Acted::Failed(None),
            },
            "2026-01-01T00:00:03.000Z",
        ),
    ];
    let read = failed.iter().fold(start, task);
    let waiting = task(read.clone(), &(absent.clone(), "2026-01-01T00:00:03.250Z"));
    let text = waiting.read_out();
    let wait = DUTY_TIMER
        .replace("duty", "attempt")
        .replace("00:00:20.000Z", "00:00:04.000Z");
    let open = list("open", &[REQUEST_TIMER, &wait]);
    assert!(text.contains(&open), "{text}");
    reads_in(&text);
    let timer = (
        Event::Due(record::Deadline::Attempt),
        "2026-01-01T00:00:04.000Z",
    );
    let text = task(waiting, &timer).read_out();
    reads_in(&text);
    refused_at_actions(&edited(&text, &started("04.000"), &started("03.250")));
    let text = task(read, &(absent.clone(), "2026-01-01T00:00:04.500Z")).read_out();
    reads_in(&text);
    refused_at_actions(&edited(&text, &started("04.500"), &started("05.000")));
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let start = Record::read_in(&unlaid()).expect("the owed laying reads in");
    let read = failed.iter().fold(start, task);
    let read = task(read, &(laid, "2026-01-01T00:00:04.250Z"));
    let text = task(read, &(absent.clone(), "2026-01-01T00:00:04.500Z")).read_out();
    assert!(!text.contains("\"instructions\"") && text.contains(&started("04.500")));
    reads_in(&text);
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let finer = |r, (event, t, micros): (&Event, &str, u64)| {
        let at = moment(t) + std::time::Duration::from_micros(micros);
        record::task(r, vec![event.clone()], at)
    };
    let read = task(start.clone(), &failed[0]);
    let read = finer(read, (&failed[1].0, failed[1].1, 500));
    let waiting = finer(read, (&absent, "2026-01-01T00:00:04.000Z", 200));
    let text = task(waiting, &(timer.0, "2026-01-01T00:00:04.500Z")).read_out();
    assert!(text.contains(&started("04.500")), "{text}");
    reads_in(&text);
    let verifying = [
        failed[0].clone(),
        (
            Event::Applied {
                number: 1,
                ended: Acted::Completed(APPLIED_MD.0.into()),
            },
            "2026-01-01T00:00:03.000Z",
        ),
        (
            Event::Verified {
                number: 2,
                ended: Read::Failed(None),
            },
            "2026-01-01T00:00:04.250Z",
        ),
        (failed[0].0.clone(), "2026-01-01T00:00:05.500Z"),
    ];
    let text = verifying.iter().fold(start, task).read_out();
    reads_in(&text);
    refused_at_actions(&edited(&text, &started("05.500"), &started("06.000")));
}

/// Group 1, issue 135's wait of an application whose due moment has passed when the read that
/// finds the change absent ends, on histories built by the driver's steps. The owner's application
/// fails at 3 s, so the next one is due at 4 s. The read that finds the change absent ends at 7 s
/// behind a read with no finding of 5 s; at 10 s as the third read, behind two with no finding of
/// 5 s and 7 s; at 7 s behind a read of unknown end at 5 s;
/// and at 7 s with the owner's second answer refused at 5 s, while that one read ran. In each the
/// task that reads that end opens the application, behind entries of later moments than 4 s, and
/// the text reads in as itself. Rejects a read-in that holds the application to the first task
/// behind its own due moment, where the read ahead of it was still open.
#[test]
fn an_application_due_ahead_of_the_end_of_its_absent_read_opens_at_that_end() {
    let answer = || Event::answer_of(br#"{"name": "ada"}"#);
    let timer = || Event::Due(record::Deadline::Attempt);
    let read = |number, ended| Event::Verified { number, ended };
    let absent = |number| {
        let reading = Reading {
            evidence: VERIFIED_MD.0.into(),
            revision: None,
            found: Some("absent".to_owned()),
        };
        read(number, Read::Failed(Some(reading)))
    };
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let lost = Read::Unknown("it missed its heartbeat".to_owned());
    let courses = [
        vec![
            (read(2, Read::Failed(None)), "05"),
            (timer(), "06"),
            (absent(3), "07"),
        ],
        vec![
            (read(2, Read::Failed(None)), "05"),
            (timer(), "06"),
            (read(3, Read::Failed(None)), "07"),
            (timer(), "09"),
            (absent(4), "10"),
        ],
        vec![(read(2, lost), "05"), (absent(3), "07")],
        vec![(answer(), "05"), (absent(2), "07")],
    ];
    let mut refused = Vec::new();
    for course in courses {
        let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        let events = [(answer(), "02"), (failed.clone(), "03")];
        let last = course.last().expect("an event").1;
        let built = (events.into_iter().chain(course.clone())).fold(start, |r, (event, at)| {
            let at = moment(&format!("2026-01-01T00:00:{at}.000Z"));
            record::task(r, vec![event], at)
        });
        let text = built.read_out();
        let opened = format!(
            "\"started_at\": \"2026-01-01T00:00:{last}.000Z\",\n      \"outcome\": \"open\""
        );
        assert!(text.contains(&opened), "{text}");
        assert!(matches!(record::open(&built)[1], Open::Apply { .. }));
        match Record::read_in(&text) {
            Ok(read) => assert_eq!(read.read_out(), text),
            Err(refusal) => refused.push((course, refusal.field().map(str::to_owned))),
        }
    }
    assert!(refused.is_empty(), "refused: {refused:?}");
}

/// Group 1, the read past the third (issue 220), on histories built by the driver's steps. Behind
/// the owner's application of 3 s the reads fail with no finding at 4 s, 5 s and 7 s, so the fourth
/// is due at 11 s. The wait and the fourth read, opened at that moment, read in as themselves, and
/// the wait is no safe pause. Refused at `actions`: that read stated at 10 s, and one more read
/// behind a third that stated the change absent. A record with a fourth read comes to a safe pause
/// by each of three ways, and reads in there: a transfer over the wait for a fifth read, whose read
/// under version 2 finds the change absent behind the laying; a fourth read of absent in the
/// verification, whose failed update's reply ended; and the laying under version 2 that ends behind
/// the fourth read there. An update that a build ahead of the rule closed `unread` at its third
/// read's end, ahead of its deadline, reads in as it closed, with nothing open. Rejects a read-in
/// that counts three reads at most, one that takes a fourth read at any moment, and one that opens
/// such a closed update again.
#[test]
fn a_read_past_the_third_stands_at_its_due_moment_and_reads_in_at_each_safe_pause() {
    let second = |s: u64| moment("2026-01-01T00:00:00.000Z") + std::time::Duration::from_secs(s);
    let task = |r, (event, s): &(Event, u64)| record::task(r, vec![event.clone()], second(*s));
    let reads_in = |text: &str| {
        let read = Record::read_in(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
        read
    };
    let refused_at_actions = |text: &str| {
        let refusal = Record::read_in(text).expect_err(text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    };
    let failed = |number, s| {
        let ended = Read::Failed(None);
        (Event::Verified { number, ended }, s)
    };
    let absent = |number, s| {
        let ended = Read::Failed(Some(Reading {
            evidence: VERIFIED_MD.0.into(),
            revision: None,
            found: Some("absent".to_owned()),
        }));
        (Event::Verified { number, ended }, s)
    };
    let timer = |s| (Event::Due(record::Deadline::Attempt), s);
    let applied = |ended| {
        let answered = Event::answer_of(br#"{"name": "ada"}"#);
        let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        let ended = (Event::Applied { number: 1, ended }, 3);
        [(answered, 2), ended].iter().fold(start, task)
    };
    let three = [failed(2, 4), timer(5), failed(3, 5), timer(7), failed(4, 7)];
    let passed = || applied(Acted::Completed(APPLIED_MD.0.into()));
    let waiting = three.iter().fold(passed(), task);
    let wait = "timer attempt 2026-01-01T00:00:11.000Z, the wait for its next verify";
    let refusal = format!("the record keeps open: {wait}");
    assert_eq!(record::safe_pause(&waiting), Err(refusal));
    reads_in(&waiting.read_out());
    let fourth = task(waiting, &timer(11));
    let text = fourth.read_out();
    reads_in(&text);
    let started = |s: &str| format!("\"started_at\": \"2026-01-01T00:00:{s}.000Z\"");
    refused_at_actions(&edited(&text, &started("11"), &started("10")));
    let ended = "\"ended_at\": \"2026-01-01T00:00:07.000Z\",\n      \"outcome\": \"failed\"";
    let evidence = VERIFIED_MD.0;
    let stated =
        format!("{ended},\n      \"evidence\": \"{evidence}\",\n      \"found\": \"absent\"");
    refused_at_actions(&edited(&text, ended, &stated));

    let laid = |s| {
        let (name, ended) = ("kai".to_owned(), Laying::Laid);
        let version = 2;
        (
            Event::Laid {
                name,
                version,
                ended,
            },
            s,
        )
    };
    let moved = |s| {
        let (to, expect) = ("kai".to_owned(), 1);
        (Event::Transfer { to, expect }, s)
    };
    let returned = |number, s| {
        let ended = Acted::Completed(INSTALLED_MD.0.into());
        (Event::Installed { number, ended }, s)
    };
    let uncertain = || applied(Acted::Failed(None));
    let by_transfer = vec![
        timer(11),
        failed(5, 11),
        moved(12),
        returned(6, 13),
        laid(14),
        absent(7, 15),
    ];
    let by_laying = vec![
        moved(3),
        returned(3, 4),
        failed(4, 5),
        timer(6),
        failed(5, 6),
        timer(8),
        failed(6, 8),
        timer(12),
        absent(7, 13),
        laid(14),
    ];
    let replied = (Event::Replied { ok: true }, 12);
    let by_absent = vec![timer(11), absent(5, 11), replied.clone()];
    let behind = |start| three.iter().fold(start, task);
    for (way, start, events) in [
        ("transfer", behind(uncertain()), by_transfer),
        ("absent", behind(passed()), by_absent),
        ("laying", uncertain(), by_laying),
    ] {
        let (last, ahead) = events.split_last().expect("an event");
        let ahead = ahead.iter().fold(start, task);
        assert!(record::safe_pause(&ahead).is_err(), "{way}: a pause ahead");
        let paused = task(ahead, last);
        assert_eq!(record::safe_pause(&paused), Ok(()), "{way}");
        reads_in(&paused.read_out());
    }

    let earlier =
        |r, (event, s): &(Event, u64)| record::task_by(r, vec![event.clone()], second(*s), false);
    let closed = three.iter().chain(&[replied]).fold(passed(), earlier);
    let read = reads_in(&closed.read_out());
    let unread = Err((Stage::Verification, Some(Stated::Unread)));
    assert_eq!((read.result(), read.replied()), (Some(&unread), Some(true)));
    assert_eq!(record::open(&read), []);
    assert_eq!(record::safe_pause(&read), Ok(()));
}

/// Group 1, the break that issue 135's wait makes in the read-in: a checkpoint written ahead of
/// the wait, whose record holds a retry, is refused. Three records that such a build wrote at a
/// safe pause, each with its retries in the task that read the end before them: `kai`'s install
/// failed at 5.25 s, 5.5 s and 5.75 s, each retry at the failed end; the read failed at 4.25 s,
/// 5.25 s and 6.25 s, likewise; and the application failed at 3 s, the read behind it found the
/// change absent at 3.25 s, and the second application started at that read's end and completed
/// the update. `next` refuses each with one line, held whole, and each reads in once its retries
/// stand at their due moments. Rejects a read-in that takes the earlier form beside its own for
/// any of the three kinds.
#[test]
fn a_checkpoint_written_ahead_of_the_wait_whose_record_holds_a_retry_is_refused() {
    let absent = (VERIFIED_MD.0, VERIFIED_MD.1, "- found: absent\n");
    let applied = (
        "/updates/runs/form-1/apply/attempt-2/evidence.md",
        "apply-2.md",
        "Added the row.\n",
    );
    let present = (
        "/updates/runs/form-1/verify/attempt-2/evidence.md",
        "verify-2.md",
        "- revision: 4f2c\n- found: present\n",
    );
    let read = |copy: (&str, &str, &str), revision: Option<&str>, found: &str| Reading {
        evidence: copy.0.into(),
        revision: revision.map(str::to_owned),
        found: Some(found.to_owned()),
    };
    let ends = [
        (Event::answer_of(br#"{"name": "ada"}"#), "02.000"),
        (
            Event::Applied {
                number: 1,
                ended: Acted::Failed(None),
            },
            "03.000",
        ),
        (
            Event::Verified {
                number: 2,
                ended: Read::Failed(Some(read(absent, None, "absent"))),
            },
            "03.250",
        ),
        (Event::Due(record::Deadline::Attempt), "04.000"),
        (
            Event::Applied {
                number: 3,
                ended: Acted::Completed(applied.0.into()),
            },
            "04.250",
        ),
        (
            Event::Verified {
                number: 4,
                ended: Read::Passed(read(present, Some("4f2c"), "present")),
            },
            "04.500",
        ),
        (Event::Replied { ok: true }, "04.500"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let applied_again = ends.into_iter().fold(start, |record, (event, at)| {
        let at = moment(&format!("2026-01-01T00:00:{at}Z"));
        record::task(record, vec![event], at)
    });
    let installs = [
        ("06.250", "05.250"),
        ("06.500", "05.500"),
        ("08.500", "05.500"),
        ("08.750", "05.750"),
    ];
    let reads = [
        ("05.250", "04.250"),
        ("06.250", "05.250"),
        ("08.250", "05.250"),
        ("09.250", "06.250"),
    ];
    let records = [
        (install_failed(), &installs[..], vec![ADA_MD]),
        (
            applied_again.read_out(),
            &[("04.000", "03.250")],
            vec![ADA_MD, absent, applied, present],
        ),
        (
            failed_verification(),
            &reads,
            vec![ADA_MD, APPLIED_MD, VERIFIED_MD],
        ),
    ];
    for (text, moves, copies) in records {
        Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        let earlier = moves.iter().fold(text, |text, (from, to)| {
            edited(&text, &format!(":{from}Z"), &format!(":{to}Z"))
        });
        let dir = checkpoint(&earlier, &copies);
        let line = format!(
            "{}/record.json: field `actions`: expected one action open at a time, an install at \
             each later version's step and its retries behind it, an application under each \
             counted answer, behind a read that found the change absent where one came before, a \
             read behind an application, each behind a failed one of its kind in the first task \
             at or behind its due moment, each in the holder's name under a version that stood at \
             its start, no more attempts than a version allows, the stage's entry open or its \
             next attempt awaited, and what each wrote and found as its end gives it",
            dir.path().display()
        );
        refused(&next(dir.path(), &[]), &line);
    }
}

/// Group 1, the break that issue 154's `outcome` makes in the read-in: the awaited answer's record
/// as a build ahead of it wrote it, its instruction's entry with `to`, `version`, `file` and `at`
/// alone, is refused at `instructions` with the missing field named, by `next` in one line, held
/// whole. Rejects a read-in that takes the earlier form as an instruction that stands.
#[test]
fn a_checkpoint_whose_instruction_states_no_outcome_is_refused() {
    let earlier = edited(&awaiting(), ",\n      \"outcome\": \"laid\"", "");
    let dir = checkpoint(&earlier, &[ADA_MD]);
    let line = format!(
        "{}/record.json: field `instructions`: missing field `outcome` at line 7 column 5",
        dir.path().display()
    );
    refused(&next(dir.path(), &[]), &line);
}

/// Group 1, the counts of refused answers (issue 233): the records of six courses read in as they
/// were: each reads out as its text, and what a further task reads falls into the same groups. The
/// owner's one refused answer
/// under a stranger's five; a former holder's five on both sides of a move; a stranger's five ahead
/// of its move, the last in the transfer's own task, and four behind it; the successor's three
/// ahead of the handoff and one in the handoff's task, which are the others'; for an address
/// that resolves behind the duty's deadline, one of the owner's and one of the successor's in the
/// resolution's task, which are the others', and three of each behind it; and a former holder's
/// four in the millisecond of the transfer that gives it the duty again, which are its own, by the
/// version that named it before. Each course's counts are written here by hand from the rule.
/// Rejects a read-in that
/// loses a count, one that tells the group of an answer of a version's own task otherwise than
/// the step, a group of its own for a successor that held nothing yet, and a group told by the
/// latest version that names the name alone.
#[test]
fn counts_of_refused_answers_read_in_as_the_record_kept_them() {
    let answers = |name: &str, authority, count| -> Vec<Event> {
        let name = Ok(name.to_owned());
        vec![Event::Answer { name, authority }; count]
    };
    let to_noor = || Event::Transfer {
        to: "noor".to_owned(),
        expect: 1,
    };
    let resolved = Event::Resolved(Ok(Holding {
        owner: "noor".to_owned(),
        successor: "sol".to_owned(),
    }));
    let unresolved = unassigned("unassigned", &[list("open", &[REQUEST_TIMER, RESOLVE])]);
    let both = |count| [answers("noor", None, count), answers("sol", None, count)].concat();
    let owners = [
        ("05", answers("ada", Some(2), 1)),
        ("06", answers("noor", None, 5)),
    ];
    let formers = [
        ("05", answers("ada", None, 4)),
        ("06", vec![to_noor()]),
        ("07", answers("ada", None, 2)),
    ];
    let strangers = [
        ("05", answers("noor", None, 4)),
        ("06", [answers("noor", None, 1), vec![to_noor()]].concat()),
        ("07", answers("noor", None, 4)),
    ];
    let successors = [
        ("05", answers("lin", None, 3)),
        ("20", answers("lin", None, 1)),
    ];
    let addressed = [("20", [both(1), vec![resolved]].concat()), ("21", both(3))];
    let to = |name: &str, expect| Event::Transfer {
        to: name.to_owned(),
        expect,
    };
    let returned = [
        ("05", vec![to_noor()]),
        ("06", vec![to("lin", 2)]),
        ("07", vec![to("noor", 3)]),
        ("07", answers("noor", None, 4)),
    ];
    let held = |name: &str, count: u64| serde_json::json!({ "name": name, "count": count });
    // The resolution's task hands the duty on at its deadline, so three of each name behind it are
    // that name's own, and no group passes three.
    let courses = [
        (
            awaiting(),
            Vec::from(owners),
            serde_json::json!({ "others": 5 }),
        ),
        (
            awaiting(),
            Vec::from(formers),
            serde_json::json!({ "held": [held("ada", 5)] }),
        ),
        (
            awaiting(),
            Vec::from(strangers),
            serde_json::json!({ "held": [held("noor", 4)], "others": 5 }),
        ),
        (
            awaiting(),
            Vec::from(successors),
            serde_json::json!({ "others": 4 }),
        ),
        (unresolved, Vec::from(addressed), serde_json::Value::Null),
        (
            awaiting(),
            Vec::from(returned),
            serde_json::json!({ "held": [held("noor", 4)] }),
        ),
    ];
    // What a further task reads falls into the same groups behind the read-in as ahead of it.
    let further = |record: Record| {
        let names = ["ada", "noor", "lin", "sol"];
        let events = names.map(|name| answers(name, None, 3)).concat();
        record::task(record, events, moment("2026-01-01T00:00:22.000Z")).read_out()
    };
    for (start, tasks, counts) in courses {
        let start = Record::read_in(&start).expect("the start reads in");
        let record = tasks.into_iter().fold(start, |record, (second, events)| {
            let at = moment(&format!("2026-01-01T00:00:{second}.000Z"));
            record::task(record, events, at)
        });
        let text = record.read_out();
        let stated: serde_json::Value = serde_json::from_str(&text).expect("a read-out is JSON");
        assert_eq!(stated["refused"], counts, "{text}");
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
        assert_eq!(further(read), further(record), "behind {text}");
    }
}

/// Group 1, the break that the counts of refused answers make in the read-in (issue 233): the
/// awaited answer's record with four refused answers of one stranger listed, as a build ahead of
/// the counts wrote it, is refused in one line that names the export under this build, by `next`
/// and by an export of such a read-out, which leaves nothing beside its directory; four listed in
/// the owner's name, a group of its own, are refused in the same words. The last three
/// beside a count of 4 read in, and each count that no record states is refused: one beside two
/// entries, one of a name with no entry of its own and one given twice, each in the words of the
/// counts' rule, and one of 3, the others' and a name's.
/// Rejects a read-in that takes a full list, of the others or of a name, and one that takes a
/// count on trust.
#[tokio::test]
async fn a_fourth_listed_refused_answer_of_a_group_is_refused() {
    let entry = |name: &str, second: &str| {
        let entry = r#"    {
      "name": "noor",
      "at": "2026-01-01T00:00:05.000Z",
      "verdict": "refused",
      "reason": "the duty is ada's"
    }"#;
        let entry = entry.replace("noor", name);
        entry.replace(":05.000Z", &format!(":{second}.000Z"))
    };
    let behind = |name: &str, seconds: &[&str], counts: &str| {
        let laid = list("instructions", &[ADA_LAID]);
        let entries: Vec<String> = seconds.iter().map(|second| entry(name, second)).collect();
        let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
        let answers = list("answers", &entries);
        edited(&awaiting(), &laid, &format!("{laid},\n{answers}{counts}"))
    };
    let problem = "field `answers`: more than the last 3 refused answers of one group, as a build \
        ahead of their counts lists them: export the update again under this build";
    let earlier = behind("noor", &["05", "06", "07", "08"], "");
    let dir = checkpoint(&earlier, &[ADA_MD]);
    let line = format!("{}/record.json: {problem}", dir.path().display());
    refused(&next(dir.path(), &[]), &line);
    let work = TempDir::new();
    let text = lay(&work, &earlier, &[ADA_MD]);
    let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
    let stood = contents(work.path());
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    let line = format!("the record as read does not read in: {problem}");
    assert_eq!(exported, Err(line));
    assert_eq!(contents(work.path()), stood);
    let own = behind("ada", &["05", "06", "07", "08"], "");
    let refusal = Record::read_in(&own).expect_err(&own);
    assert_eq!(refusal.to_string(), problem, "{own}");

    let last = ["06", "07", "08"];
    let others = ",\n  \"refused\": {\n    \"others\": 4\n  }";
    let adas = r#",
  "refused": {
    "held": [
      {
        "name": "ada",
        "count": 4
      }
    ]
  }"#;
    let row = "      {\n        \"name\": \"ada\",\n        \"count\": 4\n      }";
    for text in [behind("noor", &last, others), behind("ada", &last, adas)] {
        Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    }
    let twice = edited(adas, row, &format!("{row},\n{row}"));
    let unwritten = [
        ("refused", behind("noor", &last[1..], others)),
        ("refused", behind("noor", &last, adas)),
        ("refused", behind("ada", &last, &twice)),
        // The record read in states no count of 3, so the texts part at the comma ahead of it.
        ("answers", behind("noor", &last, &edited(others, "4", "3"))),
        ("answers", behind("ada", &last, &edited(adas, "4", "3"))),
    ];
    let rule =
        "field `refused`: expected each count once and beside the last 3 refused answers of \
        its group";
    for (field, text) in unwritten {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some(field), "{refusal}\n{text}");
        let by_rule = refusal.to_string() == rule;
        assert_eq!(by_rule, field == "refused", "{refusal}\n{text}");
    }
}

/// Group 1, an answer in the printed millisecond of the version that gives its name the duty (the
/// panel's C1 on issue 233), by two roads. A stranger answers three times; a transfer's task gives
/// it the duty 100 microseconds into a millisecond, and a later task reads its fourth answer 600
/// microseconds further on. An address resolves to its owner, and what a read's own pass hands the
/// workflow at that task's time is the end of the owner's laying and four of its answers. Each
/// record reads in and reads out as its text, and the second, at a safe pause, exports a set that
/// reads in, twice with the same text. Rejects a group told by the order in which the step
/// took the version and the answer, which the text does not state: the read-in then finds a fourth
/// entry of a group, or a count beside none, and refuses a set that this build wrote.
#[tokio::test]
async fn an_answer_in_the_millisecond_of_its_names_version_reads_in() {
    let answers = |name: &str, authority, count| -> Vec<Event> {
        let name = Ok(name.to_owned());
        vec![Event::Answer { name, authority }; count]
    };
    let to_noor = Event::Transfer {
        to: "noor".to_owned(),
        expect: 1,
    };
    let resolved = Event::Resolved(Ok(Holding {
        owner: "noor".to_owned(),
        successor: "sol".to_owned(),
    }));
    let laid = Event::Laid {
        name: "noor".to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let unresolved = unassigned("unassigned", &[list("open", &[REQUEST_TIMER, RESOLVE])]);
    let at = moment("2026-01-01T00:00:06.000Z");
    let micros = |count| at + std::time::Duration::from_micros(count);
    let tasks = [
        (
            micros(0) - std::time::Duration::from_secs(1),
            answers("noor", None, 3),
        ),
        (micros(100), vec![to_noor]),
        (micros(700), answers("noor", None, 1)),
    ];
    let pass = [vec![laid], answers("noor", Some(2), 4)].concat();
    let courses = [
        (awaiting(), Vec::from(tasks)),
        (unresolved, vec![(at, vec![resolved]), (at, pass)]),
    ];
    let mut last = String::new();
    for (start, tasks) in courses {
        let start = Record::read_in(&start).expect("the start reads in");
        let record = (tasks.into_iter()).fold(start, |record, (at, events)| {
            record::task(record, events, at)
        });
        let text = record.read_out();
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
        assert!(text.contains("\"others\": 4"), "{text}");
        last = text;
    }
    let instruction = ("/updates/assignments/noor/form-1.md", "noor.md", "noor's\n");
    let work = TempDir::new();
    let text = lay(&work, &last, &[instruction]);
    let set = work.path().join("checkpoint");
    let staging = checkpoint::staging(&set).expect("a name");
    for export in ["the first export", "the second export"] {
        let exported = run_export(&work, &staging, vec![text.clone(); 2], None).await;
        assert_eq!(exported, Ok(()), "{export}");
        let read = checkpoint::check(&set).expect(export);
        assert_eq!(read.read_out(), text, "{export}");
        fs::remove_dir_all(&set).expect("remove the set");
    }
}

/// Group 1, a count at the largest value that it holds (issue 233): a set states one of the
/// owner's refused answers and one of all others', and the record read in reads one more of each at
/// 6 s. The counts stay, and each group's last three move on, so its newest entry is that of 6 s.
/// Rejects a count that passes its largest value, which ends the task or starts again at 0, and a
/// count that stops the group's entries with itself.
#[test]
fn a_count_at_its_largest_value_stays_there() {
    let answers = |count| {
        let answer = |name: &str, authority| {
            let name = Ok(name.to_owned());
            vec![Event::Answer { name, authority }; count]
        };
        [answer("ada", Some(2)), answer("noor", None)].concat()
    };
    let at = |second: &str| moment(&format!("2026-01-01T00:00:{second}.000Z"));
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let counted = record::task(start, answers(4), at("05")).read_out();
    let most = |text: &str, count: &str| {
        edited(
            text,
            &format!("{count}: 4"),
            &format!("{count}: {}", u64::MAX),
        )
    };
    let text = most(&most(&counted, "\"count\""), "\"others\"");
    let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let read_out = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("JSON");
    let (before, after) = (
        read_out(&text),
        read_out(&record::task(read, answers(1), at("06")).read_out()),
    );
    assert_eq!(after["refused"], before["refused"]);
    let entry = |answer: &serde_json::Value| (answer["name"].clone(), answer["at"].clone());
    let listed = after["answers"].as_array().expect("the answers").iter();
    let expected = [
        ("ada", "05"),
        ("ada", "05"),
        ("noor", "05"),
        ("noor", "05"),
        ("ada", "06"),
        ("noor", "06"),
    ];
    let expected = expected.map(|(name, second)| {
        let at = format!("2026-01-01T00:00:{second}.000Z");
        (name.into(), at.into())
    });
    assert_eq!(listed.map(entry).collect::<Vec<_>>(), expected);
}

/// Group 1, the counts of refused answers across a resume (issue 233 with issue 52). The owner's
/// answers under a version that never stood are refused at 2 to 5 s and a stranger's at 6 to 10 s,
/// so the set, taken at a safe pause, states 4 of the owner's and 5 of all others' and lists each
/// group's last three. A resume at 12 s keeps the owner's duty under version 2, and one at 25 s,
/// behind the duty's deadline, hands it to `lin`. Behind each resume's first task the record reads
/// out the counts and the entries that the set states. Then the owner, the stranger and `lin` each
/// answer once over the open install: the owner's count goes on to 5; the stranger's joins the
/// others; `lin`'s joins them too, for 7, where it holds nothing, and is its own behind the
/// handoff, which leaves the others at 6 and `lin` with one entry and no count. Each count and
/// each list stands here by hand, and each record reads in as itself. Rejects a resume that drops
/// the counts, one that counts again from the listed entries, and one that files an answer by the
/// versions of the set alone.
#[test]
fn a_resumed_duty_goes_on_from_the_counts_of_refused_answers_that_its_set_states() {
    let at = |second: &str| moment(&format!("2026-01-01T00:00:{second}.000Z"));
    let answer = |name: &str, authority| {
        let name = Ok(name.to_owned());
        Event::Answer { name, authority }
    };
    let sent = [
        ("ada", "02"),
        ("ada", "03"),
        ("ada", "04"),
        ("ada", "05"),
        ("noor", "06"),
        ("noor", "07"),
        ("noor", "08"),
        ("noor", "09"),
        ("noor", "10"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let paused = sent.iter().fold(start, |record, (name, second)| {
        record::task(record, vec![answer(name, Some(7))], at(second))
    });
    assert_eq!(record::safe_pause(&paused), Ok(()));
    let set = paused.read_out();

    #[track_caller]
    fn holds(record: &Record, owners: u64, others: u64, listed: &[(&str, &str)]) {
        let text = record.read_out();
        let out: serde_json::Value = serde_json::from_str(&text).expect("a read-out is JSON");
        let counts = serde_json::json!({
            "held": [{ "name": "ada", "count": owners }],
            "others": others,
        });
        assert_eq!(out["refused"], counts, "{text}");
        let entry = |(name, second): &(&str, &str)| {
            let at = format!("2026-01-01T00:00:{second}.000Z");
            serde_json::json!([name, at, "refused"])
        };
        let answers = out["answers"].as_array().expect("the answers").iter();
        let answers = answers.map(|a| serde_json::json!([a["name"], a["at"], a["verdict"]]));
        let expected: Vec<serde_json::Value> = listed.iter().map(entry).collect();
        assert_eq!(answers.collect::<Vec<_>>(), expected, "{text}");
        let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(read.read_out(), text);
    }
    let stated = [
        ("ada", "03"),
        ("ada", "04"),
        ("ada", "05"),
        ("noor", "08"),
        ("noor", "09"),
        ("noor", "10"),
    ];
    holds(&paused, 4, 5, &stated);

    let kept = [
        ("ada", "04"),
        ("ada", "05"),
        ("noor", "10"),
        ("ada", "14"),
        ("noor", "14"),
        ("lin", "14"),
    ];
    let handed = [
        ("ada", "04"),
        ("ada", "05"),
        ("noor", "09"),
        ("noor", "10"),
        ("ada", "27"),
        ("noor", "27"),
        ("lin", "27"),
    ];
    let resumes = [
        (["12", "13", "14"], "ada", 7, &kept[..]),
        (["25", "26", "27"], "lin", 6, &handed[..]),
    ];
    for ([start, first, next], holder, others, listed) in resumes {
        let read = Record::read_in(&set).expect("the set reads in");
        let started = read.resume(at(start)).expect("the set resumes");
        let raised = record::task(started, Vec::new(), at(first));
        assert_eq!((raised.holder(), raised.version()), (Some(holder), 2));
        holds(&raised, 4, 5, &stated);
        let further = ["ada", "noor", "lin"].map(|name| answer(name, None));
        let answered = record::task(raised, Vec::from(further), at(next));
        holds(&answered, 5, others, listed);
    }
}

/// Group 3, a duty whose installs are spent, by the export's function and the built binary. The
/// export over the record passes, and `next` over the set it wrote prints the duty as moving to
/// `kai` under version 2, the failed installs 1, 2 and 3, and the duty's deadline, 20 s behind
/// the acceptance, as the one that moves it on. A transfer at 9 s to the successor `lin`, whose
/// installs under version 3 fail in actions 4, 5 and 6, is named with those alone and with the
/// request's deadline, 120 s behind the acceptance, since a task at the duty's deadline raises
/// no version where the successor holds the duty; at that deadline its timer alone leaves the
/// lines. With `--trees` the line of an instruction beside the result that states version 3
/// stands behind `kai`'s. Rejects an export that refuses such a duty, a `next` that refuses the
/// set or prints `none`, with `--trees` as without, a line that names another version's installs,
/// and one that names the duty's deadline wherever its timer stands.
#[tokio::test]
async fn a_duty_whose_installs_are_spent_is_exported_and_next_says_what_moves_it_on() {
    let work = TempDir::new();
    let text = lay(&work, &install_failed(), &[ADA_MD]);
    let set = work.path().join("checkpoint");
    let staging = checkpoint::staging(&set).expect("a name");
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(exported, Ok(()));
    let at = |moment| ["--at", moment];
    let kai = "request: form-1\nnext: moving to kai version 2, whose install failed in actions \
        1, 2, 3 and spent its attempts; a transfer to another name or the duty's deadline at \
        2026-01-01T00:00:20.000Z moves it on\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\n";
    printed(&next(&set, &at("2026-01-01T00:00:10.000Z")), kai);
    // Behind those lines, `--trees` names an instruction that states a version above the set's.
    let lin = "assignments/lin/form-1.md";
    resume::lay_at(&work, lin, "- authority: 3\n");
    let above = format!(
        "{kai}{}/{lin}: it states authority version 3, for the holder lin, above the set's 2; it \
         was last written at 2026-01-01T00:02:30.000Z, and the set's accepted_at is \
         2026-01-01T00:00:00.000Z\n",
        work.path().display()
    );
    let trees = ["--at", "2026-01-01T00:00:10.000Z", "--trees"];
    printed(&next(&set, &trees), &above);
    let to_lin = Event::Transfer {
        to: "lin".to_owned(),
        expect: 2,
    };
    let failed = |number| {
        let ended = Acted::Failed(None);
        Event::Installed { number, ended }
    };
    let timer = || Event::Due(record::Deadline::Attempt);
    let history = [
        (to_lin, "2026-01-01T00:00:09.000Z"),
        (failed(4), "2026-01-01T00:00:09.250Z"),
        (timer(), "2026-01-01T00:00:10.250Z"),
        (failed(5), "2026-01-01T00:00:10.500Z"),
        (timer(), "2026-01-01T00:00:12.500Z"),
        (failed(6), "2026-01-01T00:00:12.750Z"),
    ];
    let task = |r, (event, t): &(Event, &str)| record::task(r, vec![event.clone()], moment(t));
    let start = Record::read_in(&install_failed()).expect("the spent install reads in");
    let held = history.iter().fold(start, task);
    let dir = checkpoint(&held.read_out(), &[ADA_MD]);
    let lin = "request: form-1\nnext: moving to lin version 3, whose install failed in actions \
        4, 5, 6 and spent its attempts; a transfer to another name or the request's deadline at \
        2026-01-01T00:02:00.000Z moves it on\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n";
    let duty = "open: timer duty 2026-01-01T00:00:20.000Z\n";
    let both = format!("{lin}{duty}");
    printed(&next(dir.path(), &at("2026-01-01T00:00:13.000Z")), &both);
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), lin);
}

/// Group 3, spent installs by the driver's steps, 2 s apart, each duty refused with what action 1
/// owes: `kai`'s installs of unknown end a read; `ada`'s application that the transfer left
/// `unknown` a fence where `kai`'s failed, and a read where one returned and a transfer to `lin`
/// cut that read off; and `kai`'s install of unknown end a read where `lin`'s returned and `lin`'s
/// instruction stands. Rejects a line with no debt, one that tells it by the action's kind, and a
/// predicate that takes a later version's install for the read that an install owes.
#[test]
fn a_spent_install_is_no_safe_pause_over_an_unknown_end_and_the_line_says_what_it_owes() {
    let to = |to, expect| Event::Transfer { to, expect };
    let (kai, lin) = (|| to("kai".to_owned(), 1), || to("lin".to_owned(), 2));
    let ended = |number, ended| Event::Installed { number, ended };
    let lost = |number| ended(number, Acted::Unknown("it passed its bound".to_owned()));
    let fail = |number| ended(number, Acted::Failed(None));
    let back = |number| ended(number, Acted::Completed(INSTALLED_MD.0.into()));
    let answer = || Event::answer_of(br#"{"name": "ada"}"#);
    let due = || Event::Due(record::Deadline::Attempt);
    let unknown = vec![kai(), lost(1), lost(2), lost(3)];
    let unfenced = vec![answer(), kai(), fail(2), due(), fail(3), due(), fail(4)];
    let unread = vec![answer(), kai(), back(2), lin(), lost(4), lost(5), lost(6)];
    let laid = Event::Laid {
        name: "lin".to_owned(),
        version: 3,
        ended: Laying::Laid,
    };
    let passed_on = vec![kai(), lost(1), lin(), back(3), laid];
    let read = "reads unknown: no read behind it stated the change present or absent";
    let fence = "reads unknown: no later version's install fences it";
    for (history, kind, owes, copies) in [
        (unknown, "install", read, &[ADA_MD][..]),
        (unfenced, "apply", fence, &[ADA_MD]),
        (unread, "apply", read, &[ADA_MD, INSTALLED_MD]),
        (passed_on, "install", read, &[ADA_MD, LIN_MD, INSTALLED_MD]),
    ] {
        let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        let steps = history.into_iter().zip((2..).step_by(2));
        let built = steps.fold(start, |record, (event, second)| {
            let at = moment(&format!("2026-01-01T00:00:{second:02}.000Z"));
            record::task(record, vec![event], at)
        });
        let dir = checkpoint(&built.read_out(), copies);
        let set = dir.path().display();
        let line = format!("{set}/record.json: action 1 ({kind}) {owes}");
        let at = ["--at", "2026-01-01T00:00:19.000Z"];
        outside(&next(dir.path(), &at), &line);
    }
}

/// Group 3, issue 29's records by the built binary. The duty whose installs are spent is taken
/// through each deadline that is due: behind the duty's deadline `next` prints
/// the successor's install under version 3, and behind the request's deadline the reply failed
/// at `assignment`. A transfer during the application, built by the driver's steps, leaves the
/// application's entry `unknown`; behind `kai`'s install the record keeps the read of the
/// target open that issue 30 owes it, and is refused with that read named. Once that read found
/// the change absent, the application of unknown end owes nothing by the writer's test: a read
/// stated its effect and `kai`'s install fences it, so the record stands at a safe pause, `next`
/// prints `kai`'s awaited answer, and behind the request's deadline the reply failed at the
/// application, where an application started. Rejects a reader that takes no due deadline of a
/// moving duty, one that takes an `unknown` end with no read behind it for a safe pause, and one
/// that refuses an `unknown` end that a read and a fence settled.
#[test]
fn a_moving_duty_and_an_unknown_end_print_what_the_record_keeps_open() {
    let dir = checkpoint(&install_failed(), &[ADA_MD]);
    let at = |moment| ["--at", moment];
    let install = "request: form-1\nnext: install lin /updates/runs/form-1/install version 3\n\
        revision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: install /updates/runs/form-1/install\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:20.000Z")), install);
    let reply = "request: form-1\nnext: reply /updates/result.json failed at assignment\n\
        revision: none read\nopen: reply /updates/result.json\n";
    printed(&next(dir.path(), &at("2026-01-01T00:02:00.000Z")), reply);
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let task = |r, (event, t): &(Event, &str)| record::task(r, vec![event.clone()], moment(t));
    let history = [
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (
            Event::Transfer {
                to: "kai".to_owned(),
                expect: 1,
            },
            "2026-01-01T00:00:05.000Z",
        ),
        (
            Event::Installed {
                number: 2,
                ended: Acted::Completed(INSTALLED_MD.0.into()),
            },
            "2026-01-01T00:00:05.250Z",
        ),
        (
            Event::Laid {
                name: "kai".to_owned(),
                version: 2,
                ended: Laying::Laid,
            },
            "2026-01-01T00:00:06.000Z",
        ),
    ];
    let moved = history.iter().fold(start, task);
    let dir = checkpoint(&moved.read_out(), &[ADA_MD, KAI_MD, INSTALLED_MD]);
    let line = format!(
        "{}/record.json: the record keeps open: verify /updates/runs/form-1/verify",
        dir.path().display()
    );
    outside(&next(dir.path(), &at("2026-01-01T00:00:10.000Z")), &line);
    let absent = Event::Verified {
        number: 3,
        ended: Read::Failed(Some(Reading {
            evidence: VERIFIED_MD.0.into(),
            revision: None,
            found: Some("absent".to_owned()),
        })),
    };
    let read = task(moved, &(absent, "2026-01-01T00:00:07.000Z"));
    let dir = checkpoint(
        &read.read_out(),
        &[ADA_MD, KAI_MD, INSTALLED_MD, VERIFIED_MD],
    );
    let answer = "request: form-1\nnext: answer kai version 2\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer kai\n";
    printed(&next(dir.path(), &at("2026-01-01T00:00:10.000Z")), answer);
    let reply = "request: form-1\nnext: reply /updates/result.json failed at application\nrevision: none read\n\
        open: reply /updates/result.json\n";
    printed(&next(dir.path(), &at("2026-01-01T00:02:00.000Z")), reply);
}

/// Group 1, each kind of issue 29's entries read in from a text written by hand, each text also
/// what the driver's steps write from the history the comment states, and each read-in's
/// stage, holder, version, counted answer and result held to the record's rules, worked by hand.
/// A transfer at 5 s during the owner's application, which counted at 2 s: the application's
/// entry ends `unknown` at 5 s, `kai`'s install returns at 5.25 s, where the read of the target
/// behind the application of unknown end opens (issue 30's E1), and `kai`'s instruction stands
/// at 6 s, so the stage is the assignment again, in `kai`'s name under version 2, with the
/// owner's answer the one that counted last; rejects a read-in that keeps the application open
/// behind the transfer, or takes the owner's answer for one that counts under version 2. `kai`'s
/// install refused at the target at 5.25 s: the duty closes at the assignment, its reply
/// written; rejects a read-in that leaves a refused install open, or fails the duty at the
/// application. The owner's application refused at 3 s: the duty closes at the application in
/// the owner's name, its effect unread; rejects one that takes a refused application for a
/// passed one.
#[test]
fn each_kind_of_issue_29s_entries_reads_in_as_its_history_writes_it() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let step =
        |record, (event, at): &(Event, &str)| record::task(record, vec![event.clone()], moment(at));
    let answered = (
        Event::answer_of(br#"{"name": "ada"}"#),
        "2026-01-01T00:00:02.000Z",
    );
    let transfer = (
        Event::Transfer {
            to: "kai".to_owned(),
            expect: 1,
        },
        "2026-01-01T00:00:05.000Z",
    );
    let installed = |number, ended| {
        let event = Event::Installed { number, ended };
        (event, "2026-01-01T00:00:05.250Z")
    };
    let kai_laid = Event::Laid {
        name: "kai".to_owned(),
        version: 2,
        ended: Laying::Laid,
    };
    let install = || INSTALLED_MD.0.into();
    // The application that the transfer gave back to the assignment, and the read of the target
    // behind it, open in `kai`'s name from the install's return.
    let unknown = APPLY_OPEN.replace(
        "\"outcome\": \"open\"",
        "\"ended_at\": \"2026-01-01T00:00:05.000Z\",\n      \"outcome\": \"unknown\",\n      \
         \"reason\": \"the duty moved while it was open\"",
    );
    let second = KAI_INSTALLED.replace("\"number\": 1", "\"number\": 2");
    let reading = "    {\n      \"number\": 3,\n      \"kind\": \"verify\",\n      \
        \"holder\": \"kai\",\n      \"version\": 2,\n      \
        \"started_at\": \"2026-01-01T00:00:05.250Z\",\n      \"outcome\": \"open\"\n    }";
    let verify = "    {\n      \"kind\": \"verify\",\n      \
        \"evidence\": \"/updates/runs/form-1/verify\"\n    }";
    let awaited = AWAITED.replace("ada", "kai");
    let given_back = text(
        "held",
        "kai",
        &[
            list("open", &[REQUEST_TIMER, DUTY_TIMER, verify, &awaited]),
            list("instructions", &[ADA_LAID, KAI_LAID]),
            ADA_COUNTED.into(),
            list("actions", &[&unknown, &second, reading]),
        ],
    );
    let history = [
        answered.clone(),
        transfer.clone(),
        installed(2, Acted::Completed(install())),
        (kai_laid, "2026-01-01T00:00:06.000Z"),
    ];
    let built = history.iter().fold(start.clone(), step);
    assert_eq!(built.read_out(), given_back);
    let read = Record::read_in(&given_back).unwrap_or_else(|e| panic!("{e}\n{given_back}"));
    assert_eq!(read.read_out(), given_back);
    assert_eq!(read.stage(), Some(Stage::Assignment));
    assert_eq!((read.holder(), read.version()), (Some("kai"), 2));
    assert_eq!(read.answered_by(), Some("ada"));
    assert_eq!(read.result(), None);
    // The install that the target refused.
    let refused = KAI_INSTALLED.replace("\"completed\"", "\"refused\"");
    let returned = ",\n      \"installed_at\": \"2026-01-01T00:00:05.250Z\"";
    let at_the_target = text(
        "closed",
        "kai",
        &[
            list("instructions", &[ADA_LAID]),
            list("actions", &[&refused]),
            FAILED_ASSIGNMENT.into(),
        ],
    )
    .replace(returned, "");
    let history = [
        transfer,
        installed(1, Acted::Refused(Some(install()))),
        (Event::Replied { ok: true }, "2026-01-01T00:00:05.250Z"),
    ];
    let built = history.iter().fold(start.clone(), step);
    assert_eq!(built.read_out(), at_the_target);
    let read = Record::read_in(&at_the_target).unwrap_or_else(|e| panic!("{e}\n{at_the_target}"));
    assert_eq!(read.read_out(), at_the_target);
    assert_eq!(read.stage(), None);
    assert_eq!(read.result(), Some(&Err((Stage::Assignment, None))));
    assert_eq!((read.answered_by(), read.replied()), (None, Some(true)));
    // The application that the target refused.
    let refused = APPLIED.replace("\"completed\"", "\"refused\"");
    let application = text(
        "closed",
        "ada",
        &[
            list("instructions", &[ADA_LAID]),
            ADA_COUNTED.into(),
            list("actions", &[&refused]),
            FAILED_APPLICATION.into(),
        ],
    );
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Refused(Some(APPLIED_MD.0.into())),
    };
    let history = [
        answered,
        (applied, "2026-01-01T00:00:03.000Z"),
        (Event::Replied { ok: true }, "2026-01-01T00:00:03.000Z"),
    ];
    let built = history.iter().fold(start, step);
    assert_eq!(built.read_out(), application);
    let read = Record::read_in(&application).unwrap_or_else(|e| panic!("{e}\n{application}"));
    assert_eq!(read.read_out(), application);
    assert_eq!(
        read.result(),
        Some(&Err((Stage::Application, Some(Stated::Unread))))
    );
    assert_eq!(read.answered_by(), Some("ada"));
}

/// Group 1, each kind of issue 30's entries read in from a text written by hand, each text also
/// what the driver's steps write from the history the comment states, and each read-in's stage,
/// holder, version, counted answer and result held to the record's rules, worked by hand. The
/// request's deadline at 120 s over the owner's open application, which counted at 2 s: the
/// duty is `closing` at the application, the application's entry ended `unknown` with the duty,
/// and the close's version 2 names no holder, with its install open; rejects a read-in that
/// takes the duty for closed, or for the owner's. The close's install returned at 121 s and its
/// read found the change absent at 122 s: the result is fixed, failed at the application with
/// the change absent by that read's evidence, which the application's entry states too; rejects
/// a read-in that takes the close's read for the update's completion, or leaves the effect
/// unread. The owner's application failed at 3 s, the read at its end found the change absent
/// at 4 s, the application again at that end passed at 5 s and the verification at 6 s with the
/// revision `4f2c` (D5, E1): the update completed by the second verification's evidence;
/// rejects a read-in that takes the first application's failure for the result. That text with
/// both statements of `absent` taken out, and the failed installs with a fourth beside them, are
/// refused at `actions`: a further application behind a failed one needs a read that found the
/// change absent, and a version takes three installs at most.
#[test]
fn each_kind_of_issue_30s_entries_reads_in_as_its_history_writes_it() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let step =
        |record, (event, at): &(Event, &str)| record::task(record, vec![event.clone()], moment(at));
    let answered = (
        Event::answer_of(br#"{"name": "ada"}"#),
        "2026-01-01T00:00:02.000Z",
    );
    let history = [
        answered.clone(),
        (
            Event::Due(record::Deadline::Request),
            "2026-01-01T00:02:00.000Z",
        ),
    ];
    let built = history.iter().fold(start.clone(), step);
    let closing = closing_over_the_application();
    assert_eq!(built.read_out(), closing);
    let read = Record::read_in(&closing).unwrap_or_else(|e| panic!("{e}\n{closing}"));
    assert_eq!(read.read_out(), closing);
    assert_eq!(read.stage(), Some(Stage::Application));
    assert_eq!((read.holder(), read.version()), (None, 2));
    assert_eq!((read.answered_by(), read.result()), (Some("ada"), None));
    let install = Open::Install {
        number: 2,
        version: 2,
        closing: true,
    };
    assert_eq!(record::open(&read), [install]);
    // The close's install and its read.
    let absent = Reading {
        evidence: VERIFIED_MD.0.into(),
        revision: None,
        found: Some("absent".to_owned()),
    };
    let ends = [
        (
            Event::Installed {
                number: 2,
                ended: Acted::Completed(INSTALLED_MD.0.into()),
            },
            "2026-01-01T00:02:01.000Z",
        ),
        (
            Event::Verified {
                number: 3,
                ended: Read::Failed(Some(absent.clone())),
            },
            "2026-01-01T00:02:02.000Z",
        ),
        (Event::Replied { ok: true }, "2026-01-01T00:02:02.000Z"),
    ];
    let built = ends.iter().fold(built, step);
    let close = "    {\n      \"version\": 2,\n      \"cause\": \"close\",\n      \
        \"at\": \"2026-01-01T00:02:00.000Z\",\n      \
        \"installed_at\": \"2026-01-01T00:02:01.000Z\"\n    }";
    let first = "    {\n      \"version\": 1,\n      \"holder\": \"ada\",\n      \
        \"cause\": \"accepted\",\n      \"at\": \"2026-01-01T00:00:00.000Z\"\n    }";
    let ended = "    {\n      \"number\": 1,\n      \"kind\": \"apply\",\n      \
        \"holder\": \"ada\",\n      \"version\": 1,\n      \
        \"started_at\": \"2026-01-01T00:00:02.000Z\",\n      \
        \"ended_at\": \"2026-01-01T00:02:00.000Z\",\n      \"outcome\": \"unknown\",\n      \
        \"reason\": \"the duty ended while it was open\",\n      \"found\": \"absent\"\n    }";
    let installed = "    {\n      \"number\": 2,\n      \"kind\": \"install\",\n      \
        \"version\": 2,\n      \"started_at\": \"2026-01-01T00:02:00.000Z\",\n      \
        \"ended_at\": \"2026-01-01T00:02:01.000Z\",\n      \"outcome\": \"completed\",\n      \
        \"evidence\": \"/updates/runs/form-1/install/attempt-1/evidence.md\"\n    }";
    let reading = "    {\n      \"number\": 3,\n      \"kind\": \"verify\",\n      \
        \"version\": 2,\n      \"started_at\": \"2026-01-01T00:02:01.000Z\",\n      \
        \"ended_at\": \"2026-01-01T00:02:02.000Z\",\n      \"outcome\": \"failed\",\n      \
        \"evidence\": \"/updates/runs/form-1/verify/attempt-1/evidence.md\",\n      \
        \"found\": \"absent\"\n    }";
    let result = "  \"result\": {\n    \"version\": 0,\n    \"id\": \"form-1\",\n    \
        \"outcome\": \"failed\",\n    \"failed_stage\": \"application\",\n    \
        \"answered_by\": \"ada\",\n    \"effect\": \"absent\",\n    \
        \"evidence\": \"/updates/runs/form-1/verify/attempt-1/evidence.md\",\n    \
        \"live_adoption\": \"pending\"\n  }";
    let fixed = whole(
        REQUEST,
        "closed",
        &[
            "  \"authority_version\": 2".to_owned(),
            list("versions", &[first, close]),
            "  \"successor\": \"lin\"".to_owned(),
            list("instructions", &[ADA_LAID]),
            ADA_COUNTED.into(),
            list("actions", &[ended, installed, reading]),
            result.to_owned(),
        ],
    );
    assert_eq!(built.read_out(), fixed);
    let read = Record::read_in(&fixed).unwrap_or_else(|e| panic!("{e}\n{fixed}"));
    assert_eq!(read.read_out(), fixed);
    assert_eq!(
        (read.stage(), read.holder(), read.version()),
        (None, None, 2)
    );
    let stated = Stated::Absent(VERIFIED_MD.0.into());
    let failed = Err((Stage::Application, Some(stated)));
    assert_eq!((read.result(), read.replied()), (Some(&failed), Some(true)));
    // The application retried behind a read that found the change absent.
    let passed = Reading {
        evidence: "/updates/runs/form-1/verify/attempt-2/evidence.md".into(),
        revision: Some("4f2c".to_owned()),
        found: Some("present".to_owned()),
    };
    let history = [
        answered,
        (
            Event::Applied {
                number: 1,
                ended: Acted::Failed(None),
            },
            "2026-01-01T00:00:03.000Z",
        ),
        (
            Event::Verified {
                number: 2,
                ended: Read::Failed(Some(absent)),
            },
            "2026-01-01T00:00:04.000Z",
        ),
        (
            Event::Applied {
                number: 3,
                ended: Acted::Completed("/updates/runs/form-1/apply/attempt-2/evidence.md".into()),
            },
            "2026-01-01T00:00:05.000Z",
        ),
        (
            Event::Verified {
                number: 4,
                ended: Read::Passed(passed),
            },
            "2026-01-01T00:00:06.000Z",
        ),
        (Event::Replied { ok: true }, "2026-01-01T00:00:06.000Z"),
    ];
    let built = history.iter().fold(start, step);
    let entry = |n: u64, kind: &str, from: u64, to: u64, rest: &str| {
        format!(
            "    {{\n      \"number\": {n},\n      \"kind\": \"{kind}\",\n      \
            \"holder\": \"ada\",\n      \"version\": 1,\n      \
            \"started_at\": \"2026-01-01T00:00:0{from}.000Z\",\n      \
            \"ended_at\": \"2026-01-01T00:00:0{to}.000Z\",\n      {rest}\n    }}"
        )
    };
    let absent = ",\n      \"found\": \"absent\"";
    let first = entry(
        1,
        "apply",
        2,
        3,
        &format!("\"outcome\": \"failed\"{absent}"),
    );
    let read = format!(
        "\"outcome\": \"failed\",\n      \
         \"evidence\": \"/updates/runs/form-1/verify/attempt-1/evidence.md\"{absent}"
    );
    let second = "\"outcome\": \"completed\",\n      \
        \"evidence\": \"/updates/runs/form-1/apply/attempt-2/evidence.md\",\n      \
        \"found\": \"present\"";
    let verified = "\"outcome\": \"completed\",\n      \
        \"evidence\": \"/updates/runs/form-1/verify/attempt-2/evidence.md\",\n      \
        \"found\": \"present\",\n      \"revision\": \"4f2c\"";
    let actions = [
        first,
        entry(2, "verify", 3, 4, &read),
        entry(3, "apply", 4, 5, second),
        entry(4, "verify", 5, 6, verified),
    ];
    let retried = text(
        "closed",
        "ada",
        &[
            "  \"target_revision\": \"4f2c\"".to_owned(),
            list("instructions", &[ADA_LAID]),
            ADA_COUNTED.into(),
            list("actions", &actions.each_ref().map(String::as_str)),
            COMPLETED.replace("attempt-1", "attempt-2"),
        ],
    );
    assert_eq!(built.read_out(), retried);
    let read = Record::read_in(&retried).unwrap_or_else(|e| panic!("{e}\n{retried}"));
    assert_eq!(read.read_out(), retried);
    let completed = Ok("/updates/runs/form-1/verify/attempt-2/evidence.md".into());
    assert_eq!((read.stage(), read.result()), (None, Some(&completed)));
    assert_eq!(
        (read.answered_by(), read.target_revision()),
        (Some("ada"), Some("4f2c"))
    );
    let fourth = KAI_INSTALLED
        .replace(
            "\"completed\",\n      \"evidence\": \"/updates/runs/form-1/install/attempt-1/evidence.md\"",
            "\"failed\"",
        )
        .replace("\"number\": 1", "\"number\": 4")
        .replace("05.000Z", "10.750Z")
        .replace("05.250Z", "11.000Z");
    let spent = install_failed();
    let tail = "\"outcome\": \"failed\"\n    }\n  ]";
    let over = format!("\"outcome\": \"failed\"\n    }},\n{fourth}\n  ]");
    for text in [retried.replace(absent, ""), edited(&spent, tail, &over)] {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
    }
}

/// The read of the last merge, finding 1: an answer counted ahead of the duty's deadline inside
/// the millisecond that the deadline falls in reads in. Accepted at 0.0009 s, so the duty is due
/// at 20.0009 s: the owner's answer counts under version 1 at 20.0002 s and a transfer to `kai`
/// in that task gives the stage back to the assignment; a task at 20.0009 s hands `kai`'s
/// assignment to the successor under version 3. On disk the acceptance reads 0 s and the
/// answer, the transfer and the handoff each 20 s. Rejects a read-in that calls an answer of the
/// deadline's displayed millisecond late.
#[test]
fn an_answer_and_its_reset_inside_the_duty_deadlines_millisecond_read_in() {
    let request = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let base = moment("2026-01-01T00:00:00.000Z");
    let micros = |n: u64| base + std::time::Duration::from_micros(n);
    let start =
        Record::accept(request.request().clone(), micros(900)).expect("the acceptance reads");
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let answered = vec![
        Event::answer_of(br#"{"name": "ada"}"#),
        Event::Transfer {
            to: "kai".to_owned(),
            expect: 1,
        },
    ];
    let record = record::task(start, vec![laid], micros(1_000_000));
    let record = record::task(record, answered, micros(20_000_200));
    let due = vec![Event::Due(record::Deadline::Duty)];
    let handed = record::task(record, due, micros(20_000_900));
    let text = handed.read_out();
    let at = |at: &str| format!("\"at\": \"2026-01-01T00:00:{at}Z\"");
    let third = "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"deadline\"";
    for stated in [
        "\"accepted_at\": \"2026-01-01T00:00:00.000Z\"".to_owned(),
        format!("{},\n      \"verdict\": \"counted\"", at("20.000")),
        format!("\"cause\": \"transfer\",\n      {}", at("20.000")),
        format!("{third},\n      {}", at("20.000")),
    ] {
        assert!(text.contains(&stated), "{stated}\n{text}");
    }
    let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(read.read_out(), text);
    assert_eq!((read.holder(), read.version()), (Some("lin"), 3));
    assert_eq!(read.stage(), Some(Stage::Assignment));
}

/// The read of the last merge, finding 2: a counted answer excuses a held assignment's missing
/// duty timer only where a later version gave its stage back at or behind the duty's deadline,
/// since that version's task read the deadline over the application with no handoff. The owner's
/// answer counts at 2 s, a transfer to `kai` gives the stage back, `kai`'s install returns a
/// quarter second later and `kai`'s instruction stands a second behind the transfer. With the
/// transfer at 5 s the duty's timer stays open, and that text with its timer taken out is
/// refused at `open`; with the transfer at 25 s the text keeps no duty timer and reads in,
/// `kai`'s under version 2. Rejects a read-in that takes any counted answer for a read of the
/// deadline.
#[test]
fn a_counted_answer_excuses_a_missing_duty_timer_only_where_its_stage_ran_to_the_deadline() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let build = |transfer: &str, installed: &str, laid: &str| {
        let history = [
            (
                Event::answer_of(br#"{"name": "ada"}"#),
                "2026-01-01T00:00:02.000Z",
            ),
            (
                Event::Transfer {
                    to: "kai".to_owned(),
                    expect: 1,
                },
                transfer,
            ),
            (
                Event::Installed {
                    number: 2,
                    ended: Acted::Completed(INSTALLED_MD.0.into()),
                },
                installed,
            ),
            (
                Event::Laid {
                    name: "kai".to_owned(),
                    version: 2,
                    ended: Laying::Laid,
                },
                laid,
            ),
        ];
        let built = history.iter().fold(start.clone(), |r, (event, at)| {
            record::task(r, vec![event.clone()], moment(at))
        });
        built.read_out()
    };
    let early = build(
        "2026-01-01T00:00:05.000Z",
        "2026-01-01T00:00:05.250Z",
        "2026-01-01T00:00:06.000Z",
    );
    let untimed = edited(&early, &format!(",\n{DUTY_TIMER}"), "");
    let refusal = Record::read_in(&untimed).expect_err(&untimed);
    assert_eq!(refusal.field(), Some("open"), "{refusal}\n{untimed}");
    let late = build(
        "2026-01-01T00:00:25.000Z",
        "2026-01-01T00:00:25.250Z",
        "2026-01-01T00:00:26.000Z",
    );
    assert!(!late.contains("\"deadline\": \"duty\""), "{late}");
    let read = Record::read_in(&late).unwrap_or_else(|e| panic!("{e}\n{late}"));
    assert_eq!(read.read_out(), late);
    assert_eq!((read.holder(), read.version()), (Some("kai"), 2));
    assert_eq!(read.stage(), Some(Stage::Assignment));
}

/// The read of the last merge, finding 3: the duty's deadline hands the duty over in the first
/// task at or behind it that finds the duty held, so a version by the deadline stands behind no
/// entry of a later millisecond than the deadline's. Built by the transition function, each
/// with its third version: the owner's answer at 2 s, a transfer to `kai` at 25 s, whose task
/// read the deadline over the application, and a transfer to the successor at 30 s; and a
/// transfer to `kai` at 5 s, `kai`'s install returned at 19 s, and a task at 30 s that hands the
/// duty to the successor. The second reads in; the first with its third version's cause made
/// `deadline`, and the second with the install's return moved to 25 s, are each refused at
/// `versions`. Rejects a read-in that holds a handoff to the deadline's moment alone.
#[test]
fn a_handoff_stands_behind_no_task_that_read_the_duty_deadline_ahead_of_it() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let transfer = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let installed = Event::Installed {
        number: 1,
        ended: Acted::Completed(INSTALLED_MD.0.into()),
    };
    let build = |history: &[(Event, &str)]| {
        let built = history.iter().fold(start.clone(), |r, (event, at)| {
            record::task(r, vec![event.clone()], moment(at))
        });
        built.read_out()
    };
    let read_twice = build(&[
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (transfer("kai", 1), "2026-01-01T00:00:25.000Z"),
        (transfer("lin", 2), "2026-01-01T00:00:30.000Z"),
    ]);
    let third = "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"transfer\"";
    let claimed = edited(&read_twice, third, &third.replace("transfer", "deadline"));
    let handed = build(&[
        (transfer("kai", 1), "2026-01-01T00:00:05.000Z"),
        (installed, "2026-01-01T00:00:19.000Z"),
        (
            Event::Due(record::Deadline::Duty),
            "2026-01-01T00:00:30.000Z",
        ),
    ]);
    let handoff =
        "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"deadline\",\n      \
        \"at\": \"2026-01-01T00:00:30.000Z\"";
    assert!(handed.contains(handoff), "{handed}");
    let read = Record::read_in(&handed).unwrap_or_else(|e| panic!("{e}\n{handed}"));
    assert_eq!(read.read_out(), handed);
    assert_eq!((read.holder(), read.version()), (Some("lin"), 3));
    let returned_late = handed.replace("T00:00:19.000Z", "T00:00:25.000Z");
    for text in [claimed, returned_late] {
        let refusal = Record::read_in(&text).expect_err(&text);
        assert_eq!(refusal.field(), Some("versions"), "{refusal}\n{text}");
    }
}

/// The second read of the last repairs, its first fault: a claimed handoff stands behind no
/// transfer that the line of versions puts ahead of it at a moment behind the duty's deadline's
/// millisecond, though the two tie. Accepted at 0.0009 s, so the duty is due at 20.0009 s and
/// reads 20 s on disk; the owner's answer counts at 20.0002 s, where its application opens, a
/// transfer to `kai` at 25 s gives the stage back, its task having read the deadline over the
/// application with no handoff, and a transfer to the successor at 25 s in another task takes
/// version 3: that text reads in. With version 3's cause made `deadline`, the text claims a
/// handoff at 25 s behind `kai`'s transfer of 25 s, whose task read the deadline first (in the
/// writer, `reckon` reads it ahead of a transfer), and it is refused at `versions`. Rejects a
/// read-in that holds the entries ahead of a handoff to that handoff's moment alone.
#[test]
fn a_claimed_handoff_stands_behind_no_transfer_behind_the_duty_deadlines_millisecond() {
    let request = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let base = moment("2026-01-01T00:00:00.000Z");
    let micros = |n: u64| base + std::time::Duration::from_micros(n);
    let start =
        Record::accept(request.request().clone(), micros(900)).expect("the acceptance reads");
    let transfer = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let history = [
        (laid, micros(1_000_000)),
        (Event::answer_of(br#"{"name": "ada"}"#), micros(20_000_200)),
        (transfer("kai", 1), micros(25_000_000)),
        (transfer("lin", 2), micros(25_000_000)),
    ];
    let built = (history.iter()).fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], *at)
    });
    let genuine = built.read_out();
    let read = Record::read_in(&genuine).unwrap_or_else(|e| panic!("{e}\n{genuine}"));
    assert_eq!(read.read_out(), genuine);
    let third =
        "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"transfer\",\n      \
        \"at\": \"2026-01-01T00:00:25.000Z\"";
    let claimed = edited(&genuine, third, &third.replace("transfer", "deadline"));
    let refusal = Record::read_in(&claimed).expect_err(&claimed);
    assert_eq!(refusal.field(), Some("versions"), "{refusal}\n{claimed}");
}

/// The second read of the last repairs, its second fault: where the duty's deadline is 0
/// seconds, the deadline is the acceptance itself, and no answer counts ahead of it, since the
/// first task of the duty reads that deadline ahead of its answers. A request of a duty of 0 s
/// and a request's deadline of 120 s, accepted at 0 s with no laying: the owner's answer counts
/// under version 1, where its application opens, a transfer to `kai` takes version 2 and a
/// transfer to the successor version 3, each in a task of its own inside the acceptance's
/// millisecond, built on a duty of 20 s by the driver's steps. With the request's duty made 0 s,
/// version 3's cause made `deadline` and the duty's timer taken out, as a handoff at the
/// acceptance would leave it, the text is refused at `answers`: the owner's count stands under
/// a version below the handoff's at that deadline's own moment. Rejects a read-in that lets the
/// deadline's millisecond hold a count ahead of a deadline of 0 s.
#[test]
fn a_duty_of_zero_seconds_holds_no_count_ahead_of_its_handoff() {
    let request = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let base = moment("2026-01-01T00:00:00.000Z");
    let micros = |n: u64| base + std::time::Duration::from_micros(n);
    let start = Record::accept(request.request().clone(), base).expect("the acceptance reads");
    let transfer = |to: &str, expect| Event::Transfer {
        to: to.to_owned(),
        expect,
    };
    let history = [
        (Event::answer_of(br#"{"name": "ada"}"#), micros(200)),
        (transfer("kai", 1), micros(300)),
        (transfer("lin", 2), micros(400)),
    ];
    let built = (history.iter()).fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], *at)
    });
    let genuine = built.read_out();
    let duty = "\\\"duty_deadline_seconds\\\": 20";
    let third = "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"transfer\"";
    let zero = edited(&genuine, duty, &duty.replace("20", "0"));
    let zero = edited(&zero, third, &third.replace("transfer", "deadline"));
    let zero = edited(&zero, &format!(",\n{DUTY_TIMER}"), "");
    let refusal = Record::read_in(&zero).expect_err(&zero);
    assert_eq!(refusal.field(), Some("answers"), "{refusal}\n{zero}");
}

/// The read of the last merge, finding 7: an install that the target refused ends the
/// assignment where it closes the duty. A transfer to `kai` at 5 s, whose install the target
/// refused at 5.25 s, and the reply: the read-in's stage ends are the assignment's at 5.25 s
/// alone. Rejects a read-in that ends no stage at a refused install.
#[test]
fn a_refused_install_ends_the_assignment_in_the_read_in() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let history = [
        (
            Event::Transfer {
                to: "kai".to_owned(),
                expect: 1,
            },
            "2026-01-01T00:00:05.000Z",
        ),
        (
            Event::Installed {
                number: 1,
                ended: Acted::Refused(Some(INSTALLED_MD.0.into())),
            },
            "2026-01-01T00:00:05.250Z",
        ),
        (Event::Replied { ok: true }, "2026-01-01T00:00:05.250Z"),
    ];
    let built = history.iter().fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], moment(at))
    });
    let text = built.read_out();
    let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(read.read_out(), text);
    let ended = [(Stage::Assignment, moment("2026-01-01T00:00:05.250Z"))];
    assert_eq!(read.ends(), &ended[..]);
}

/// The read of the last merge, finding 9: an action under a version that `versions` does not
/// give is refused at `actions`, also under the greatest version the form can state. The
/// owner's application refused at 3 s behind the answer at 2 s, built by the transition
/// function, with its version made 18446744073709551615. Rejects a read-in that computes that
/// version's successor before it finds the version.
#[test]
fn an_action_under_the_greatest_version_is_refused_by_its_field() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let history = [
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (
            Event::Applied {
                number: 1,
                ended: Acted::Refused(Some(APPLIED_MD.0.into())),
            },
            "2026-01-01T00:00:03.000Z",
        ),
        (Event::Replied { ok: true }, "2026-01-01T00:00:03.000Z"),
    ];
    let built = history.iter().fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], moment(at))
    });
    let acting = "\"version\": 1,\n      \"started_at\"";
    let text = edited(
        &built.read_out(),
        acting,
        &acting.replace('1', &u64::MAX.to_string()),
    );
    let refusal = Record::read_in(&text).expect_err(&text);
    assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{text}");
}

/// The read of the last merge, finding 4: each application stands under the answer that
/// counted under its version, in that answer's name, one open at a time. Built by the driver's
/// steps in three tasks of the millisecond at 2 s: the owner's answer under version 1 and a
/// transfer to `kai`, `kai`'s install's return, and `kai`'s answer under version 2. The transfer
/// in the owner's task gives the stage back ahead of the driver's step, so the owner's answer
/// has no application (issue 30, the panel's C21); the install completes and `kai`'s
/// application stays open, each at 2 s. The text with `kai`'s application made the owner's, and
/// the text with a second open application of `kai`'s behind his first, are each refused at
/// `actions`. Rejects a read-in that pairs an application with a counted answer by its moment
/// alone, and one that takes two entries open at once.
#[test]
fn each_counted_answer_has_an_application_of_its_own() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let base = moment("2026-01-01T00:00:02.000Z");
    let micros = |n: u64| base + std::time::Duration::from_micros(n);
    let answered = vec![
        Event::answer_of(br#"{"name": "ada"}"#),
        Event::Transfer {
            to: "kai".to_owned(),
            expect: 1,
        },
    ];
    let installed = vec![Event::Installed {
        number: 1,
        ended: Acted::Completed(INSTALLED_MD.0.into()),
    }];
    let record = record::task(start, answered, micros(100));
    let record = record::task(record, installed, micros(200));
    let kai = vec![Event::answer_of(br#"{"name": "kai"}"#)];
    let genuine = record::task(record, kai, micros(300)).read_out();
    let applying = |n: u64, name: &str, version: u64| {
        format!(
            "    {{\n      \"number\": {n},\n      \"kind\": \"apply\",\n      \
            \"holder\": \"{name}\",\n      \"version\": {version},\n      \
            \"started_at\": \"2026-01-01T00:00:02.000Z\",\n      \"outcome\": \"open\"\n    }}"
        )
    };
    assert!(
        genuine.contains(&format!("{}\n  ]", applying(2, "kai", 2))),
        "{genuine}"
    );
    let read = Record::read_in(&genuine).unwrap_or_else(|e| panic!("{e}\n{genuine}"));
    assert_eq!(read.read_out(), genuine);
    let kais = applying(2, "kai", 2);
    let owners = edited(&genuine, &kais, &applying(2, "ada", 1));
    let doubled = edited(
        &genuine,
        &kais,
        &format!("{kais},\n{}", applying(3, "kai", 2)),
    );
    for borrowed in [owners, doubled] {
        let refusal = Record::read_in(&borrowed).expect_err(&borrowed);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{borrowed}");
    }
}

/// The read of the last merge, finding 5: each passed application has a read of its own at its
/// end, under its version and in its name. Built by the driver's steps: the owner's answer at
/// 2 s and its application passed at 3 s, where the owner's verification opens; a transfer to
/// `kai` at 5 s, which ends that verification `unknown` and leaves the stage the verification
/// (issue 30); `kai`'s install's return at 5.25 s, where the verification reads again in `kai`'s
/// name. `kai`'s answer at 7 s is refused, since an answer counted already. The text with the
/// owner's verification taken out, numbered in their places, and the text with a second open
/// read of `kai`'s behind his first, are each refused at `actions`. Rejects a read-in that holds
/// a passed application's read by its count alone.
#[test]
fn each_passed_application_has_a_verification_of_its_own() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let history = [
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (
            Event::Applied {
                number: 1,
                ended: Acted::Completed(APPLIED_MD.0.into()),
            },
            "2026-01-01T00:00:03.000Z",
        ),
        (
            Event::Transfer {
                to: "kai".to_owned(),
                expect: 1,
            },
            "2026-01-01T00:00:05.000Z",
        ),
        (
            Event::Installed {
                number: 3,
                ended: Acted::Completed(INSTALLED_MD.0.into()),
            },
            "2026-01-01T00:00:05.250Z",
        ),
        (
            Event::answer_of(br#"{"name": "kai"}"#),
            "2026-01-01T00:00:07.000Z",
        ),
    ];
    let built = history.iter().fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], moment(at))
    });
    assert_eq!(built.stage(), Some(Stage::Verification));
    let genuine = built.read_out();
    let owners = "    {\n      \"number\": 2,\n      \"kind\": \"verify\",\n      \
        \"holder\": \"ada\",\n      \"version\": 1,\n      \
        \"started_at\": \"2026-01-01T00:00:03.000Z\",\n      \
        \"ended_at\": \"2026-01-01T00:00:05.000Z\",\n      \"outcome\": \"unknown\",\n      \
        \"reason\": \"the duty moved while it was open\"\n    },\n";
    let kais = |n: u64| {
        format!(
            "    {{\n      \"number\": {n},\n      \"kind\": \"verify\",\n      \
            \"holder\": \"kai\",\n      \"version\": 2,\n      \
            \"started_at\": \"2026-01-01T00:00:05.250Z\",\n      \"outcome\": \"open\"\n    }}"
        )
    };
    assert!(genuine.contains(owners), "{genuine}");
    assert!(genuine.contains(&format!("{}\n  ]", kais(4))), "{genuine}");
    let read = Record::read_in(&genuine).unwrap_or_else(|e| panic!("{e}\n{genuine}"));
    assert_eq!(read.read_out(), genuine);
    let number = |n: u64| format!("\"number\": {n}");
    let unread = edited(&genuine, owners, "")
        .replacen(&number(3), &number(2), 1)
        .replacen(&number(4), &number(3), 1);
    let doubled = edited(&genuine, &kais(4), &format!("{},\n{}", kais(4), kais(5)));
    for borrowed in [unread, doubled] {
        let refusal = Record::read_in(&borrowed).expect_err(&borrowed);
        assert_eq!(refusal.field(), Some("actions"), "{refusal}\n{borrowed}");
    }
}

/// The read of the last merge, finding 12: the document's rules of `actions` hold a counted
/// answer below a version by the deadline and a read that ended `unknown` short of the duty's
/// close. Built by the driver's steps: the owner's answer under version 1 at 2 s, a transfer to
/// `kai` at 5 s over the open application, which ends it `unknown`, `kai`'s install's return at
/// 5.25 s, where the read behind that application opens; that read ends `unknown` at 5.5 s with
/// the runner's reason, and the read again at its end finds the change absent at 5.75 s; `kai`'s
/// instruction at 6 s, and a task at 20 s that hands `kai`'s assignment to the successor under
/// version 3, whose install opens. The text reads in as itself, in the successor's name under
/// version 3, with the owner's counted answer under version 1 and the read of unknown end ahead
/// of the one that found the change absent.
#[test]
fn a_count_below_the_handoffs_version_and_an_unknown_verification_read_in() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let history = [
        (
            Event::answer_of(br#"{"name": "ada"}"#),
            "2026-01-01T00:00:02.000Z",
        ),
        (
            Event::Transfer {
                to: "kai".to_owned(),
                expect: 1,
            },
            "2026-01-01T00:00:05.000Z",
        ),
        (
            Event::Installed {
                number: 2,
                ended: Acted::Completed(INSTALLED_MD.0.into()),
            },
            "2026-01-01T00:00:05.250Z",
        ),
        (
            Event::Verified {
                number: 3,
                ended: Read::Unknown("its heartbeat stopped".to_owned()),
            },
            "2026-01-01T00:00:05.500Z",
        ),
        (
            Event::Verified {
                number: 4,
                ended: Read::Failed(Some(Reading {
                    evidence: VERIFIED_MD.0.into(),
                    revision: None,
                    found: Some("absent".to_owned()),
                })),
            },
            "2026-01-01T00:00:05.750Z",
        ),
        (
            Event::Laid {
                name: "kai".to_owned(),
                version: 2,
                ended: Laying::Laid,
            },
            "2026-01-01T00:00:06.000Z",
        ),
        (
            Event::Due(record::Deadline::Duty),
            "2026-01-01T00:00:20.000Z",
        ),
    ];
    let built = history.iter().fold(start, |r, (event, at)| {
        record::task(r, vec![event.clone()], moment(at))
    });
    let text = built.read_out();
    let unknown =
        "\"kind\": \"verify\",\n      \"holder\": \"kai\",\n      \"version\": 2,\n      \
        \"started_at\": \"2026-01-01T00:00:05.250Z\",\n      \
        \"ended_at\": \"2026-01-01T00:00:05.500Z\",\n      \"outcome\": \"unknown\",\n      \
        \"reason\": \"its heartbeat stopped\"\n    },\n    \
        {\n      \"number\": 4,\n      \"kind\": \"verify\"";
    let third = "\"version\": 3,\n      \"holder\": \"lin\",\n      \"cause\": \"deadline\"";
    let last = "\"number\": 5,\n      \"kind\": \"install\"";
    for stated in [ADA_COUNTED, unknown, third, last] {
        assert!(text.contains(stated), "{stated}\n{text}");
    }
    let read = Record::read_in(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(read.read_out(), text);
    assert_eq!((read.holder(), read.version()), (Some("lin"), 3));
    assert_eq!(read.stage(), Some(Stage::Assignment));
}

/// Group 3, a duty that completed over one install attempt of unknown
/// end. The history, by the driver's steps: a transfer to `kai` at 5 s; the first install of
/// version 2 ends `unknown` at 5.1 s with no report, and the second returns at 5.25 s; `kai`'s
/// instruction stands at 6 s and `kai`'s answer counts at 7 s; the application passes at 8 s;
/// the verification passes at 9.25 s with the revision `4f2c` and no `- found:` line; the reply
/// writes the result. The record is closed, its result reads `completed`, and it keeps nothing
/// open. A closed duty whose reply has ended owes nothing on an earlier attempt, so `next` prints
/// `none`; while it is open, behind `kai`'s laying at 6 s, the first install's unknown end holds
/// the pause, and the line names it. Rejects a reader that refuses a completed duty for good with
/// "action 1 (install) reads unknown", and one that asks no duty what an attempt owes.
#[test]
fn a_completed_duty_over_an_install_attempt_of_unknown_end_prints_none() {
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let step =
        |record, (event, at): &(Event, &str)| record::task(record, vec![event.clone()], moment(at));
    let installed = "/updates/runs/form-1/install/attempt-2/evidence.md";
    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 1,
    };
    let lost = Event::Installed {
        number: 1,
        ended: Acted::Unknown("it missed its heartbeat".to_owned()),
    };
    let returned = Event::Installed {
        number: 2,
        ended: Acted::Completed(installed.into()),
    };
    let laid = Event::Laid {
        name: "kai".to_owned(),
        version: 2,
        ended: Laying::Laid,
    };
    let applied = Event::Applied {
        number: 3,
        ended: Acted::Completed(APPLIED_MD.0.into()),
    };
    let verified = Event::Verified {
        number: 4,
        ended: Read::Passed(Reading {
            evidence: VERIFIED_MD.0.into(),
            revision: Some("4f2c".to_owned()),
            found: None,
        }),
    };
    let history = [
        (transfer, "2026-01-01T00:00:05.000Z"),
        (lost, "2026-01-01T00:00:05.100Z"),
        (returned, "2026-01-01T00:00:05.250Z"),
        (laid, "2026-01-01T00:00:06.000Z"),
        (
            Event::answer_of(br#"{"name": "kai"}"#),
            "2026-01-01T00:00:07.000Z",
        ),
        (applied, "2026-01-01T00:00:08.000Z"),
        (verified, "2026-01-01T00:00:09.250Z"),
        (Event::Replied { ok: true }, "2026-01-01T00:00:09.250Z"),
    ];
    let open = history[..4].iter().fold(start.clone(), step);
    let files = [
        ADA_MD,
        KAI_MD,
        (installed, "install.md", "Installed version 2.\n"),
    ];
    let dir = checkpoint(&open.read_out(), &files);
    let line = format!(
        "{}/record.json: action 1 (install) reads unknown: no read behind it stated the change \
         present or absent",
        dir.path().display()
    );
    outside(
        &next(dir.path(), &["--at", "2026-01-01T00:00:06.000Z"]),
        &line,
    );
    let built = history.iter().fold(start, step);
    // The writer's own account: the duty is closed, completed by the verification's evidence in
    // `kai`'s name, with its reply written, no close's version and nothing open.
    assert_eq!(built.stage(), None);
    assert_eq!(built.result(), Some(&Ok(VERIFIED_MD.0.into())));
    assert_eq!(
        (built.answered_by(), built.replied()),
        (Some("kai"), Some(true))
    );
    assert_eq!((built.holder(), built.version()), (Some("kai"), 2));
    assert_eq!(record::open(&built), Vec::new());
    let text = built.read_out();
    assert!(text.contains("\"outcome\": \"completed\",\n    \"answered_by\": \"kai\""));
    let copies = [
        ADA_MD,
        KAI_MD,
        (installed, "install.md", "Installed version 2.\n"),
        APPLIED_MD,
        (VERIFIED_MD.0, "verify.md", "- revision: 4f2c\n"),
    ];
    let dir = checkpoint(&text, &copies);
    printed(
        &next(dir.path(), &["--at", "2026-01-01T00:00:10.000Z"]),
        "request: form-1\nnext: none completed /updates/result.json\nrevision: 4f2c\n",
    );
}

/// The set of the record `text` with the files `files`, laid by hand and written by the export,
/// each read by `next`: both print `lines`, with the paths as each set's record names them.
async fn read_and_exported(text: &str, files: &[(&str, &str, &str)], lines: &str) {
    printed(&next(checkpoint(text, files).path(), &[]), lines);
    let work = TempDir::new();
    let text = lay(&work, text, files);
    let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
    let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
    assert_eq!(exported, Ok(()));
    let lines = lines.replace("/updates", work.path().to_str().expect("a UTF-8 path"));
    printed(&next(&work.path().join("checkpoint"), &[]), &lines);
}

/// Groups 3 and 4, two duties of one end, by the driver's steps, each read by `next` and
/// exported: each closed as a failure at its application, whose first attempt ended `unknown`,
/// with its effect unread, since the close's read gave no finding, and its reply wrote the
/// result. In the first the runner reports the unknown end at 3 s, read 2 finds the change absent
/// at 4 s, and the close's install 3 of version 2 and its read 4 follow. In the second no read
/// stands ahead of the close: the request's deadline comes over the open application, and the
/// close's install 2 and its read 3 follow. Rejects a predicate that asks a closed duty what an
/// earlier attempt owes, which passes the first by its read ahead of the fence and refuses the
/// second for good with "action 1 (apply) reads unknown".
#[tokio::test]
async fn a_failed_duty_over_an_application_of_unknown_end_is_read_and_exported() {
    let at = |t: &str| moment(&format!("2026-01-01T00:{t}.000Z"));
    let installed = |number| Event::Installed {
        number,
        ended: Acted::Completed(INSTALLED_MD.0.into()),
    };
    let read = |number, reading| Event::Verified {
        number,
        ended: Read::Failed(reading),
    };
    let lost = Event::Applied {
        number: 1,
        ended: Acted::Unknown("it missed its heartbeat".to_owned()),
    };
    let absent = Reading {
        evidence: VERIFIED_MD.0.into(),
        revision: None,
        found: Some("absent".to_owned()),
    };
    let answered = || (Event::answer_of(br#"{"name": "ada"}"#), "00:02");
    let replied = |t| (Event::Replied { ok: true }, t);
    let with_a_read = vec![
        answered(),
        (lost, "00:03"),
        (read(2, Some(absent)), "00:04"),
        (installed(3), "00:05"),
        (read(4, None), "00:06"),
        replied("00:06"),
    ];
    let without = vec![
        answered(),
        (Event::Due(record::Deadline::Request), "02:00"),
        (installed(2), "02:01"),
        (read(3, None), "02:02"),
        replied("02:02"),
    ];
    let copies = [ADA_MD, VERIFIED_MD, INSTALLED_MD];
    for (history, copies) in [
        (with_a_read, &copies[..]),
        (without, &[ADA_MD, INSTALLED_MD]),
    ] {
        let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        let built = (history.into_iter()).fold(start, |record, (event, t)| {
            record::task(record, vec![event], at(t))
        });
        let unread = Err((Stage::Application, Some(Stated::Unread)));
        assert_eq!(
            (built.result(), built.replied()),
            (Some(&unread), Some(true))
        );
        let lines = "request: form-1\nnext: none failed at application /updates/result.json; the \
            effect is unread, which says nothing of the target: read the target ahead of any \
            further request\nrevision: none read\n";
        read_and_exported(&built.read_out(), copies, lines).await;
    }
}

/// Group 4, two read-outs of one closed duty that differ by one field at line 20, counted by hand,
/// as two workers of two builds give them: `target_revision`, which the second lacks, and a field
/// of another build ahead of it, which the first lacks. The refusal names the line and what each
/// read-out holds there. Rejects a refusal that names one read-out's field alone, which is the
/// field behind the missing one in one of the two, and one that names a later place.
#[tokio::test]
async fn two_read_outs_that_differ_by_a_field_are_refused_with_the_place_named() {
    let revision = "  \"target_revision\": \"4f2c\",\n";
    let without = edited(&verified(), revision, "");
    let further = edited(
        &verified(),
        revision,
        &format!("  \"spare\": 1,\n{revision}"),
    );
    for (second, place) in [
        (
            without,
            "`target_revision` in the first and `instructions` in the second",
        ),
        (
            further,
            "`target_revision` in the first and `spare` in the second",
        ),
    ] {
        let work = TempDir::new();
        let first = lay(&work, &verified(), &[ADA_MD, APPLIED_MD, VERIFIED_MD]);
        let second = lay(&work, &second, &[]);
        let before = contents(work.path());
        let staging = checkpoint::staging(&work.path().join("checkpoint")).expect("a name");
        let refusal = run_export(&work, &staging, vec![first, second], None).await;
        assert_eq!(refusal, Err(format!("{CHANGED} at line 20, {place}")));
        assert_eq!(contents(work.path()), before);
    }
}

/// Group 4: a destination that the duty needs is refused with nothing laid, over the awaited
/// answer's record, whose result, `runs` and `holds` do not stand yet: the result's path, a place
/// in each of the three trees, and one through a link that resolves into a tree. So is a
/// destination that cannot be compared with the result, whose directory is spelled through a
/// directory that does not stand yet, and so is a staging path that is the result, or one in another
/// directory than the destination's. A destination outside exports as before. Rejects an export
/// with no such check, one that leaves a tree out or compares the paths as text, one that takes a
/// comparison that failed for a path outside, and a check behind the staging.
#[tokio::test]
async fn an_export_to_a_path_the_duty_needs_is_refused_ahead_of_any_staging() {
    let result = "it is the result of request form-1; no set was written; choose another directory";
    let tree = "it lies in a directory the runtime writes beside the result of request form-1; no \
        set was written; choose another directory";
    for (to, problem) in [
        ("result.json", result),
        ("assignments/ada/set", tree),
        ("runs/form-1/set", tree),
        ("holds/set", tree),
        ("link/set", tree),
        // A tree's own name, which does not stand yet: the set would become the tree.
        ("runs", tree),
        ("holds", tree),
        // A tree's name in another letter case, whose directory does not stand yet.
        ("RUNS/set", tree),
    ] {
        let work = TempDir::new();
        let text = lay(&work, &awaiting(), &[ADA_MD]);
        let link = work.path().join("link");
        std::os::unix::fs::symlink(work.path().join("assignments/ada"), link).expect("link it");
        let before = contents(work.path());
        let to = work.path().join(to);
        let staging = checkpoint::staging(&to).expect("a name");
        let reads = scripted(vec![text.clone(), text]);
        let refusal = checkpoint::export(&to, &staging, reads, |_| false).await;
        assert_eq!(refusal, Err(format!("{}: {problem}", to.display())));
        assert_eq!(contents(work.path()), before);
    }

    // A staging path that the caller gives is held to the same, with a destination that passes, and
    // to a name of its own beside that destination, so one sync keeps both names.
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let before = contents(work.path());
    let beside = "expected the staging directory under another name beside the destination";
    let named = edited(&text, "result.json", ".set.export-4-5-6");
    for (staging, problem) in [
        (".set.export-4-5-6", result),
        ("assignments/ada/staged", beside),
        ("set", beside),
        // No name of its own: joined to its directory it is an entry that stands.
        ("..", beside),
    ] {
        let staging = work.path().join(staging);
        let reads = scripted(vec![named.clone(), named.clone()]);
        let reached = |point| panic!("the export reached {point:?}");
        let refusal = checkpoint::export(&work.path().join("set"), &staging, reads, reached).await;
        assert_eq!(refusal, Err(format!("{}: {problem}", staging.display())));
        assert_eq!(contents(work.path()), before);
    }
    // The destination's directory under another spelling is the same directory.
    let staging = work.path().join("assignments/../.set.export-1-2-3");
    let reads = scripted(vec![text.clone(), text]);
    let ended = checkpoint::export(&work.path().join("set"), &staging, reads, |_| false).await;
    assert_eq!(ended, Ok(()));

    // The request's result is `later/../result.json`, and `later` does not stand yet.
    let work = TempDir::new();
    let unmade = edited(
        &awaiting(),
        r#"\"result.json\""#,
        r#"\"later/../result.json\""#,
    )
    .replace("/updates/assignments", "/updates/later/../assignments");
    let text = lay(&work, &unmade, &[]);
    let to = work.path().join("result.json");
    let staging = checkpoint::staging(&to).expect("a name");
    let reads = scripted(vec![text.clone(), text]);
    let refusal = checkpoint::export(&to, &staging, reads, |_| false).await;
    let line = format!(
        "{}: not compared with the paths the runtime writes for request form-1: {}: No such file \
         or directory (os error 2); no set was written",
        to.display(),
        work.path().join("later/..").display()
    );
    assert_eq!(refusal, Err(line));
    assert_eq!(contents(work.path()), []);

    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    fs::create_dir(work.path().join("runs-notes")).expect("lay a directory");
    let to = work.path().join("runs-notes/set");
    let staging = checkpoint::staging(&to).expect("a name");
    let reads = scripted(vec![text.clone(), text]);
    let exported = checkpoint::export(&to, &staging, reads, |_| false).await;
    assert_eq!(exported, Ok(()));
    assert!(checkpoint::check(&to).is_ok());
}

/// Group 4: an export handed a staging name of another form than `checkpoint::staging` gives is
/// refused by that name ahead of its first read, with nothing made: a plain name, a name of the
/// duty's own, one with no number, one of two numbers and one with a letter among them. The first
/// is a directory that stands with a file in it, and both stand behind the refusal. Rejects a
/// function that stages at whatever name it is told, and removes that directory where it fails: a
/// second export could be let into it, since no rule knows it for a staging directory.
#[tokio::test]
async fn an_export_at_a_staging_name_of_another_form_is_refused_with_nothing_made() {
    let work = TempDir::new();
    lay(&work, &awaiting(), &[ADA_MD]);
    fs::create_dir(work.path().join("staged")).expect("lay a directory");
    fs::write(work.path().join("staged/kept.md"), "kept\n").expect("lay its file");
    let before = contents(work.path());
    for name in [
        "staged",
        "runs",
        ".set.export",
        ".set.export-1-2",
        ".set.export-1-2-x",
    ] {
        let staging = work.path().join(name);
        let unread = async || -> Result<String, String> { panic!("the export read the record") };
        let ended = checkpoint::export(&work.path().join("set"), &staging, unread, |_| false).await;
        let problem = "expected a staging name of the form \
             `.<name>.export-<pid>-<nanoseconds>-<n>`, since a failed export removes it";
        assert_eq!(ended, Err(format!("{}: {problem}", staging.display())));
        assert_eq!(contents(work.path()), before);
    }
}

/// Group 4: a destination inside another export's staging directory, spelled whole, through a link
/// or in another letter case, which a directory can fold, is refused ahead of the first read with
/// that directory's name as spelled in the line, and nothing is
/// written there. A name that only begins so takes a set. Rejects an export that takes any
/// destination whose parent stands: the other export's cleanup removes such a set with its own.
#[tokio::test]
async fn an_export_into_a_staging_directory_is_refused_ahead_of_any_read() {
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let [staged, other] = [".x.export-1-2-3", ".x.export-1-2"].map(|name| work.path().join(name));
    fs::create_dir_all(staged.join("files")).expect("lay a staging directory");
    fs::create_dir_all(work.path().join(".x.EXPORT-1-2-3")).expect("lay another case");
    fs::create_dir(&other).expect("lay a directory");
    std::os::unix::fs::symlink(&staged, work.path().join("link")).expect("link it");
    let before = contents(work.path());
    for (to, name) in [
        (".x.export-1-2-3/set", ".x.export-1-2-3"),
        ("link/files/set", ".x.export-1-2-3"),
        (".x.EXPORT-1-2-3/set", ".x.EXPORT-1-2-3"),
    ] {
        let to = work.path().join(to);
        let staging = checkpoint::staging(&to).expect("a name");
        let unread = async || -> Result<String, String> { panic!("the export read the record") };
        let refusal = checkpoint::export(&to, &staging, unread, |_| false).await;
        let line = "an export's staging directory, which that export renames or removes; choose \
             another directory";
        let line = format!("{}: it lies in {name}, {line}", to.display());
        assert_eq!(refusal, Err(line));
        assert_eq!(contents(work.path()), before);
    }
    let to = other.join("set");
    let staging = checkpoint::staging(&to).expect("a name");
    let reads = scripted(vec![text.clone(), text]);
    let ended = checkpoint::export(&to, &staging, reads, |_| false).await;
    assert_eq!(ended, Ok(()));
}

/// Group 4: while a first export is inside its second read, with its copies staged, a second export
/// whose destination lies in the first one's staging directory is refused, and what the first one
/// staged stands as it was. The same caller's set beside that directory then stands whole behind the
/// first one's failure, which removes its own staging directory alone. Rejects an export that takes
/// any destination whose parent stands: its set ends `Ok` and goes with the first one's cleanup.
#[tokio::test]
async fn a_second_export_into_the_first_ones_staging_directory_is_refused_and_loses_no_set() {
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let to = work.path().join("first");
    let staging = checkpoint::staging(&to).expect("a name");
    let second = |to: PathBuf| {
        let reads = scripted(vec![text.clone(), text.clone()]);
        let staging = checkpoint::staging(&to).expect("a name");
        async move { checkpoint::export(&to, &staging, reads, |_| false).await }
    };
    let mut reads = 0;
    let read = async || {
        reads += 1;
        if reads == 1 {
            return Ok(text.clone());
        }
        let staged = contents(&staging);
        let inside = staging.join("second");
        let line = format!(
            "{}: it lies in {}, an export's staging directory, which that export renames or \
             removes; choose another directory",
            inside.display(),
            staging.file_name().unwrap().display()
        );
        assert_eq!(second(inside).await, Err(line));
        assert_eq!(contents(&staging), staged);
        assert_eq!(second(work.path().join("second")).await, Ok(()));
        Err("the second read failed".to_owned())
    };
    let ended = checkpoint::export(&to, &staging, read, |_| false).await;
    assert_eq!(ended, Err("the second read failed".to_owned()));
    checkpoint::check(&work.path().join("second")).expect("the second export's set stands");
    assert!(!staging.exists() && !to.exists());
}

/// Tells this test binary, run again as a child, the directory of the case below.
const BOUND: &str = "FACTORY_RUNTIME_TEST_BOUND";
/// A destination and a staging path that follow the working directory, though both are absolute.
const BY_CWD: [&str; 2] = ["/proc/self/cwd/set", "/proc/self/cwd/.set.export-1-2-3"];

/// `None` once a child process that ran the case `name` alone has passed; in that child, a directory
/// that holds the awaited answer's files, which it enters, and the read-out laid there.
fn child_of(name: &str) -> Option<(PathBuf, String)> {
    if let Some(work) = std::env::var_os(BOUND).map(PathBuf::from) {
        std::env::set_current_dir(&work).expect("enter the directory");
        let text = fs::read_to_string(work.join("read-out.json")).expect("read the read-out");
        return Some((work, text));
    }
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    work.write("read-out.json", &text);
    let output = Command::new(std::env::current_exe().expect("this test binary"))
        .args(["--exact", name])
        .env(BOUND, work.path())
        .output()
        .expect("run this test again as a child");
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{printed}");
    assert!(printed.contains("1 passed"), "{printed}");
    None
}

/// Lays `other` in `work` with a directory `.set.export-1-2-3` that holds a file; its path and contents.
fn other_in(work: &Path) -> (PathBuf, Contents) {
    let other = work.join("other");
    fs::create_dir_all(other.join(".set.export-1-2-3")).expect("lay the other directory");
    fs::write(other.join(".set.export-1-2-3/kept.md"), "Another's.\n").expect("lay a file");
    (other.clone(), contents(&other))
}

/// Group 4, in a process of its own, since it changes the working directory: an export of
/// relative paths whose callback enters `other` just ahead of the rename puts the set at the
/// destination as bound at its entry; one whose callback enters `other` behind the copies, and
/// whose second read then fails, removes its own staging directory; and `other`, which holds an
/// entry of the staging name, stays as it was by both. From a working directory that was removed
/// a relative destination, and one by `/proc/self/cwd`, is refused ahead of any read, and one spelled
/// whole exports. Rejects an export that resolves either path at its use, which renames or removes
/// the entry of `other`, one that keeps a path whose directory does not resolve, and one that asks
/// for the working directory where neither path needs it.
#[tokio::test]
async fn an_export_keeps_to_its_paths_as_bound_at_its_entry() {
    let Some((work, text)) = child_of("an_export_keeps_to_its_paths_as_bound_at_its_entry") else {
        return;
    };
    let ((other, before), gone) = (other_in(&work), work.join("gone"));
    fs::create_dir(&gone).expect("lay a directory");
    let enter = |dir: &Path| std::env::set_current_dir(dir).expect("enter a directory");
    let entering = |at| {
        let other = &other;
        move |point| {
            if point == at {
                enter(other);
            }
            false
        }
    };
    let twice = || scripted(vec![text.clone(), text.clone()]);
    let (to, staging) = (Path::new("set"), Path::new(".set.export-1-2-3"));

    enter(&work);
    let ended = checkpoint::export(to, staging, twice(), entering(checkpoint::Point::Renaming));
    assert_eq!(ended.await, Ok(()));
    assert_eq!(contents(&other), before);
    checkpoint::check(&work.join("set")).expect("the set stands at the bound destination");

    enter(&work);
    fs::remove_dir_all("set").expect("remove the set");
    let once = scripted(vec![text.clone()]);
    let ended = checkpoint::export(to, staging, once, entering(checkpoint::Point::Copied));
    assert_eq!(ended.await, Err("no read-out is left".to_owned()));
    assert_eq!(contents(&other), before);
    assert!(!work.join("set").exists() && !work.join(".set.export-1-2-3").exists());

    // The first read enters `other`: the paths were bound ahead of it.
    enter(&work);
    let entering = async || {
        enter(&other);
        Ok::<_, String>(text.clone())
    };
    let ended = checkpoint::export(to, staging, entering, |_| false).await;
    assert_eq!(ended, Ok(()));
    assert_eq!(contents(&other), before);
    fs::remove_dir_all(work.join("set")).expect("the set stands at the bound destination");
    enter(&work);
    let [by_cwd, beside] = BY_CWD.map(Path::new);
    let ended = checkpoint::export(by_cwd, beside, entering, |_| false).await;
    assert_eq!((ended, contents(&other)), (Ok(()), before));
    fs::remove_dir_all(work.join("set")).expect("the set stands at the bound destination");

    enter(&gone);
    fs::remove_dir(&gone).expect("remove the working directory");
    let unread = async || -> Result<String, String> { panic!("the export read the record") };
    let ended = checkpoint::export(to, staging, unread, |_| false).await;
    let line = "the working directory: No such file or directory (os error 2)";
    assert_eq!(ended, Err(line.to_owned()));
    // By `/proc/self/cwd` that directory still stands, and no path leads to it.
    let ended = checkpoint::export(by_cwd, beside, unread, |_| false).await;
    let line = "/proc/self/cwd: it does not resolve to a path";
    let cause = "No such file or directory (os error 2)";
    assert_eq!(ended, Err(format!("{line}: {cause}")));
    let (to, staging) = (work.join(to), work.join(staging));
    let ended = checkpoint::export(&to, &staging, twice(), |_| false).await;
    assert_eq!(ended, Ok(()));
}

/// Group 4, in a process of its own: the paths lead through `/proc/self/cwd`, and the second read
/// enters `other` and fails. The entry of the staging name there stands with its file, and the
/// export's own is gone. Rejects a cleanup that looks an absolute path up again.
#[tokio::test]
async fn a_failed_export_removes_what_it_staged_and_no_other() {
    let Some((work, text)) = child_of("a_failed_export_removes_what_it_staged_and_no_other") else {
        return;
    };
    let (other, before) = other_in(&work);
    let mut first = Some(text);
    let read = async || {
        first.take().ok_or_else(|| {
            std::env::set_current_dir(&other).expect("enter a directory");
            "the read failed".to_owned()
        })
    };
    let [to, staging] = BY_CWD.map(Path::new);
    let ended = checkpoint::export(to, staging, read, |_| false).await;
    assert_eq!(ended, Err("the read failed".to_owned()));
    assert_eq!(contents(&other), before);
    assert!(!work.join("set").exists() && !work.join(".set.export-1-2-3").exists());
}

/// Group 4, in a process of its own: with the same paths, a callback that enters `other` just ahead
/// of the rename leaves the set in the directory checked at the entry, and `other` as it was.
/// Rejects a rename that looks an absolute path up again: `Ok`, with the entry of `other` as the set.
#[tokio::test]
async fn an_export_publishes_in_the_directory_of_its_entry() {
    let Some((work, text)) = child_of("an_export_publishes_in_the_directory_of_its_entry") else {
        return;
    };
    let (other, before) = other_in(&work);
    let entering =
        |p| p == checkpoint::Point::Renaming && std::env::set_current_dir(&other).is_err();
    let [to, staging] = BY_CWD.map(Path::new);
    let reads = scripted(vec![text.clone(), text]);
    let ended = checkpoint::export(to, staging, reads, entering).await;
    assert_eq!(ended, Ok(()));
    assert_eq!(contents(&other), before);
    checkpoint::check(&work.join("set")).expect("the set stands in the directory of the entry");
}

/// Group 4: as above, where the parent of both paths is a link that the callback points at `other`.
/// Rejects an export that binds the working directory alone.
#[tokio::test]
async fn an_export_keeps_to_the_directory_a_link_gave_at_its_entry() {
    use std::os::unix::fs::symlink;
    let work = TempDir::new();
    let text = lay(&work, &awaiting(), &[ADA_MD]);
    let (here, link) = (work.path().join("here"), work.path().join("current"));
    let (other, before) = other_in(work.path());
    fs::create_dir(&here).expect("lay a directory");
    symlink(&here, &link).expect("link it");
    let changing = |at| {
        let change = || fs::remove_file(&link).and_then(|()| symlink(&other, &link));
        at == checkpoint::Point::Renaming && change().is_err()
    };
    let (to, staging) = (link.join("set"), link.join(".set.export-1-2-3"));
    let reads = scripted(vec![text.clone(), text]);
    let ended = checkpoint::export(&to, &staging, reads, changing).await;
    assert_eq!(ended, Ok(()));
    assert_eq!(contents(&other), before);
    checkpoint::check(&here.join("set")).expect("the set stands in the directory of the entry");
}

/// Group 4, in a process of its own at umask 022: the first read points the link above both paths
/// below a directory that cannot be searched, and the set takes the bits that a request file of 640
/// lends in the directory bound at the entry. By hand: 750 for each directory, 640 for each file.
/// Rejects modes asked through the destination as given, whose failed look lends the owner's bits
/// alone, `700 700 600 600`; as root that look does not fail, and the case tells nothing.
#[tokio::test]
async fn an_export_asks_its_entry_s_directory_for_the_modes() {
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
    let Some((work, text)) = child_of("an_export_asks_its_entry_s_directory_for_the_modes") else {
        return;
    };
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
    let record: serde_json::Value = serde_json::from_str(&text).unwrap();
    let request = work.join("request.json");
    fs::write(&request, record["request"]["text"].as_str().unwrap()).unwrap();
    fs::set_permissions(&request, fs::Permissions::from_mode(0o640)).unwrap();
    let [here, shut, link] = ["here", "shut", "current"].map(|name| work.join(name));
    fs::create_dir(&here).unwrap();
    fs::create_dir_all(shut.join("in")).unwrap();
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    symlink(&here, &link).unwrap();
    let mut first = true;
    let reads = async || {
        if std::mem::replace(&mut first, false) {
            fs::remove_file(&link).unwrap();
            symlink(shut.join("in"), &link).unwrap();
        }
        Ok::<_, String>(text.clone())
    };
    let (to, staging) = (link.join("set"), link.join(".set.export-1-2-3"));
    let ended = checkpoint::export(&to, &staging, reads, |_| false).await;
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(ended, Ok(()));
    let bits = ["", "files", "record.json", "manifest.json"]
        .map(|name| fs::metadata(here.join("set").join(name)).unwrap().mode() & 0o777)
        .map(|bits| format!("{bits:o}"));
    assert_eq!(bits, ["750", "750", "640", "640"]);
}
