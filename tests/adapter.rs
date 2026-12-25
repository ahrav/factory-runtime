//! The workshop adapter, `adapter/workshop.sh`, on made-up factories. The plain cases hand it a
//! stand-in for the runtime, a script that records each call, and run it under `sh` and under each
//! shell of another family that stands on the `PATH`; the two cases marked `#[ignore]` hand it the
//! build under test, on the stack that `./check.sh` starts. Each expectation is written by hand
//! from the contract of the release `v0.2.1`, `docs/contract/v0.md` at that tag, and from the
//! statuses that the script's head states.

mod common;
mod support;

use common::{example, tree, TempDir};
use factory_runtime::update::Request;
use rustix::process::{kill_process_group, Pid, Signal};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The shells the plain cases run under, each with the arguments that make it read `sh`'s language.
const SHELLS: [(&str, &[&str]); 4] = [
    ("sh", &[]),
    ("dash", &[]),
    ("ksh", &[]),
    ("zsh", &["--emulate", "sh"]),
];
const ID: &str = "report-7";
const CHANGE: &str = "Show the count of builds that passed this week";
/// The answer line of the owner's instruction, and the call that brings it.
const LINE: &str = "factory-runtime answer --request report-7 --as ada --authority 1\n";
const CALL: &str = "answer --request report-7 --as ada --authority 1\n";

