//! The fence's cases, `docs/contract/v0/fence/cases.sh`, run as an adopter runs them: against the
//! shipped example, which passes all eight, against wrong appliers, each of which fails a case of
//! the sentence it breaks, and against verifiers whose evidence reads another way. The cases'
//! expectations are sentences of part 4 of `docs/contract/v0.md`, which the script names; the
//! lines expected here are written by hand, but for the counts where a case's verdict is left open.
//!
//! Each command names its script by a path, which the cases split at white space, so a tree or a
//! temporary directory whose path holds a blank fails these tests.

mod common;

use common::{example, start_of, stat_of, tree, TempDir};
use factory_runtime::update::{
    applier_instruction, install_instruction, verifier_instruction, Request,
};
use rustix::process::{kill_process, Pid, Signal};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

/// How each case's line begins behind its verdict.
const CASES: [&str; 8] = [
    "1. the same application twice makes the change once",
    "2. an application under a former version is refused and leaves the target as it was",
    "3. an install stores its version, and a later lower application is refused",
    "4. a version stored for one request id binds no other id",
    "5. an applier behind a killed one makes the change",
    "6. no change under version 1 lands behind the return of version 2's install",
    "7. appliers of eight request ids at once on one target each make their change",
    "8. installs of versions 9 down to 2 at once leave version 9 stored",
];

/// A fresh target of the shipped example: a dashboard with no request's line.
const FRESH: &str = "set -eu\nmkdir -- \"$1\"\nprintf '# Dashboard\\n' >\"$1/dashboard.md\"\n";

/// The line behind the counts where a case failed, and nowhere else.
const ASKS_MORE: &str = "cases.sh: a failed case can ask more of a pair than part 4 of the \
    contract does: see \"The cases ask more of a pair than part 4 does\" in \
    docs/contract/v0/README.md";

fn sh(script: &Path) -> String {
    format!("sh {}", script.display())
}

/// The script with its commands and its count of moments.
fn script(fresh: &str, apply: &str, verify: &str, trials: &str) -> Command {
    let mut script = Command::new("sh");
    script
        .arg(tree().join("docs/contract/v0/fence/cases.sh"))
        .env("FRESH", fresh)
        .env("APPLY", apply)
        .env("VERIFY", verify)
        .env("TRIALS", trials);
    script
}

/// Runs the cases at `trials` moments and returns their status and what they printed on the
/// standard output. What the commands print is shown where the test fails.
fn cases(dir: &TempDir, fresh: &str, apply: &str, verify: &str, trials: &str) -> (i32, String) {
    let output = script(fresh, apply, verify, trials)
        .env("TMPDIR", dir.path())
        .output()
        .expect("run the cases");
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    let printed = String::from_utf8(output.stdout).expect("the lines are text");
    (output.status.code().expect("a status"), printed)
}

/// Whether `line` is the line of `case` under `verdict`, or under any of the three for `ANY`.
fn reads(line: &str, verdict: &str, case: &str) -> bool {
    if verdict == ANY {
        return [OK, FAILED, NOT].iter().any(|each| reads(line, each, case));
    }
    let named = line.strip_prefix(verdict).map(str::trim_start);
    named.is_some_and(|named| named.starts_with(case))
}

/// Held shared by each run of the cases at 12 moments, and alone by a case that starts many
/// commands at once. The cases spread their moments over one measured application, so a run keeps
/// them beside a steady load alone: beside a burst that begins behind its measure, each moment can
/// come ahead of the application's comparison, and an applier with no lock then passes case 6.
static MOMENTS: RwLock<()> = RwLock::new(());

/// Runs the cases against the dashboard's `apply` and `verify` at 12 moments and holds them to
/// the status, to each case's verdict in turn, to the line of counts, which for `ANY` is the one
/// that the verdicts printed give, and to the line that a failed case brings, which no other run
/// prints.
fn hold(dir: &TempDir, apply: &Path, verify: &Path, status: i32, verdicts: [&str; 8], last: &str) {
    let _steady = MOMENTS.read().unwrap_or_else(PoisonError::into_inner);
    let fresh = sh(&dir.write("fresh.sh", FRESH));
    let (ended, printed) = cases(dir, &fresh, &sh(apply), &sh(verify), "12");
    let lines: Vec<&str> = printed.lines().collect();
    let failed = verdicts.contains(&"FAILED");
    assert_eq!(lines.len(), 9 + usize::from(failed), "{printed}");
    for ((line, verdict), case) in lines.iter().zip(verdicts).zip(CASES) {
        assert!(
            reads(line, verdict, case),
            "expected {verdict:?} of {case:?} in\n{printed}"
        );
    }
    let count = |verdict: &str| lines[..8].iter().filter(|l| l.starts_with(verdict)).count();
    let [ok, failures, unjudged] = [OK, FAILED, NOT].map(count);
    let counts = format!("cases.sh: {ok} ok, {failures} failed, {unjudged} not judged");
    let last = if last == ANY { &counts } else { last };
    assert_eq!(lines[8], last, "{printed}");
    assert_eq!(lines.get(9), failed.then_some(&ASKS_MORE), "{printed}");
    assert_eq!(ended, status, "{printed}");
}

