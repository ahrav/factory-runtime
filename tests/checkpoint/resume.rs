//! The resume with no server standing (P8, P3 and the read-in's three additions). Every record
//! text is written by hand from the note's D8 and issue 13's table, on the texts of the file
//! above; the histories the driver's steps take are held to those texts, and never the reverse.
//!
//! The owner's answer is awaited since 1 s in every set but where a case says otherwise. The
//! resumed workflow starts at 10 s, its first task comes at 10.5 s, the raised version's install
//! returns at 10.75 s and its read ends at 11 s.

use super::*;
use factory_runtime::update::{
    applier_instruction, assignment_instruction, install_instruction, RequestFile,
};
use factory_runtime::workflow::{door, record_input, request_input, room, Input};

const LEFT: &str = "the installation that the duty left may have run it";

/// The moment `at` seconds behind the acceptance, inside the first three minutes.
fn t(at: &str) -> String {
    let (seconds, millis) = at.split_once('.').unwrap_or((at, "000"));
    let seconds: u32 = seconds.parse().expect("whole seconds");
    format!(
        "2026-01-01T00:0{}:{:02}.{millis}Z",
        seconds / 60,
        seconds % 60
    )
}

/// A JSON object of a list with the members `members`, as the read-out writes one; a value
/// with no digit alone is quoted.
fn object(members: &[(&str, &str)]) -> String {
    let member = |(name, value): &(&str, &str)| match value.parse::<u64>() {
        Ok(number) => format!("      \"{name}\": {number}"),
        Err(_) => format!("      \"{name}\": \"{value}\""),
    };
    let members: Vec<String> = members.iter().map(member).collect();
    format!("    {{\n{}\n    }}", members.join(",\n"))
}

/// The entry of a version in `versions`; an empty holder and an empty return are left out.
fn version(number: &str, holder: &str, cause: &str, at: &str, installed: &str) -> String {
    let (at, installed) = (t(at), (!installed.is_empty()).then(|| t(installed)));
    let mut members = vec![("version", number)];
    members.extend((!holder.is_empty()).then_some(("holder", holder)));
    members.extend([("cause", cause), ("at", at.as_str())]);
    members.extend(installed.as_deref().map(|at| ("installed_at", at)));
    object(&members)
}

/// An entry of `actions` from `from` to `to`, open where `to` is empty, with `rest` behind its
/// outcome.
fn action(
    [number, kind, holder, version]: [&str; 4],
    [from, to]: [&str; 2],
    outcome: &str,
    rest: &[(&str, &str)],
) -> String {
    let (from, to) = (t(from), (!to.is_empty()).then(|| t(to)));
    let mut members = vec![("number", number), ("kind", kind)];
    members.extend((!holder.is_empty()).then_some(("holder", holder)));
    members.extend([("version", version), ("started_at", from.as_str())]);
    members.extend(to.as_deref().map(|at| ("ended_at", at)));
    members.push(("outcome", outcome));
    members.extend(rest);
    object(&members)
}

/// The application that the resume of the awaited answer enters at `at`, with what a read
/// behind it found.
fn left(at: &str, found: Option<&str>) -> String {
    let mut rest = vec![("reason", LEFT)];
    rest.extend(found.map(|found| ("found", found)));
    action(["1", "apply", "ada", "1"], [at, at], "unknown", &rest)
}

/// The text of the record that a resume of the awaited answer builds, with `state`, the raised
/// version's entry and holder, and the members behind `successor`.
fn built(state: &str, holder: &str, raised: &str, rest: &[String]) -> String {
    let first = version("1", "ada", "accepted", "0", "");
    let mut members = Vec::new();
    members.extend((!holder.is_empty()).then(|| format!("  \"holder\": \"{holder}\"")));
    members.push("  \"authority_version\": 2".to_owned());
    members.push(list("versions", &[&first, raised]));
    members.push("  \"successor\": \"lin\"".to_owned());
    members.extend(rest.iter().cloned());
    whole(REQUEST, state, &members)
}

fn installed(number: usize, ended: Acted) -> Event {
    Event::Installed { number, ended }
}

/// The end of the read `number` that found the change `found`.
fn found(number: usize, found: &str) -> Event {
    let read = Reading {
        evidence: VERIFIED_MD.0.into(),
        revision: Some("4f2c".to_owned()),
        found: Some(found.to_owned()),
    };
    let ended = match found {
        "present" => Read::Passed(read),
        _ => Read::Failed(Some(read)),
    };
    Event::Verified { number, ended }
}

