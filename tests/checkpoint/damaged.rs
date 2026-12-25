//! Group 6, a set damaged one way at a time, by the built binary with no server standing: each
//! file of a whole set cut short, at each byte of its last 64 and at each 31st ahead of them, each
//! character of a digest's line of the manifest changed, and each member of one set laid into
//! another. `next` and `resume` each end a damaged set at status 1 with one line and nothing on
//! the output, and `resume` reaches no connection. Where a damage leaves the manifest's words as
//! they were, as its closing line feed cut off does, the set is whole, and both commands say of
//! it what they say of the whole one.
//!
//! Three cases fail on the base, ahead of the looks of `resumable` and the check of `behind`: a file
//! of the duty's working directory that a carry between two hosts cut short while the set stands
//! whole. Two are the holder's instruction and the hold of the result's path: the base's `resume`
//! looks at neither and goes on to its connection; on the stack the update then fails at its first
//! laying, or the engine ends it with no result (`tests/stack/checkpoint.rs`). The third is the
//! instruction of an install that a raise behind the export made: cut short, it states a lower
//! version or none, and the base's `resume` takes a set that is behind. Two cases more hold the
//! looks to the worker's: each state of the two files that the laying and the take accept is
//! taken, and a whole instruction of an attempt as each release laid it is taken. One case holds
//! an attempt's directory that the carry brought with no instruction to the same refusal, and one
//! holds the pass over another duty's file ahead of the line of a file that is not whole.

use super::*;
use factory_runtime::update::{
    applier_instruction, assignment_instruction, install_instruction, moved_notice, Request, Terms,
};

/// What a command made of a set: `Ok` with what it printed where it ended as it does over a whole
/// set, at status 0 or at the connection, and `Err` with the line where it refused by the files.
/// Any other end, as a panic's text, a signal, a second line or a line with no name of the
/// program, is `None`.
fn end(output: &Output) -> Option<Result<String, String>> {
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    let one = said.ends_with('\n') && said.lines().count() == 1;
    let named = said.starts_with("factory-runtime: ");
    match output.status.code() {
        Some(0) if said.is_empty() => Some(Ok(out)),
        Some(1)
            if out.is_empty() && one && said.starts_with("factory-runtime: TEMPORAL_ADDRESS") =>
        {
            Some(Ok(said))
        }
        Some(1) if out.is_empty() && one && named => Some(Err(said)),
        _ => None,
    }
}