/// Rejects a script that fails a pair which holds the contract.
#[test]
fn the_shipped_example_passes_the_eight_cases() {
    hold(
        &TempDir::new(),
        &example("apply.sh"),
        &example("verify.sh"),
        0,
        ["ok"; 8],
        "cases.sh: 8 ok, 0 failed, 0 not judged",
    );
}

/// The shipped applier less the one line that takes its lock, which lets another applier's
/// comparison, store and change fall between its own.
fn unlocked(dir: &TempDir) -> PathBuf {
    let shipped = fs::read_to_string(example("apply.sh")).expect("read the applier");
    let unlocked: Vec<&str> = shipped.lines().filter(|line| *line != "flock 9").collect();
    assert_eq!(unlocked.len() + 1, shipped.lines().count());
    dir.write("apply.sh", &(unlocked.join("\n") + "\n"))
}

/// Rejects a script that passes an applier with no exclusion where eight commands run at once.
/// Case 6 is not asked of this applier: beside a load that begins behind the script's measure each
/// moment can come ahead of the applier's comparison, which then refuses the change as a right
/// applier's does. The first two pairs of `PAIRS`, whose lock and stored version stand in the
/// command's directory, hold case 6 at every load: its first moment waits no time, and so comes
/// ahead of their change whatever the measure was.
#[test]
fn an_applier_with_no_lock_fails_both_cases_of_eight_commands_at_once() {
    let dir = TempDir::new();
    let apply = unlocked(&dir);
    let verdicts = [OK, OK, OK, OK, OK, ANY, FAILED, FAILED];
    hold(&dir, &apply, &example("verify.sh"), 1, verdicts, ANY);
}

/// A verifier that runs the shipped one with its evidence at `$2.whole` and its status in
/// `$status`, and then the shell's words `then`.
fn then(dir: &TempDir, then: &str) -> PathBuf {
    let verify = sh(&example("verify.sh"));
    let wrapped = format!("status=0\n{verify} \"$1\" \"$2.whole\" || status=$?\n{then}\n");
    dir.write("verify.sh", &wrapped)
}

/// A verifier that runs the shipped one, hands its evidence through the shell's words `filter`
/// and ends at its status.
fn behind(dir: &TempDir, filter: &str) -> PathBuf {
    let through = format!("LC_ALL=C {filter} \"$2.whole\" >\"$2\"\nexit \"$status\"");
    then(dir, &through)
}

/// A verifier may state no finding (part 4), and behind one that never states the change absent
/// nothing shows that the refused application left it out. Rejects a script that reads `ok` there.
#[test]
fn a_case_whose_finding_the_verifier_leaves_out_is_not_judged() {
    let dir = TempDir::new();
    let verify = behind(&dir, "grep -vx -e '- found: absent'");
    let mut verdicts = ["ok"; 8];
    verdicts[1] = "not judged";
    let last = "cases.sh: 7 ok, 0 failed, 1 not judged";
    hold(&dir, &example("apply.sh"), &verify, 3, verdicts, last);
}

/// The worker checks a verifier's evidence whole (part 4), so one byte that is no UTF-8, here in
/// the revision's line, leaves the read with no finding too, and each case that looks at the target
/// has none. Rejects a script that reads an item from evidence which the worker takes as none.
#[test]
fn evidence_that_is_no_utf_8_to_its_end_states_no_item() {
    let dir = TempDir::new();
    let verify = behind(&dir, r"sed 's/^- revision: .*/- revision: r1\xff/'");
    let mut verdicts = ["not judged"; 8];
    verdicts[7] = "ok";
    let last = "cases.sh: 1 ok, 0 failed, 7 not judged";
    hold(&dir, &example("apply.sh"), &verify, 3, verdicts, last);
}

/// The worker takes a carriage return ahead of a line's end as part of that end. Rejects a script
/// that reads it into the item's value, and so finds no finding stated.
#[test]
fn evidence_whose_lines_end_in_a_carriage_return_reads_as_the_shipped_one() {
    let dir = TempDir::new();
    let verify = behind(&dir, r"sed 's/$/\r/'");
    let last = "cases.sh: 8 ok, 0 failed, 0 not judged";
    hold(&dir, &example("apply.sh"), &verify, 0, ["ok"; 8], last);
}