/// A made-up factory in a directory of its own, the shell its case runs the adapter under, and the
/// text of the adapter it runs. Its table holds a second duty whose name is the same number as the
/// first's, and a column that no profile names.
struct Shop {
    dir: TempDir,
    shell: (&'static str, &'static [&'static str]),
}

/// How one run of the adapter ended: its status, its standard output and its standard error.
type End = (i32, String, String);

/// The `PATH` of the cases' own run.
fn search_path() -> String {
    std::env::var("PATH").expect("a PATH of UTF-8 text stands")
}

/// Runs the case on a fresh factory under each shell that stands.
fn under_each_shell(case: impl Fn(&Shop)) {
    let dirs = search_path();
    let stands = |name: &str| std::env::split_paths(&dirs).any(|dir| dir.join(name).is_file());
    // The first shell has to stand, so that no case passes with nothing run.
    let runs = |name: &str| name == SHELLS[0].0 || stands(name);
    for shell in SHELLS.into_iter().filter(|(name, _)| runs(name)) {
        println!("under {}", shell.0);
        case(&Shop::new(shell));
    }
}

impl Shop {
    fn new(shell: (&'static str, &'static [&'static str])) -> Shop {
        let dir = TempDir::new();
        let shop = Shop { dir, shell };
        for place in ["places/ada", "places/lin"] {
            fs::create_dir_all(shop.path(place)).expect("make a place");
        }
        shop.write(
            "duties.tsv",
            &format!(
                "check\towed\tholder\tnext\toutcome\n\
                 look\t1e1\tdeputy\treporter\tAnother change\n\
                 read\t10\treporter\tdeputy\t{CHANGE}\n"
            ),
        );
        shop.write(
            "holders.tsv",
            "holder\trole\nlin\tdeputy\nada\treporter\nkai\tlead\n",
        );
        shop.stand_in("");
        shop
    }

    /// A path of the factory, resolved as the adapter prints it.
    fn path(&self, name: &str) -> PathBuf {
        let root = fs::canonicalize(self.dir.path()).expect("the directory resolves");
        root.join(name)
    }

    fn write(&self, name: &str, text: &str) {
        self.dir.write(name, text);
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// Lays a stand-in for the pinned release that records its words and then runs `behavior`, and
    /// the profile that names it.
    fn stand_in(&self, behavior: &str) {
        self.stand_in_named("echo 'factory-runtime 0.2.1'", behavior);
    }

    /// The same, whose answer to `--version` is what `word` does. The question is recorded in a file
    /// of its own, so that the calls hold acts alone.
    fn stand_in_named(&self, word: &str, behavior: &str) {
        let calls = self.path("calls");
        let record = format!("printf '%s\\n' \"$*\" >>'{}'", calls.display());
        let asked = self.path("asked").display().to_string();
        let named = format!("[ \"$*\" != --version ] || {{ echo >>'{asked}'; {word}; exit; }}");
        self.program("runtime", &format!("{named}\n{record}\n{behavior}"));
        self.profile(|_| {});
    }

    /// Lays a program of the shell. A process of its own writes it, so that no case that starts a
    /// process meanwhile holds it open for a write when the adapter runs it.
    fn program(&self, name: &str, body: &str) {
        let laid = Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$1\" >\"$0\" && chmod +x \"$0\"",
            ])
            .args([self.path(name).as_os_str(), body.as_ref()])
            .status();
        assert!(laid.expect("sh runs").success());
    }

    /// Runs the adapter with `body` in the place of the program `tool`, whose own `PATH` is the
    /// cases'.
    fn run_with(&self, tool: &str, body: &str, words: &[&str]) -> End {
        let real = search_path();
        fs::create_dir_all(self.path("tools")).expect("make a directory");
        self.program(&format!("tools/{tool}"), &format!("PATH='{real}'\n{body}"));
        let path = format!("{}:{real}", self.path("tools").display());
        self.run_on(&path, &tree().join("adapter/workshop.sh"), words)
    }

    /// Writes the factory's profile for the runtime that stands, with `edit` made to it.
    fn profile(&self, edit: impl Fn(&mut Value)) {
        let mut profile = json!({
            "profile": 0,
            "runtime": {
                "binary": "runtime", "release": "v0.2.1", "sha256": sum(&self.path("runtime"))
            },
            "table": {
                "file": "duties.tsv", "responsibility": "owed", "role": "holder",
                "successor": "next", "change": "outcome"
            },
            "holders": {"file": "holders.tsv", "role": "role", "holder": "holder"},
            "scope": "reports",
            "target": "board",
            "duty_deadline_seconds": 20,
            "deadline_seconds": 120,
            "places": "places",
            "work": "work"
        });
        edit(&mut profile);
        self.write("profile.json", &profile.to_string());
    }

    /// Runs the adapter with `words`, a run that has not ended at 20 seconds ending at 124.
    fn run(&self, words: &[&str]) -> End {
        self.run_text(&tree().join("adapter/workshop.sh"), words)
    }

    fn run_text(&self, adapter: &Path, words: &[&str]) -> End {
        self.run_on(&search_path(), adapter, words)
    }

    /// Runs the text `adapter` with `path` as its `PATH`.
    fn run_on(&self, path: &str, adapter: &Path, words: &[&str]) -> End {
        let output = Command::new("timeout")
            .args(["-k", "1", "20", self.shell.0])
            .args(self.shell.1)
            .arg(adapter)
            .args(words)
            .current_dir(self.path(""))
            .env_clear()
            .env("PATH", path)
            .output()
            .expect("timeout runs");
        let text = |bytes| String::from_utf8(bytes).expect("the adapter prints UTF-8");
        let status = output.status.code().expect("the adapter ends by no signal");
        (status, text(output.stdout), text(output.stderr))
    }

    /// The words that run the adapter under the case's shell, for a text of the shell.
    fn command(&self) -> String {
        let adapter = tree().join("adapter/workshop.sh");
        format!(
            "{} {} '{}'",
            self.shell.0,
            self.shell.1.join(" "),
            adapter.display()
        )
    }

    fn start(&self) -> End {
        self.run(&["start", "profile.json", "10", ID])
    }

    fn deliver(&self) -> End {
        self.run(&["deliver", "profile.json", ID])
    }

    fn bring(&self) -> End {
        self.run(&["bring", "profile.json", ID])
    }

    /// The calls that the stand-in recorded so far, which are then forgotten.
    fn calls(&self) -> String {
        let calls = standing(fs::read_to_string(self.path("calls"))).unwrap_or_default();
        standing(fs::remove_file(self.path("calls")));
        calls
    }

    /// Starts the update and lays the owner's instruction, as the runtime does.
    fn started(&self) {
        assert_eq!(self.start().0, 0);
        self.calls();
        self.lay("ada", 1);
    }

    /// Lays the instruction of `name` under version `n` where part 4 of the contract has it.
    fn lay(&self, name: &str, n: u8) {
        let laid = format!("work/{ID}/run/assignments/{name}");
        fs::create_dir_all(self.path(&laid)).expect("make the assignment's directory");
        self.write(&format!("{laid}/{ID}.md"), &instruction(name, n));
    }

    /// The entries of a directory of the factory in order, none where it does not stand.
    fn names(&self, dir: &str) -> Vec<String> {
        let entries = standing(fs::read_dir(self.path(dir))).into_iter().flatten();
        let mut names: Vec<String> = entries
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.into_string().expect("a UTF-8 name"))
            .collect();
        names.sort();
        names
    }

    /// The receipts of the update's deliveries, or of the answers brought.
    fn receipts(&self, kind: &str) -> Vec<String> {
        self.names(&format!("work/{ID}/{kind}"))
    }
}

/// The instruction of part 4 of the contract, for the shop's request, with two of the paragraphs
/// behind the answer's command left out.
fn instruction(name: &str, n: u8) -> String {
    format!(
        "# Assignment\n\n\
         You own the update of request {ID}. With your answer you take the duty; the application of \
         the change and its verification follow your answer.\n\n\
         - request: {ID}\n- target: /factory/board\n- change: {CHANGE}\n- authority: {n}\n\
         - result: /factory/work/{ID}/run/result.json\n\
         - answer by: 2026-12-20T09:14:20.250Z, behind which the duty goes to lin\n\
         - the update ends: 2026-12-20T09:16:00.250Z\n\n\
         Where you come to this file late, read the update's record first, ahead of the answer:\n\n    \
         factory-runtime record --request {ID} --out -\n\n\
         It says who holds the duty (`holder`), under which version (`authority_version`), and what \
         the update waits for (`open`). Where it names another holder, nothing is asked of you.\n\n\
         The answer:\n\n    \
         factory-runtime answer --request {ID} --as {name} --authority {n}\n\n\
         This file is the runtime's: leave its bytes as laid and keep notes elsewhere. Where the \
         duty comes back to you with an answer due, its instruction stands at this path under \
         another `- authority: `; answer with the command of the file as it then stands.\n"
    )
}

/// The notice of part 4 of the contract that the owner's duty moved to version 2, for the shop's
/// request.
const NOTICE: &str = "# Assignment moved on\n\n\
    The duty on the update of request report-7 moved on from ada, so nothing is asked of you here \
    and this file holds no command that answers.\n\n\
    - request: report-7\n- moved to version: 2\n\
    - result: /factory/work/report-7/run/result.json\n\
    - the update ends: 2026-12-20T09:16:00.250Z\n\n\
    The record says who holds the duty now, under which version, and what the update waits \
    for:\n\n    factory-runtime record --request report-7 --out -\n\n\
    The command needs `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` of the installation whose worker \
    laid this file. This file is the runtime's: leave its bytes as laid and keep notes elsewhere. \
    Where an instruction is laid for ada again, it takes this file's place.\n";

/// What a look at a path found, or nothing where nothing stands; another error fails the case.
fn standing<T>(look: std::io::Result<T>) -> Option<T> {
    match look {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        look => Some(look.expect("the look fails by absence alone")),
    }
}

/// The sha256 of a file, as `sha256sum` prints it.
fn sum(file: &Path) -> String {
    let output = Command::new("sha256sum").arg(file).output();
    let text = String::from_utf8(output.expect("sha256sum runs").stdout).expect("a sum");
    text.split(' ').next().expect("a sum").to_owned()
}

/// Holds a run to `status`, to nothing on its standard output, and to one line of the adapter's
/// own on its standard error that holds each of `words`.
fn refused(end: &End, status: i32, words: &[&str]) {
    let (ended, output, errors) = end;
    assert_eq!((*ended, output.as_str()), (status, ""), "{errors}");
    assert_eq!(errors.matches('\n').count(), 1, "{errors}");
    assert!(errors.starts_with("workshop.sh: "), "{errors}");
    for word in words {
        assert!(errors.contains(word), "{word}: {errors}");
    }
}

/// The request holds the duty's own line of the table, the holders that the holders' file gives its
/// two roles, and the pair of deadlines that the profile gives this duty by its name. Rejects a
/// cell of another column or line, a compare of cells as numbers, under which the table holds two
/// lines of the duty, and the pair of every duty.
#[test]
fn start_writes_the_request_of_the_dutys_own_line() {
    under_each_shell(|shop| {
        shop.profile(|profile| {
            let own = json!({"duty_deadline_seconds": 30, "deadline_seconds": 90});
            profile["deadlines"] = json!({"10": own});
        });
        // A link of the factory's own, which the request names as the profile does.
        symlink("wall", shop.path("board")).expect("lay a link");
        assert_eq!(shop.start(), (0, String::new(), String::new()));
        let file = shop.path("work/report-7/request.json");
        // The file's own text: the reader resolves the result's path.
        let text: Value =
            serde_json::from_str(&shop.read("work/report-7/request.json")).expect("JSON");
        assert_eq!(text["result"], "run/result.json");
        let request = Request::read(&file).expect("the runtime's reader takes the request");
        assert_eq!(request.id(), "report-7");
        assert_eq!(request.scope(), "reports");
        assert_eq!(request.responsibility(), "10");
        assert_eq!(request.target(), shop.path("board"));
        assert_eq!(request.change(), CHANGE);
        let pair = request.pair().expect("the request names its pair");
        assert_eq!(
            (pair.owner.as_str(), pair.successor.as_str()),
            ("ada", "lin")
        );
        assert_eq!(request.duty_deadline_seconds(), 30);
        assert_eq!(request.deadline_seconds(), 90);
        assert_eq!(request.result(), shop.path("work/report-7/run/result.json"));
        assert_eq!(shop.calls(), format!("request {}\n", file.display()));
        assert_eq!(shop.names("work/report-7"), ["request.json"]);
        // The first duty has no pair of its own there, and takes the profile's two figures.
        assert_eq!(shop.run(&["start", "profile.json", "1e1", "look-1"]).0, 0);
        let request = Request::read(&shop.path("work/look-1/request.json")).expect("it reads");
        assert_eq!(request.duty_deadline_seconds(), 20);
        assert_eq!(request.deadline_seconds(), 120);
    });
}

/// Under another release and under another sum each command ends ahead of every act, with an update
/// under way whose instruction waits for its delivery and whose answer waits to be brought, also
/// where the profile holds another field that is refused; a release of two lines is no release.
/// Rejects a pin that `start` alone checks, a release that is compared by its first letters alone,
/// and a profile's form that is held ahead of its release or of its binary's sum.
#[test]
fn no_command_acts_on_a_runtime_that_is_not_the_pins() {
    under_each_shell(|shop| {
        assert_eq!(
            shop.run(&["version"]),
            (
                0,
                "workshop.sh: version 0.2.1, pinned to the release v0.2.1 with its contract's \
                 version 0\n"
                    .to_owned(),
                String::new()
            )
        );
        let stated = "1".repeat(64);
        let held = sum(&shop.path("runtime"));
        let faults: [(&str, &str, [&str; 2]); 4] = [
            ("release", "v0.2.0", ["v0.2.0", "v0.2.1"]),
            ("release", "v0.2.11", ["v0.2.11", "to v0.2.1\n"]),
            ("sha256", &stated, [&stated, &held]),
            ("release", "v0.2.1\n", ["`runtime.release`", "no text"]),
        ];
        for (field, value, words) in faults {
            // Also a profile that holds an unknown field.
            for other_form in [false, true] {
                shop.profile(|profile| {
                    profile["runtime"][field] = json!(value);
                    if other_form {
                        profile["lanes"] = json!(3);
                    }
                });
                for end in [shop.start(), shop.deliver(), shop.bring()] {
                    refused(&end, 3, &words);
                    assert_eq!(shop.calls(), "");
                    assert!(!shop.path("asked").exists());
                    assert!(!shop.path("work").exists());
                    assert!(shop.names("places/ada").is_empty());
                    assert!(shop.names("places/lin").is_empty());
                }
            }
        }

        shop.profile(|_| {});
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        fs::remove_file(shop.path("work/report-7/delivered/ada.1")).expect("a receipt stood");
        fs::remove_file(shop.path("places/ada/report-7.1.md")).expect("a copy stood");
        for (field, value, words) in faults {
            shop.profile(|profile| profile["runtime"][field] = json!(value));
            refused(&shop.deliver(), 3, &words);
            assert!(shop.names("places/ada").is_empty());
            assert!(shop.receipts("delivered").is_empty());
        }
        shop.profile(|_| {});
        assert_eq!(shop.deliver().0, 0);
        shop.write("places/ada/report-7.1.answer", LINE);
        for (field, value, words) in faults {
            shop.profile(|profile| profile["runtime"][field] = json!(value));
            refused(&shop.bring(), 3, &words);
        }
        assert_eq!(shop.calls(), "");
        assert!(shop.receipts("brought").is_empty());
    });
}

/// The binary's own word names the pinned release, with or without a build's commit behind a `+`,
/// and each command asks for it behind the check of the sum and ahead of every act. Rejects a word
/// compared by its first letters or on another line than the first, one taken from a call that
/// failed, and a binary that runs ahead of the check of its sum.
#[test]
fn no_command_acts_on_a_binary_whose_own_word_is_not_the_pins() {
    under_each_shell(|shop| {
        let wanted = "wants `factory-runtime 0.2.1`";
        for (word, found) in [
            ("echo factory-runtime 0.1.0", "`factory-runtime 0.1.0`"),
            ("echo factory-runtime 0.2.11", "`factory-runtime 0.2.11`"),
            ("echo a factory-runtime 0.2.1", "`a factory-runtime 0.2.1`"),
            ("echo; echo factory-runtime 0.2.1", "``"),
            ("echo factory-runtime 0.2.1; exit 1", "``"),
            (":", "``"),
        ] {
            shop.stand_in_named(word, "");
            for end in [shop.start(), shop.deliver(), shop.bring()] {
                refused(&end, 3, &[found, wanted]);
                assert_eq!(shop.calls(), "");
                assert!(!shop.path("work").exists());
            }
        }
        for word in [
            "echo factory-runtime 0.2.1",
            "echo factory-runtime 0.2.1+4cf77529; echo another line",
        ] {
            shop.stand_in_named(word, "");
            assert_eq!(shop.start().0, 0, "{word}");
            assert!(shop.calls().starts_with("request "), "{word}");
        }

        fs::remove_file(shop.path("asked")).expect("the word was asked for");
        shop.profile(|profile| profile["runtime"]["sha256"] = json!("1".repeat(64)));
        refused(&shop.deliver(), 3, &["has the sha256"]);
        assert!(!shop.path("asked").exists());
    });
}

/// A `PATH` that finds a tool in the working directory is refused by each command, with a holder's
/// program under the name of a tool in its place and an update whose instruction waits there.
/// Rejects an adapter that runs a holder's program as the factory's user.
#[test]
fn no_command_looks_its_tools_up_in_a_holders_place() {
    under_each_shell(|shop| {
        shop.started();
        shop.write("places/ada/report-7.1.answer", LINE);
        let ran = format!(": >'{}'", shop.path("ran").display());
        shop.program("places/ada/rm", &ran);
        let (real, adapter) = (search_path(), tree().join("adapter/workshop.sh"));
        for path in [
            format!(":{real}"),
            format!("{real}:"),
            format!("/made-up::{real}"),
            format!("./tools:{real}"),
        ] {
            for words in [
                &["start", "profile.json", "10", ID][..],
                &["deliver", "profile.json", ID],
                &["bring", "profile.json", ID],
            ] {
                refused(&shop.run_on(&path, &adapter, words), 3, &["PATH"]);
            }
        }
        assert!(!shop.path("ran").exists());
        assert_eq!(shop.names("places/ada"), ["report-7.1.answer", "rm"]);
        assert_eq!(shop.calls(), "");
    });
}

/// Each refusal of `start` names what it refuses, and no call, no work directory stands behind it.
#[test]
fn start_refuses_a_duty_a_holder_a_profile_an_id_and_places_ahead_of_an_act() {
    under_each_shell(|shop| {
        let holds = |end: End, words: &[&str]| {
            refused(&end, 3, words);
            assert_eq!(shop.calls(), "");
            assert!(!shop.path("work").exists() && !shop.path("x").exists());
        };
        holds(
            shop.run(&["start", "profile.json", "11", ID]),
            &["duties.tsv", "11"],
        );
        let long = "a".repeat(201);
        for id in ["../x", "", &long] {
            holds(
                shop.run(&["start", "profile.json", "10", id]),
                &["the id", id],
            );
        }
        let outside = [
            ("kai\tdeputy\n", ["holders.tsv", "reporter"]),
            (
                "lin\tdeputy\nada\treporter\nkai\treporter\n",
                ["2 lines", "reporter"],
            ),
            ("lin\tdeputy\n../ada\treporter\n", ["the holder", "../ada"]),
        ];
        for (lines, words) in outside {
            shop.write("holders.tsv", &format!("holder\trole\n{lines}"));
            holds(shop.start(), &words);
        }
        // A duty with no successor and a duty with no change, beside a person who holds no role; and
        // a change in another encoding, whose third letter is no UTF-8 text.
        let duties = shop.read("duties.tsv");
        shop.write("holders.tsv", "holder\trole\nkai\t\nada\treporter\n");
        shop.write("duties.tsv", &duties.replace("\tdeputy\tShow", "\t\tShow"));
        holds(shop.start(), &["nothing under next", "10"]);
        shop.write("holders.tsv", "holder\trole\nlin\tdeputy\nada\treporter\n");
        // By hand: the line's own words and its line feed take 53 bytes and the longest authority
        // 18, so 185 letters of an id and a holder's name reach 256 bytes, and one more passes them.
        shop.write("duties.tsv", &duties);
        let near = "a".repeat(182);
        let over = shop.run(&["start", "profile.json", "10", &format!("{near}a")]);
        holds(over, &["ada", "257 bytes", "256"]);
        shop.write("holders.tsv", "holder\trole\nlind\tdeputy\nada\treporter\n");
        let over = shop.run(&["start", "profile.json", "10", &near]);
        holds(over, &["lind", "257 bytes", "256"]);
        shop.write("holders.tsv", "holder\trole\nlin\tdeputy\nada\treporter\n");
        assert_eq!(shop.run(&["start", "profile.json", "10", &near]).0, 0);
        shop.calls();
        fs::remove_dir_all(shop.path("work")).expect("the work directory goes");
        shop.write("duties.tsv", &duties.replace(CHANGE, ""));
        holds(shop.start(), &["nothing under outcome", "10"]);
        let mut latin = duties.replace(CHANGE, "Pr@fung").into_bytes();
        latin
            .iter_mut()
            .filter(|b| **b == b'@')
            .for_each(|b| *b = 0xfc);
        fs::write(shop.path("duties.tsv"), latin).expect("write the table");
        holds(shop.start(), &["outcome", "UTF-8"]);
        shop.write("duties.tsv", &duties);

        type Edit = fn(&mut Value);
        let edits: [(Edit, &str); 11] = [
            (|p| p["work"] = json!("work\n"), "`work`"),
            (|p| p["table"]["role"] = json!("a\u{1b}b"), "`table.role`"),
            (|p| p["deadlines"] = json!({"1\n": {}}), "`deadlines`"),
            (|p| p["profile"] = json!(1), "`profile`"),
            (
                |p| drop(p.as_object_mut().map(|p| p.remove("places"))),
                "`places`",
            ),
            (
                |p| drop(p["table"].as_object_mut().map(|t| t.remove("change"))),
                "`table.change`",
            ),
            (|p| p["runtime"]["note"] = json!("x"), "\"runtime.note\""),
            (
                |p| p["deadline_seconds"] = json!("120"),
                "`deadline_seconds`",
            ),
            (
                |p| p["deadlines"] = json!({"10": {"deadline_seconds": 9}}),
                "`deadlines.10.duty_deadline_seconds`",
            ),
            (|p| p["holders"]["holder"] = json!("name"), "column name"),
            (|p| p["scope"] = json!(""), "`scope`"),
        ];
        for (edit, word) in edits {
            shop.profile(edit);
            holds(shop.start(), &[word]);
        }
        shop.profile(|_| {});
        fs::create_dir(shop.path("own\n")).expect("make a directory");
        fs::rename(shop.path("profile.json"), shop.path("own\n/profile.json")).expect("it moves");
        holds(
            shop.run(&["start", "own\n/profile.json", "10", ID]),
            &["line feed"],
        );

        // By hand: the places inside the work directory, the work directory, the target and the
        // profile's own directory inside the places, the first of them through a link; and the root,
        // which holds every path, as the places and as the work directory.
        // No binary runs ahead of these checks, one inside the places least of all.
        let _ = fs::remove_file(shop.path("asked"));
        symlink(shop.path("places"), shop.path("spot")).expect("lay a link");
        let inside: [(Edit, &str); 6] = [
            (|p| p["places"] = json!("/"), "`places`, /\n"),
            (|p| p["work"] = json!("/"), "`work`, /\n"),
            (|p| p["places"] = json!("work/places"), "`places`"),
            (|p| p["work"] = json!("spot/ada/work"), "`work`"),
            (|p| p["target"] = json!("places/ada/board"), "`target`"),
            (
                |p| {
                    p["places"] = json!("..");
                    p["work"] = json!("/made-up/work");
                    p["target"] = json!("/made-up/board");
                },
                "the profile's directory",
            ),
        ];
        for (edit, word) in inside {
            shop.profile(edit);
            holds(shop.start(), &[word, "lies inside"]);
        }
        assert!(shop.names("places/ada").is_empty());
        // A copy of each file that the profile names, inside the places and named through the link.
        for (at, name) in [
            ("/runtime/binary", "runtime"),
            ("/table/file", "duties.tsv"),
            ("/holders/file", "holders.tsv"),
        ] {
            fs::copy(shop.path(name), shop.path("places").join(name)).expect(name);
            shop.profile(|p| *p.pointer_mut(at).expect(at) = json!(format!("spot/{name}")));
            holds(shop.start(), &[&at[1..].replace('/', "."), "lies inside"]);
        }
        shop.profile(|_| {});
        fs::rename(shop.path("profile.json"), shop.path("places/profile.json")).expect("it moves");
        symlink("places/profile.json", shop.path("profile.json")).expect("lay a link");
        holds(shop.start(), &["the profile's own file", "lies inside"]);
        fs::remove_file(shop.path("profile.json")).expect("the link goes");
        // A holder's link that leads out of the places again.
        symlink("..", shop.path("places/out")).expect("lay a link");
        for (at, name) in [
            ("/target", "board"),
            ("/work", "work"),
            ("/runtime/binary", "runtime"),
            ("/table/file", "duties.tsv"),
            ("/holders/file", "holders.tsv"),
        ] {
            shop.profile(|p| *p.pointer_mut(at).expect(at) = json!(format!("spot/out/{name}")));
            let field = format!("the field `{}`", at[1..].replace('/', "."));
            holds(shop.start(), &[&field, "inside the field `places`"]);
        }
        assert!(!shop.path("asked").exists());
        shop.profile(|_| {});
        for own in [
            "places/out/profile.json",
            &shop.path("spot/out/profile.json").display().to_string(),
        ] {
            let end = shop.run(&["start", own, "10", ID]);
            holds(end, &["the profile's own file", "the field `places`"]);
        }
        // By hand: a directory beside the places whose name begins with theirs lies in none of them.
        shop.profile(|p| {
            p["work"] = json!("places.work");
            p["target"] = json!("places.board");
        });
        assert_eq!(shop.start(), (0, String::new(), String::new()));
        assert_eq!(shop.names("places.work/report-7"), ["request.json"]);
    });
}

/// Part 4 of the adapter's document: words that are not those of one of its four commands end at
/// status 2. By hand: the usage's one line on the standard error names the four as the part does,
/// and nothing is done: the binary is not asked and no work directory is made. Rejects an adapter
/// that takes a command with a word too many or too few, one that ends at 0 behind a word that is
/// no command, and one that reads the profile and asks the binary ahead of its usage.
#[test]
fn words_of_no_command_end_at_2_with_the_usage_and_nothing_done() {
    under_each_shell(|shop| {
        for words in [
            &[][..],
            &["answer", "profile.json", ID],
            &["version", "profile.json"],
            &["start", "profile.json", "10"],
            &["start", "profile.json", "10", ID, ID],
            &["deliver", "profile.json"],
            &["deliver", "profile.json", ID, ID],
            &["bring", "profile.json"],
            &["bring", "profile.json", ID, ID],
        ] {
            let (status, output, errors) = shop.run(words);
            assert_eq!((status, output.as_str()), (2, ""), "{words:?}: {errors}");
            assert_eq!(errors.matches('\n').count(), 1, "{words:?}: {errors}");
            for part in [
                "usage: sh adapter/workshop.sh ",
                "start <profile> <responsibility> <id>",
                "deliver <profile> <id>",
                "bring <profile> <id>",
                "version",
            ] {
                assert!(errors.contains(part), "{words:?}: {part}: {errors}");
            }
            assert!(!shop.path("asked").exists() && !shop.path("work").exists());
        }
    });
}

/// Parts 3 and 4 of the adapter's document: `deliver` and `bring` refuse an id with no request by
/// the line that names the request's path, and make nothing for it; and they refuse an id that is
/// no name of 1 to 200 ASCII letters, digits, `-` and `_`. For each such id a result stands where
/// it would lead under the work directory. Rejects an adapter that makes the id's directory ahead
/// of its refusal, one that takes any id, and one that looks for the result ahead of the name.
#[test]
fn deliver_and_bring_refuse_an_id_with_no_request_and_one_that_is_no_name() {
    under_each_shell(|shop| {
        let each = |id: &str, line: &str| {
            for command in ["deliver", "bring"] {
                let end = shop.run(&[command, "profile.json", id]);
                let line = format!("workshop.sh: {line}\n");
                assert_eq!(end, (3, String::new(), line), "{command}");
            }
        };
        let file = shop.path("work/report-7/request.json");
        each(
            ID,
            &format!("no request of {ID} stands at {}", file.display()),
        );
        assert!(!shop.path("work").exists());
        fs::create_dir(shop.path("work")).expect("make the work directory");
        let long = "a".repeat(201);
        for id in ["../x", "", &long] {
            let run = format!("work/{id}/run");
            fs::create_dir_all(shop.path(&run)).expect("make a directory");
            shop.write(&format!("{run}/result.json"), "{}\n");
            each(
                id,
                &format!("the id {id} is no name of 1 to 200 ASCII letters, digits, - and _"),
            );
        }
    });
}

/// A table and a holders' file that are replaced while `start` runs, here by the first run of
/// `awk`, give a request of the edition that stood at the start. Rejects a read for each cell.
#[test]
fn start_takes_every_cell_from_one_read_of_each_file() {
    under_each_shell(|shop| {
        let edit = "sed -i 's/Show the/Hide the/' duties.tsv\nsed -i 's/ada/kai/' holders.tsv";
        let words = ["start", "profile.json", "10", ID];
        let end = shop.run_with("awk", &format!("{edit}\nexec awk \"$@\""), &words);
        assert_eq!(end, (0, String::new(), String::new()));
        assert!(shop.read("duties.tsv").contains("Hide the"));
        let request = Request::read(&shop.path("work/report-7/request.json")).expect("it reads");
        assert_eq!(request.change(), CHANGE);
        assert_eq!(request.pair().expect("a pair").owner, "ada");
    });
}

/// The runtime's own line and status of a refusal stand ahead of the adapter's.
#[test]
fn a_refusal_of_the_runtime_ends_start_at_1_behind_its_own_line() {
    under_each_shell(|shop| {
        shop.stand_in("echo 'factory-runtime: field `change`' >&2; exit 4");
        let errors = "factory-runtime: field `change`\n\
                      workshop.sh: the runtime's request ended at status 4\n";
        assert_eq!(shop.start(), (1, String::new(), errors.to_owned()));
    });
}

/// In a holder's place a delivery follows no link and replaces nothing that stands: each entry
/// laid there stays as it was, and only an equal copy counts as delivered.
#[test]
fn a_delivery_follows_no_link_and_replaces_nothing_in_a_place() {
    under_each_shell(|shop| {
        shop.started();
        let copy = "places/ada/report-7.1.md";
        let passed = |words: &[&str]| {
            refused(&shop.deliver(), 3, words);
            assert!(shop.receipts("delivered").is_empty());
        };
        fs::remove_dir(shop.path("places/ada")).expect("the place goes");
        passed(&["places/ada"]);
        symlink(shop.path("places/lin"), shop.path("places/ada")).expect("lay a link");
        passed(&["places/ada"]);
        assert!(shop.names("places/lin").is_empty());
        fs::remove_file(shop.path("places/ada")).expect("the link goes");
        // A link to a directory whose name is the place's with a line feed behind it.
        fs::create_dir(shop.path("places/ada\n")).expect("make a directory");
        symlink("ada\n", shop.path("places/ada")).expect("lay a link");
        passed(&["places/ada"]);
        assert!(shop.names("places/ada\n").is_empty());
        fs::remove_file(shop.path("places/ada")).expect("the link goes");
        fs::create_dir(shop.path("places/ada")).expect("make the place");

        // The link's target holds the very bytes of the instruction, and is no copy in the place.
        shop.write("outside", &instruction("ada", 1));
        symlink(shop.path("outside"), shop.path(copy)).expect("lay a link");
        passed(&["report-7.1.md"]);
        shop.write("outside", "As it was.\n");
        passed(&["report-7.1.md"]);
        assert_eq!(shop.read("outside"), "As it was.\n");
        assert_eq!(shop.names("places/ada"), ["report-7.1.md"]);
        assert!(shop.path(copy).is_symlink());
        fs::remove_file(shop.path(copy)).expect("the link goes");
        symlink(shop.path("absent"), shop.path(copy)).expect("lay a link");
        passed(&["report-7.1.md"]);
        assert!(!shop.path("absent").exists());
        fs::remove_file(shop.path(copy)).expect("the link goes");
        shop.write(copy, "The holder's own words.\n");
        passed(&["report-7.1.md"]);
        assert_eq!(shop.read(copy), "The holder's own words.\n");
        // The instruction with one byte behind it, and with its last byte gone.
        let whole = instruction("ada", 1);
        for other in [format!("{whole}\n"), whole[..whole.len() - 1].to_owned()] {
            shop.write(copy, &other);
            passed(&["report-7.1.md"]);
            assert_eq!(shop.read(copy), other);
        }

        // A copy that a killed run left with no receipt.
        shop.write(copy, &instruction("ada", 1));
        let stood = fs::metadata(shop.path(copy)).expect("the copy").ino();
        let line = format!("workshop.sh: delivered {}\n", shop.path(copy).display());
        assert_eq!(shop.deliver(), (0, line, String::new()));
        assert_eq!(shop.receipts("delivered"), ["ada.1"]);
        assert_eq!(
            fs::metadata(shop.path(copy)).expect("the copy").ino(),
            stood
        );
    });
}

/// Part 4 of the adapter's document, status 3 of `deliver` and `bring`: a holder's place that is a
/// link, and one that is missing, is passed over, the other holder is still served in the same
/// run, and once the place is back the next run serves the first. The runtime lays no two
/// instructions of one version; two make both holders' deliveries due in one run. Rejects an
/// adapter that opens a linked place, one whose run ends at a place it passes over or at a missing
/// one alone, one that ends at 0 behind it, and one that counts it as served.
#[test]
fn a_linked_or_missing_place_is_passed_over_and_the_other_holder_is_served() {
    under_each_shell(|shop| {
        shop.started();
        let place = shop.path("places/ada");
        for (n, linked) in [(1, true), (2, false)] {
            for name in ["ada", "lin"] {
                shop.lay(name, n);
                let line = LINE.replace("ada", name).replace("1\n", &format!("{n}\n"));
                shop.write(&format!("places/{name}/report-7.{n}.answer"), &line);
            }
            for command in ["deliver", "bring"] {
                let run = || shop.run(&[command, "profile.json", ID]);
                let served = |name: &str| match command {
                    "deliver" => {
                        let copy = shop.path(&format!("places/{name}/report-7.{n}.md"));
                        format!("workshop.sh: delivered {}\n", copy.display())
                    }
                    _ => format!(
                        "workshop.sh: brought the answer of {name} to the request report-7 under \
                         authority {n}\n"
                    ),
                };
                fs::rename(&place, shop.path("spot")).expect("the place moves");
                if linked {
                    symlink("../spot", &place).expect("lay a link");
                }
                let (status, output, errors) = run();
                assert_eq!(output, served("lin"), "{errors}");
                let words = ["places/ada is a link or no directory that opens"];
                refused(&(status, String::new(), errors), 3, &words);
                if linked {
                    fs::remove_file(&place).expect("the link goes");
                }
                fs::rename(shop.path("spot"), &place).expect("the place is back");
                assert_eq!(run(), (0, served("ada"), String::new()));
            }
        }
    });
}

/// A link and a FIFO at the run's own staging name stay as they were, unwritten and unremoved, and
/// the place is passed over; a wrapper that becomes the adapter, and so keeps its process id, lays
/// them. The next run, of another id, delivers. Rejects a removal of a name that the run did not
/// make.
#[test]
fn a_delivery_passes_over_a_place_whose_staging_name_stands() {
    under_each_shell(|shop| {
        shop.started();
        shop.write("outside", "As it was.\n");
        for lay in ["ln -s ../../outside", "mkfifo"] {
            let name = "places/ada/.report-7.1.md.$$.staging";
            let text = format!("{lay} \"{name}\"\nexec {} \"$@\"\n", shop.command());
            shop.write("behind.sh", &text);
            let words = ["deliver", "profile.json", ID];
            let end = shop.run_text(&shop.path("behind.sh"), &words);
            refused(&end, 3, &["places/ada/.report-7.1.md.", ".staging stands"]);
            assert_eq!(
                shop.names("places/ada").len(),
                1,
                "{lay}: the entry stays alone"
            );
            assert_eq!(shop.read("outside"), "As it was.\n");
            assert!(shop.receipts("delivered").is_empty());
            fs::remove_dir_all(shop.path("places/ada")).expect("the place goes");
            fs::create_dir(shop.path("places/ada")).expect("make the place");
        }
        assert_eq!(shop.deliver().0, 0);
        assert_eq!(shop.names("places/ada"), ["report-7.1.md"]);
        assert_eq!(shop.read("places/ada/report-7.1.md"), instruction("ada", 1));
    });
}

/// A factory whose umask closes its files to others delivers a copy that a holder of another user
/// can read, and writes its own files as that umask has them. Rejects a copy whose mode is the
/// umask's, which counts as delivered and which its holder cannot open.
#[test]
fn a_delivered_copy_can_be_read_by_its_holder_under_a_closed_umask() {
    under_each_shell(|shop| {
        shop.started();
        let text = format!("umask 077\nexec {} \"$@\"\n", shop.command());
        shop.write("closed.sh", &text);
        let words = ["deliver", "profile.json", ID];
        assert_eq!(shop.run_text(&shop.path("closed.sh"), &words).0, 0);
        let mode = |name: &str| fs::metadata(shop.path(name)).expect(name).mode() & 0o777;
        assert_eq!(mode("places/ada/report-7.1.md"), 0o644);
        assert_eq!(mode("work/report-7/delivered/ada.1"), 0o600);
    });
}

/// Two deliveries of one instruction that overlap at the staging step, each run's tools held where
/// the other's step falls. In the first schedule the second run stands ahead of its create while
/// the first links, and is through it when the first removes its staging name; in the second the
/// first run stands ahead of its link while the second is killed behind its create. Rejects one
/// staging name for both, under which the first leaves no copy and the second an empty one with a
/// receipt.
#[test]
fn two_deliveries_at_once_leave_one_whole_copy() {
    under_each_shell(|shop| {
        shop.started();
        let real = search_path();
        let tool = |run: &str, name: &str, body: &str| {
            fs::create_dir_all(shop.path(run)).expect("make a directory");
            let wait = "until_stands() { until [ -e \"$at/$1\" ]; do sleep 0.01; done; }";
            let head = format!("PATH='{real}' at='{}'", shop.path("").display());
            shop.program(&format!("{run}/{name}"), &format!("{head}\n{wait}\n{body}"));
        };
        let path = |run: &str| format!("{}:{real}", shop.path(run).display());
        let deliver = format!("{} deliver \"$at/profile.json\" {ID}", shop.command());
        let words = ["deliver", "profile.json", ID];
        let adapter = tree().join("adapter/workshop.sh");
        let whole = || {
            assert_eq!(shop.read("places/ada/report-7.1.md"), instruction("ada", 1));
            assert_eq!(shop.receipts("delivered"), ["ada.1"]);
        };

        let second = format!("PATH='{}' {deliver} >\"$at/second\" 2>&1", path("two"));
        let link = format!(
            "{{ {second}; echo $? >\"$at/ended\"; }} &\nuntil_stands creates\n\
             ln \"$@\"; end=$?; : >\"$at/linked\"; exit $end"
        );
        tool("one", "ln", &link);
        let remove = "[ -e \"$at/linked\" ] || exec rm \"$@\"\nuntil_stands created\n\
                      rm \"$@\"; : >\"$at/removed\"";
        tool("one", "rm", remove);
        let create = "case $* in *of=.report*) ;; *) exec dd \"$@\" ;; esac\n: >\"$at/creates\"\n\
                      until_stands linked\ndd \"$@\"; end=$?; : >\"$at/created\"; exit $end";
        tool("two", "dd", create);
        tool("two", "ln", "until_stands removed\nexec ln \"$@\"");
        let (end, _, errors) = shop.run_on(&path("one"), &adapter, &words);
        let until = Instant::now() + Duration::from_secs(20);
        while fs::read_to_string(shop.path("ended")).map_or(true, |text| text.is_empty()) {
            assert!(Instant::now() < until, "the second run did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!((end, errors.as_str()), (0, ""));
        assert_eq!(shop.read("ended"), "0\n", "{}", shop.read("second"));
        whole();
        assert_eq!(shop.names("places/ada"), ["report-7.1.md"]);

        fs::remove_file(shop.path("places/ada/report-7.1.md")).expect("the copy goes");
        fs::remove_file(shop.path("work/report-7/delivered/ada.1")).expect("it stood");
        let killed = format!(
            "PATH='{}' setsid -w {deliver} >\"$at/second\" 2>&1",
            path("killed")
        );
        tool("held", "ln", &format!("{killed}\nexec ln \"$@\""));
        let empty = "case $* in *of=.report*) dd \"$@\" if=/dev/null; kill -KILL 0 ;; esac\n\
                     exec dd \"$@\"";
        tool("killed", "dd", empty);
        assert_eq!(shop.run_on(&path("held"), &adapter, &words).0, 0);
        whole();
        assert_eq!(
            shop.names("places/ada").len(),
            2,
            "the killed run's name stays"
        );
    });
}

/// A standing copy whose read fails is not delivered, a copy whose write fails leaves no name in
/// the place, and an answer file of which one read gives a part alone is read whole: a `dd` that
/// ends above 0 behind the last byte, one that may write one block of 512 or of 1,024 bytes to its
/// staging name, and one that gives the answer line alone of a longer file where the adapter does
/// not ask for a full block.
#[test]
fn a_failed_read_and_a_short_one_count_for_nothing() {
    under_each_shell(|shop| {
        shop.started();
        // The file's limit is below the instruction's 2,000 letters and above the line of `dd`,
        // which a shell may keep in a file, and the signal of the limit is ignored, so the write
        // fails behind its create.
        let laid = "work/report-7/run/assignments/ada/report-7.md";
        let long = instruction("ada", 1).replace(CHANGE, &"a".repeat(2000));
        shop.write(laid, &long);
        let full = "case $* in *of=.report*) trap '' XFSZ; ulimit -f 1 ;; esac\nexec dd \"$@\"";
        let end = shop.run_with("dd", full, &["deliver", "profile.json", ID]);
        refused(&end, 3, &["report-7.1.md", "cannot be written"]);
        assert!(shop.names("places/ada").is_empty());
        assert!(shop.receipts("delivered").is_empty());
        shop.lay("ada", 1);
        shop.write("places/ada/report-7.1.md", &instruction("ada", 1));
        let failed = "case $* in *if=report-7.1.md*) dd \"$@\"; exit 1 ;; esac\nexec dd \"$@\"";
        let end = shop.run_with("dd", failed, &["deliver", "profile.json", ID]);
        refused(&end, 3, &["report-7.1.md"]);
        assert!(shop.receipts("delivered").is_empty());
        assert_eq!(shop.deliver().0, 0);

        shop.write("places/ada/report-7.1.answer", &format!("{LINE}not yet\n"));
        let short = format!(
            "case $* in *fullblock*) ;; *) set -- \"$@\" bs={} ;; esac\nexec dd \"$@\"",
            LINE.len()
        );
        let end = shop.run_with("dd", &short, &["bring", "profile.json", ID]);
        refused(&end, 4, &["report-7.1.answer", "the answer line"]);
        assert_eq!(shop.calls(), "");
    });
}

/// An entry of a holder's place that is swapped behind the adapter's test of its kind, here by the
/// `dd` that reads it, is read as bytes, through no link and with no wait: a link to a file that
/// holds the very bytes and a FIFO, each in the place of a standing copy with no receipt and in the
/// place of an answer. Rejects a read that leaves the kind to the test ahead of it.
#[test]
fn an_entry_swapped_behind_its_test_is_read_through_no_link_and_with_no_wait() {
    under_each_shell(|shop| {
        shop.started();
        let swapped = |name: &str, lay: &str| {
            format!("case $* in *if={name}*) rm {name}; {lay} {name} ;; esac\nexec dd \"$@\"")
        };
        let copy = "places/ada/report-7.1.md";
        shop.write("outside", &instruction("ada", 1));
        for lay in ["ln -s ../../outside", "mkfifo"] {
            shop.write(copy, &instruction("ada", 1));
            let dd = swapped("report-7.1.md", lay);
            let end = shop.run_with("dd", &dd, &["deliver", "profile.json", ID]);
            refused(&end, 3, &["report-7.1.md", "another entry"]);
            assert!(shop.receipts("delivered").is_empty(), "{lay}");
            fs::remove_file(shop.path(copy)).expect("the entry goes");
        }
        assert_eq!(shop.deliver().0, 0);

        let answer = "places/ada/report-7.1.answer";
        shop.write("outside", LINE);
        for (lay, cause) in [
            ("ln -s ../../outside", "cannot be read"),
            ("mkfifo", "the answer line"),
        ] {
            shop.write(answer, LINE);
            let dd = swapped("report-7.1.answer", lay);
            let end = shop.run_with("dd", &dd, &["bring", "profile.json", ID]);
            refused(&end, 4, &["report-7.1.answer", cause]);
            assert_eq!(shop.calls(), "", "{lay}");
            assert!(shop.receipts("brought").is_empty(), "{lay}");
            fs::remove_file(shop.path(answer)).expect("the entry goes");
        }
    });
}

/// Behind a handoff the runtime leaves the owner's instruction beside the successor's, and one run
/// carries the successor's alone; behind a transfer to a third name it carries neither, and where
/// an instruction of the request states no authority it carries none.
#[test]
fn a_delivery_carries_the_instruction_of_the_highest_version_alone() {
    under_each_shell(|shop| {
        shop.started();
        shop.lay("lin", 2);
        assert_eq!(shop.deliver().0, 0);
        assert!(shop.names("places/ada").is_empty());
        assert_eq!(shop.names("places/lin"), ["report-7.2.md"]);
        assert_eq!(shop.read("places/lin/report-7.2.md"), instruction("lin", 2));
        assert_eq!(shop.receipts("delivered"), ["lin.2"]);
        shop.lay("kai", 10);
        shop.lay("ada", 9);
        assert_eq!(shop.deliver(), (0, String::new(), String::new()));
        assert!(shop.names("places/ada").is_empty());
        let laid = "work/report-7/run/assignments/kai/report-7.md";
        let text = instruction("kai", 10).replace("- authority: 10\n", "- authority: ten\n");
        shop.write(laid, &text);
        refused(&shop.deliver(), 3, &["kai", "authority"]);
        assert!(shop.names("places/ada").is_empty());
        assert_eq!(shop.calls(), "");
        // A change that ends as the authority's item does: the item is read at its line's start.
        shop.lay("kai", 10);
        let text = instruction("lin", 11).replace(CHANGE, "Count each - authority: 12");
        shop.write("work/report-7/run/assignments/lin/report-7.md", &text);
        assert_eq!(shop.deliver().0, 0);
        assert_eq!(
            shop.names("places/lin"),
            ["report-7.11.md", "report-7.2.md"]
        );
        assert_eq!(shop.read("places/lin/report-7.11.md"), text);
        // Each laid instruction stands as the runtime laid it.
        let laid = shop.read("work/report-7/run/assignments/ada/report-7.md");
        assert_eq!(laid, instruction("ada", 9));
    });
}

/// `deliver` takes the owner and the successor of the one request, each a name as `start` writes
/// it, and runs no word of the request's file. Each round lays another file in the request's
/// place behind a `start`, with the owner's instruction due; `other` is a program of the case's
/// own that leaves the file `ran`. By hand: no round's file is one JSON object whose two holders
/// are names of 1 to 200 ASCII letters, digits, `-` and `_`, so the adapter refuses each at
/// status 3 with its one line, delivers nothing, and no `ran` stands. Rejects a script that hands
/// `eval` a list as jq quotes it for the shell, one quoted word each member, where the shell
/// starts the second; one that holds the owner alone; one that takes every text, an empty one
/// and one with a `/` or a quote among them, or every value but a list; and one that reads each
/// JSON value of the file by itself, or takes a file of no value for a request.
#[test]
fn a_delivery_runs_no_word_of_a_request_whose_holder_is_no_text() {
    under_each_shell(|shop| {
        shop.started();
        let ran = shop.path("ran");
        shop.program("other", &format!(": >'{}'", ran.display()));
        let other = shop.path("other").display().to_string();
        let file = format!("work/{ID}/request.json");
        let written = shop.read(&file);
        let line = format!(
            "workshop.sh: {} cannot be read, or holds no one JSON object whose owner and \
             successor are names of 1 to 200 ASCII letters, digits, - and _\n",
            shop.path(&file).display()
        );
        let edits = [
            ("owner", json!(["ada", other])),
            ("successor", json!(["lin", other])),
            ("owner", json!("")),
            ("successor", json!("")),
            ("owner", json!("../ada")),
            ("successor", json!(format!("lin'; {other}; '"))),
            ("owner", json!(7)),
            ("successor", Value::Null),
        ];
        let edited = |(name, value): &(&str, Value)| {
            let mut request: Value = serde_json::from_str(&written).expect("the request");
            request[*name] = value.clone();
            request.to_string()
        };
        let mut files: Vec<String> = edits.iter().map(edited).collect();
        // A second JSON value behind the request as `start` wrote it, and a file of no value.
        let second = format!("{written}{}", files[0]);
        files.extend([format!("{written}{written}"), second, String::new()]);
        for text in &files {
            shop.write(&file, text);
            assert_eq!(shop.deliver(), (3, String::new(), line.clone()), "{text}");
            assert!(!ran.exists(), "a word of the request's file ran: {text}");
            assert!(shop.names("places/ada").is_empty() && shop.names("places/lin").is_empty());
            assert!(shop.receipts("delivered").is_empty());
        }
    });
}

/// Behind a handoff the runtime puts its notice, which states no authority, in the place of the
/// owner's instruction: a delivery carries it to no place, carries the successor's instruction and
/// leaves the owner's place with the copy it held. A file whose first line differs from the
/// notice's by one byte is refused as any other that states no authority. Ahead of that, with no
/// instruction of version 2 laid yet and nothing in the owner's place, a delivery carries nothing.
/// Files alone hold that for a notice that stands ahead of the run's copies; they cannot hold a
/// notice that comes between the copy of the owner's instruction and the listing, so there a
/// stand-in for `cp` puts it behind the copy. Rejects an adapter that a notice stops, one that
/// delivers it, one that passes over every file with no authority, and one that counts a notice for
/// nothing and carries the overtaken copy.
#[test]
fn a_delivery_passes_over_the_notice_of_a_former_holder() {
    under_each_shell(|shop| {
        shop.started();
        let laid = "work/report-7/run/assignments/ada/report-7.md";
        let nothing = |end: End| {
            assert_eq!(end, (0, String::new(), String::new()));
            assert_eq!(shop.read(laid), NOTICE);
            assert!(shop.names("places/ada").is_empty());
            assert!(shop.names("places/lin").is_empty());
            assert!(shop.receipts("delivered").is_empty());
        };
        shop.write(laid, NOTICE);
        nothing(shop.deliver());
        shop.lay("ada", 1);
        shop.write("notice", NOTICE);
        let notice = shop.path("notice");
        let overtaken = format!("cp \"$@\" && exec cp '{}' \"$2\"", notice.display());
        nothing(shop.run_with("cp", &overtaken, &["deliver", "profile.json", ID]));

        shop.lay("ada", 1);
        assert_eq!(shop.deliver().0, 0);
        shop.write(laid, NOTICE);
        shop.lay("lin", 2);
        let (status, _, errors) = shop.deliver();
        assert_eq!((status, errors.as_str()), (0, ""));
        assert_eq!(shop.read("places/lin/report-7.2.md"), instruction("lin", 2));
        assert_eq!(shop.names("places/ada"), ["report-7.1.md"]);
        assert_eq!(shop.read("places/ada/report-7.1.md"), instruction("ada", 1));
        assert_eq!(shop.receipts("delivered"), ["ada.1", "lin.2"]);

        shop.write(laid, &NOTICE.replacen("moved on\n", "moved in\n", 1));
        shop.lay("lin", 3);
        refused(&shop.deliver(), 3, &["ada", "states no one authority"]);
        assert_eq!(shop.names("places/lin"), ["report-7.2.md"]);
    });
}

/// A notice that names no version, or two, refuses the id, with the successor's instruction laid
/// beside it. Rejects an adapter that counts such a notice for nothing, and one that takes either
/// of its two versions.
#[test]
fn a_notice_that_names_no_one_version_refuses_the_delivery() {
    under_each_shell(|shop| {
        shop.started();
        shop.lay("lin", 2);
        let item = "- moved to version: 2\n";
        for items in ["", "- moved to version: 2\n- moved to version: 3\n"] {
            let laid = "work/report-7/run/assignments/ada/report-7.md";
            shop.write(laid, &NOTICE.replacen(item, items, 1));
            let file = shop.path(laid).display().to_string();
            refused(&shop.deliver(), 3, &[&file, "states no one authority"]);
            assert!(shop.names("places/ada").is_empty());
            assert!(shop.names("places/lin").is_empty());
            assert!(shop.receipts("delivered").is_empty());
        }
    });
}

/// A laid file is read once, and its kind and its version are of that one read. The worker lays
/// the former holder's next instruction over the notice behind the adapter's first look at it,
/// here by a stand-in for `sed` behind its first call: the notice counts by the version it names,
/// 3, so the successor's instruction under 2 is not delivered and the one under 3 is, byte for
/// byte. Rejects an adapter that reads the file again for its kind, takes the instruction for a
/// notice that names no version, and refuses the id; one that counts no notice and delivers the
/// instruction under 2; and one that prints the line of a delivery and writes other bytes.
#[test]
fn a_laid_file_that_is_replaced_behind_its_read_counts_by_that_read() {
    under_each_shell(|shop| {
        shop.started();
        let laid = "work/report-7/run/assignments/ada/report-7.md";
        shop.write("next", &instruction("ada", 4));
        let swap = format!(
            "sed \"$@\"; end=$?\n[ -e \"$0.ran\" ] || cp '{}' '{}'\n: >\"$0.ran\"\nexit $end",
            shop.path("next").display(),
            shop.path(laid).display()
        );
        let copy = shop.path("places/lin/report-7.3.md");
        let line = format!("workshop.sh: delivered {}\n", copy.display());
        for (n, line) in [(2, String::new()), (3, line)] {
            shop.write(laid, &NOTICE.replacen("version: 2", "version: 3", 1));
            shop.lay("lin", n);
            standing(fs::remove_file(shop.path("tools/sed.ran")));
            let end = shop.run_with("sed", &swap, &["deliver", "profile.json", ID]);
            assert_eq!(end, (0, line, String::new()), "the successor's under {n}");
            assert_eq!(shop.read(laid), instruction("ada", 4));
        }
        assert_eq!(shop.names("places/lin"), ["report-7.3.md"]);
        assert_eq!(shop.read("places/lin/report-7.3.md"), instruction("lin", 3));
    });
}

/// Each entry of a holder's place that is no answer of its own is passed over with a line that
/// names it and the cause, and brings nothing. Rejects an adapter that reads through a link, that
/// waits at a FIFO, that cuts a longer file to its bound, that takes another holder's line,
/// that takes another id's or strips the four blanks (part 6 of the adapter's document), and
/// one that takes the delivered instruction for an answer. The line for a file that does not hold
/// the answer line ends with the line that is wanted, held whole for the line with no line feed
/// and for other words. Rejects an adapter whose line names no line that is wanted, and one whose
/// line holds the bytes of the holder's file. An answer under a lower version than one that stands
/// laid is sent, and its line says that it counts for nothing. Rejects an adapter whose line for
/// it reads as the line of an answer that can count, and one that says so of the answer under the
/// highest version.
#[test]
fn only_the_holders_own_plain_answer_line_is_brought() {
    under_each_shell(|shop| {
        shop.started();
        let answer = "places/ada/report-7.1.answer";
        shop.write(answer, LINE);
        assert_eq!(shop.bring(), (0, String::new(), String::new()));
        assert_eq!(
            shop.calls(),
            "",
            "an answer to an instruction that was not delivered"
        );
        fs::remove_file(shop.path(answer)).expect("the answer goes");
        assert_eq!(shop.deliver().0, 0);
        assert_eq!(shop.bring(), (0, String::new(), String::new()));

        shop.write("outside", LINE);
        let long = format!("{LINE}{}", "\n".repeat(257 - LINE.len()));
        let named = LINE.replace("ada", "lin");
        let stale = LINE.replace("--authority 1", "--authority 2");
        let (indented, other) = (format!("    {LINE}"), LINE.replace(ID, "report-8"));
        let entries: [(&str, &str, &str); 9] = [
            ("ln -s ../../outside \"$0\"", "", "link"),
            ("mkfifo \"$0\"", "", "no regular file"),
            ("mkdir \"$0\"", "", "no regular file"),
            ("printf %s \"$1\" >\"$0\"", &long, "more than 256 bytes"),
            ("printf %s \"$1\" >\"$0\"", &named, "the answer line"),
            ("printf %s \"$1\" >\"$0\"", &stale, "the answer line"),
            ("printf %s \"$1\" >\"$0\"", &indented, "the answer line"),
            ("printf %s \"$1\" >\"$0\"", &other, "the answer line"),
            ("cp report-7.1.md \"$0\"", "", "report-7.1.answer"),
        ];
        for (lay, text, cause) in entries {
            let laid = Command::new("sh")
                .args(["-c", lay, "report-7.1.answer", text])
                .current_dir(shop.path("places/ada"))
                .status();
            assert!(laid.expect("sh runs").success(), "{lay}");
            refused(&shop.bring(), 4, &["report-7.1.answer", cause]);
            assert_eq!(shop.calls(), "", "{lay}");
            assert!(shop.receipts("brought").is_empty(), "{lay}");
            let gone = Command::new("rm").arg("-r").arg(shop.path(answer)).status();
            assert!(gone.expect("rm runs").success());
        }
        // The answer line with no line feed.
        shop.write(answer, LINE.trim_end());
        let wants = format!(
            "workshop.sh: {} does not hold the answer line of the delivered instruction; it is \
             passed over; it wants {} and one line feed\n",
            shop.path(answer).display(),
            LINE.trim_end()
        );
        assert_eq!(shop.bring(), (4, String::new(), wants.clone()));
        assert_eq!(shop.calls(), "");

        // The owner's entry is passed over, with the same line for its other words, and the
        // successor's answer is brought by the same run.
        shop.lay("lin", 2);
        assert_eq!(shop.deliver().0, 0);
        shop.write(answer, "yes\n");
        let line = "factory-runtime answer --request report-7 --as lin --authority 2\n";
        shop.write("places/lin/report-7.2.answer", line);
        let brought =
            "workshop.sh: brought the answer of lin to the request report-7 under authority 2\n";
        assert_eq!(shop.bring(), (4, brought.to_owned(), wants));
        assert_eq!(
            shop.calls(),
            "answer --request report-7 --as lin --authority 2\n"
        );
        assert_eq!(shop.receipts("brought"), ["lin.2"]);
        // The owner's answer to the instruction that the successor's overtook.
        shop.write(answer, LINE);
        let overtaken = "workshop.sh: brought the answer of ada to the request report-7 under \
                         authority 1; it counts for nothing, since authority 2 is laid for the \
                         request\n";
        assert_eq!(shop.bring(), (0, overtaken.to_owned(), String::new()));
        assert_eq!(shop.calls(), CALL);
        assert_eq!(shop.receipts("brought"), ["ada.1", "lin.2"]);
    });
}

/// A notice in the former holder's file counts for `bring` by the version it names, as it does for
/// `deliver`: with no instruction of that version laid, the owner's answer to the instruction that
/// the notice replaced is sent, and its line says that it counts for nothing. A laid file that
/// states no one authority stops no answer and clears no count: an answer under a version that is
/// below the highest of the other files, and not below every one of them, gets the longer line,
/// and `deliver` names the file. Rejects an adapter whose `bring` passes over a notice or stops
/// its count at one, so that the owner's line reads as the line of an answer that can count; one
/// that refuses to bring where `deliver` refuses to deliver; one whose count stops at the file
/// that states none or is cleared by it; and one that opens the answering holder's file alone.
#[test]
fn an_answer_behind_the_notice_of_a_former_holder_is_brought_as_one_that_counts_for_nothing() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        shop.write("work/report-7/run/assignments/ada/report-7.md", NOTICE);
        shop.write("places/ada/report-7.1.answer", LINE);
        let overtaken = "workshop.sh: brought the answer of ada to the request report-7 under \
                         authority 1; it counts for nothing, since authority 2 is laid for the \
                         request\n";
        assert_eq!(shop.bring(), (0, overtaken.to_owned(), String::new()));
        assert_eq!(shop.calls(), CALL);
        assert_eq!(shop.receipts("brought"), ["ada.1"]);

        shop.lay("lin", 3);
        assert_eq!(shop.deliver().0, 0);
        // A file that states none stands laid behind the notice, which names version 2, and the
        // holder's own of version 3, and ahead of the one that states the highest.
        shop.lay("kai", 10);
        let none = NOTICE.replacen("- moved to version: 2\n", "", 1);
        shop.write("work/report-7/run/assignments/kai/report-7.md", &none);
        shop.lay("zed", 10);
        let line = "factory-runtime answer --request report-7 --as lin --authority 3\n";
        shop.write("places/lin/report-7.3.answer", line);
        let brought = "workshop.sh: brought the answer of lin to the request report-7 under \
                       authority 3; it counts for nothing, since authority 10 is laid for the \
                       request\n";
        assert_eq!(shop.bring(), (0, brought.to_owned(), String::new()));
        assert_eq!(shop.calls(), line.replacen("factory-runtime ", "", 1));
        assert_eq!(shop.receipts("brought"), ["ada.1", "lin.3"]);
        refused(&shop.deliver(), 3, &["kai/report-7.md states no one"]);
    });
}

/// The line on the standard error that names `path`, with the cause that part 4 of the adapter's
/// document gives, for a run of `deliver` that carries nothing.
fn unread(path: &Path, cause: &str) -> String {
    let path = path.display();
    format!("workshop.sh: {path} {cause}; nothing of report-7 is delivered\n")
}

/// Holds that nothing was delivered, and that once the successor's instruction of version 2 is laid
/// as the runtime lays it, the next `deliver` prints the line of its delivery alone. Rejects an
/// adapter that makes a copy or a receipt ahead of its refusal, and one that carries the lower
/// version along with the highest.
fn delivers_the_highest_once_it_reads(shop: &Shop) {
    assert!(shop.names("places/ada").is_empty() && shop.names("places/lin").is_empty());
    assert!(shop.receipts("delivered").is_empty());
    shop.lay("lin", 2);
    let copy = shop.path("places/lin/report-7.2.md");
    let line = format!("workshop.sh: delivered {}\n", copy.display());
    assert_eq!(shop.deliver(), (0, line, String::new()));
}

/// Part 4 of the adapter's document, status 3 of `deliver`: with the owner's instruction laid and
/// not carried yet, an entry at an instruction's name that is a link or no regular file, whoever's
/// name it is, refuses the id by the line that names it; nothing is delivered. Rejects the adapter
/// with the refusal's line taken out, which carries the owner's instruction at status 0, follows a
/// link to a file that reads and ends with another line at a file that does not; one that holds the
/// owner's and the successor's names alone; one that takes a link to a file that reads for a laid
/// file; and, for a user whom a mode binds, one that copies through a link ahead of its refusal.
#[test]
fn an_entry_that_is_no_plain_file_at_an_instructions_name_refuses_the_delivery() {
    under_each_shell(|shop| {
        for (name, lay) in [
            ("lin", "mkdir report-7.md"),
            ("lin", "ln -s absent report-7.md"),
            ("lin", "ln -s report-7.md report-7.md"),
            ("lin", ": >shut; chmod 0 shut; ln -s shut report-7.md"),
            ("lin", "ln -s ../ada/report-7.md report-7.md"),
            ("lin", "mkfifo report-7.md"),
            ("kai", "mkdir report-7.md"),
        ] {
            let shop = &Shop::new(shop.shell);
            shop.started();
            let dir = shop.path(&format!("work/report-7/run/assignments/{name}"));
            fs::create_dir(&dir).expect("make the assignment's directory");
            let mut sh = Command::new("sh");
            sh.args(["-c", lay]).current_dir(&dir);
            assert!(sh.status().expect("sh runs").success(), "{lay}");
            let line = unread(&dir.join("report-7.md"), "is a link or no regular file");
            assert_eq!(shop.deliver(), (3, String::new(), line), "{name}: {lay}");
            fs::remove_dir_all(&dir).expect("the entry goes");
            delivers_the_highest_once_it_reads(shop);
        }
    });
}

/// Part 4 of the adapter's document, status 3 of `deliver`: with the owner's instruction of version
/// 1 and the successor's of version 2 laid, `run`, the successor's and a third holder's directory
/// with no search bit, and the directory of the instructions with no read bit and with no search
/// bit, each refuse the id by the line that names the directory; nothing is delivered. `bring` sends
/// an answer over each. A directory whose name is no holder's refuses nothing. Rejects the adapter
/// with the line of `run` and the holders' directories taken out, which carries a lower version or
/// nothing at status 0; the one with the line of the instructions' directory taken out, which
/// carries both instructions with no read bit, and nothing with no search bit; one that asks for one
/// of these two rights alone, or holds the two holders alone; one that refuses at any name; and one
/// whose `bring` refuses. A mode denies nothing to the superuser: there the case ends as passed,
/// with one line that says so.
#[test]
fn a_directory_of_instructions_that_cannot_be_read_refuses_the_delivery() {
    // The mode denies its owner the listing, or this user reads past every mode.
    let probe = TempDir::new();
    let bits = |dir: &Path, mode| {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).expect("set the mode");
    };
    bits(probe.path(), 0o000);
    let listed = fs::read_dir(probe.path()).is_ok();
    bits(probe.path(), 0o700);
    if listed {
        println!("not run: this user lists a directory of mode 0, so no mode denies it a read");
        return;
    }
    under_each_shell(|shop| {
        for (dir, mode, cause) in [
            ("run", 0o600, "cannot be searched"),
            ("run/assignments/lin", 0o600, "cannot be searched"),
            ("run/assignments/kai", 0o600, "cannot be searched"),
            ("run/assignments", 0o300, "cannot be listed or searched"),
            ("run/assignments", 0o600, "cannot be listed or searched"),
        ] {
            let shop = &Shop::new(shop.shell);
            shop.started();
            shop.lay("lin", 2);
            shop.lay("kai", 1);
            let dir = shop.path("work/report-7").join(dir);
            bits(&dir, mode);
            let end = shop.deliver();
            bits(&dir, 0o700);
            assert_eq!(end, (3, String::new(), unread(&dir, cause)), "{mode:o}");
            let other = shop.path("work/report-7/run/assignments/lost+found");
            fs::create_dir(&other).expect("make a directory");
            bits(&other, 0o600);
            delivers_the_highest_once_it_reads(shop);
            let line = LINE.replace("ada", "lin").replace("1\n", "2\n");
            shop.write("places/lin/report-7.2.answer", &line);
            bits(&dir, mode);
            let end = shop.bring();
            bits(&dir, 0o700);
            assert_eq!((end.0, end.2.as_str()), (0, ""), "{mode:o}");
            assert_eq!(shop.receipts("brought"), ["lin.2"]);
        }
    });
}