/// The two commands over `dir`, each by [`end`].
fn both(dir: &Path) -> [(&'static str, Output); 2] {
    [
        ("next", next(dir, &["--at", "2026-01-01T00:00:30.000Z"])),
        ("resume", resume::resume(dir)),
    ]
}

/// Each file of the set at `dir`, by its path below it.
fn members(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = contents(dir)
        .into_iter()
        .filter(|(_, bytes)| bytes.is_some())
        .map(|(path, _)| PathBuf::from(path))
        .collect();
    found.sort();
    found
}

/// The lengths to which the walk of a cut set cuts a member of `length` bytes: each 31st from
/// none, a stride that is no multiple of 2 or of 8 and so meets no one alignment alone, up to the
/// member's last 64 bytes, and each length inside those.
fn cuts(length: usize) -> impl Iterator<Item = usize> {
    let last = length.saturating_sub(64);
    (0..last).step_by(31).chain(last..length)
}

/// Each file of an open set, cut short, is refused by both commands, but for the manifest with
/// its closing line feed cut off, which states what the whole one states. Rejects a reader that
/// takes a member with its last line feed cut off, or cut at another byte of its last 64. The
/// walk is of the lengths that [`cuts`] gives, so that the plain tests stay short: a cut at
/// another byte ahead of a member's last 64 is not walked, so a reader that takes a member cut at
/// one such place and at no other, as behind an earlier line or entry of it, passes unless the
/// stride meets that place.
#[test]
fn a_set_with_a_file_cut_at_any_byte_is_refused_by_next_and_by_resume() {
    let place = TempDir::new();
    let set = resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let whole: Vec<_> = both(set.path()).into_iter().map(|(_, o)| end(&o)).collect();
    assert!(
        matches!(whole[0], Some(Ok(_))),
        "next over the whole set: {whole:?}"
    );
    assert!(
        matches!(whole[1], Some(Ok(_))),
        "resume over the whole set: {whole:?}"
    );
    let mut wrong = Vec::new();
    let mut driven = 0;
    for file in members(set.path()) {
        let bytes = fs::read(&file).expect("read a member");
        for length in cuts(bytes.len()) {
            fs::write(&file, &bytes[..length]).expect("cut a member");
            driven += 1;
            for (n, (command, output)) in both(set.path()).into_iter().enumerate() {
                let same = file.ends_with("manifest.json")
                    && bytes[length..].iter().all(u8::is_ascii_whitespace);
                let held = match end(&output) {
                    Some(Err(_)) => !same,
                    taken @ Some(Ok(_)) => same && taken == whole[n],
                    None => false,
                };
                if !held {
                    wrong.push(format!(
                        "{command} over {} cut to {length} of {} bytes: {output:?}",
                        file.display(),
                        bytes.len()
                    ));
                }
            }
        }
        fs::write(&file, &bytes).expect("lay the member whole again");
    }
    assert!(
        wrong.is_empty(),
        "{} of {driven} cuts:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    eprintln!("cuts driven: {driven}");
}

/// The character that takes the place of `byte` in the walk of the manifest's digests: a digest's
/// letter in the other case, a digit one higher, a blank as a tab, and any other as `x`.
fn other(byte: u8) -> u8 {
    match byte {
        b'a'..=b'f' => byte.to_ascii_uppercase(),
        b'0'..=b'9' => b'0' + (byte - b'0' + 1) % 10,
        b' ' => b'\t',
        _ => b'x',
    }
}

/// The manifest of an open set with one character changed and no other byte, each character of
/// each line that states a digest in turn, to the one that [`other`] gives for it, is refused by
/// both commands, or states what the whole one states where the change is of blank space alone.
/// Rejects a reader that takes a digest in another case or a digit of it changed. The walk is of
/// the digests' lines alone, one change a character, so that the plain tests stay short: a change
/// of another line, as of a length, a path or a mark of the structure there, and a second
/// character at one place are not walked;
/// `a_set_with_a_file_missing_or_changed_is_refused_with_that_file_named` holds chosen ones.
#[test]
fn a_manifest_with_one_character_changed_is_refused_or_states_the_same() {
    let place = TempDir::new();
    let set = resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let whole: Vec<_> = both(set.path()).into_iter().map(|(_, o)| end(&o)).collect();
    let file = set.path().join("manifest.json");
    let bytes = fs::read(&file).expect("read the manifest");
    let stated = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).ok();
    let (mut wrong, mut driven, mut same) = (Vec::new(), 0, 0);
    let mut start = 0;
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let digest = line.windows(8).any(|word| word == b"\"sha256\"");
        for at in (start..start + line.len()).filter(|_| digest) {
            let other = other(bytes[at]);
            let mut changed = bytes.clone();
            changed[at] = other;
            fs::write(&file, &changed).expect("change the manifest");
            driven += 1;
            // A change that leaves the manifest's JSON value as it was changes blank space alone.
            let equal = stated(&changed).is_some_and(|value| Some(value) == stated(&bytes));
            same += usize::from(equal);
            for (n, (command, output)) in both(set.path()).into_iter().enumerate() {
                let held = match end(&output) {
                    Some(Err(_)) => !equal,
                    taken @ Some(Ok(_)) => equal && taken == whole[n],
                    None => false,
                };
                if !held {
                    wrong.push(format!(
                        "{command} over a manifest with byte {at} changed from {:?} to {:?}: {output:?}",
                        bytes[at] as char, other as char
                    ));
                }
            }
        }
        start += line.len();
    }
    assert!(
        wrong.is_empty(),
        "{} of {driven} changes:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    eprintln!("changes driven: {driven}, of blank space alone: {same}");
}

/// Each member of one set of a duty laid into another set of the same duty, at its own name and
/// at each other member's, is refused by both commands, but for a copy whose bytes both sets
/// hold under one name.
#[test]
fn a_member_of_another_set_of_the_duty_is_refused_by_next_and_by_resume() {
    let place = TempDir::new();
    let sets = [
        resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]),
        resume::placed(&place, &transferred(), &[ADA_MD, KAI_MD, INSTALLED_MD]),
        resume::placed(&place, &awaiting(), &[ADA_MD]),
    ];
    let (mut wrong, mut driven) = (Vec::new(), 0);
    for (a, into) in sets.iter().enumerate() {
        let whole: Vec<_> = both(into.path())
            .into_iter()
            .map(|(_, o)| end(&o))
            .collect();
        assert!(
            whole.iter().all(|end| matches!(end, Some(Ok(_)))),
            "{whole:?}"
        );
        for (b, from) in sets.iter().enumerate().filter(|(b, _)| *b != a) {
            for member in members(from.path()) {
                let laid = fs::read(&member).expect("read a member");
                for place in members(into.path()) {
                    let stood = fs::read(&place).expect("read a member");
                    fs::write(&place, &laid).expect("lay another set's member");
                    driven += 1;
                    for (n, (command, output)) in both(into.path()).into_iter().enumerate() {
                        let held = match end(&output) {
                            Some(Err(_)) => laid != stood,
                            taken @ Some(Ok(_)) => laid == stood && taken == whole[n],
                            None => false,
                        };
                        if !held {
                            wrong.push(format!(
                                "{command} over set {a} with {} of set {b} at {}: {output:?}",
                                member.display(),
                                place.display()
                            ));
                        }
                    }
                    fs::write(&place, &stood).expect("lay the member back");
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {driven} layings:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    eprintln!("layings driven: {driven}");
}

/// `resume` over `set`, whose record names its files in `place`, with the file at `file` there
/// cut at each byte of `whole` in turn, the whole one laid first and last: with the whole file
/// the resume goes on to its connection, and each cut that it does not refuse by one line which
/// names the file. A cut is of bytes, so one inside a character of the text is laid as it falls.
fn taken_over_a_cut(place: &TempDir, set: &TempDir, file: &str, whole: &str) -> Vec<String> {
    let named = format!("factory-runtime: {}: ", place.path().join(file).display());
    let mut taken = Vec::new();
    for length in (0..=whole.len()).rev() {
        resume::lay_bytes_at(place, file, &whole.as_bytes()[..length]);
        let output = resume::resume(set.path());
        let held = match end(&output) {
            Some(Ok(_)) => length == whole.len(),
            Some(Err(line)) => length < whole.len() && line.starts_with(&named),
            None => false,
        };
        if !held {
            let cut = format!("{file} cut to {length} of {} bytes", whole.len());
            taken.push(format!("{cut}: {output:?}"));
        }
    }
    resume::lay_at(place, file, whole);
    taken
}

/// The request of the record that the set at `set` holds, and the terms of its layings.
fn asked(set: &TempDir) -> (Request, Terms) {
    let record = fs::read_to_string(set.path().join("record.json")).expect("read the record");
    let request = record::request_of(&record).expect("the request reads");
    let read = Record::read_in(&record).expect("the record reads in");
    (request, read.terms())
}

/// The instruction of the first install of the duty `form-1`, below the result's directory.
const ATTEMPT: &str = "runs/form-1/install/attempt-1/instruction.md";

/// A carry between two hosts that is cut short leaves a file of the duty's working directory
/// short at its path, while the set, carried whole, holds that file's copy under its digest. The
/// holder's instruction is such a file: the laying behind a resume takes a file that stands there
/// for the request's own only where its bytes are an instruction's or a notice's whole, and fails
/// the update for good over any other, as the case of `checkpoint/resume.rs` on a laying that
/// fails for good behind a resume holds. So `resume` refuses, ahead of any connection and with
/// the id free, a set whose holder's instruction stands at its path with other bytes than the
/// runtime laid there, by one line that names the file, as it refuses an entry at the result's
/// path. The whole file is the holder's instruction as the runtime lays it, which the laying
/// takes: the set's copy of it is not read, so the text that the other cases give that copy would
/// itself be refused there. Rejects a resume that holds the copy to its digest and does not look
/// at the file, which starts the update, raises the version at the target and leaves the update
/// failed at its first laying.
#[test]
fn a_resume_refuses_a_holders_instruction_that_stands_cut_short_at_its_path() {
    let place = TempDir::new();
    let files = [ADA_MD, LIN_MD, INSTALLED_MD];
    let set = resume::placed(&place, &handed(), &files);
    let (request, terms) = asked(&set);
    for (path, _, text) in files {
        resume::lay_at(&place, path.trim_start_matches("/updates/"), text);
    }
    // The install's evidence stands beside the instruction of its attempt, as the runtime laid it.
    resume::lay_at(&place, ATTEMPT, &install_instruction(&request, 2));
    let whole = assignment_instruction(&request, "lin", 2, &terms);
    let file = LIN_MD.0.trim_start_matches("/updates/");
    let taken = taken_over_a_cut(&place, &set, file, &whole);
    assert!(
        taken.is_empty(),
        "{} cuts:\n{}",
        taken.len(),
        taken.join("\n")
    );
}

/// The hold of the result's path is a second such file: one line, the request's id, which each
/// laying, application and reply of the resumed update reads, and ends at once over an entry
/// that is no hold of its request. So `resume` refuses a set over a hold that stands with other
/// bytes than that line, by one line that names the hold. Rejects a resume that does not look at
/// the hold, behind which the update is started, installs its version at the target, and is
/// ended by the engine with no result and no reply.
#[test]
fn a_resume_refuses_a_hold_that_stands_cut_short_at_its_path() {
    let place = TempDir::new();
    let set = resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let taken = taken_over_a_cut(&place, &set, "holds/result.json", "form-1\n");
    assert!(
        taken.is_empty(),
        "{} cuts:\n{}",
        taken.len(),
        taken.join("\n")
    );
}

/// A third such file is the one sign of a set that is behind: the instruction of an install that
/// a raise behind the export made, a transfer's or a handoff's, which states the raised version
/// in its last line. Where that install has not returned, no holder's instruction states the
/// version beside it. Cut short by the carry, the file states a lower version, as `1` for `12`,
/// or none, and the scan of the duty's trees passes over it as over a file that is no
/// instruction. So `resume` refuses a set beside a file at an install's instruction path that is
/// not an install's instruction whole, by one line that names the file, as it refuses one that
/// states a version above the set's. Rejects a resume that reads the version from whatever bytes
/// stand: it takes the set and raises the version that the raise behind the export took, and
/// where that install reached the target, the target admits the resume's as equal, and the duty
/// goes back to the holder that the raise removed.
#[test]
fn a_resume_refuses_a_raises_instruction_that_stands_cut_short_in_the_dutys_trees() {
    let place = TempDir::new();
    let set = resume::placed(&place, &awaiting(), &[ADA_MD]);
    let record = fs::read_to_string(set.path().join("record.json")).expect("read the record");
    let request = record::request_of(&record).expect("the request reads");
    let file = ATTEMPT;
    let named = format!("factory-runtime: {}: ", place.path().join(file).display());
    let mut taken = Vec::new();
    for version in [2, 12] {
        let whole = install_instruction(&request, version);
        for length in (0..=whole.len()).rev() {
            resume::lay_bytes_at(&place, file, &whole.as_bytes()[..length]);
            let output = resume::resume(set.path());
            if !matches!(end(&output), Some(Err(line)) if line.starts_with(&named)) {
                let cut = format!("version {version}, cut to {length} of {}", whole.len());
                taken.push(format!("{cut} bytes: {output:?}"));
            }
        }
    }
    assert!(
        taken.is_empty(),
        "{} cuts:\n{}",
        taken.len(),
        taken.join("\n")
    );
}

/// The two looks of `resume` held to the worker's, state by state, over a set that `lin` holds
/// under version 2, so that the laying behind a resume is `lin`'s under version 3. The verdicts
/// are written out from the rules of the laying and of the take: the laying leaves the
/// instruction of its own version, replaces the request's own file of a lower one, an
/// instruction or a notice, and refuses every other entry for good; the take passes the
/// request's own line and refuses every other entry. A state that the worker takes goes on to
/// the connection, and one that it refuses is refused by one line that names the file. The last
/// two states are files that the set names and no look reads, a former holder's instruction and
/// an install's evidence, each cut to half its copy: the worker reads neither behind a resume,
/// and `resume` does not tell them; the evidence stands beside its attempt's whole instruction.
/// Rejects a look that holds the file to the set's copy, which
/// refuses the lower version's instruction and the notice, and one that takes any file that
/// states no higher version, which takes the notice of version 3 and another holder's text.
#[test]
fn a_resume_takes_each_state_of_the_two_files_that_the_worker_takes_and_refuses_each_other() {
    let place = TempDir::new();
    let set = resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let (request, terms) = asked(&set);
    resume::lay_at(&place, ATTEMPT, &install_instruction(&request, 2));
    let lin = |version| assignment_instruction(&request, "lin", version, &terms);
    let notice = |version| moved_notice(&request, "lin", version, &terms);
    let (holders, hold) = ("assignments/lin/form-1.md", "holds/result.json");
    let half = |(path, _, text): (&'static str, &str, &str)| {
        let file = path.trim_start_matches("/updates/");
        (file, text[..text.len() / 2].to_owned(), true)
    };
    let states = [
        (holders, lin(2), true),
        (holders, lin(1), true),
        (holders, notice(2), true),
        (holders, notice(3), false),
        (holders, lin(3), false),
        (holders, lin(2) + "\n", false),
        (
            holders,
            assignment_instruction(&request, "ada", 2, &terms),
            false,
        ),
        (hold, "form-1\n".to_owned(), true),
        (hold, "form-2\n".to_owned(), false),
        (hold, "form-1\n\n".to_owned(), false),
        half(ADA_MD),
        half(INSTALLED_MD),
    ];
    let judged = |file: &str, taken: bool| {
        let output = resume::resume(set.path());
        let named = format!("factory-runtime: {}: ", place.path().join(file).display());
        match end(&output) {
            Some(Ok(_)) if taken => None,
            Some(Err(line)) if !taken && line.starts_with(&named) => None,
            _ => Some(format!("{output:?}")),
        }
    };
    let mut wrong = Vec::new();
    wrong.extend(judged(holders, true).map(|end| format!("neither file stands: {end}")));
    for (file, bytes, taken) in &states {
        resume::lay_at(&place, file, bytes);
        wrong.extend(judged(file, *taken).map(|end| format!("{file} holding {bytes:?}: {end}")));
        fs::remove_file(place.path().join(file)).expect("remove the file");
    }
    for file in [holders, hold] {
        fs::create_dir_all(place.path().join(file)).expect("lay a directory");
        wrong.extend(judged(file, false).map(|end| format!("{file}, a directory: {end}")));
        fs::remove_dir(place.path().join(file)).expect("remove the directory");
    }
    // A link at a directory of either file, which the laying and the take refuse for good.
    let aside = place.path().join("aside");
    fs::create_dir_all(place.path().join("assignments")).expect("lay the holders' tree");
    fs::create_dir_all(&aside).expect("lay a directory aside");
    for dir in ["assignments/lin", "holds", "assignments"] {
        let link = place.path().join(dir);
        let _ = fs::remove_dir_all(&link);
        std::os::unix::fs::symlink(&aside, &link).expect("lay a link");
        wrong.extend(judged(dir, false).map(|end| format!("{dir}, a link: {end}")));
        fs::remove_file(&link).expect("remove the link");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // The request's own notice of a higher version is told as the sign of a raise that it is, by
    // both versions, and not as a damaged file.
    resume::lay_at(&place, holders, &notice(3));
    let said = String::from_utf8_lossy(&resume::resume(set.path()).stderr).into_owned();
    assert!(said.contains("of version 3, above the set's 2"), "{said}");
}

/// An attempt's instruction is the runtime's own file, and an installation can hold one that an
/// earlier release laid. Whole and under the set's version, each is taken: the application's as
/// the release v0.1.0 laid it, written out here from that release's source, the application's as
/// this build lays it, and the install's, whose text the releases share. Cut at each byte, each
/// is refused by one line that names the file. Rejects a check by the whole text of this build's
/// instruction, which refuses the whole file of v0.1.0, and one that reads a version from
/// whatever bytes stand, which takes each cut.
#[test]
fn a_resume_takes_a_whole_instruction_of_an_attempt_as_each_release_laid_it() {
    let place = TempDir::new();
    let set = resume::placed(&place, &awaiting(), &[ADA_MD]);
    let (request, _) = asked(&set);
    let earlier = format!(
        "# Apply the change\n\nApply the change to the dashboard target once. Write as evidence \
         what you changed, or that the target held the change already.\n\n- request: {}\n\
         - target: {}\n- change: {}\n- authority: 1\n",
        request.id(),
        request.target().display(),
        request.change()
    );
    let laid = [
        ("runs/form-1/apply/attempt-1/instruction.md", earlier),
        (
            "runs/form-1/apply/attempt-2/instruction.md",
            applier_instruction(&request, 1),
        ),
        (
            "runs/form-1/install/attempt-1/instruction.md",
            install_instruction(&request, 1),
        ),
    ];
    let mut taken = Vec::new();
    for (file, whole) in &laid {
        taken.extend(taken_over_a_cut(&place, &set, file, whole));
    }
    assert!(
        taken.is_empty(),
        "{} cuts:\n{}",
        taken.len(),
        taken.join("\n")
    );
}

/// A carry that ends early leaves files that are not there as well as a short one. An attempt's
/// directory that stands with its evidence and no instruction is the same sign as a short
/// instruction: an install or an application was made there, behind the export where a raise
/// made it, and the version that it was made under is not read. So `resume` refuses a set
/// beside such a directory by one line that names the instruction, and takes it once the
/// instruction stands there whole under the set's version. Rejects a scan that passes over an
/// attempt with no instruction, which takes the set and raises the version that the raise took.
#[test]
fn a_resume_refuses_an_attempts_directory_that_the_carry_brought_with_no_instruction() {
    let place = TempDir::new();
    let set = resume::placed(&place, &awaiting(), &[ADA_MD]);
    let (request, _) = asked(&set);
    let attempts = [
        (
            "runs/form-1/install/attempt-1",
            install_instruction(&request, 1),
        ),
        (
            "runs/form-1/apply/attempt-1",
            applier_instruction(&request, 1),
        ),
    ];
    let mut wrong = Vec::new();
    for (attempt, whole) in attempts {
        let file = format!("{attempt}/instruction.md");
        let named = format!("factory-runtime: {}: ", place.path().join(&file).display());
        resume::lay_at(
            &place,
            &format!("{attempt}/evidence.md"),
            "What the attempt did.\n",
        );
        let output = resume::resume(set.path());
        if !matches!(end(&output), Some(Err(line)) if line.starts_with(&named)) {
            wrong.push(format!("{attempt} with no instruction: {output:?}"));
        }
        resume::lay_at(&place, &file, &whole);
        let output = resume::resume(set.path());
        if !matches!(end(&output), Some(Ok(_))) {
            wrong.push(format!("{attempt} with its instruction: {output:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// An attempt's instruction that is not whole can be another duty's: on a directory that folds
/// case, `Form-1` lays its attempts at the paths of `form-1`, and the scan passes over a file
/// whose item `- request: ` names another id. That pass stands ahead of the line of a file that
/// is not whole, and in such a file the item counts where a line feed ends its line. So the
/// install's instruction of `Form-1` under version 2, at the path of this duty's attempt, is
/// passed over whole and cut at each byte behind that line feed, and gives the line cut at each
/// byte ahead of it, where the item does not read: each cut inside the id, which is an id of its
/// own, is among them. The file is made as the case of `checkpoint/resume.rs` on a file that
/// names another request makes it, with no directory that folds case. This duty's own
/// instruction, which names this id wherever its item reads, is held to the line at each cut by
/// the two cases that cut an attempt's instruction above. Rejects a scan that holds a file to
/// its form ahead of the pass, which refuses a set beside another duty's short file, and one
/// that reads the item from a line that no line feed ends, which takes `- request: Form` for
/// another duty's.
#[test]
fn a_resume_passes_over_another_dutys_short_instruction_where_its_item_still_reads() {
    let place = TempDir::new();
    let set = resume::placed(&place, &awaiting(), &[ADA_MD]);
    let (request, _) = asked(&set);
    let item = "- request: Form-1\n";
    let whole = install_instruction(&request, 2).replace("- request: form-1\n", item);
    let reads = whole.find(item).expect("the item stands in the text") + item.len();
    let named = format!(
        "factory-runtime: {}: ",
        place.path().join(ATTEMPT).display()
    );
    let mut wrong = Vec::new();
    for length in (0..=whole.len()).rev() {
        resume::lay_bytes_at(&place, ATTEMPT, &whole.as_bytes()[..length]);
        let output = resume::resume(set.path());
        let held = match end(&output) {
            Some(Ok(_)) => length >= reads,
            Some(Err(line)) => length < reads && line.starts_with(&named),
            None => false,
        };
        if !held {
            let cut = format!("cut to {length} of {} bytes", whole.len());
            wrong.push(format!("{cut}: {output:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} cuts:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
