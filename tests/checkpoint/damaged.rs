//! Group 6, a set damaged one way at a time, by the built binary with no server standing: each
//! file of a whole set cut at each byte of its length, each character of the manifest changed,
//! and each member of one set laid into another. `next` and `resume` each end a damaged set at
//! status 1 with one line and nothing on the output, and `resume` reaches no connection. Where a
//! damage leaves the manifest's words as they were, as its closing line feed cut off does, the
//! set is whole, and both commands say of it what they say of the whole one.
//!
//! Three cases stand marked `#[ignore]`, since they fail on the base: a file of the duty's working
//! directory that a carry between two hosts cut short while the set stands whole. Two are the
//! holder's instruction and the hold of the result's path: `resume` looks at neither and goes on
//! to its connection; on the stack the update then fails at its first laying, or the engine ends
//! it with no result (`tests/stack/checkpoint.rs`). The third is the instruction of an install
//! that a raise behind the export made: cut short, it states a lower version or none, and
//! `resume` takes a set that is behind.

use super::*;
use factory_runtime::update::install_instruction;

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

/// Each file of an open set cut at each byte of its length is refused by both commands, but for
/// the manifest with its closing line feed cut off, which states what the whole one states.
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
        for length in 0..bytes.len() {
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

/// The characters that take the place of each character of the manifest in turn: the digits of a
/// digest in both cases, JSON's own marks and blank space.
const OTHERS: &[u8] = b"01afAF \t\n\",:{}[]\\x";

/// The manifest of an open set with one character changed, each character in turn to each of
/// [`OTHERS`], is refused by both commands, or states what the whole one states where the change
/// is of blank space alone. Rejects a reader that takes a digest in another case or a digit of
/// it changed, and one that reads past a mark it does not know.
#[test]
fn a_manifest_with_one_character_changed_is_refused_or_states_the_same() {
    let place = TempDir::new();
    let set = resume::placed(&place, &handed(), &[ADA_MD, LIN_MD, INSTALLED_MD]);
    let whole: Vec<_> = both(set.path()).into_iter().map(|(_, o)| end(&o)).collect();
    let file = set.path().join("manifest.json");
    let bytes = fs::read(&file).expect("read the manifest");
    let stated = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).ok();
    let (mut wrong, mut driven, mut same) = (Vec::new(), 0, 0);
    for at in 0..bytes.len() {
        for other in OTHERS.iter().filter(|other| **other != bytes[at]) {
            let mut changed = bytes.clone();
            changed[at] = *other;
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
                        bytes[at] as char, *other as char
                    ));
                }
            }
        }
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
/// names the file.
fn taken_over_a_cut(place: &TempDir, set: &TempDir, file: &str, whole: &str) -> Vec<String> {
    let named = format!("factory-runtime: {}: ", place.path().join(file).display());
    let mut taken = Vec::new();
    for length in (0..=whole.len()).rev() {
        resume::lay_at(place, file, &whole[..length]);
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

/// A carry between two hosts that is cut short leaves a file of the duty's working directory
/// short at its path, while the set, carried whole, holds that file's copy under its digest. The
/// holder's instruction is such a file: the laying behind a resume takes a file that stands there
/// for the request's own only where its bytes are an instruction's or a notice's whole, and fails
/// the update for good over any other, as the case of `checkpoint/resume.rs` on a laying that
/// fails for good behind a resume holds. So `resume` refuses, ahead of any connection and with
/// the id free, a set whose holder's instruction stands at its path with other bytes than the
/// set's copy of it, by one line that names the file, as it refuses an entry at the result's
/// path. Rejects a resume that holds the copy to its digest and does not look at the file, which
/// starts the update, raises the version at the target and leaves the update failed at its first
/// laying.
#[test]
#[ignore = "fails on the base: resume looks at no file that the set holds a copy of"]
fn a_resume_refuses_a_holders_instruction_that_stands_cut_short_at_its_path() {
    let place = TempDir::new();
    let files = [ADA_MD, LIN_MD, INSTALLED_MD];
    let set = resume::placed(&place, &handed(), &files);
    for (path, _, text) in files {
        resume::lay_at(&place, path.trim_start_matches("/updates/"), text);
    }
    let (path, _, whole) = LIN_MD;
    let file = path.trim_start_matches("/updates/");
    let taken = taken_over_a_cut(&place, &set, file, whole);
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
#[ignore = "fails on the base: resume does not look at the hold of the result's path"]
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
#[ignore = "fails on the base: a cut instruction of the duty's trees states a lower version or none"]
fn a_resume_refuses_a_raises_instruction_that_stands_cut_short_in_the_dutys_trees() {
    let place = TempDir::new();
    let set = resume::placed(&place, &awaiting(), &[ADA_MD]);
    let record = fs::read_to_string(set.path().join("record.json")).expect("read the record");
    let request = record::request_of(&record).expect("the request reads");
    let file = "runs/form-1/install/attempt-1/instruction.md";
    let named = format!("factory-runtime: {}: ", place.path().join(file).display());
    let mut taken = Vec::new();
    for version in [2, 12] {
        let whole = install_instruction(&request, version);
        for length in (0..=whole.len()).rev() {
            resume::lay_at(&place, file, &whole[..length]);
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