/// Part 4 of the adapter's document, status 0 of `deliver`: with no directory of instructions yet,
/// and with an empty one, none is due and no line is printed. Rejects an adapter that refuses a
/// directory that does not stand, one that makes it, and one that refuses where its listing gives
/// no name.
#[test]
fn a_tree_of_instructions_that_does_not_stand_yet_ends_a_delivery_at_0() {
    under_each_shell(|shop| {
        assert_eq!(shop.start().0, 0);
        assert_eq!(shop.deliver(), (0, String::new(), String::new()));
        assert!(!shop.path("work/report-7/run").exists());
        fs::create_dir_all(shop.path("work/report-7/run/assignments")).expect("make it");
        assert_eq!(shop.deliver(), (0, String::new(), String::new()));
    });
}

/// Part 4 of the adapter's document: `bring` sends an answer whatever stands at an instruction's
/// name, here a directory at the successor's, which `deliver` refuses, and counts the versions
/// behind it. Rejects an adapter whose `bring` refuses the id as its `deliver` does, and one whose
/// count ends at the entry.
#[test]
fn an_answer_is_brought_beside_an_entry_that_refuses_the_delivery() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        let entry = shop.path("work/report-7/run/assignments/lin/report-7.md");
        fs::create_dir_all(&entry).expect("make a directory");
        shop.lay("zed", 2);
        shop.write("places/ada/report-7.1.answer", LINE);
        let line = "workshop.sh: brought the answer of ada to the request report-7 under \
                    authority 1; it counts for nothing, since authority 2 is laid for the \
                    request\n";
        assert_eq!(shop.bring(), (0, line.to_owned(), String::new()));
    });
}