/// The three verdicts of a case's line, and a case that a pair is not held to.
const FAILED: &str = "FAILED";
const OK: &str = "ok";
const NOT: &str = "not judged";
const ANY: &str = "";

/// One pair of which one command is wrong: what is wrong with it; the texts of the shipped
/// applier that are replaced, each by the text beside it, none for the shipped applier; the
/// shell's words behind the shipped verifier's run, none for the shipped verifier; the count of
/// moments; and the verdicts of the eight cases.
type Pair<'a> = (
    &'a str,
    &'a [(&'a str, &'a str)],
    &'a str,
    &'a str,
    [&'a str; 8],
);

/// The words that leave an applier's evidence blank, in the place of the words that write it.
const BLANK: &str = r#">/dev/null; echo >"$evidence""#;
/// The verifier's words that hand its evidence on with no revision.
const BARE: &str = r#"grep -v -e '^- revision: ' "$2.whole" >"$2"; exit "$status""#;
/// The applier's words that drop the directory which stands for its exclusion.
const DROP: &str = r#"rmdir "$target/dashboard.held""#;

/// The wrong pairs, the three that rest on moments first. `BLANK`, `DROP` and `LONG`, 250
/// letters, stand in a row for those words. Each
/// wrong applier breaks one sentence of part 4 at every moment or through most of its run, and
/// none has a fault of a narrow window. A verdict is held where it does not rest on one moment's
/// place: cases 1 to 4 stop nothing and start no two commands at once; case 5 is held where every
/// later application fails it, or the exclusion is left through most of a run; case 6 where every
/// install fails it, or every moment ahead of the application's change; and cases 7 and 8 where
/// every run of their commands fails them.
#[rustfmt::skip]
const PAIRS: [Pair; 30] = [
    ("the lock and the stored version stand in the command's directory",
        &[(r#"exec 9>>"$target/"#, "exec 9>>\""), ("store_file=$target/", "store_file=$PWD/")], "", "12",
        [OK, FAILED, OK, OK, ANY, FAILED, ANY, ANY]),
    ("they stand in the command's directory, and the verifier states no revision",
        &[(r#"exec 9>>"$target/"#, "exec 9>>\""), ("store_file=$target/", "store_file=$PWD/")], BARE, "12",
        [NOT, FAILED, OK, OK, ANY, FAILED, ANY, ANY]),
    ("a killed applier leaves its exclusion, and the next applier ends on it",
        &[("flock 9\n", "mkdir \"$target/dashboard.held\" 2>/dev/null || exit 1\ntrap - EXIT\n"),
          (r#"trap 'rm -f -- "$staged"' EXIT"#, r#"trap 'rm -f -- "$staged"; DROP' EXIT"#),
          ("trap - EXIT", "trap 'DROP' EXIT")], "", "12",
        [OK, OK, OK, OK, FAILED, ANY, ANY, ANY]),
    ("a second application appends its line again, and the verifier states no revision",
        &[(r#"if [ "$held" -gt 0 ]; then"#, "if false; then")], BARE, "1",
        [FAILED, NOT, OK, OK, ANY, ANY, ANY, ANY]),
    ("an application reports its line and writes none",
        &[(r#"mv -fT -- "$staged" "$dashboard""#, r#"rm -f -- "$staged""#)], "", "1",
        [FAILED, OK, FAILED, FAILED, FAILED, ANY, FAILED, ANY]),
    ("an application that appended its line leaves its evidence blank",
        &[(r#""$line" >"$evidence""#, r#""$line" BLANK"#)], "", "1",
        [FAILED, OK, FAILED, FAILED, ANY, ANY, FAILED, FAILED]),
    ("an application that appended its line leaves evidence that is no UTF-8",
        &[(r#""$line" >"$evidence""#, r#""$line" >"$evidence"; printf '\377' >>"$evidence""#)], "", "1",
        [FAILED, OK, FAILED, FAILED, ANY, ANY, FAILED, FAILED]),
    ("an application that found its line leaves its evidence blank",
        &[(r#""$dashboard" "$id" >"$evidence""#, r#""$dashboard" "$id" BLANK"#)], "", "1",
        [FAILED, OK, OK, OK, ANY, ANY, ANY, ANY]),
    ("every application leaves its evidence blank",
        &[(r#""$line" >"$evidence""#, r#""$line" BLANK"#),
          (r#""$dashboard" "$id" >"$evidence""#, r#""$dashboard" "$id" BLANK"#)], "", "1",
        [FAILED, OK, FAILED, FAILED, FAILED, ANY, FAILED, FAILED]),
    ("an install leaves its evidence blank",
        &[(r#""$authority" "$id" >"$evidence""#, r#""$authority" "$id" BLANK"#)], "", "1",
        [OK, FAILED, FAILED, FAILED, ANY, FAILED, ANY, ANY]),
    ("a refusal stores the lower version",
        &[("exit 3", r#"printf '%s\n' "$authority" >"$store_file"; exit 3"#)], "", "1",
        [OK, FAILED, OK, OK, ANY, ANY, ANY, ANY]),
    ("a refusal appends an empty line to the target",
        &[("exit 3", r#"echo >>"$dashboard"; exit 3"#)], "", "1",
        [OK, FAILED, OK, OK, ANY, ANY, ANY, ANY]),
    ("a version one below the stored one is admitted",
        &[(r#"-lt "$stored" ]; then"#, r#"-lt "$((stored - 1))" ]; then"#)], "", "1",
        [OK, FAILED, FAILED, OK, ANY, ANY, ANY, FAILED]),
    ("the versions are compared as text",
        &[(r#"[ "$authority" -lt "$stored" ]"#, r#"expr "x$authority" \< "x$stored" >/dev/null"#)],
        "", "1", [OK, OK, FAILED, OK, ANY, ANY, ANY, ANY]),
    ("one stored version for all request ids",
        &[("/$id.authority", "/all.authority")], "", "1",
        [OK, OK, OK, FAILED, ANY, ANY, ANY, ANY]),
    ("a read that passes states no finding",
        &[], r#"grep -vx -e '- found: present' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, OK, NOT, NOT, NOT, ANY, NOT, ANY]),
    ("a revision of blanks",
        &[], r#"sed 's/^- revision: .*/- revision:  /' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("a revision of U+00A0 alone",
        &[], r#"sed 's/^- revision: .*/- revision: \xc2\xa0/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("a revision of U+2003 alone",
        &[], r#"sed 's/^- revision: .*/- revision: \xe2\x80\x83/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("a revision of U+3000 alone",
        &[], r#"sed 's/^- revision: .*/- revision: \xe3\x80\x80/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("a refusal appends an empty line to the target, and each revision ends in U+00A0",
        &[("exit 3", r#"echo >>"$dashboard"; exit 3"#)],
        r#"sed 's/^- revision: .*/&\xc2\xa0/' "$2.whole" >"$2"; exit "$status""#, "1",
        [OK, FAILED, OK, OK, ANY, ANY, ANY, ANY]),
    ("a revision's line above 256 bytes",
        &[], r#"sed 's/^- revision: .*/&LONG/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("a finding behind a first line of its name above 256 bytes",
        &[], r#"sed 's/^- found: .*/- found: LONG\n&/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, NOT, NOT, NOT, ANY, NOT, ANY]),
    ("a finding behind which the evidence ends in a carriage return and no line feed",
        &[], r#"{ head -c -1 "$2.whole"; printf '\r'; } >"$2"; exit "$status""#, "1",
        [NOT, NOT, NOT, NOT, NOT, ANY, NOT, ANY]),
    ("a finding with a NUL byte behind it",
        &[], r#"sed 's/^- found: .*/&\x00/' "$2.whole" >"$2"; exit "$status""#, "1",
        [NOT, NOT, NOT, NOT, NOT, ANY, NOT, ANY]),
    ("no revision, and a finding on a last line with no end",
        &[], r#"grep -v -e '^- revision: ' "$2.whole" | head -c -1 >"$2"; exit "$status""#, "1",
        [NOT, NOT, OK, OK, ANY, NOT, ANY, ANY]),
    ("evidence that is a link",
        &[], r#"ln -s "$2.whole" "$2"; exit "$status""#, "1",
        [NOT, NOT, NOT, NOT, NOT, NOT, NOT, ANY]),
    ("a verifier that ends at status 1 whatever it read",
        &[], r#"cat "$2.whole" >"$2"; exit 1"#, "1",
        [FAILED, OK, FAILED, FAILED, FAILED, ANY, FAILED, ANY]),
    ("a verifier that ends at status 0 whatever it read",
        &[], r#"cat "$2.whole" >"$2"; exit 0"#, "1",
        [OK, FAILED, OK, OK, ANY, ANY, ANY, ANY]),
    ("a verifier that ends at status 137, as one stopped at its limit",
        &[], r#"cat "$2.whole" >"$2"; exit 137"#, "1",
        [FAILED, FAILED, FAILED, FAILED, FAILED, FAILED, FAILED, ANY]),
];

/// Each case names the pair that breaks its sentence, and reads a verifier's evidence and status
/// as the worker does: an item of white space alone, Unicode's as well, of a line above 256 bytes,
/// behind such a first line or in a link states nothing, nor does a finding with a NUL byte or a
/// carriage return that no line feed follows, where a last line with no end states its item;
/// `present` counts on a read that passes alone and `absent` on one that fails; a read that passes
/// with no finding leaves its case not judged; and a case that failed reads `FAILED` also where it
/// lacks an item. Rejects a script of which one case asks less than
/// its sentence: a status or evidence that is not asked, a change or a revision that is not
/// compared, versions that text orders as numbers do, commands of one directory alone. The three
/// pairs that rest on moments run beside each other alone, and then the others at once.
#[test]
fn each_case_names_the_pair_that_breaks_its_sentence() {
    let _alone = MOMENTS.write().unwrap_or_else(PoisonError::into_inner);
    let shipped = fs::read_to_string(example("apply.sh")).expect("read the applier");
    let (at_moments, at_once) = PAIRS.split_at(3);
    for pairs in [at_moments, at_once] {
        std::thread::scope(|scope| {
            for pair in pairs {
                scope.spawn(|| shows(&shipped, *pair));
            }
        });
    }
}

/// Runs the cases against one wrong pair and holds them to its verdicts and to the status that
/// the verdicts give.
fn shows(shipped: &str, (what, changes, words, trials, verdicts): Pair) {
    let mut applier = shipped.to_owned();
    for (from, to) in changes {
        assert!(applier.contains(from), "{what}: no {from:?} in the applier");
        let to = to.replace("BLANK", BLANK).replace("DROP", DROP);
        applier = applier.replace(from, &to);
    }
    let dir = TempDir::new();
    let apply = dir.write("apply.sh", &applier);
    let verify = match words {
        "" => example("verify.sh"),
        words => then(&dir, &words.replace("LONG", &"x".repeat(250))),
    };
    let fresh = sh(&dir.write("fresh.sh", FRESH));
    let (ended, printed) = cases(&dir, &fresh, &sh(&apply), &sh(&verify), trials);
    let lines: Vec<&str> = printed.lines().collect();
    assert!(lines.len() >= 9, "{what}:\n{printed}");
    for ((line, verdict), case) in lines.iter().zip(verdicts).zip(CASES) {
        assert!(
            verdict == ANY || reads(line, verdict, case),
            "{what}: expected {verdict:?} of {case:?} in\n{printed}"
        );
    }
    let status = if verdicts.contains(&FAILED) { 1 } else { 3 };
    assert_eq!(ended, status, "{what}:\n{printed}");
}

/// The words of the script's function `name`, as they stand there.
fn function(name: &str) -> String {
    let script = tree().join("docs/contract/v0/fence/cases.sh");
    let script = fs::read_to_string(script).expect("read the script");
    let begins = format!("\n{name}() {{\n");
    let (_, body) = script.split_once(&begins).expect("the function");
    let (body, _) = body.split_once("\n}\n").expect("its end");
    format!("{begins}{body}\n}}\n")
}

/// The revision that the script's `look` takes from each evidence under `locale`, empty where it
/// takes none. Its functions run as they stand there, and the evidence stands in a command's place.
fn revisions(locale: &str, evidence: &[String]) -> Vec<String> {
    let dir = TempDir::new();
    let files = evidence.iter().enumerate();
    let files = files.map(|(at, text)| dir.write(&format!("{at}.md"), text));
    let functions = ["written", "item", "look"].map(function).concat();
    let words = format!(
        "set -uf\nVERIFY=: ins=: last=: bad=''\ninstruct() {{ :; }}\nstart() {{ :; }}\n\
         finish() {{ status=0; }}\n{functions}\
         for ev in \"$@\"; do look id change; printf '%s\\000' \"$revision\"; done\n"
    );
    let ran = Command::new("sh")
        .args(["-c", &words, "sh"])
        .args(files)
        .env("LC_ALL", locale)
        .output()
        .expect("run the functions");
    assert!(ran.status.success(), "{ran:?}");
    let read = String::from_utf8(ran.stdout).expect("the revisions are text");
    let read: Vec<String> = read.split_terminator('\0').map(str::to_owned).collect();
    assert_eq!(read.len(), evidence.len());
    read
}

/// The worker takes a revision as stated where `str::trim` leaves something of it, so each
/// character that `char::is_whitespace` takes states none, alone or among the others, and counts
/// beside a letter, and each neighbor of one that is no white space counts alone. A line feed ends
/// the line, so it stands in no value. Rejects a script that knows white space by the shell and
/// its locale, and one that takes a byte of such a character, or a range about it, as blank.
#[test]
fn a_revision_of_unicode_white_space_alone_is_none_under_each_locale() {
    let blanks: Vec<char> = ('\0'..=char::MAX)
        .filter(|each| each.is_whitespace() && *each != '\n')
        .collect();
    let stated = |value: String| (value.clone(), value);
    let mut values = vec![(blanks.iter().collect(), String::new())];
    for blank in &blanks {
        values.push((blank.to_string(), String::new()));
        values.push(stated(format!("{blank}r{blank}")));
        let code = u32::from(*blank);
        for near in [code - 1, code + 1].map(char::from_u32) {
            let near = near.expect("a neighbor");
            if !near.is_whitespace() {
                values.push(stated(near.to_string()));
            }
        }
    }
    // The carriage return ahead of the line feed is the line's end, and one more is the value's.
    let evidence = |(value, _): &(String, String)| format!("- revision: {value}\r\n");
    let evidence: Vec<String> = values.iter().map(evidence).collect();
    for locale in ["C", "C.UTF-8"] {
        for ((value, stated), read) in values.iter().zip(revisions(locale, &evidence)) {
            assert_eq!(&read, stated, "of the revision {value:?} under {locale}");
        }
    }
}

/// The worker keeps a line of at most 256 bytes and counts its end among them, so a last line with
/// no end may hold 256 bytes of item, and one that a line feed ends 255. What each line states:
///
/// | Bytes of the item, its name among them | No end | A line feed | A carriage return and a line feed |
/// |---|---|---|---|
/// | 254 | the value | the value | the value |
/// | 255 | the value | the value | nothing |
/// | 256 | the value | nothing | nothing |
/// | 257 | nothing | nothing | nothing |
///
/// Rejects a script that holds each line to one count of bytes without its end.
#[test]
fn an_items_line_is_held_to_256_bytes_with_its_end() {
    let states = [
        (254, [true, true, true]),
        (255, [true, true, false]),
        (256, [true, false, false]),
        (257, [false, false, false]),
    ];
    let mut lines = Vec::new();
    for (bytes, stated) in states {
        let value = "r".repeat(bytes - "- revision: ".len());
        for (end, stated) in ["", "\n", "\r\n"].into_iter().zip(stated) {
            let read = if stated { value.clone() } else { String::new() };
            lines.push((bytes, end, format!("- revision: {value}{end}"), read));
        }
    }
    let evidence: Vec<String> = lines.iter().map(|line| line.2.clone()).collect();
    for ((bytes, end, _, stated), read) in lines.iter().zip(revisions("C", &evidence)) {
        assert_eq!(&read, stated, "of {bytes} bytes and the end {end:?}");
    }
}

/// A target's path of two lines would hand the applier the first line as its target. Rejects a
/// script that runs a command there.
#[test]
fn a_temporary_directory_of_two_lines_ends_the_cases_ahead_of_the_first() {
    let dir = TempDir::new();
    let two_lines = dir.path().join("a\nb");
    fs::create_dir(&two_lines).expect("make the directory");
    let touch = format!("touch {}", dir.path().join("ran").display());
    let mut script = script(&touch, &touch, &touch, "1");
    let output = script.env("TMPDIR", &two_lines).output().expect("run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(!dir.path().join("ran").exists(), "{output:?}");
    let left = fs::read_dir(&two_lines).expect("list it").count();
    assert_eq!(left, 0);
}

/// Where the list of mounts names the cases' directory, as where FRESH mounted a file system at
/// its target, the cases leave it and name it. A stand-in of `grep` gives that word. Rejects a
/// cleanup that removes the directory across the mount, with the files of that file system.
#[test]
fn a_directory_that_holds_a_mount_is_left_and_named() {
    let dir = TempDir::new();
    let bin = dir.programs("bin");
    let grep = "#!/bin/sh\n[ \"$3\" = /proc/self/mountinfo ]\n";
    fs::write(bin.join("grep"), grep).expect("write the stand-in");
    fs::set_permissions(bin.join("grep"), fs::Permissions::from_mode(0o755)).expect("its mode");
    let path = std::env::var("PATH").expect("a PATH");
    let fresh = dir.write("fresh.sh", "mkdir \"$1\"\n: >\"$1/kept\"\nexit 1\n");
    let output = script(&sh(&fresh), "true", "true", "1")
        .env("PATH", format!("{}:{path}", bin.display()))
        .env("TMPDIR", dir.path())
        .output()
        .expect("run the cases");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    let left = said.lines().find_map(|line| {
        let named = line.strip_prefix("cases.sh: ")?;
        named.split_once(" is left, since a file system is mounted there")
    });
    let (left, _) = left.unwrap_or_else(|| panic!("no directory is named: {said}"));
    assert!(Path::new(left).join("1-target/kept").exists(), "{said}");
}

/// Each instruction that the cases hand a command is, byte for byte, the one that the worker
/// renders for the same request, whose values are read from the instruction's own list. Rejects a
/// script whose text stayed behind a change of the worker's.
#[test]
fn the_cases_hand_over_the_workers_instructions() {
    let dir = TempDir::new();
    let kept = dir.path().join("kept");
    fs::create_dir(&kept).expect("make the directory of copies");
    let copy = format!(
        "cp -- \"$1\" \"{}/$(basename \"${{1%/*}}\")\"\n",
        kept.display()
    );
    let copy = sh(&dir.write("copy.sh", &copy));
    cases(&dir, "mkdir", &copy, &copy, "1");

    let shipped = fs::read_to_string(example("request.json")).expect("read the request");
    let mut request: Value = serde_json::from_str(&shipped).expect("the request is JSON");
    let mut kinds = [0; 3];
    for entry in fs::read_dir(&kept).expect("list the copies") {
        let handed = fs::read_to_string(entry.expect("a copy").path()).expect("read a copy");
        let item = |name: &str| {
            let prefix = format!("- {name}: ");
            handed.lines().find_map(|line| line.strip_prefix(&prefix))
        };
        request["id"] = json!(item("request").expect("a request"));
        request["target"] = json!(item("target").expect("a target"));
        if let Some(change) = item("change") {
            request["change"] = json!(change);
        }
        let read = Request::read(&dir.write("request.json", &request.to_string()));
        let read = read.expect("the request reads");
        let version = item("authority").map(|version| version.parse().expect("a whole number"));
        let (kind, rendered) = match (item("change"), version) {
            (Some(_), Some(version)) => (0, applier_instruction(&read, version)),
            (None, Some(version)) => (1, install_instruction(&read, version)),
            (_, None) => (2, verifier_instruction(&read)),
        };
        assert_eq!(handed, rendered);
        kinds[kind] += 1;
    }
    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}

/// The first of the programs named `name` that the PATH holds.
fn program(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").expect("a PATH");
    let found = std::env::split_paths(&path).find_map(|dir| {
        let file = dir.join(name);
        file.is_file().then_some(file)
    });
    found.unwrap_or_else(|| panic!("the PATH holds no {name}"))
}

/// Where the cases cannot run they say why in one line, end at status 2 and start no command: a
/// variable that names no command, a count of moments outside 1 to 9999, and a PATH that holds no
/// `setsid` or no `timeout`, without which a right pair would read `FAILED`. Rejects a script that
/// runs a case there.
#[test]
fn cases_that_cannot_run_end_at_status_2_with_their_reason_and_start_no_command() {
    let dir = TempDir::new();
    let touch = format!("touch {}", dir.path().join("ran").display());
    let ends = |name: &str, value: &str, reason: &str| {
        let mut script = script(&touch, &touch, &touch, "1");
        script.env(name, value).env("TMPDIR", dir.path());
        let output = script.output().expect("run");
        assert_eq!(output.status.code(), Some(2), "{reason}: {output:?}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(said, format!("cases.sh: {reason}\n"));
        assert!(output.stdout.is_empty(), "{reason}: {output:?}");
        let left = fs::read_dir(dir.path()).expect("list it").count();
        assert_eq!(left, 0, "{reason}: a command ran or a directory is left");
    };
    ends("APPLY", "", "FRESH, APPLY and VERIFY each name a command");
    for trials in ["0", "x1", "10000"] {
        let reason = format!("TRIALS is a whole number from 1 to 9999, and not {trials}");
        ends("TRIALS", trials, &reason);
    }
    let needed = [
        "sh", "cat", "date", "grep", "iconv", "mkdir", "mktemp", "rm", "sed", "setsid", "sleep",
        "timeout",
    ];
    for absent in ["setsid", "timeout"] {
        let bin = dir.programs(absent);
        for name in needed.iter().filter(|name| **name != absent) {
            symlink(program(name), bin.join(name)).expect("link a program");
        }
        let reason = format!("the cases need the program {absent}, and the PATH names none");
        ends("PATH", bin.to_str().expect("a path of text"), &reason);
    }
}

/// A command of the cases gets each word of its text whole, with no pattern expanded, no
/// variable of the engine and a temporary directory inside the cases' own, and what it leaves
/// running in its group is killed at its end, as the worker kills it. Each command here notes
/// what it got and leaves a process that would lay a file a second later. Rejects a script that
/// starts a command another way than the worker does.
#[test]
fn a_command_gets_what_the_worker_gives_it_and_leaves_no_process() {
    let alone = MOMENTS.write().unwrap_or_else(PoisonError::into_inner);
    let dir = TempDir::new();
    let (notes, late) = (dir.path().join("notes"), dir.path().join("late"));
    let note = format!(
        "printf '%s %s %s\\n' \"$1\" \"${{TEMPORAL_ADDRESS-}}${{TEMPORAL_NAMESPACE-}}\" \"$TMPDIR\" \
         >>{}\n(sleep 1; : >{}) &\nexit 1\n",
        notes.display(),
        late.display()
    );
    let note = sh(&dir.write("note.sh", &note)) + " *";
    let fresh = sh(&dir.write("fresh.sh", FRESH));
    let output = script(&fresh, &note, &note, "1")
        .env("TMPDIR", dir.path())
        .env("TEMPORAL_ADDRESS", "address")
        .env("TEMPORAL_NAMESPACE", "namespace")
        .stderr(Stdio::null())
        .output()
        .expect("run the cases");
    drop(alone);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!late.exists(), "a process outlived its command's end");
    let notes = fs::read_to_string(notes).expect("read the notes");
    assert!(notes.lines().count() > 8, "{notes}");
    let own = format!("{}/fence-cases.", dir.path().display());
    for line in notes.lines() {
        let got = line
            .strip_prefix("*  ")
            .and_then(|rest| rest.strip_prefix(&own));
        assert!(got.is_some_and(|rest| rest.ends_with("/tmp")), "{line}");
    }
}

/// Ended by a TERM while an applier runs, the cases end at 128 and the signal's number, kill the
/// applier and remove their directory. Rejects a script that a signal ends with a command or a
/// directory left.
#[test]
fn a_term_ends_the_cases_at_143_with_no_command_and_no_directory_left() {
    let dir = TempDir::new();
    let running = dir.path().join("running");
    let slow = format!(
        "echo $$ >{0}.new\nmv {0}.new {0}\nsleep 60\n",
        running.display()
    );
    let slow = sh(&dir.write("slow.sh", &slow));
    let fresh = sh(&dir.write("fresh.sh", FRESH));
    let mut script = script(&fresh, &slow, &slow, "1");
    script.env("TMPDIR", dir.path()).stdout(Stdio::null());
    let mut cases = script
        .stderr(Stdio::null())
        .spawn()
        .expect("start the cases");
    let within = |what: &str, done: &dyn Fn() -> bool| {
        let begun = Instant::now();
        while !done() {
            assert!(begun.elapsed() < Duration::from_secs(30), "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    within("no applier started", &|| running.exists());
    let applier = fs::read_to_string(&running).expect("read the applier's number");
    kill_process(Pid::from_child(&cases), Signal::TERM).expect("signal the cases");
    let status = cases.wait().expect("wait for the cases");
    assert_eq!(status.code(), Some(143));
    // A killed applier stands as a zombie until its new parent has waited for it.
    within("the applier still runs", &|| {
        stat_of(applier.trim()).is_none_or(|fields| fields.starts_with('Z'))
    });
    let left = fs::read_dir(dir.path()).expect("list it");
    let left = left.filter_map(|entry| entry.expect("an entry").file_name().into_string().ok());
    let left: Vec<String> = left
        .filter(|name| name.starts_with("fence-cases."))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// The shell reads a command's end as soon as it ends, and the kernel can then give the command's
/// number to another process. The script's `signal`, and `finish`, which signals at a command's
/// end, are run as they stand there over a process of this test's, alone and as the leader of a
/// group: named by its number with another start than its own, or with none, it runs on, and with
/// its own start it is killed. Rejects a script that signals whatever process has the number.
#[test]
fn a_number_that_another_process_took_gets_no_signal() {
    let functions = ["born", "signal", "finish"].map(function).concat();
    let ends = |command: &str| {
        let words = format!(
            "set -uf\nroot='' running=' {command} '\n{functions}\
             signal KILL '{command}'\nfinish '{command}:1'\n"
        );
        let ran = Command::new("sh").args(["-c", &words]).output();
        let ran = ran.expect("run the functions");
        assert!(ran.stderr.is_empty(), "{ran:?}");
    };
    for leads in [false, true] {
        let mut sleep = Command::new("sleep");
        sleep.arg("30");
        if leads {
            sleep.process_group(0);
        }
        let mut sleep = sleep.spawn().expect("start a process");
        let pid = Pid::from_child(&sleep);
        let (number, start) = (pid.as_raw_nonzero(), start_of(pid).expect("its start"));
        for another in [format!("{number}.{start}0"), format!("{number}.")] {
            ends(&another);
            // A signal sent has ended the process well inside this time.
            std::thread::sleep(Duration::from_millis(100));
            let ended = sleep.try_wait().expect("look at the process");
            assert_eq!(ended, None, "signaled as the command {another:?}");
        }
        ends(&format!("{number}.{start}"));
        let ended = sleep.wait().expect("wait for the process");
        assert_eq!(ended.signal(), Some(Signal::KILL.as_raw()), "{ended:?}");
    }
}