/// The record of the set `text` resumed at the workflow's start `start`, behind the tasks
/// `history`, each at its moment; the first takes no event where it is `None`.
fn resumed(text: &str, start: &str, history: &[(Option<Event>, &str)]) -> Record {
    let set = Record::read_in(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let start = set.resume(moment(&t(start))).expect("the set resumes");
    history.iter().fold(start, |record, (event, at)| {
        record::task(record, event.iter().cloned().collect(), moment(&t(at)))
    })
}

/// The driver's record reads out as `text`, and `text` reads in as that record.
#[track_caller]
fn holds(record: &Record, text: &str) {
    assert_eq!(record.read_out(), text);
    let read = Record::read_in(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(read.read_out(), text);
    assert_eq!(record::open(&read), record::open(record));
    assert_eq!(read.result(), record.result());
    assert_eq!(read.replied(), record.replied());
}

fn returned() -> Acted {
    Acted::Completed(INSTALLED_MD.0.into())
}

/// Each record that a resume builds, against its text by hand: the resume's own version, its
/// holder kept by the cause `resume`, with the install open alone beside the timers; the read
/// alone behind the install's return; the owner's laying and answer behind a read that stated the
/// change, absent or present, with no answer counted; the handoff's version where the first task
/// reaches the duty's deadline that no task had read; the resume's own where the handoff stands
/// already; and the close's, whose read leaves the result at the assignment. Each reads in as
/// itself. Rejects a resume that keeps the version, one that raises it twice, a deadline counted
/// from the resume, and a read-in that takes none of what a resume writes.
#[test]
fn each_record_a_resume_builds_is_the_one_written_by_hand() {
    let evidence = ("evidence", INSTALLED_MD.0);
    let first = (None, "10.500");
    let back = (Some(installed(2, returned())), "10.750");
    let ada = list("instructions", &[ADA_LAID]);
    let runs = |kind: &str| {
        let dir = format!("/updates/runs/form-1/{kind}");
        object(&[("kind", kind), ("evidence", &dir)])
    };
    let install =
        |holder: &str, at: &str| action(["2", "install", holder, "2"], [at, ""], "open", &[]);
    let done = |holder: &str, from: &str, to: &str| {
        let entry = ["2", "install", holder, "2"];
        action(entry, [from, to], "completed", &[evidence])
    };

    let own = version("2", "ada", "resume", "10.500", "");
    let rest = [
        list("open", &[REQUEST_TIMER, DUTY_TIMER, &runs("install")]),
        ada.clone(),
        list("actions", &[&left("10", None), &install("ada", "10.500")]),
    ];
    let text = built("moving", "ada", &own, &rest);
    holds(
        &resumed(&awaiting(), "10", std::slice::from_ref(&first)),
        &text,
    );

    let own = version("2", "ada", "resume", "10.500", "10.750");
    let reading = action(["3", "verify", "ada", "2"], ["10.750", ""], "open", &[]);
    let rest = [
        list("open", &[REQUEST_TIMER, DUTY_TIMER, &runs("verify")]),
        ada.clone(),
        list(
            "actions",
            &[
                &left("10", None),
                &done("ada", "10.500", "10.750"),
                &reading,
            ],
        ),
    ];
    let text = built("held", "ada", &own, &rest);
    holds(
        &resumed(&awaiting(), "10", &[first.clone(), back.clone()]),
        &text,
    );

    for (stated, outcome) in [("absent", "failed"), ("present", "completed")] {
        let read = [
            ("evidence", VERIFIED_MD.0),
            ("found", stated),
            ("revision", "4f2c"),
        ];
        let read = action(
            ["3", "verify", "ada", "2"],
            ["10.750", "11"],
            outcome,
            &read,
        );
        let rest = [
            "  \"target_revision\": \"4f2c\"".to_owned(),
            list("open", &[REQUEST_TIMER, DUTY_TIMER, LAY, AWAITED]),
            ada.clone(),
            list(
                "actions",
                &[
                    &left("10", Some(stated)),
                    &done("ada", "10.500", "10.750"),
                    &read,
                ],
            ),
        ];
        let text = built("held", "ada", &own, &rest);
        let history = [first.clone(), back.clone(), (Some(found(3, stated)), "11")];
        holds(&resumed(&awaiting(), "10", &history), &text);
    }

    // The workflow starts behind the duty's deadline, which its first task reads.
    let handoff = version("2", "lin", "deadline", "25.500", "");
    let rest = [
        list("open", &[REQUEST_TIMER, &runs("install")]),
        ada.clone(),
        list("actions", &[&left("25", None), &install("lin", "25.500")]),
    ];
    let text = built("moving", "lin", &handoff, &rest);
    holds(&resumed(&awaiting(), "25", &[(None, "25.500")]), &text);

    // The handoff stands in the set, so the raise is the resume's own, for the successor.
    let again = resumed(&handed(), "30", &[(None, "30.500")]);
    let text = again.read_out();
    let own = version("3", "lin", "resume", "30.500", "");
    assert!(text.contains(&own), "{text}");
    holds(&again, &text);

    // The close behind the request's deadline: its install, its read and the reply.
    let close = version("2", "", "close", "125.500", "");
    let rest = [
        list("open", &[&runs("install")]),
        ada.clone(),
        list("actions", &[&left("125", None), &install("", "125.500")]),
    ];
    let text = built("closing", "", &close, &rest);
    let late = [
        (None, "125.500"),
        (Some(installed(2, returned())), "125.750"),
        (Some(found(3, "present")), "126"),
        (Some(Event::Replied { ok: true }), "126"),
    ];
    holds(&resumed(&awaiting(), "125", &late[..1]), &text);
    let close = version("2", "", "close", "125.500", "125.750");
    let read = [
        ("evidence", VERIFIED_MD.0),
        ("found", "present"),
        ("revision", "4f2c"),
    ];
    let read = action(
        ["3", "verify", "", "2"],
        ["125.750", "126"],
        "completed",
        &read,
    );
    let entries = [
        &left("125", Some("present"))[..],
        &done("", "125.500", "125.750"),
        &read,
    ];
    let rest = [
        "  \"target_revision\": \"4f2c\"".to_owned(),
        ada,
        list("actions", &entries),
        FAILED_ASSIGNMENT.to_owned(),
    ];
    let text = built("closed", "", &close, &rest);
    holds(&resumed(&awaiting(), "125", &late), &text);
}

fn step(record: Record, (event, at): &(Event, &str)) -> Record {
    record::task(record, vec![event.clone()], moment(&t(at)))
}

fn laid(name: &str, version: u64) -> Event {
    ending(name, version, Laying::Laid)
}

fn ending(name: &str, version: u64, ended: Laying) -> Event {
    let name = name.to_owned();
    Event::Laid {
        name,
        version,
        ended,
    }
}

/// A set with a counted answer: the owner's counted at 2 s, a transfer to `kai` came over its
/// application at 5 s, the read behind the install found the change absent, and `kai`'s answer
/// is awaited since 6.5 s.
fn counted() -> String {
    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 1,
    };
    let history = [
        (Event::answer_of(br#"{"name": "ada"}"#), "2"),
        (transfer, "5"),
        (installed(2, returned()), "5.250"),
        (found(3, "absent"), "6"),
        (laid("kai", 2), "6.500"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    history.iter().fold(start, step).read_out()
}

/// The result a resumed duty ends with, by whether an answer counted in the record read in and
/// by what the resume's read finds (the maintainers' correction of the ticket). With the owner's
/// counted: the change found completes the update in the owner's name, and never in that of
/// `kai`, who holds the duty and never answered; found absent, or found by a close, it
/// fails at the application with what the read stated; and a close whose install did not return,
/// failed or of unknown end, ends the duty with no result. With none counted: the change found
/// completes nothing until the owner's answer under version 2 counts, and with no answer the
/// update fails at the assignment with nothing said of the target; an answer ahead of the read
/// is refused, and so is one behind it that names no version or the checkpoint's. Rejects a
/// result that names the holder of the entry of unknown end, a completed
/// one that names nobody, an effect beside a failed assignment, and an answer that counts behind
/// a resume with the raised version not named.
#[test]
fn a_result_behind_a_resume_names_the_answer_that_counted_last_or_nobody() {
    let evidence = PathBuf::from(VERIFIED_MD.0);
    let first = (None, "10.500");
    let deadline = (Some(Event::Due(record::Deadline::Request)), "120");
    let set = counted();
    let back = (Some(installed(5, returned())), "10.750");
    let present = (Some(found(6, "present")), "11");
    let done = resumed(&set, "10", &[first.clone(), back.clone(), present]);
    assert_eq!(done.result(), Some(&Ok(evidence.clone())));
    assert_eq!(done.answered_by(), Some("ada"));
    holds(&done, &done.read_out());
    let absent = (Some(found(6, "absent")), "11");
    let failed = |stated| Some(Err((Stage::Application, Some(stated))));
    let history = [first.clone(), back.clone(), absent, deadline.clone()];
    let ended = resumed(&set, "10", &history);
    let stated = failed(Stated::Absent(evidence.clone()));
    assert_eq!(ended.result().cloned(), stated);
    assert_eq!(ended.answered_by(), Some("ada"));
    let late = [
        (None, "125.500"),
        (Some(installed(5, returned())), "125.750"),
        (Some(found(6, "present")), "126"),
    ];
    let ended = resumed(&set, "125", &late);
    assert_eq!(ended.result().cloned(), failed(Stated::Applied(evidence)));
    holds(&ended, &ended.read_out());
    // With no return of the close's install nothing shows that the duty lives here.
    for end in [failure(5), lost(5)] {
        let ended = resumed(&set, "125", &[late[0].clone(), (end, "125.750")]);
        ends_with_no_reply(&ended, 3, NO_RETURN);
    }

    let set = awaiting();
    let ada = |version: u64| {
        let answer = format!(r#"{{"name": "ada", "authority": {version}}}"#);
        Some(Event::answer_of(answer.as_bytes()))
    };
    let stands = [
        first,
        (Some(installed(2, returned())), "10.750"),
        (ada(2), "10.800"),
        (Some(found(3, "present")), "11"),
        (Some(laid("ada", 2)), "11.500"),
    ];
    let awaited = resumed(&set, "10", &stands);
    assert_eq!((awaited.result(), awaited.answered_by()), (None, None));
    assert_eq!(record::open(&awaited).last(), Some(&Open::Answer));
    record::safe_pause(&awaited).expect("the awaited answer is a safe pause");
    let applied = Event::Applied {
        number: 4,
        ended: Acted::Completed(APPLIED_MD.0.into()),
    };
    let history = [
        (Event::answer_of(br#"{"name": "ada"}"#), "12"),
        (ada(1).expect("an answer"), "12"),
        (ada(2).expect("an answer"), "12"),
        (applied, "13"),
        (found(5, "present"), "14"),
    ];
    let done = history.iter().fold(awaited.clone(), step);
    assert_eq!(done.result(), Some(&Ok(VERIFIED_MD.0.into())));
    assert_eq!(done.answered_by(), Some("ada"));
    holds(&done, &done.read_out());
    // Of the owner's answers behind the read, the one that names the raised version counted.
    let out = done.read_out();
    for refused in [
        "the answer names no version, and ada held the duty ahead of version 2",
        "the answer names version 1, and the duty stands at version 2",
    ] {
        let reason = format!("\"reason\": \"{refused}\"");
        assert!(out.contains(&reason), "{refused}: {out}");
    }
    assert_eq!(out.matches("\"verdict\": \"counted\"").count(), 1, "{out}");
    let silent = record::task(awaited, Vec::new(), moment(&t("120")));
    assert_eq!(silent.result(), Some(&Err((Stage::Assignment, None))));
    assert_eq!(silent.answered_by(), None);
    holds(&silent, &silent.read_out());
}

/// A start one millisecond ahead of the set's last moment, the owner's laying at 1 s, is refused
/// with both moments named, and one equal to it is taken. Rejects a comparison left out, one
/// with the acceptance, and one that refuses the moment itself.
#[test]
fn a_start_ahead_of_the_sets_last_moment_is_refused_and_one_at_it_is_taken() {
    let from = |at: &str| {
        let set = Record::read_in(&awaiting()).expect("the awaited answer reads in");
        set.resume(moment(at)).map(|_| ())
    };
    let line = "the moment 2026-01-01T00:00:00.999Z is ahead of 2026-01-01T00:00:01.000Z, the \
        last moment it shows reached";
    assert_eq!(from("2026-01-01T00:00:00.999Z"), Err(line.to_owned()));
    assert_eq!(from("2026-01-01T00:00:01.000Z"), Ok(()));
}

/// The text of the resume that the target refused at 10.75 s: the record is closed with no reply
/// and no result.
fn refused_resume() -> String {
    let own = version("2", "ada", "resume", "10.500", "");
    let entry = ["2", "install", "ada", "2"];
    let evidence = [("evidence", INSTALLED_MD.0)];
    let refused = action(entry, ["10.500", "10.750"], "refused", &evidence);
    let rest = [
        list("instructions", &[ADA_LAID]),
        list("actions", &[&left("10", None), &refused]),
    ];
    built("closed", "ada", &own, &rest)
}

/// A refused install of the version that a resume raised ends the duty with no reply, by each of
/// the three causes: the resume's own, whose text is written by hand, the handoff's and the
/// close's. The closed record is at a safe pause, `next` says that the target refused that
/// version, and a duty whose install was refused on its ordinary course, its reply spent, still
/// reads as a reply that ended with no result. Rejects a stale resume that replies, one that
/// takes a further version, and a closed record with no result read one way whatever it holds.
#[test]
fn a_refused_install_of_the_raised_version_closes_with_no_reply_and_next_says_which() {
    let refusal = Acted::Refused(Some(INSTALLED_MD.0.into()));
    let refusals = |start: &str, first: &str| {
        let end = (Some(installed(2, refusal.clone())), first);
        resumed(&awaiting(), start, &[(None, first), end])
    };
    let own = [
        (None, "10.500"),
        (Some(installed(2, refusal.clone())), "10.750"),
    ];
    holds(&resumed(&awaiting(), "10", &own), &refused_resume());
    for (start, first) in [("25", "25.500"), ("125", "125.500")] {
        let ended = refusals(start, first);
        assert_eq!((ended.stage(), ended.version()), (None, 2));
        assert_eq!((ended.result(), record::open(&ended)), (None, Vec::new()));
        holds(&ended, &ended.read_out());
    }
    let copies = [ADA_MD, INSTALLED_MD];
    let dir = checkpoint(&refused_resume(), &copies);
    let line = "request: form-1\nnext: none /updates/result.json; the target refused version 2, \
        which the resume raised; the record holds no result, and none follows from this \
        installation\nrevision: none read\n";
    printed(&next(dir.path(), &[]), line);
    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 1,
    };
    let ordinary = [
        (transfer, "5"),
        (installed(1, refusal.clone()), "5.250"),
        (Event::Replied { ok: false }, "5.250"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let dir = checkpoint(&ordinary.iter().fold(start, step).read_out(), &copies);
    let line = "request: form-1\nnext: none failed at assignment /updates/result.json; the record \
        holds no result, since the reply ended without one\nrevision: none read\n";
    printed(&next(dir.path(), &[]), line);
}

fn failure(number: usize) -> Option<Event> {
    Some(installed(number, Acted::Failed(None)))
}

fn refusal(number: usize) -> Option<Event> {
    Some(installed(number, Acted::Refused(None)))
}

/// An install whose refusal at the target is lost with its attempt's heartbeat.
fn lost(number: usize) -> Option<Event> {
    let reason = "it missed its heartbeat".to_owned();
    Some(installed(number, Acted::Unknown(reason)))
}

fn install(number: usize, version: u64, closing: bool) -> Open {
    Open::Install {
        number,
        version,
        closing,
    }
}

/// Holds `record`, which reads in as itself, to the version that stands, its holder and the one
/// action it keeps open beside its timers.
#[track_caller]
fn stands(record: &Record, version: u64, holder: Option<&str>, action: &[Open]) {
    assert_eq!((record.version(), record.holder()), (version, holder));
    let timer = |item: &Open| matches!(item, Open::Timer { .. });
    let named: Vec<Open> = (record::open(record).into_iter())
        .filter(|item| !timer(item))
        .collect();
    assert_eq!(named, action);
    holds(record, &record.read_out());
}

/// Holds `record` to the end of a resume with no reply: closed at `version` with no result, no reply and
/// nothing open, at a safe pause, and `resume` told so by a line that begins with `why` and, where no
/// install had returned, ends by saying that the target is read first.
#[track_caller]
fn ends_with_no_reply(record: &Record, version: u64, why: &str) {
    assert_eq!((record.stage(), record.version()), (None, version));
    assert_eq!((record.result(), record.replied()), (None, None));
    assert_eq!(record::open(record), Vec::new());
    record::safe_pause(record).expect("nothing is owed on this installation");
    holds(record, &record.read_out());
    let read = if why == NO_RETURN { READ_FIRST } else { "" };
    let line = format!(
        "{why} version {version}, which the resume raised; the record holds no result, and none \
         follows from this installation{read}"
    );
    assert_eq!(record::raised(&record.read_out(), version), Some(Err(line)));
}

const REFUSED: &str = "the target refused";
const NO_RETURN: &str = "no install had returned by the request's deadline under";
const READ_FIRST: &str = "; no read of the target stands behind the resume: read the target ahead \
    of any further request";

/// A transfer in the time of the install that a resume opened first is refused with that install
/// named, also over the retry behind a lost refusal, so the retry meets the target's refusal and
/// the duty ends with no reply. The door refuses it as the handler does, whether it expects the
/// version that stands or the next one, which the duty's deadline would take were it not held.
/// Behind the install's return the transfer is taken, and a refusal
/// closes the duty as it closes any other. Rejects a transfer that takes version 3, which a
/// target two versions ahead of the set admits as equal, a fence that outlives the return, and a
/// door that lets a transfer for the next version through to the handler, whose refusal by value
/// would answer the same command for good.
#[test]
fn a_transfer_waits_for_the_return_of_an_install_behind_the_resume() {
    let refused = |mut record: Record, number: usize, at: &str| {
        let before = record.clone();
        let line = format!(
            "the duty resumes at version 2 and takes no other until its install returns: action \
             {number} (install) reads open"
        );
        for expect in [2, 3] {
            assert_eq!(record.admission("kai", expect), Some(line.clone()));
        }
        assert_eq!(record.transfer("kai", 2, moment(&t(at))), Err(line));
        assert_eq!(record, before);
    };
    let first = (None, "10.500");
    let course = [first.clone(), (lost(2), "12"), (refusal(3), "13")];
    refused(resumed(&awaiting(), "10", &course[..1]), 2, "11");
    refused(resumed(&awaiting(), "10", &course[..2]), 3, "12.500");
    ends_with_no_reply(&resumed(&awaiting(), "10", &course), 2, REFUSED);

    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 2,
    };
    let ordinary = [
        first,
        (Some(installed(2, returned())), "10.750"),
        (Some(transfer), "11"),
        (refusal(4), "12"),
    ];
    let moved = resumed(&awaiting(), "10", &ordinary[..3]);
    stands(&moved, 3, Some("kai"), &[install(4, 3, false)]);
    let closing = resumed(&awaiting(), "10", &ordinary);
    stands(&closing, 4, None, &[install(5, 4, true)]);
}

/// A task at or behind the duty's deadline, 20 s, hands nothing on while the install that a
/// resume opened at 19.5 s is open, nor behind an end that is no return: the retry's refusal ends
/// the duty with no reply, and a return, also a retry's, brings the handoff in its own task. In
/// the wait behind a failed end a transfer is refused with the failed install named, the duty's
/// deadline hands nothing on, and the task at the attempt's due moment opens the retry alone.
/// Rejects a handoff that takes version 3 at the deadline or at the attempt's timer, a transfer
/// that takes it inside the wait, and a handoff that the wait loses.
#[test]
fn the_duty_deadlines_handoff_waits_for_the_return_of_an_install_behind_the_resume() {
    let course = [
        (None, "19.500"),
        (None, "20"),
        (lost(2), "21"),
        (refusal(3), "22"),
    ];
    for (tasks, number) in [(2, 2), (3, 3)] {
        let held = resumed(&awaiting(), "19", &course[..tasks]);
        stands(&held, 2, Some("ada"), &[install(number, 2, false)]);
    }
    ends_with_no_reply(&resumed(&awaiting(), "19", &course), 2, REFUSED);
    for tasks in [2, 3] {
        let back = (Some(installed(tasks, returned())), "22");
        let history = [&course[..tasks], &[back]].concat();
        let handed = resumed(&awaiting(), "19", &history);
        stands(&handed, 3, Some("lin"), &[install(tasks + 1, 3, false)]);
    }
    // The failed install waits a second for its retry, and both rules hold inside that wait.
    let mut waiting = vec![(None, "19.500"), (failure(2), "19.750"), (None, "20")];
    let attempt = Open::Timer {
        deadline: record::Deadline::Attempt,
        due: moment(&t("20.750")),
    };
    let mut held = resumed(&awaiting(), "19", &waiting);
    let line = "the duty resumes at version 2 and takes no other until its install returns: \
        action 2 (install) reads failed";
    assert_eq!(held.admission("kai", 2).as_deref(), Some(line));
    let judged = held.transfer("kai", 2, moment(&t("20.250")));
    assert_eq!(judged, Err(line.to_owned()));
    stands(&held, 2, Some("ada"), &[]);
    assert!(record::open(&held).contains(&attempt), "{held:?}");
    waiting.push((None, "20.750"));
    let retried = resumed(&awaiting(), "19", &waiting);
    stands(&retried, 2, Some("ada"), &[install(3, 2, false)]);
    waiting.push((Some(installed(3, returned())), "21"));
    let handed = resumed(&awaiting(), "19", &waiting);
    stands(&handed, 3, Some("lin"), &[install(4, 3, false)]);
}

/// A task at or behind the request's deadline, 120 s, takes no version while the install that a
/// resume opened at 119.5 s is open: its refusal ends the duty with no reply, and so does an end
/// that is no return, with no further attempt; its return brings the close, whose read fixes the
/// failed result. Rejects a close that takes version 3 at the deadline, a retry behind it, and a
/// wait that leaves a duty that is not stale with no result.
#[test]
fn the_request_deadlines_close_waits_for_the_end_of_the_install_behind_the_resume() {
    let course = |end| [(None, "119.500"), (None, "120"), (end, "121")];
    let held = resumed(&awaiting(), "119", &course(None));
    stands(&held, 2, Some("lin"), &[install(2, 2, false)]);
    ends_with_no_reply(
        &resumed(&awaiting(), "119", &course(refusal(2))),
        2,
        REFUSED,
    );
    for end in [lost(2), failure(2)] {
        ends_with_no_reply(&resumed(&awaiting(), "119", &course(end)), 2, NO_RETURN);
    }
    let closing = resumed(&awaiting(), "119", &course(Some(installed(2, returned()))));
    stands(&closing, 3, None, &[install(3, 3, true)]);
    let rest = [
        (installed(3, returned()), "121.500"),
        (found(4, "absent"), "122"),
    ];
    let done = rest.iter().fold(closing, step);
    assert_eq!(done.result(), Some(&Err((Stage::Assignment, None))));
    holds(&done, &done.read_out());
}

/// Three installs behind a resume that end with no return, the retry of the failed first at its due
/// moment, 12 s, leave version 2 standing with its timers alone: neither a transfer nor the duty's
/// deadline takes a further version, an answer is refused since the install has not returned, and
/// the request's deadline ends the duty with no reply. No end of the three says that the target
/// would have admitted it, and version 3 could be admitted as equal. Rejects a further version behind
/// spent attempts, and a result where nothing showed that the duty lives here.
#[test]
fn a_resume_whose_installs_all_failed_takes_no_further_version_and_ends_with_no_reply() {
    let course = [
        (None, "10.500"),
        (failure(2), "11"),
        (None, "12"),
        (lost(3), "12.500"),
        (failure(4), "13"),
        (None, "20"),
        (None, "120"),
    ];
    let spent = resumed(&awaiting(), "10", &course[..6]);
    stands(&spent, 2, Some("ada"), &[]);
    let line = "the duty resumes at version 2 and takes no other until its install returns: \
        action 4 (install) reads failed";
    assert_eq!(spent.refusal("kai", 2).as_deref(), Some(line));
    let answered = step(spent, &(Event::answer_of(br#"{"name": "ada"}"#), "20"));
    let reason = "\"reason\": \"the duty moves to version 2, whose install has not returned\"";
    assert!(answered.read_out().contains(reason), "{answered:?}");
    let ended = resumed(&awaiting(), "10", &course);
    ends_with_no_reply(&ended, 2, NO_RETURN);
    let dir = checkpoint(&ended.read_out(), &[ADA_MD]);
    let line = format!(
        "request: form-1\nnext: none /updates/result.json; {NO_RETURN} version 2, which the \
         resume raised; the record holds no result, and none follows from this installation; no \
         read of the target stands behind the resume: read the target ahead of any further \
         request\nrevision: none read\n"
    );
    printed(&next(dir.path(), &[]), &line);
    ends_with_no_reply(&resumed(&awaiting(), "10", &course), 2, NO_RETURN);
}

/// While the read behind a resume's install is owed, the holder's own answer is refused by that
/// read, and an answer in another name by its name, as of any duty, since that read's statement
/// does not let it count. An answer in nobody's name, one that gives its name twice or one in a
/// name of 201 bytes, is kept refused with no name and its reader's own reason. None counts.
/// Rejects a judge that gives the read's reason ahead of the name or of the reader's, whose sender
/// waits for the read and sends the same answer again for nothing.
#[test]
fn an_answer_over_the_read_that_settles_a_resume_is_told_the_read_or_whose_the_duty_is() {
    let back = (Some(installed(2, returned())), "10.750");
    let settling = resumed(&awaiting(), "10", &[(None, "10.500"), back]);
    let owed = "the duty resumes at version 2, and no read has stated the target's change";
    for (name, reason) in [("ada", owed), ("kai", "the duty is ada's")] {
        let sent = format!("{{\"name\": \"{name}\"}}");
        let answer = Event::answer_of(sent.as_bytes());
        let answered = step(settling.clone(), &(answer, "10.900"));
        let entry = format!("\"reason\": \"{reason}\"");
        assert!(answered.read_out().contains(&entry), "{answered:?}");
        assert_eq!(answered.answered_by(), None, "{name}");
    }
    let long = format!("{{\"name\": \"{}\"}}", "k".repeat(201));
    for (sent, reason) in [
        (
            r#"{"name": "ada", "name": "ada"}"#,
            "the answer repeats its name",
        ),
        (
            &long,
            "the answer gives a name of 201 bytes: expected at most 200",
        ),
    ] {
        let answer = Event::answer_of(sent.as_bytes());
        let answered = step(settling.clone(), &(answer, "10.900"));
        let kept = object(&[
            ("at", &t("10.900")),
            ("verdict", "refused"),
            ("reason", reason),
        ]);
        let out = answered.read_out();
        assert!(out.contains(&list("answers", &[&kept])), "{out}");
        assert_eq!(answered.answered_by(), None, "{sent}");
    }
}

/// While no install behind a resume has returned, an answer in another name than the holder's is
/// refused by its name, over the open install and behind the three that ended with no return; the
/// case of the installs that all failed holds what the holder's own answer is told there. Rejects a
/// judge that gives the install's reason ahead of the name, whose reader waits for the install and
/// answers again for nothing.
#[test]
fn an_answer_while_no_install_behind_a_resume_has_returned_is_told_whose_the_duty_is() {
    let open = resumed(&awaiting(), "10", &[(None, "10.500")]);
    stands(&open, 2, Some("ada"), &[install(2, 2, false)]);
    let ends = [
        (None, "10.500"),
        (failure(2), "11"),
        (None, "12"),
        (failure(3), "12.500"),
        (None, "14.500"),
        (failure(4), "15"),
    ];
    let spent = resumed(&awaiting(), "10", &ends);
    stands(&spent, 2, Some("ada"), &[]);
    let entry = object(&[
        ("name", "lin"),
        ("version", "2"),
        ("at", &t("16")),
        ("verdict", "refused"),
        ("reason", "the duty is ada's"),
    ]);
    for record in [open, spent] {
        let answer = Event::answer_of(br#"{"name": "lin", "authority": 2}"#);
        let answered = step(record.clone(), &(answer, "16"));
        let out = answered.read_out();
        assert!(out.contains(&list("answers", &[&entry])), "{out}");
        assert_eq!(record::open(&answered), record::open(&record));
        holds(&answered, &out);
    }
}

/// The two ends of a resumed duty with no reply, a refused install and no install returned by the
/// request's deadline, are exported by the export's own function, and `next` reads each set back
/// with the end named: over the second it says that the target is read first, and over the first
/// it does not. Rejects an export that asks a closed duty with no result what the resume's
/// application owes, and a `next` that calls such a duty completed or its reply ended.
#[tokio::test]
async fn a_resumed_duty_that_ended_with_no_reply_is_exported_and_next_reads_its_set_back() {
    let course = [(None, "118.500"), (failure(2), "119.250"), (None, "120")];
    let unreturned = resumed(&awaiting(), "118", &course).read_out();
    let raised = "version 2, which the resume raised; the record holds no result, and none \
        follows from this installation";
    for (text, why, read) in [
        (refused_resume(), REFUSED, ""),
        (unreturned, NO_RETURN, READ_FIRST),
    ] {
        let work = TempDir::new();
        let text = lay(&work, &text, &[ADA_MD, INSTALLED_MD]);
        let set = work.path().join("checkpoint");
        let staging = checkpoint::staging(&set).expect("a name");
        let exported = run_export(&work, &staging, vec![text.clone(), text], None).await;
        assert_eq!(exported, Ok(()));
        let line = format!(
            "request: form-1\nnext: none {}/result.json; {why} {raised}{read}\n\
             revision: none read\n",
            work.path().display()
        );
        printed(&next(&set, &[]), &line);
    }
}

/// A resumed duty that closes is at no safe pause, and the line says what the end of its close's
/// install without a return does. Resumed behind the request's deadline, 120 s, it ends with no
/// result and no reply, since no install behind the resume has returned. Where that deadline comes
/// over the settling read, behind the return at 10.75 s, it fixes the failed assignment, which
/// states nothing of the target. Where an answer counted under the returned version and that
/// deadline comes over its application, the close's install that ends without returning fixes
/// `unread`, as of any duty. Rejects a line that says `unread` of either of the first two, as of a
/// close over an application, one that tells a resumed duty's close by its stage alone, and one
/// that tells it by the resume alone, also behind a return and a counted answer.
#[test]
fn a_resumed_duty_that_closes_is_refused_with_what_its_closes_install_can_still_end_in() {
    let returns = [
        (None, "10.500"),
        (Some(installed(2, returned())), "10.750"),
        (None, "120"),
    ];
    let answer = Event::answer_of(br#"{"name": "ada", "authority": 2}"#);
    let answered = [
        (None, "10.500"),
        (Some(installed(2, returned())), "10.750"),
        (Some(found(3, "absent")), "11"),
        (Some(laid("ada", 2)), "11.500"),
        (Some(answer), "12"),
        (None, "120"),
    ];
    for (start, history, stage, ends) in [
        (
            "125",
            &[(None, "125.500")][..],
            "assignment",
            "which ends the duty with no result and no reply",
        ),
        (
            "10",
            &returns,
            "assignment",
            "which fixes the failed assignment with nothing stated of the target",
        ),
        (
            "10",
            &answered,
            "application",
            "which fixes `unread` with no read",
        ),
    ] {
        let line = format!(
            "the duty closes at the {stage}: its close's read fixes the result, or its close's \
             install ends without returning, {ends}"
        );
        let closing = resumed(&awaiting(), start, history);
        assert_eq!(record::safe_pause(&closing), Err(line));
    }
}

/// An install of a resumed duty ends `unknown` with the text of the resume's own mark as its
/// reason, which the record takes from any driver. The duty keeps version 2, the retry of that
/// install opens while attempts are left, and a transfer is refused with the install named; behind
/// three such ends it still takes no version, and the request's deadline ends it with no reply.
/// The read-in takes that text on an install: the record is held to its text by hand. Rejects a
/// mark that is told by its reason alone, behind which the raise is owed again and version 3
/// follows with no install returned.
#[test]
fn an_install_that_ends_with_the_marks_own_text_is_no_mark_and_the_duty_keeps_its_version() {
    let marked = |number| Some(installed(number, Acted::Unknown(LEFT.to_owned())));
    let course = [
        (None, "10.500"),
        (marked(2), "11"),
        (marked(3), "12"),
        (marked(4), "13"),
        (None, "120"),
    ];
    let mut retried = resumed(&awaiting(), "10", &course[..2]);
    stands(&retried, 2, Some("ada"), &[install(3, 2, false)]);
    let line = "the duty resumes at version 2 and takes no other until its install returns: \
        action 3 (install) reads open";
    assert_eq!(retried.admission("kai", 2).as_deref(), Some(line));
    let judged = retried.transfer("kai", 2, moment(&t("11.500")));
    assert_eq!(judged, Err(line.to_owned()));

    let runs = object(&[
        ("kind", "install"),
        ("evidence", "/updates/runs/form-1/install"),
    ]);
    let entry = |number, span, outcome, rest: &[_]| {
        action([number, "install", "ada", "2"], span, outcome, rest)
    };
    let ended = entry("2", ["10.500", "11"], "unknown", &[("reason", LEFT)]);
    let retry = entry("3", ["11", ""], "open", &[]);
    let rest = [
        list("open", &[REQUEST_TIMER, DUTY_TIMER, &runs]),
        list("instructions", &[ADA_LAID]),
        list("actions", &[&left("10", None), &ended, &retry]),
    ];
    let own = version("2", "ada", "resume", "10.500", "");
    holds(&retried, &built("moving", "ada", &own, &rest));

    let spent = resumed(&awaiting(), "10", &course[..4]);
    stands(&spent, 2, Some("ada"), &[]);
    let line = line.replace(
        "action 3 (install) reads open",
        "action 4 (install) reads unknown",
    );
    assert_eq!(spent.admission("kai", 2), Some(line));
    ends_with_no_reply(&resumed(&awaiting(), "10", &course), 2, NO_RETURN);
}

/// The request's deadline, 120 s, inside the second that a resume's failed install waits for its
/// retry: the task at the deadline finds no install open and ends the duty with no result and no
/// reply, and the retry that was due at 120.25 s is not made. Rejects a deadline that waits for
/// the attempts that are left, and a retry behind it.
#[test]
fn the_request_deadline_inside_a_resumed_installs_wait_ends_the_duty_with_no_further_attempt() {
    let course = [
        (None, "118.500"),
        (failure(2), "119.250"),
        (None, "120"),
        (None, "120.250"),
    ];
    let waiting = resumed(&awaiting(), "118", &course[..2]);
    let due = "the record keeps open: timer attempt 2026-01-01T00:02:00.250Z, the wait for its \
        next install";
    assert_eq!(record::safe_pause(&waiting), Err(due.to_owned()));
    for tasks in [3, 4] {
        let ended = resumed(&awaiting(), "118", &course[..tasks]);
        ends_with_no_reply(&ended, 2, NO_RETURN);
        let actions = ended.read_out().matches("\"number\": ").count();
        assert_eq!(actions, 2, "the resume's entry and its one install");
    }
}

/// The owner's answer counted, the application completed, and a read stated the change absent. A
/// transfer to `kai` came inside the wait behind that read, and his three installs failed at their
/// due moments, so the duty stands in the verification with its timer alone, at a safe pause that
/// `next` reads. A resume refuses it by its stage, and the command ahead of any connection. The
/// read-in tells the stage by the latest application, which behind a resume is the resume's own,
/// so a resume that took this set would write a record that does not read in: the case reads that
/// record in where no refusal comes. Rejects a resume with no such refusal.
#[test]
fn a_duty_paused_in_the_verification_is_read_by_next_and_not_resumed() {
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(APPLIED_MD.0.into()),
    };
    let transfer = Event::Transfer {
        to: "kai".to_owned(),
        expect: 1,
    };
    let failed = |number| installed(number, Acted::Failed(None));
    let due = || Event::Due(record::Deadline::Attempt);
    let history = [
        (Event::answer_of(br#"{"name": "ada"}"#), "2"),
        (applied, "3"),
        (found(2, "absent"), "4"),
        (transfer, "4.500"),
        (failed(3), "5"),
        (due(), "6"),
        (failed(4), "6.500"),
        (due(), "8.500"),
        (failed(5), "9"),
    ];
    let start = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let paused = history.iter().fold(start, step);
    assert_eq!(paused.stage(), Some(Stage::Verification));
    stands(&paused, 2, Some("kai"), &[]);
    assert_eq!(record::safe_pause(&paused), Ok(()));

    let place = TempDir::new();
    let copies = [ADA_MD, APPLIED_MD, VERIFIED_MD];
    let dir = placed(&place, &paused.read_out(), &copies);
    let lines = "request: form-1\nnext: moving to kai version 2, whose install failed in actions \
        3, 4, 5 and spent its attempts; a transfer to another name or the request's deadline at \
        2026-01-01T00:02:00.000Z moves it on\nrevision: 4f2c\n\
        open: timer request 2026-01-01T00:02:00.000Z\n";
    printed(
        &next(dir.path(), &["--at", "2026-01-01T00:00:10.000Z"]),
        lines,
    );

    let line =
        "the duty stands at the verification, and a resume takes a duty up at its assignment";
    let taken = paused.resume(moment(&t("10"))).map(|start| {
        let first = record::task(start, Vec::new(), moment(&t("10.500")));
        holds(&first, &first.read_out());
    });
    assert_eq!(taken, Err(line.to_owned()));
    let named = format!("{}/record.json: {line}", dir.path().display());
    refused(&resume(dir.path()), &named);
}

/// A duty that was resumed once, whose install returned and whose answer is awaited, is read out
/// and in as an export does and resumed again. The first resume's returned install says nothing
/// of the installation the duty goes to now: a transfer, the duty's deadline's handoff and a
/// result wait until an install behind the second resume has returned, and each follows that
/// return. Rejects a wait that reads the entries from the first resume's application, which
/// finds the first one's return and holds nothing.
#[test]
fn a_second_resume_waits_for_the_return_of_an_install_of_its_own() {
    let first = [
        (None, "10.500"),
        (Some(installed(2, returned())), "10.750"),
        (Some(found(3, "absent")), "11"),
        (Some(laid("ada", 2)), "11.500"),
    ];
    let paused = resumed(&awaiting(), "10", &first);
    record::safe_pause(&paused).expect("the answer is awaited");
    let set = paused.read_out();
    let back = |at| (Some(installed(5, returned())), at);
    let open = install(5, 3, false);

    let transfer = |history: &[_]| {
        let mut record = resumed(&set, "12", history);
        let judged = record.transfer("kai", 3, moment(&t("13")));
        (record, judged)
    };
    let (held, judged) = transfer(&[(None, "12.500")]);
    let line = "the duty resumes at version 3 and takes no other until its install returns: \
        action 5 (install) reads open";
    assert_eq!(judged, Err(line.to_owned()));
    stands(&held, 3, Some("ada"), std::slice::from_ref(&open));
    let (moved, judged) = transfer(&[(None, "12.500"), back("12.750")]);
    assert_eq!(judged, Ok(()));
    stands(&moved, 4, Some("kai"), &[install(7, 4, false)]);

    let duty = [(None, "19.500"), (None, "20"), back("21")];
    let held = resumed(&set, "19", &duty[..2]);
    stands(&held, 3, Some("ada"), std::slice::from_ref(&open));
    let handed = resumed(&set, "19", &duty);
    stands(&handed, 4, Some("lin"), &[install(6, 4, false)]);

    let request = |end| [(None, "119.500"), (None, "120"), end];
    let held = resumed(&set, "119", &request(back("121"))[..2]);
    stands(&held, 3, Some("lin"), &[open]);
    for (end, why) in [(refusal(5), REFUSED), (failure(5), NO_RETURN)] {
        let ended = resumed(&set, "119", &request((end, "121")));
        ends_with_no_reply(&ended, 3, why);
    }
    let closing = resumed(&set, "119", &request(back("121")));
    stands(&closing, 4, None, &[install(6, 4, true)]);
}

/// The duty that moved to `kai` under version 2 and whose three installs there ended `failed`
/// keeps its timers alone. A resume takes it as it takes every open duty: it enters its
/// application of unknown end for `kai` under version 2, raises version 3 for him, and opens that
/// version's first install behind the three that stand. Version 3 has three installs of its own,
/// each opened at its due moment, and where each fails as well the duty keeps its timers alone
/// again and is at no safe pause.
/// Rejects a resume that refuses such a set, one that installs version 2 again, and one that
/// counts the spent installs against version 3.
#[test]
fn a_duty_whose_installs_are_spent_is_resumed_under_the_next_version_with_installs_of_its_own() {
    let spent = |number: &str, from: &str, to: &str| {
        action([number, "install", "kai", "2"], [from, to], "failed", &[])
    };
    let runs = object(&[
        ("kind", "install"),
        ("evidence", "/updates/runs/form-1/install"),
    ]);
    let text = whole(
        REQUEST,
        "moving",
        &[
            "  \"holder\": \"kai\"".to_owned(),
            "  \"authority_version\": 3".to_owned(),
            list(
                "versions",
                &[
                    &version("1", "ada", "accepted", "0", ""),
                    &version("2", "kai", "transfer", "5", ""),
                    &version("3", "kai", "resume", "10.500", ""),
                ],
            ),
            "  \"successor\": \"lin\"".to_owned(),
            list("open", &[REQUEST_TIMER, DUTY_TIMER, &runs]),
            list("instructions", &[ADA_LAID]),
            list(
                "actions",
                &[
                    &spent("1", "5", "5.250"),
                    &spent("2", "6.250", "6.500"),
                    &spent("3", "8.500", "8.750"),
                    &action(
                        ["4", "apply", "kai", "2"],
                        ["10", "10"],
                        "unknown",
                        &[("reason", LEFT)],
                    ),
                    &action(["5", "install", "kai", "3"], ["10.500", ""], "open", &[]),
                ],
            ),
        ],
    );
    let course = [
        (None, "10.500"),
        (failure(5), "11"),
        (None, "12"),
        (failure(6), "12.500"),
        (None, "14.500"),
        (failure(7), "15"),
    ];
    holds(&resumed(&install_failed(), "10", &course[..1]), &text);
    for (tasks, number) in [(3, 6), (5, 7)] {
        let again = resumed(&install_failed(), "10", &course[..tasks]);
        stands(&again, 3, Some("kai"), &[install(number, 3, false)]);
    }
    let again = resumed(&install_failed(), "10", &course);
    stands(&again, 3, Some("kai"), &[]);
    let owed = "action 4 (apply) reads unknown: no later version's install fences it";
    assert_eq!(record::safe_pause(&again), Err(owed.to_owned()));
}

/// What `resume` reads from a read-out while it waits for the version it raised: nothing while
/// that version's install is open, nothing from a text that does not read in, as a later build's
/// can be, and the resumed start once the install has returned. The version counts by its number:
/// the read-out of a resume that raised version 2, its install returned, gives nothing to a wait
/// for version 3. Rejects a wait that ends at 0 ahead of the install's return, one that takes a
/// text it cannot read as a refusal, and one that takes any resume the record shows for its own.
#[test]
fn a_read_out_with_no_outcome_of_the_raise_is_no_refusal() {
    let first = (None, "10.500");
    let open = resumed(&awaiting(), "10", std::slice::from_ref(&first)).read_out();
    let later = open.replace("\"cause\": \"resume\"", "\"cause\": \"a later build's\"");
    assert!(Record::read_in(&later).is_err());
    for text in [&open, &later] {
        assert_eq!(record::raised(text, 2), None, "{text}");
    }
    let back = (Some(installed(2, returned())), "10.750");
    let back = resumed(&awaiting(), "10", &[first, back]);
    let (done, trimmed) = (back.read_out(), back.read_out_within(0));
    assert!(trimmed.contains("\"left_out\""), "{trimmed}");
    assert_eq!(record::raised(&trimmed, 2), None);
    assert_eq!(record::raised(&done, 2), Some(Ok(moment(&t("10")))));
    assert_eq!(record::raised(&done, 3), None);
}

/// The door ahead of the first task's raise, by each cause the raise can have: the resume's own
/// over a handed duty and over the owner's, the handoff's and the close's. It rejects a transfer
/// that expects the version that stands and one that expects the version the raise takes. The
/// handler would raise first and refuse either by value, and an accepted update keeps its first
/// outcome, so the same command could never be taken. The door of `transfer`, which the validator
/// calls, gives the record's line. Rejects a door that lets either through, and one that asks the
/// record's refusal of the version alone and then the count.
#[test]
fn a_transfer_in_a_resumes_first_task_is_rejected_at_the_door() {
    let sets = [
        (handed(), "30", 2),
        (awaiting(), "10", 1),
        (awaiting(), "25", 1),
        (awaiting(), "125", 1),
    ];
    for (set, at, version) in sets {
        let start = resumed(&set, at, &[]);
        let line = format!(
            "the duty resumes from version {version} and takes no transfer until its install \
             returns"
        );
        for expect in [version, version + 1] {
            let said = start.admission("kai", expect);
            assert_eq!(said.as_ref(), Some(&line), "{at} s, expecting {expect}");
            let said = door(&start, "kai", expect);
            assert_eq!(said.as_ref(), Err(&line), "{at} s, expecting {expect}");
        }
    }
}

/// The transfer that the first task rejected, made again. The handler, which raises first, would
/// have refused it in that task too; while the install is open the door gives the same line, and
/// behind its return both take the transfer. Rejects a door that stays shut behind the return.
#[test]
fn the_transfer_that_a_resumes_first_task_rejects_is_taken_behind_the_installs_return() {
    let course = [(None, "30.500"), (Some(installed(3, returned())), "30.750")];
    let mut open = resumed(&handed(), "30", &[]);
    let line = "the duty resumes at version 3 and takes no other until its install returns: \
        action 3 (install) reads open";
    let refused = open.transfer("kai", 3, moment(&t("30.500")));
    assert_eq!(refused, Err(line.to_owned()));
    assert_eq!(open.admission("kai", 3).as_deref(), Some(line));

    let mut back = resumed(&handed(), "30", &course);
    assert_eq!(back.admission("kai", 3), None);
    assert_eq!(back.transfer("kai", 3, moment(&t("31"))), Ok(()));
    stands(&back, 4, Some("kai"), &[install(5, 4, false)]);
}

/// The error of a laying in a directory that refuses writes, as [`ADA_FAILED`] states it.
const DENIED: &str = "/updates/assignments/ada: Permission denied (os error 13)";

/// The entry of `instructions` to `to` under `version`, which ended at `at` as `outcome`, a
/// failed one with [`DENIED`].
fn instruction(to: &str, version: &str, at: &str, outcome: &str) -> String {
    let (file, at) = (format!("/updates/assignments/{to}/form-1.md"), t(at));
    let mut members = vec![("to", to), ("version", version), ("file", &file)];
    members.extend([("at", at.as_str()), ("outcome", outcome)]);
    members.extend((outcome == "failed").then_some(("reason", DENIED)));
    object(&members)
}

/// A duty that tells the allocation, resumed behind 40 transfers between `kai` and `ada` and
/// stepped to its first task. Its request's scope of 180,000 letters leaves a history 41 moves by
/// the working of `tests/moves.rs`: `A` is 182,381 and `T` 181,354, so 37,293,452 / 908,824 =
/// 41.03, and 125 where the request tells nothing.
///
/// - The record is the one by hand, whose request tells as the set's does and which holds no
///   count of tells. Rejects a resume that drops the field, and a record that carries a count.
/// - What it tells first states the raised version, the cause `resume` and a duty that moves.
///   Rejects a summary of the set as it stood.
/// - The 40 installs read in, the resume's own and the application it entered are 83 inputs,
///   above the 82 of 41 moves. Rejects a count of 125, and one of this history's entries alone, 3
///   inputs, each of which takes the move; and a line that leaves the resume's entries out.
#[test]
fn a_resumed_duty_that_tells_counts_every_entry_against_the_count_of_a_telling_request() {
    let evidence = [("evidence", INSTALLED_MD.0)];
    let mut versions = vec![version("1", "ada", "accepted", "0", "")];
    let mut actions = Vec::new();
    for moves in 1..=40 {
        let holder = if moves % 2 == 0 { "ada" } else { "kai" };
        let (number, taken) = (moves.to_string(), (moves + 1).to_string());
        versions.push(version(&taken, holder, "transfer", "5", "5"));
        let install = [&number, "install", holder, &taken];
        actions.push(action(install, ["5", "5"], "completed", &evidence));
    }
    let written = |state, number, open: &str, versions: &[String], actions: &[String]| {
        let entries = |name, all: &[String]| {
            let all: Vec<&str> = all.iter().map(String::as_str).collect();
            list(name, &all)
        };
        let members = [
            "  \"holder\": \"ada\"".to_owned(),
            format!("  \"authority_version\": {number}"),
            entries("versions", versions),
            "  \"successor\": \"lin\"".to_owned(),
            list("open", &[REQUEST_TIMER, DUTY_TIMER, open]),
            list(
                "instructions",
                &[ADA_LAID, &instruction("ada", "41", "6", "laid")],
            ),
            entries("actions", actions),
        ];
        let text = whole(REQUEST, state, &members);
        let last = r#"\"result.json\"}"#;
        let tells = r#"\"result.json\", \"tell\": \"allocation\"}"#;
        edited(&edited(&text, last, tells), "reports", &"s".repeat(180_000))
    };
    let set = written("held", 41, AWAITED, &versions, &actions);
    let record = resumed(&set, "10", &[(None, "10.500")]);

    versions.push(version("42", "ada", "resume", "10.500", ""));
    actions.push(action(
        ["41", "apply", "ada", "41"],
        ["10", "10"],
        "unknown",
        &[("reason", LEFT)],
    ));
    let install = ["42", "install", "ada", "42"];
    actions.push(action(install, ["10.500", ""], "open", &[]));
    let open = object(&[
        ("kind", "install"),
        ("evidence", "/updates/runs/form-1/install"),
    ]);
    holds(&record, &written("moving", 42, &open, &versions, &actions));
    assert!(record.request().tells());

    let first = record.summary(1);
    let stated = (first.authority_version, first.cause.as_deref());
    assert_eq!(stated, (42, Some("resume")));
    assert_eq!(first.state, "moving");

    let refused = room(&record).expect_err("the count is reached");
    assert!(refused.contains(" a history holds 41 moves "), "{refused}");
    let opened = " the record opened 41 installs, 1 applications and 0 reads;";
    assert!(refused.contains(opened), "{refused}");
}

/// The entries of `actions` of the resumed awaited answer behind its read at 11 s, which stated
/// the change `stated`: the mark, the returned install and the read.
fn settled(stated: &str) -> [String; 3] {
    let returned = [("evidence", INSTALLED_MD.0)];
    let read = [
        ("evidence", VERIFIED_MD.0),
        ("found", stated),
        ("revision", "4f2c"),
    ];
    let outcome = if stated == "present" {
        "completed"
    } else {
        "failed"
    };
    let (install, verify) = (["2", "install", "ada", "2"], ["3", "verify", "ada", "2"]);
    [
        left("10", Some(stated)),
        action(install, ["10.500", "10.750"], "completed", &returned),
        action(verify, ["10.750", "11"], outcome, &read),
    ]
}

/// The awaited answer resumed, behind its settling read of `stated` at 11 s: the owner's laying
/// under version 2 is named.
fn laying(stated: &str) -> Record {
    let history = [
        (None, "10.500"),
        (Some(installed(2, returned())), "10.750"),
        (Some(found(3, stated)), "11"),
    ];
    resumed(&awaiting(), "10", &history)
}

/// The laying behind a resume fails for good. With no answer counted the entry is listed under
/// the raised version with its reason, and the update fails at the assignment with nothing said
/// of the target, whether the read found the change or not; the reply opens, and its end writes
/// the result. Where an answer had counted, the update fails at the application with what the
/// read stated. The same end ahead of the install's return leaves the record equal, since the
/// duty moves and names no laying, and so does a failed or a laid end between that return and the
/// settling read's end. Rejects a laying's end that is taken while the duty moves or while that
/// read is owed, a failed laying behind a resume that leaves no entry, and an effect beside a
/// failed assignment.
#[test]
fn a_laying_that_fails_for_good_behind_a_resume_lists_its_entry_and_fails_the_update() {
    let denied = |name| ending(name, 2, Laying::Failed(DENIED.to_owned()));
    let own = version("2", "ada", "resume", "10.500", "10.750");
    let entries = [ADA_LAID, &instruction("ada", "2", "11.500", "failed")];
    for stated in ["absent", "present"] {
        let failed = step(laying(stated), &(denied("ada"), "11.500"));
        assert_eq!(failed.result(), Some(&Err((Stage::Assignment, None))));
        let actions = settled(stated);
        let revision = "  \"target_revision\": \"4f2c\"".to_owned();
        let ended = [
            list("instructions", &entries),
            list("actions", &actions.each_ref().map(String::as_str)),
        ];
        let pending = [&[revision.clone(), list("open", &[REPLY])], &ended[..]].concat();
        holds(&failed, &built("closed", "ada", &own, &pending));
        let replied = step(failed, &(Event::Replied { ok: true }, "12"));
        let written = [&[revision], &ended[..], &[FAILED_ASSIGNMENT.to_owned()]].concat();
        holds(&replied, &built("closed", "ada", &own, &written));
    }

    let moving = resumed(&awaiting(), "10", &[(None, "10.500")]);
    let early = step(moving.clone(), &(denied("ada"), "10.600"));
    assert_eq!(early, moving);

    let back = (Some(installed(2, returned())), "10.750");
    let settling = resumed(&awaiting(), "10", &[(None, "10.500"), back]);
    for end in [denied("ada"), laid("ada", 2)] {
        let early = step(settling.clone(), &(end.clone(), "10.900"));
        assert_eq!(early, settling, "{end:?}");
    }

    let history = [
        (None, "10.500"),
        (Some(installed(5, returned())), "10.750"),
        (Some(found(6, "absent")), "11"),
        (
            Some(ending("kai", 3, Laying::Failed(DENIED.to_owned()))),
            "11.500",
        ),
    ];
    let failed = resumed(&counted(), "10", &history);
    let absent = Stated::Absent(VERIFIED_MD.0.into());
    let ended = Err((Stage::Application, Some(absent)));
    assert_eq!(failed.result(), Some(&ended));
    assert_eq!(failed.answered_by(), Some("ada"));
    let kai = [
        instruction("kai", "2", "6.500", "laid"),
        instruction("kai", "3", "11.500", "failed"),
    ];
    let entries = list("instructions", &[ADA_LAID, &kai[0], &kai[1]]);
    assert!(failed.read_out().contains(&entries), "{failed:?}");
    holds(&failed, &failed.read_out());
}

/// The awaited answer resumed, its owner's laying under version 2 ended by the engine at 19 s,
/// at the bound of its tries, ahead of the duty's deadline at 20 s.
fn outlasted() -> Record {
    let ended = ending("ada", 2, Laying::Outlasted(DENIED.to_owned()));
    step(laying("absent"), &(ended, "19"))
}

/// The text of [`outlasted`]: the duty is held, and the laying stays named with its last error.
fn outlasted_text() -> String {
    let file = "/updates/assignments/ada/form-1.md";
    let lay = [
        ("kind", "lay"),
        ("name", "ada"),
        ("evidence", file),
        ("reason", DENIED),
    ];
    let actions = settled("absent");
    let rest = [
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("open", &[REQUEST_TIMER, DUTY_TIMER, &object(&lay), AWAITED]),
        list("instructions", &[ADA_LAID]),
        list("actions", &actions.each_ref().map(String::as_str)),
    ];
    let own = version("2", "ada", "resume", "10.500", "10.750");
    built("held", "ada", &own, &rest)
}

/// The laying behind a resume outlasts the bound of its tries: the duty stays held with the
/// laying named and its last error beside it, at no safe pause, and the task at the duty's
/// deadline hands the duty to the successor and lists the laying as failed with that error.
/// Rejects an end at the bound that fails the update at once, a laying that is dropped there with
/// no entry, and a handoff that loses the kept error.
#[test]
fn a_laying_that_outlasts_its_bound_behind_a_resume_stays_named_to_the_duty_deadline() {
    let held = outlasted();
    holds(&held, &outlasted_text());
    let named = "the record keeps open: lay ada /updates/assignments/ada/form-1.md";
    assert_eq!(record::safe_pause(&held), Err(named.to_owned()));

    let handed = record::task(held, Vec::new(), moment(&t("20")));
    let runs = [
        ("kind", "install"),
        ("evidence", "/updates/runs/form-1/install"),
    ];
    let [mark, install, read] = settled("absent");
    let next = action(["4", "install", "lin", "3"], ["20", ""], "open", &[]);
    let versions = [
        version("1", "ada", "accepted", "0", ""),
        version("2", "ada", "resume", "10.500", "10.750"),
        version("3", "lin", "deadline", "20", ""),
    ];
    let entry = instruction("ada", "2", "20", "failed");
    let members = [
        "  \"holder\": \"lin\"".to_owned(),
        "  \"authority_version\": 3".to_owned(),
        list("versions", &versions.each_ref().map(String::as_str)),
        "  \"successor\": \"lin\"".to_owned(),
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("open", &[REQUEST_TIMER, &object(&runs)]),
        list("instructions", &[ADA_LAID, &entry]),
        list("actions", &[&mark, &install, &read, &next]),
    ];
    holds(&handed, &whole(REQUEST, "moving", &members));
}

/// A set that names a laying whose tries ended at their bound is not resumed: its duty stands at
/// no safe pause until the deadline that bounds the laying. The command's refusal is a row of
/// `a_resume_refuses_by_the_callers_files_ahead_of_any_connection`. Rejects a safe pause that
/// rests on such a laying.
#[test]
fn a_set_that_names_a_laying_at_its_bound_is_not_resumed() {
    let set = Record::read_in(&outlasted_text()).expect("the text reads in");
    let taken = set.resume(moment(&t("19.500"))).map(|_| ());
    let named = "the record keeps open: lay ada /updates/assignments/ada/form-1.md";
    assert_eq!(taken, Err(named.to_owned()));
}

/// A set whose owner's laying failed to the duty's deadline, the successor's answer awaited, is
/// resumed: the command's check takes it with no copy of the file that no laying laid, the first
/// task raises version 3 for the successor by `resume`, and the set's two entries stand ahead of
/// the one that the laying behind the read adds. Rejects a check that asks a copy of a failed
/// entry's file, and a read-in that refuses what a resume writes behind such an entry.
#[test]
fn a_set_with_a_failed_laying_is_resumed_and_its_entries_stand_first() {
    let set = handed().replace(ADA_LAID, ADA_FAILED);
    let place = TempDir::new();
    let dir = placed(&place, &set, &[LIN_MD, INSTALLED_MD]);
    let taken = checkpoint::resumable(dir.path()).map(|record| record.version());
    assert_eq!(taken, Ok(2));

    let history = [
        (None, "30.500"),
        (Some(installed(3, returned())), "30.750"),
        (Some(found(4, "absent")), "31"),
        (Some(laid("lin", 3)), "31.500"),
    ];
    for tasks in 1..=2 {
        let behind = resumed(&set, "30", &history[..tasks]);
        let kept = list("instructions", &[ADA_FAILED, LIN_LAID]);
        assert!(behind.read_out().contains(&kept), "{behind:?}");
        holds(&behind, &behind.read_out());
    }
    let versions = [
        version("1", "ada", "accepted", "0", ""),
        version("2", "lin", "deadline", "20", "20.250"),
        version("3", "lin", "resume", "30.500", "30.750"),
    ];
    let mark = [("reason", LEFT), ("found", "absent")];
    let read = [
        ("evidence", VERIFIED_MD.0),
        ("found", "absent"),
        ("revision", "4f2c"),
    ];
    let evidence = [("evidence", INSTALLED_MD.0)];
    let actions = [
        LIN_INSTALLED,
        &action(["2", "apply", "lin", "2"], ["30", "30"], "unknown", &mark),
        &action(
            ["3", "install", "lin", "3"],
            ["30.500", "30.750"],
            "completed",
            &evidence,
        ),
        &action(
            ["4", "verify", "lin", "3"],
            ["30.750", "31"],
            "failed",
            &read,
        ),
    ];
    let awaited = AWAITED.replace("ada", "lin");
    let laid = instruction("lin", "3", "31.500", "laid");
    let members = [
        "  \"holder\": \"lin\"".to_owned(),
        "  \"authority_version\": 3".to_owned(),
        list("versions", &versions.each_ref().map(String::as_str)),
        "  \"successor\": \"lin\"".to_owned(),
        "  \"target_revision\": \"4f2c\"".to_owned(),
        list("open", &[REQUEST_TIMER, &awaited]),
        list("instructions", &[ADA_FAILED, LIN_LAID, &laid]),
        list("actions", &actions),
    ];
    let text = whole(REQUEST, "held", &members);
    holds(&resumed(&set, "30", &history), &text);
}

/// A deadline that comes while the read that settles the resume's mark is owed, open or in the
/// wait between two reads: no laying was named ahead of it, so `instructions` holds the set's
/// entries and no other. The duty's deadline hands the duty on, and the request's closes it.
/// Rejects a deadline that lists a failed laying which no task named and no worker started.
#[test]
fn a_deadline_over_the_settling_read_lists_no_laying() {
    let unread = Event::Verified {
        number: 3,
        ended: Read::Failed(None),
    };
    let course = [
        (None, "10.500"),
        (Some(installed(2, returned())), "10.750"),
        (Some(unread), "19.500"),
    ];
    for (tasks, at, holder) in [
        (2, "20", Some("lin")),
        (3, "20", Some("lin")),
        (2, "120", None),
    ] {
        let history = [&course[..tasks], &[(None, at)]].concat();
        let moved = resumed(&awaiting(), "10", &history);
        stands(&moved, 3, holder, &[install(4, 3, holder.is_none())]);
        let kept = list("instructions", &[ADA_LAID]);
        assert!(moved.read_out().contains(&kept), "{}", moved.read_out());
    }
}

#[test]
fn the_successor_of_a_resumed_handoff_answers_with_no_version_named() {
    let history = [
        (None, "25.500"),
        (Some(installed(2, returned())), "25.750"),
        (Some(found(3, "absent")), "26"),
        (Some(laid("lin", 2)), "26.500"),
        (Some(Event::answer_of(br#"{"name": "lin"}"#)), "27"),
    ];
    let answered = resumed(&awaiting(), "25", &history);
    assert_eq!(answered.answered_by(), Some("lin"));
    assert_eq!(answered.stage(), Some(Stage::Application));
}

/// What the read-in holds of the three things a resume writes, each on the text of the refused
/// resume with one place changed: the cause `resume` names the holder that stood, another cause
/// keeps no holder, and the application of unknown end states an end at its own start, the
/// reason of a resume, and the install behind it. The end is changed twice: to 11 s, behind the
/// install's start, and to 10.25 s, ahead of it, where the rule on that end alone refuses it; the
/// entry held twice
/// stands ahead of an application first, and of the install only then. Rejects a version that
/// keeps its holder by any cause, a resume that hands the duty on, an application under no
/// counted answer, an entry of a resume that ended behind its start, and one that no install
/// follows.
#[test]
fn the_read_in_holds_what_a_resume_writes() {
    let text = refused_resume();
    let field = |text: &str, from: &str, to: &str| {
        let text = edited(text, from, to);
        let refused = Record::read_in(&text).expect_err(&text);
        refused.field().map(str::to_owned)
    };
    let raised = |holder: &str, cause: &str| version("2", holder, cause, "10.500", "");
    let own = raised("ada", "resume");
    for (holder, cause) in [("kai", "resume"), ("ada", "transfer")] {
        let found = field(&text, &own, &raised(holder, cause));
        assert_eq!(found.as_deref(), Some("versions"), "{holder} {cause}");
    }
    let entry = left("10", None);
    let ended = |at: &str| {
        let (from, to) = (t("10"), t(at));
        entry.replace(
            &format!("\"ended_at\": \"{from}"),
            &format!("\"ended_at\": \"{to}"),
        )
    };
    let lost = entry.replace(LEFT, "it missed its heartbeat");
    for changed in [ended("11"), ended("10.250"), lost] {
        let found = field(&text, &entry, &changed);
        assert_eq!(found.as_deref(), Some("actions"), "{changed}");
    }
    let numbered = |number: &str| format!("\"number\": {number},\n      \"kind\": \"install\"");
    let third = edited(&text, &numbered("2"), &numbered("3"));
    let second = entry.replace("\"number\": 1", "\"number\": 2");
    let twice = format!("{entry},\n{second}");
    let found = field(&third, &entry, &twice);
    assert_eq!(found.as_deref(), Some("actions"), "{twice}");
}

/// Runs `resume` on `dir` with both connection variables unset.
pub(super) fn resume(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["resume", "--from"])
        .arg(dir)
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE")
        .output()
        .expect("run the binary")
}

/// The checkpoint of `text` with `copies`, its request and files in the directory `updates` of
/// `place` in the place of `/updates`.
pub(super) fn placed(place: &TempDir, text: &str, copies: &[(&str, &str, &str)]) -> TempDir {
    let moved = |text: &str| text.replace("/updates/", &format!("{}/", place.path().display()));
    let copies: Vec<_> = copies.iter().map(|(p, c, t)| (moved(p), *c, *t)).collect();
    let copies: Vec<_> = copies
        .iter()
        .map(|(p, c, t)| (p.as_str(), *c, *t))
        .collect();
    checkpoint(&moved(text), &copies)
}

/// A closed set whose application, or whose verification with the result, names a relative path
/// as its evidence, under a manifest made to match, is refused by `next` and by `resume` at that
/// action's `evidence`. Rejects a read-in that takes any text for a path, under which `next`
/// prints `none completed` and `resume` ends at status 0 over a path that each reader's working
/// directory gives another file (pull request 171, round C46; pull request 178, round C21).
#[test]
fn a_set_whose_action_names_a_relative_evidence_path_is_refused_at_that_evidence() {
    let place = TempDir::new();
    for (n, named) in [APPLIED_MD, VERIFIED_MD].into_iter().enumerate() {
        let relative = named.0.trim_start_matches("/updates/");
        let mut copies = [ADA_MD, APPLIED_MD, VERIFIED_MD];
        copies[n + 1].0 = relative;
        let dir = placed(&place, &verified().replace(named.0, relative), &copies);
        let line = format!(
            "{}/record.json: field `actions[{n}].evidence`: expected an absolute path",
            dir.path().display()
        );
        refused(&next(dir.path(), &[]), &line);
        refused(&resume(dir.path()), &line);
    }
}

/// The refusals that the caller's own files show, each in the order the usage gives, at status 1
/// with one line and with no server named, so nothing is started: a set that is not whole, a
/// record outside a safe pause, by an open application and by a laying whose tries outlasted their
/// bound, a record of a build ahead of issue 154, whose instruction states no `outcome`, a
/// request whose target leads through a link into the runtime's
/// runs, by the laying's own check, which a corrected tree passes, a result that stands and that
/// the set lacks, over an open record and a closed one, and a host whose clock is behind the set.
/// A closed record ends at status 0 with how it ended, also where its own result stands. An open
/// set that nothing refuses goes on to the connection, also that of a duty whose installs are
/// spent. Rejects a resume over a standing result, one that starts a closed update, one that
/// leaves the request's paths to the laying, with the id spent, one that refuses a duty that
/// waits for its timers alone, and one that asks a server ahead of the files.
#[test]
fn a_resume_refuses_by_the_callers_files_ahead_of_any_connection() {
    let place = TempDir::new();
    let result = place.path().join("result.json");
    let copies = [ADA_MD];
    let set = |text: &str, copies: &[_]| placed(&place, text, copies);
    let at = |dir: &TempDir, rest: &str| format!("{}/{rest}", dir.path().display());
    let closed = |dir: &TempDir, how: &str| {
        let line = format!("request form-1: nothing was started: the update is closed, {how}\n");
        printed(&resume(dir.path()), &line);
    };

    let dir = set(&awaiting(), &copies);
    fs::remove_file(dir.path().join("files/ada.md")).expect("remove a copy");
    let gone = at(&dir, "files/ada.md: No such file or directory (os error 2)");
    refused(&resume(dir.path()), &gone);
    let dir = set(&applying(), &copies);
    let apply = format!("{}/runs/form-1/apply", place.path().display());
    let open = at(
        &dir,
        &format!("record.json: the record keeps open: apply {apply}"),
    );
    refused(&resume(dir.path()), &open);
    let kept = [ADA_MD, INSTALLED_MD, VERIFIED_MD];
    let dir = set(&outlasted_text(), &kept);
    let file = format!("{}/assignments/ada/form-1.md", place.path().display());
    let named = format!("record.json: the record keeps open: lay ada {file}");
    refused(&resume(dir.path()), &at(&dir, &named));
    let earlier = edited(&awaiting(), ",\n      \"outcome\": \"laid\"", "");
    let dir = set(&earlier, &copies);
    let missing = "record.json: field `instructions`: missing field `outcome` at line 7 column 5";
    refused(&resume(dir.path()), &at(&dir, missing));
    // A read-out that left entries out, laid as a set by hand.
    let awaited = Record::read_in(&awaiting()).expect("the awaited answer reads in");
    let dir = set(&awaited.read_out_within(0), &copies);
    let parts = "record.json: field `left_out`: a checkpoint needs the whole record, and this \
        read-out leaves out the oldest entries of its lists to stand under its cap";
    refused(&resume(dir.path()), &at(&dir, parts));
    let dir = set(&awaiting(), &copies);
    let spent = set(&install_failed(), &copies);
    for dir in [&spent, &dir] {
        let output = resume(dir.path());
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(
            said.starts_with("factory-runtime: TEMPORAL_ADDRESS"),
            "{said}"
        );
    }

    // The request's target leads through a link into the runtime's directory of runs.
    fs::create_dir_all(place.path().join("runs/board")).expect("make a run's directory");
    let link = place.path().join("board");
    std::os::unix::fs::symlink(place.path().join("runs/board"), &link).expect("lay a link");
    let within = fs::canonicalize(place.path()).expect("the place stands");
    let led = format!(
        "record.json: field `target`: expected a path outside {}/runs in any letter case",
        within.display()
    );
    refused(&resume(dir.path()), &at(&dir, &led));
    fs::remove_file(link).expect("remove the link");
    let output = resume(dir.path());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("TEMPORAL_ADDRESS"), "{said}");
    let ahead = set(&awaiting().replace("2026-", "2999-"), &copies);
    let output = resume(ahead.path());
    let said = String::from_utf8_lossy(&output.stderr);
    let clock = format!(
        "factory-runtime: {}: this host's clock is behind",
        ahead.path().display()
    );
    assert!(said.starts_with(&clock), "{said}");
    let last = "is ahead of 2999-01-01T00:00:01.000Z, the last moment it shows reached\n";
    assert!(said.ends_with(last) && said.lines().count() == 1, "{said}");
    assert_eq!(output.status.code(), Some(1));

    let ended = [ADA_MD, LIN_MD, INSTALLED_MD];
    let spent = set(&closed_in_the_assignment(None), &ended);
    let none = "the record holds no result, since the reply ended without one";
    closed(&spent, none);
    let written = set(&closed_in_the_assignment(Some(FAILED_ASSIGNMENT)), &ended);
    place.write("result.json", "a result that another run wrote\n");
    closed(&written, "failed at assignment");
    let line = format!(
        "{}: an entry stands at the result's path, and the checkpoint holds no result",
        result.display()
    );
    for dir in [&dir, &spent, &ahead] {
        refused(&resume(dir.path()), &line);
    }
}

/// Lays `text` at `file` of `place`, last written at 150 s, behind the acceptance.
pub(super) fn lay_at(place: &TempDir, file: &str, text: &str) {
    lay_bytes_at(place, file, text.as_bytes());
}

/// Lays `bytes` at `file` of `place` as [`lay_at`] lays a text, also where they are no text.
pub(super) fn lay_bytes_at(place: &TempDir, file: &str, bytes: &[u8]) {
    let path = place.path().join(file);
    fs::create_dir_all(path.parent().expect("a directory")).expect("lay the directories");
    fs::write(&path, bytes).expect("write the file");
    let file = fs::File::options().write(true).open(&path);
    let written = file.and_then(|file| file.set_modified(moment(&t("150"))));
    written.expect("set the file's time");
}

/// The line for the file `file` of the trees beside the result in `place`, which states the
/// version and the holder `states`, over a set at version 1.
fn above(place: &TempDir, file: &str, states: &str) -> String {
    format!(
        "{}/{file}: it states authority version {states}, above the set's 1; it was last \
         written at 2026-01-01T00:02:30.000Z, and the set's accepted_at is \
         2026-01-01T00:00:00.000Z",
        place.path().display()
    )
}

/// The document's hand check of the same, run in the result's directory: the versions that both
/// trees state, beside the set's.
const TREES_BY_HAND: &str = "grep -H '^- authority: ' assignments/*/<id>.md \
    runs/<id>/install/attempt-*/instruction.md runs/<id>/apply/attempt-*/instruction.md\n    \
    jq .authority_version <dir>/record.json";

/// A set that the duty's own trees show to be behind is refused at status 1 with one line for
/// each instruction there that states a version above the set's, and `next --trees` prints the
/// same lines behind its own, where `next` alone speaks of the set. The trees: a transfer to
/// `kai` behind the export, its install and `kai`'s instruction under version 2; then `kai`'s
/// application as well; then a first resume's install alone, at the version the second would
/// raise. Passed over: files at the set's own version, another duty's of a higher one, a file
/// that states none, and a name with no file of the duty. The document's hand check names the
/// same files. With nothing above the set's version the resume goes on to the connection, and a
/// file that does not read is refused by name. Rejects a resume that installs the transfer's own
/// version, which the target admits as equal, and gives the duty back to the holder it removed,
/// one that asks for two versions above, a `next` that reads the trees unasked, and one that
/// reads them only where `--at` stands ahead of the word.
#[test]
fn a_set_that_the_dutys_own_trees_show_to_be_behind_is_refused_with_each_file_named() {
    let place = TempDir::new();
    let dir = placed(&place, &awaiting(), &[ADA_MD]);
    let record = fs::read_to_string(dir.path().join("record.json")).expect("read the record");
    let request = record::request_of(&record).expect("the request reads");
    let terms = Record::read_in(&record)
        .expect("the record reads in")
        .terms();
    let line = |file: &str, states: &str| above(&place, file, states);
    let connects = |dir: &TempDir| {
        let output = resume(dir.path());
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            said.starts_with("factory-runtime: TEMPORAL_ADDRESS"),
            "{said}"
        );
    };
    let install = |n: u64| install_instruction(&request, n);
    let (first, second) = (
        "runs/form-1/install/attempt-1/instruction.md",
        "runs/form-1/install/attempt-2/instruction.md",
    );
    lay_at(
        &place,
        "assignments/ada/form-1.md",
        &assignment_instruction(&request, "ada", 1, &terms),
    );
    lay_at(&place, "assignments/kai/form-2.md", "- authority: 9\n");
    lay_at(
        &place,
        "assignments/lin/form-1.md",
        "an instruction of no version\n",
    );
    lay_at(&place, first, &install(1));
    connects(&dir);

    let kai = "assignments/kai/form-1.md";
    lay_at(
        &place,
        kai,
        &assignment_instruction(&request, "kai", 2, &terms),
    );
    lay_at(&place, second, &install(2));
    let transferred = [line(kai, "2, for the holder kai"), line(second, "2")];
    refused(
        &resume(dir.path()),
        &transferred.join("\nfactory-runtime: "),
    );
    // The order: a standing result ahead of the trees, the trees ahead of the host's clock, and
    // neither tree read for a closed set.
    let ahead = placed(&place, &awaiting().replace("2026-", "2999-"), &[ADA_MD]);
    let output = resume(ahead.path());
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        said.contains("kai/form-1.md: it states authority"),
        "{said}"
    );
    let copies = [ADA_MD, LIN_MD, INSTALLED_MD];
    // Files at version 2 show nothing against a set that stands at 2 itself. Its holder is `lin`,
    // whose file the laying behind a resume judges: there it is the instruction as it was laid.
    let lin = "assignments/lin/form-1.md";
    lay_at(
        &place,
        lin,
        &assignment_instruction(&request, "lin", 2, &terms),
    );
    connects(&placed(&place, &handed(), &copies));
    lay_at(&place, lin, "an instruction of no version\n");
    let text = closed_in_the_assignment(None);
    lay_at(
        &place,
        "runs/form-1/install/attempt-3/instruction.md",
        &install(3),
    );
    let output = resume(placed(&place, &text, &copies).path());
    assert_eq!(output.status.code(), Some(0), "a closed set: {output:?}");
    fs::remove_dir_all(place.path().join("runs/form-1/install/attempt-3")).expect("remove it");
    let result = place.write("result.json", "a result that another run wrote\n");
    let stands = "an entry stands at the result's path, and the checkpoint holds no result";
    refused(
        &resume(dir.path()),
        &format!("{}: {stands}", result.display()),
    );
    fs::remove_file(result).expect("remove the result");
    let at = ["--at", "2026-01-01T00:00:10.000Z"];
    let alone = "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n";
    printed(&next(dir.path(), &at), alone);
    let lines = format!("{alone}{}\n", transferred.join("\n"));
    printed(&next(dir.path(), &[&at[..], &["--trees"]].concat()), &lines);
    // With no `--at` the word stands alone: the same lines behind `next`'s own at this moment.
    let own = next(dir.path(), &[]);
    let lines = String::from_utf8(own.stdout).expect("UTF-8 text") + &transferred.join("\n");
    printed(&next(dir.path(), &["--trees"]), &(lines + "\n"));

    let applied = "runs/form-1/apply/attempt-1/instruction.md";
    lay_at(&place, applied, &applier_instruction(&request, 2));
    let answered = [&transferred[..], &[line(applied, "2")]].concat();
    refused(&resume(dir.path()), &answered.join("\nfactory-runtime: "));
    let document = fs::read_to_string(common::tree().join("docs/MIGRATION.md"));
    assert!(document.expect("read the document").contains(TREES_BY_HAND));
    let set = dir.path().to_str().expect("a UTF-8 path");
    let by_hand = TREES_BY_HAND
        .replace("<id>", "form-1")
        .replace("<dir>", set);
    let output = Command::new("sh")
        .args(["-c", &by_hand])
        .current_dir(place.path())
        .output()
        .expect("run the hand check");
    let told = String::from_utf8(output.stdout).expect("UTF-8 text");
    let stated = |(file, version): (&str, u64)| format!("{file}:- authority: {version}\n");
    let ada = "assignments/ada/form-1.md";
    let files = [(ada, 1), (kai, 2), (first, 1), (second, 2), (applied, 2)];
    assert_eq!(told, files.map(stated).concat() + "1\n");

    // A holder's file is moved away alone, and an attempt's with its directory, which refuses as
    // well where it stands with no instruction.
    fs::remove_file(place.path().join(kai)).expect("move the file away");
    let attempt = |file: &str| place.path().join(file).parent().map(Path::to_owned);
    fs::remove_dir_all(attempt(applied).expect("a directory")).expect("move the attempt away");
    refused(&resume(dir.path()), &line(second, "2"));
    fs::remove_dir_all(attempt(second).expect("a directory")).expect("move the attempt away");
    connects(&dir);
    fs::create_dir_all(place.path().join(second)).expect("lay a directory");
    let unread = format!(
        "{}/{second}: Is a directory (os error 21)",
        place.path().display()
    );
    refused(&resume(dir.path()), &unread);
}

/// The update's input by the bytes of its start: the request's object and the object with the one
/// field `record` each stand, byte for byte as written here, as the start's one payload under the
/// one metadata entry of a JSON text, and read back to their start. Any object with the member
/// `carried`, whatever its value and beside whatever other members, a record's and a request's
/// among them, reads as a carried record. A sequence, an object with a field of another name
/// beside the record or beside the request's two, and a field held twice are each refused, the
/// last three by the field's name. Rejects the
/// derived reader of an untagged pair of types, which takes a sequence of one string for a record
/// and the last of two values, since the converter drops the first ahead of a typed read; a start
/// that writes the file through another encoder; and a reader that looks for `carried` behind
/// `record`, or takes each unknown object for a carried record.
#[test]
fn an_update_starts_from_one_of_two_objects_and_nothing_else() {
    let read = |json: &str| Input::read(json.as_bytes()).map_err(|refused| refused.to_string());
    let request = r#"{"path":"/updates/request.json","text":"{}"}"#;
    let file: RequestFile = serde_json::from_str(request).expect("the carried form decodes");
    let record = r#"{"record":"a text"}"#;
    for (json, start, input) in [
        (request, request_input(&file), Input::Request(file)),
        (
            record,
            record_input("a text"),
            Input::Record("a text".to_owned()),
        ),
    ] {
        let [written] = &start.payloads[..] else {
            panic!("{} payloads", start.payloads.len());
        };
        assert_eq!(String::from_utf8_lossy(&written.data), json);
        let entry = ("encoding".to_owned(), b"json/plain".to_vec());
        assert_eq!(written.metadata, [entry].into());
        assert_eq!(read(json), Ok(input));
    }
    for json in [
        r#"{"carried":{"version":7}}"#,
        r#"{"carried":null}"#,
        r#"{"version":1,"carried":[],"entries":[]}"#,
        r#"{"carried":"a","record":"b"}"#,
        r#"{"path":"/a","text":"b","carried":0}"#,
    ] {
        assert_eq!(read(json), Ok(Input::Carried), "{json}");
    }
    let named = [
        (
            r#"{"record":"a","signed":true}"#,
            "field `signed`: unknown field",
        ),
        (
            r#"{"path":"/a","text":"b","record":"c"}"#,
            "field `path`: unknown field",
        ),
        (r#"{"record":"a","record":"b"}"#, "field `record`: repeated"),
        (r#"{"carried":1,"carried":2}"#, "field `carried`: repeated"),
        (
            r#"{"path":"/a","text":"b","text":"c"}"#,
            "field `text`: repeated",
        ),
        (r#"{"path":"/a"}"#, "field `text`: missing"),
        (r#"["a text"]"#, "not one JSON object"),
        (r#"["/a","b"]"#, "not one JSON object"),
    ];
    for (json, line) in named {
        let refused = read(json).expect_err(json);
        assert!(refused.contains(line), "{json}: {refused}");
    }
}

/// The holders' tree is shared by every request with a result in the same directory. Among
/// 2,002 directories that each hold another request's file, two hold the duty's as well: the
/// one that the listing gives last, and the last by name of the others. `resume` and
/// `next --trees` name both, in the order of their paths, and no file of the other request.
/// Rejects a scan that stops at a count of entries and reports what it has, whether it counts
/// ahead of an ordering by name or behind one, and one that keeps the order of the listing.
#[test]
fn a_tree_that_other_requests_share_hides_no_file_of_the_duty() {
    let place = TempDir::new();
    let dir = placed(&place, &awaiting(), &[ADA_MD]);
    // The last name first, so a listing in the order of the laying is not the order of the names.
    for n in (0..2_002).rev() {
        let other = format!("assignments/holder-{n:04}/form-2.md");
        lay_at(&place, &other, "- authority: 9\n");
    }
    let listing = fs::read_dir(place.path().join("assignments")).expect("list the tree");
    let name = |entry: std::io::Result<fs::DirEntry>| entry.expect("an entry").file_name();
    let mut names: Vec<_> = listing.map(name).collect();
    let listed_last = names.pop().expect("a last entry");
    let mut both = [names.into_iter().max().expect("a last name"), listed_last];
    both.sort();
    let lines = both.map(|holder| {
        let holder = holder.to_str().expect("a UTF-8 name");
        let file = format!("assignments/{holder}/form-1.md");
        lay_at(&place, &file, "- authority: 2\n");
        above(&place, &file, &format!("2, for the holder {holder}"))
    });
    refused(&resume(dir.path()), &lines.join("\nfactory-runtime: "));
    let at = ["--at", "2026-01-01T00:00:10.000Z", "--trees"];
    let lines = format!(
        "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
         open: timer request 2026-01-01T00:02:00.000Z\n\
         open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n{}\n",
        lines.join("\n")
    );
    printed(&next(dir.path(), &at), &lines);
}

/// A file at this duty's path that names another request is no sign of this duty: on a directory
/// that folds case, `Form-1` lays its instructions at the paths of `form-1`. A holder's and an
/// install's file there that name `Form-1` and state version 2 leave the set at version 1 open to
/// `resume`, and `next --trees` prints the set's lines alone. The same two files are named by both
/// commands where they name `form-1`, and where their item holds no id. Rejects a scan that takes
/// any file at the path for the duty's, one that compares the ids with no regard to case, and one
/// that passes over a file whose item does not read.
#[test]
fn a_file_of_the_trees_that_names_another_request_is_no_sign_of_the_duty() {
    let place = TempDir::new();
    let dir = placed(&place, &awaiting(), &[ADA_MD]);
    let kai = "assignments/kai/form-1.md";
    let install = "runs/form-1/install/attempt-1/instruction.md";
    let trees = ["--at", "2026-01-01T00:00:10.000Z", "--trees"];
    let alone = "request: form-1\nnext: answer ada version 1\nrevision: none read\n\
        open: timer request 2026-01-01T00:02:00.000Z\n\
        open: timer duty 2026-01-01T00:00:20.000Z\nopen: answer ada\n";

    for file in [kai, install] {
        lay_at(&place, file, "- request: Form-1\n- authority: 2\n");
    }
    printed(&next(dir.path(), &trees), alone);
    let output = resume(dir.path());
    let said = String::from_utf8_lossy(&output.stderr);
    let connects = "factory-runtime: TEMPORAL_ADDRESS";
    assert!(said.starts_with(connects), "{said}");

    let lines = [
        above(&place, kai, "2, for the holder kai"),
        above(&place, install, "2"),
    ];
    for item in ["- request: form-1", "- request: form 2"] {
        for file in [kai, install] {
            lay_at(&place, file, &format!("{item}\n- authority: 2\n"));
        }
        refused(&resume(dir.path()), &lines.join("\nfactory-runtime: "));
        let told = format!("{alone}{}\n", lines.join("\n"));
        printed(&next(dir.path(), &trees), &told);
    }
}