/// The command that part 6 of the adapter's document gives a holder, as the document holds it, for
/// the shop's instruction.
fn documented_command() -> String {
    let text = fs::read_to_string(tree().join("adapter/README.md")).expect("the document");
    let from = text
        .find("    sed -n 's/^    ")
        .expect("the command of part 6");
    let command = text[from..]
        .split("\n\n")
        .next()
        .expect("the command's lines");
    command.replace("week-7.1", "report-7.1")
}

/// The document's command, run in the holder's place, writes from the delivered instruction the
/// answer file that `bring` takes, readable to every user under a closed umask. From a copy that
/// gives no answer line, or two, or whose last such line ends in no line feed, it ends above 0
/// with its line and leaves the standing answer as it is and no scratch name. At one that stands, a
/// file, a link to a file and a dangling link, it ends so behind the line of `dd`, and the name
/// and the bytes it leads to stand as they were. By hand: the file is the answer line and one
/// line feed. Rejects a command that renames whatever `sed` printed over a standing answer at
/// status 0, one that counts the line feeds of what `sed` printed, one that writes over a file at
/// its scratch name or through a link there, and one whose answer file a closed umask keeps from
/// the adapter's user.
#[test]
fn the_documents_command_writes_the_holders_answer_or_leaves_the_one_that_stands() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        let run = || {
            let command = format!("umask 077\n{}", documented_command());
            let mut holder = Command::new(shop.shell.0);
            holder.args(shop.shell.1).args(["-c", &command]);
            holder.current_dir(shop.path("places/ada"));
            holder.output().expect("the holder's shell runs")
        };
        let done = run();
        assert!(done.status.success(), "{done:?}");
        let answer = "places/ada/report-7.1.answer";
        assert_eq!(shop.read(answer), LINE);
        let mode = fs::metadata(shop.path(answer)).expect("the answer").mode();
        assert_eq!(mode & 0o444, 0o444);
        let none = instruction("ada", 1).replace("    factory-runtime", "factory-runtime");
        let two = format!(
            "{}    factory-runtime answer --as lin\n",
            instruction("ada", 1)
        );
        // One answer line whose line feed is cut off, and a second one whose line feed is.
        let whole = instruction("ada", 1);
        let (ahead, _) = whole.split_once(LINE).expect("the answer's line");
        let cut = format!("{ahead}{}", LINE.trim_end());
        let two_cut = two.trim_end().to_owned();
        let scratch = shop.path("places/ada/report-7.1.tmp");
        for copy in [none, two, cut, two_cut] {
            shop.write("places/ada/report-7.1.md", &copy);
            let failed = run();
            assert!(!failed.status.success(), "{copy}");
            assert_eq!(failed.stderr, b"no answer file was written\n", "{copy}");
            assert_eq!(shop.read(answer), LINE, "{copy}");
            assert!(standing(fs::symlink_metadata(&scratch)).is_none(), "{copy}");
        }
        // A scratch name that stands, over the instruction as it was delivered.
        shop.write("places/ada/report-7.1.md", &instruction("ada", 1));
        let stood = "As it was.\n";
        shop.write("outside", stood);
        for (link, bytes) in [
            ("", Some(stood)),
            ("../../outside", Some(stood)),
            ("../../absent", None),
        ] {
            match link {
                "" => shop.write("places/ada/report-7.1.tmp", stood),
                target => symlink(target, &scratch).expect("the link is laid"),
            }
            let failed = run();
            assert!(!failed.status.success(), "{link}");
            let line = b"no answer file was written\n";
            assert!(failed.stderr.ends_with(line), "{link}: {failed:?}");
            let read = standing(fs::read_to_string(&scratch));
            assert_eq!(read.as_deref(), bytes, "{link}");
            fs::remove_file(&scratch).expect("the scratch name stands");
            assert_eq!(shop.read(answer), LINE, "{link}");
        }
        assert_eq!(shop.bring().0, 0);
        assert_eq!(shop.calls(), CALL);
    });
}

/// Each command again over the same files, the holder having taken its copy away between two
/// deliveries: one request file, one copy and one call of `answer`, whose line names the request,
/// the holder and the version. A second `start` reaches the runtime, whose refusal it is, and one
/// of another change does not.
#[test]
fn a_second_run_of_each_command_does_nothing_twice() {
    under_each_shell(|shop| {
        shop.started();
        let file = "work/report-7/request.json";
        let (text, stood) = (shop.read(file), fs::metadata(shop.path(file)));
        assert_eq!(shop.start().0, 0);
        assert_eq!(
            fs::metadata(shop.path(file)).unwrap().ino(),
            stood.unwrap().ino()
        );
        let request = format!("request {}\n", shop.path(file).display());
        assert_eq!(shop.calls(), request, "the second start's own call");
        let duties = shop.read("duties.tsv");
        shop.write("duties.tsv", &duties.replace(CHANGE, "Show nothing"));
        refused(&shop.start(), 3, &["request.json"]);
        assert_eq!((shop.read(file), shop.calls()), (text, String::new()));

        assert_eq!(shop.deliver().0, 0);
        fs::remove_file(shop.path("places/ada/report-7.1.md")).expect("the copy stood");
        assert_eq!(shop.deliver(), (0, String::new(), String::new()));
        assert!(shop.names("places/ada").is_empty());
        shop.write("places/ada/report-7.1.answer", LINE);
        let line =
            "workshop.sh: brought the answer of ada to the request report-7 under authority 1\n";
        assert_eq!(shop.bring(), (0, line.to_owned(), String::new()));
        assert_eq!(shop.bring(), (0, String::new(), String::new()));
        assert_eq!(shop.calls(), CALL);
    });
}

/// A call of `answer` that does not end is ended at the bound that the script's head states, here
/// a copy of the script whose bound reads one second and whose kill follows two seconds behind it,
/// and one that ends above 0 ends the run: each leaves no receipt, so the next run sends the answer
/// again. A call that ignores the bound's first signal is killed, and its line names the bound too.
/// The call runs outside the places. Rejects a call from the holder's place, where the adapter
/// stands when it has read the answer.
#[test]
fn an_answer_that_fails_or_does_not_end_leaves_no_receipt() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        shop.write("places/ada/report-7.1.answer", LINE);
        let text = fs::read_to_string(tree().join("adapter/workshop.sh")).expect("the adapter");
        let bounds = "\nANSWER_SECONDS=30\nKILL_SECONDS=5\n";
        assert_eq!(text.matches(bounds).count(), 1);
        let text = text.replace(bounds, "\nANSWER_SECONDS=1\nKILL_SECONDS=2\n");
        shop.write("bounded.sh", &text);
        shop.stand_in("exec sleep 60");
        let end = shop.run_text(&shop.path("bounded.sh"), &["bring", "profile.json", ID]);
        refused(&end, 1, &["answer", "TERM at 1 seconds", "KILL 2 seconds"]);
        // The shell may say on a line of its own that the bound's process was killed.
        shop.stand_in("trap '' TERM\nexec sleep 60");
        let end = shop.run_text(&shop.path("bounded.sh"), &["bring", "profile.json", ID]);
        let line = "its bound, TERM at 1 seconds and KILL 2 seconds behind it\n";
        assert_eq!((end.0, end.1.as_str()), (1, ""), "{}", end.2);
        assert!(end.2.ends_with(line), "{}", end.2);
        shop.stand_in("exit 7");
        refused(&shop.bring(), 1, &["answer", "status 7"]);
        assert!(shop.receipts("brought").is_empty());
        // The runtime works in no directory that a holder writes in, the places among them.
        shop.stand_in(&format!("pwd -P >'{}'", shop.path("where").display()));
        assert_eq!(shop.bring().0, 0);
        assert_eq!(shop.receipts("brought"), ["ada.1"]);
        assert_eq!(shop.calls(), CALL.repeat(4));
        let at = shop.read("where");
        assert!(!Path::new(&at).starts_with(shop.path("places")), "{at}");
    });
}

/// Part 4 of the adapter's document: a call of `answer` that fails ends the run of `bring` at 1 at
/// once, and its other answers wait for the next run. By hand: with an answer of each holder due,
/// the run makes one call and leaves no receipt, and the next run brings both. Rejects an adapter
/// that goes on to the next answer and ends at 1 behind it, one that writes a receipt of the
/// failed call, and one that drops the answers that waited.
#[test]
fn a_failed_answer_ends_the_run_ahead_of_the_next_answer() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        shop.lay("lin", 2);
        assert_eq!(shop.deliver().0, 0);
        shop.write("places/ada/report-7.1.answer", LINE);
        let line = "factory-runtime answer --request report-7 --as lin --authority 2\n";
        shop.write("places/lin/report-7.2.answer", line);
        shop.stand_in("exit 7");
        refused(&shop.bring(), 1, &["answer ended at status 7"]);
        assert_eq!(shop.calls().matches('\n').count(), 1);
        assert!(shop.receipts("brought").is_empty());
        shop.stand_in("");
        assert_eq!(shop.bring().0, 0);
        assert_eq!(shop.receipts("brought"), ["ada.1", "lin.2"]);
    });
}

/// An entry at the result's path ends the update for the adapter, whatever the entry holds.
#[test]
fn an_update_that_ended_is_delivered_and_brought_nothing() {
    under_each_shell(|shop| {
        shop.started();
        assert_eq!(shop.deliver().0, 0);
        shop.write("places/ada/report-7.1.answer", LINE);
        shop.lay("lin", 2);
        shop.write("work/report-7/run/result.json", "no result\n");
        for end in [shop.deliver(), shop.bring()] {
            let line = "workshop.sh: the update report-7 has ended; nothing is left to do\n";
            assert_eq!(end, (0, line.to_owned(), String::new()));
        }
        assert!(shop.names("places/lin").is_empty());
        assert_eq!(shop.calls(), "");
    });
}

/// A child of a stack case, the leader of a process group that ends with it. Once the child is
/// reaped its number can name another group, so nothing is signalled then.
struct Group {
    child: Child,
    reaped: bool,
}

impl Drop for Group {
    fn drop(&mut self) {
        if !self.reaped {
            let _ = kill_process_group(Pid::from_child(&self.child), Signal::KILL);
            let _ = self.child.wait();
        }
    }
}

/// The made-up factory of `adapter/example` with the build under test as its runtime, in a
/// namespace of its own whose worker runs the reference client's two scripts.
struct Factory {
    _worker: Group,
    shop: Shop,
    namespace: String,
}

impl Factory {
    async fn new(case: &str, edit: impl Fn(&mut Value)) -> Factory {
        let shop = Shop {
            dir: TempDir::new(),
            shell: SHELLS[0],
        };
        for dir in ["board", "places/ada", "places/lin"] {
            fs::create_dir_all(shop.path(dir)).expect("make a directory");
        }
        for name in [
            "profile.json",
            "duties.tsv",
            "holders.tsv",
            "board/dashboard.md",
        ] {
            fs::copy(tree().join("adapter/example").join(name), shop.path(name)).expect(name);
        }
        for name in ["apply.sh", "verify.sh"] {
            fs::copy(example(name), shop.path(name)).expect(name);
        }
        let runtime = env!("CARGO_BIN_EXE_factory-runtime");
        let mut profile = serde_json::from_str(&shop.read("profile.json")).expect("a profile");
        edit(&mut profile);
        profile["runtime"]["binary"] = json!(runtime);
        profile["runtime"]["sha256"] = json!(sum(Path::new(runtime)));
        shop.write("profile.json", &profile.to_string());
        let namespace = support::namespace(case);
        support::client(&namespace).await;
        let mut worker = Command::new(runtime);
        worker.args([
            "worker",
            "--apply",
            "sh apply.sh",
            "--verify",
            "sh verify.sh",
        ]);
        let worker = group(worker.current_dir(shop.path("")), &namespace);
        Factory {
            _worker: worker,
            shop,
            namespace,
        }
    }

    fn adapter(&self, words: &[&str]) -> Command {
        let mut command = Command::new("sh");
        command.arg(tree().join("adapter/workshop.sh")).args(words);
        command.current_dir(self.shop.path(""));
        command
    }

    /// Runs the adapter once in the case's namespace, prints how it ended and returns its status.
    fn run(&self, words: &[&str]) -> i32 {
        let mut command = self.adapter(words);
        let output = command.env("TEMPORAL_NAMESPACE", &self.namespace).output();
        let output = output.expect("sh runs");
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let (out, errors) = (text(&output.stdout), text(&output.stderr));
        let status = output.status.code().expect("the adapter ends by no signal");
        println!("{words:?}: {status}\n{out}{errors}");
        status
    }

    /// Delivers until `file` stands in the factory, each run at status 0 and with a `bring` at
    /// status 0 behind it, and fails the case at `until`.
    fn delivered(&self, id: &str, file: &str, until: Instant) {
        while !self.shop.path(file).exists() {
            assert!(Instant::now() < until, "{file} is not there in time");
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(self.run(&["deliver", "profile.json", id]), 0);
            assert_eq!(self.run(&["bring", "profile.json", id]), 0);
        }
    }

    /// The result of the update `id`.
    fn result(&self, id: &str) -> Value {
        let text = self.shop.read(&format!("work/{id}/run/result.json"));
        serde_json::from_str(&text).expect("the result is JSON")
    }
}

fn group(command: &mut Command, namespace: &str) -> Group {
    command.env("TEMPORAL_NAMESPACE", namespace);
    let child = command.stdin(Stdio::null()).process_group(0).spawn();
    Group {
        child: child.expect("the process starts"),
        reaped: false,
    }
}

/// Waits for `start` to end and returns its status, and fails the case at `until`.
fn ended(start: &mut Group, until: Instant) -> Option<i32> {
    loop {
        if let Some(status) = start.child.try_wait().expect("look at the process") {
            start.reaped = true;
            return status.code();
        }
        assert!(Instant::now() < until, "the update did not end in time");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The whole path: from the made-up table, holders' file and profile to `completed`, behind the
/// answer file that the owner copies out of its delivered instruction; and each command once more
/// behind the end, which leaves the one result as it was.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_runs_from_the_table_to_completed_behind_the_owners_own_answer() {
    let id = "workshop-1";
    let factory = Factory::new(id, |_| {}).await;
    let shop = &factory.shop;
    let start = ["start", "profile.json", "build-report", id];
    // The profile's deadline of the request, with ten seconds for the reply behind it.
    let until = Instant::now() + Duration::from_secs(130);
    let mut started = group(&mut factory.adapter(&start), &factory.namespace);
    let copy = "places/ada/workshop-1.1.md";
    while !shop.path("work/workshop-1/request.json").exists() {
        assert!(Instant::now() < until, "no request was written");
        std::thread::sleep(Duration::from_millis(50));
    }
    factory.delivered(id, copy, until);
    assert_eq!(shop.read("board/dashboard.md"), "# Dashboard\n");
    let line = "factory-runtime answer --request workshop-1 --as ada --authority 1\n";
    assert!(shop.read(copy).contains(&format!("\n    {line}")));
    shop.write("places/ada/workshop-1.1.answer", line);
    assert_eq!(factory.run(&["bring", "profile.json", id]), 0);
    assert_eq!(ended(&mut started, until), Some(0));
    let result = factory.result(id);
    assert_eq!(result["outcome"], "completed", "{result}");
    assert_eq!(result["answered_by"], "ada", "{result}");
    let board =
        "# Dashboard\n- Show the count of builds that passed this week (request workshop-1)\n";
    assert_eq!(shop.read("board/dashboard.md"), board);

    assert_eq!(factory.run(&start), 1);
    assert_eq!(factory.run(&["deliver", "profile.json", id]), 0);
    assert_eq!(factory.run(&["bring", "profile.json", id]), 0);
    assert_eq!(factory.result(id), result);
    assert_eq!(shop.read("board/dashboard.md"), board);
    assert_eq!(
        shop.names("places/ada"),
        ["workshop-1.1.answer", "workshop-1.1.md"]
    );
    assert!(shop.names("places/lin").is_empty());
}

/// Two instructions delivered and never answered: the owner's, and the successor's behind the
/// duty's deadline, with a `bring` behind each delivery. The update fails at its assignment, and
/// no answer was brought. Rejects an adapter that answers on a delivery, or that reads a receipt
/// or an instruction as an answer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_whose_instructions_are_delivered_and_never_answered_fails_at_assignment() {
    let id = "workshop-2";
    // The handoff's install has the 28 seconds between the two deadlines, as in the handoff case
    // of tests/stack_update.rs.
    let factory = Factory::new(id, |profile| {
        profile["duty_deadline_seconds"] = json!(6);
        profile["deadline_seconds"] = json!(34);
    })
    .await;
    let shop = &factory.shop;
    let start = ["start", "profile.json", "build-report", id];
    let until = Instant::now() + Duration::from_secs(44);
    let mut started = group(&mut factory.adapter(&start), &factory.namespace);
    while !shop.path("work/workshop-2/request.json").exists() {
        assert!(Instant::now() < until, "no request was written");
        std::thread::sleep(Duration::from_millis(50));
    }
    for (copy, version) in [
        ("places/ada/workshop-2.1.md", "- authority: 1\n"),
        ("places/lin/workshop-2.2.md", "- authority: 2\n"),
    ] {
        factory.delivered(id, copy, until);
        assert!(shop.read(copy).contains(version), "{copy}");
        assert_eq!(factory.run(&["bring", "profile.json", id]), 0);
    }
    assert_eq!(ended(&mut started, until), Some(1));
    let result = factory.result(id);
    assert_eq!(result["outcome"], "failed", "{result}");
    assert_eq!(result["failed_stage"], "assignment", "{result}");
    assert_eq!(result.get("answered_by"), None, "{result}");
    assert_eq!(shop.names("places/ada"), ["workshop-2.1.md"]);
    assert_eq!(shop.names("places/lin"), ["workshop-2.2.md"]);
    assert_eq!(shop.names("work/workshop-2/delivered"), ["ada.1", "lin.2"]);
    assert!(shop.names("work/workshop-2/brought").is_empty());
    assert_eq!(shop.read("board/dashboard.md"), "# Dashboard\n");
}
