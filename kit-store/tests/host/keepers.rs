//! The two keepers of a channel in the lines on a freeze and on a wait that no rule knows.

use super::*;

const BOTH: &str =
    "The keeper of the channel looks at it each day, or the second keeper where that one is absent, and ";
const HAND: &str = "calls `lift` where its reason holds no more";
const HARM: &str = "ends the harm of tool release 1 by a cure, by `go-back` at each campaign that it hits, or by `lift` with --right WHY";

impl Fleet {
    fn freeze_now(&self) -> Value {
        body(&self.host.dir.join("channel/head.json"))["frozen"].take()
    }

    /// The one line that names the keepers, in `fleet` and in `advance`.
    fn keepers(&self) -> Option<String> {
        let one = |said: String| {
            let lines = said
                .lines()
                .filter(|line| line.contains("No hour ends this"));
            let lines: Vec<_> = lines.collect();
            assert!(lines.len() < 2, "{said}");
            let line = lines.first()?.split_once("No hour ends this ");
            line.map(|(_, line)| line.to_owned())
        };
        let (fleet, advance) = (one(self.says()), one(self.advance()));
        assert_eq!(fleet, advance);
        fleet
    }
}

#[test]
fn each_freeze_names_its_keepers_and_the_act_and_stays() {
    let fleet = Fleet::new();
    let path = fleet.host.dir.join("channel/head.json");
    let over = "finds who wrote the head by the other key, ends that access to the channel, and calls `lift` behind the check by two roles";
    let forms = [
        (json!(["tool", "tool 1"]), "it loses rows", vec![HARM]),
        (json!(["tool", "tool 1 +"]), "a week", vec![HAND, HARM]),
        (json!(["*"]), "a week", vec![HAND]),
        (
            json!(["*"]),
            "over the head by the key 0123456789ab. a doubt",
            vec![over],
        ),
    ];
    for (kits, why, acts) in forms {
        for minutes in [60, 25 * 60, 9 * 24 * 60] {
            let mut head = body(&path);
            head["frozen"] = json!({"kits": kits, "at": ago(minutes).trim(), "why": why});
            head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
            sign_head(&fleet.host, &head);
            let line = fleet.keepers().unwrap_or_else(|| panic!("{why}"));
            assert!(line.starts_with(&format!("freeze. {BOTH}")), "{line}");
            assert!(acts.iter().all(|act| line.contains(act)), "{line}");
            let one = line.matches("calls `lift`").count() == usize::from(acts[0] != HARM);
            assert!(one && !line.contains(" by 20"), "{line}");
            assert_eq!(fleet.freeze_now()["kits"], kits, "{why}");
        }
    }
}

/// Rejects a second freeze that takes the act of the first one away, or that puts an hour of its own on it.
#[test]
fn a_second_freeze_takes_no_act_from_the_first() {
    let fleet = Fleet::new();
    let out = fleet.call("stop", &["tool", "1", "it loses rows"]);
    let said = text(&out.stderr);
    assert!(
        !out.status.success() && said.contains(BOTH) && said.contains(HARM),
        "{said}"
    );
    let said = fleet.publish("freeze", &["a week for another kit"]);
    assert!(said.contains(BOTH), "{said}");
    let line = fleet.keepers().unwrap();
    assert!(line.contains(HAND) && line.contains(HARM), "{line}");
}

#[test]
fn a_harm_behind_a_lift_is_no_freeze_and_a_cure_that_stands_ends_the_line() {
    let fleet = Fleet::new();
    assert!(!fleet
        .call("stop", &["tool", "1", "it loses rows"])
        .status
        .success());
    fleet.publish("lift", &["tool"]);
    assert_eq!(fleet.freeze_now()["kits"], json!(["tool 1"]));
    let line = fleet.keepers().unwrap();
    assert!(line.starts_with("harm. ") && line.contains(HARM), "{line}");
    assert!(!line.contains(HAND), "{line}");

    fleet.ship(2, "h1");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("tool release 2 stands"), "{said}");
    assert!(!said.contains("No hour ends this"), "{said}");
    assert_eq!(
        [fleet.freeze_now(), json!(fleet.keepers())],
        [Value::Null, Value::Null]
    );
}

/// `go-back` refuses the store's own program.
#[test]
fn no_line_names_go_back_for_the_stores_own_release() {
    let fleet = Fleet::new();
    let tree = fleet.tree("made-store", "echo release 1");
    fleet.publish(
        "ship",
        &[
            "kit-store",
            "v1",
            &tree,
            "says",
            "test",
            "--stages",
            "h1 / *",
        ],
    );
    fleet.head_with("kit-store", |row| {
        let named = row["staged"]["release"].take();
        *row = json!({"stands": named});
    });
    let out = fleet.call("stop", &["kit-store", "1", "a fault"]);
    let said = text(&out.stderr);
    assert!(!out.status.success(), "{said}");
    let line = fleet.keepers().unwrap();
    for said in [&said, &line] {
        assert!(!said.contains("go-back"), "{said}");
        assert!(
            said.contains("ends the harm of kit-store release 1 by a cure, or by `lift`"),
            "{said}"
        );
    }
    let back = fleet.on(1, &["go-back", "this-host", "kit-store", "1", "a fault"]);
    assert!(!back.status.success(), "{back:?}");
}

/// Release 3 waits for a reason that no rule knows, and release 2 waits for release 3. The kind in the data is the measure.
#[test]
fn fleet_names_the_keepers_for_each_release_of_the_kind_unknown() {
    let (fleet, _) = owed::five_pages();
    for name in ["second", "third"] {
        let stages = ["--stages", "h1 / *", "--rest", "60"];
        fleet.ship_draft(&fleet.draft(name, name), &stages);
        fleet.pass(1);
    }
    let named = || {
        let said = fleet.says();
        let line = |n: u64| {
            let start = format!("page release {n} waits for `unknown`");
            let line = said.lines().find(|line| line.contains(&start));
            line.is_some_and(|line| {
                line.contains("The keeper of the channel reads that and gives it to the one whom it names, or the second keeper does")
            })
        };
        [2, 3].map(line)
    };
    let kinds = || [2, 3].map(|n| fleet.host.row("page", n)["kind"] == "unknown");
    assert_eq!([named(), kinds()], [[false; 2]; 2]);
    change(&fleet.host.dir.join("channel/hosts/h1.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        let mut third = trials.iter_mut().filter(|trial| trial["release"] == 3);
        let third = third.next().unwrap();
        (third["kind"], third["why"]) = ("unknown".into(), "a new reason".into());
        third["since"] = Value::Null;
    });
    assert_eq!([named(), kinds()], [[true; 2]; 2]);
}

/// Runs the one `rotate` call between the backticks of SAID in a shell.
fn runs_the_call(fleet: &Fleet, said: &str) -> Output {
    let call = said
        .split('`')
        .find_map(|word| word.strip_prefix("kit-store rotate "));
    let call = call.unwrap_or_else(|| panic!("{said}"));
    let program = fleet.host.command().get_program().to_owned();
    let mut shell = Command::new("sh");
    shell.args(["-c", &format!("exec \"$0\" rotate {call}")]);
    shell.arg(program).output().unwrap()
}

/// A `rotate` ends behind its first write or ahead of its last one. Rejects a fault without the exact call, one that names a key of another change,
/// and a `fleet` that is silent while the timers rest.
#[test]
fn a_rotate_that_was_cut_off_names_its_call_and_who_makes_it() {
    for signed in [false, true] {
        let fleet = Fleet::new();
        let host = &fleet.host;
        let place = host.dir.join("the publisher's keys");
        fs::create_dir(&place).unwrap();
        let first = place.join("first");
        fs::copy(host.dir.join("key"), &first).unwrap();
        let [first, second, third] =
            ["first", "second", "third"].map(|name| place.join(name).to_str().unwrap().to_owned());
        let file = host.path("channel.json");
        let changes = |key: &str, next: &str| {
            host.ok(&["key", next]);
            let (file, head) = (Path::new(&file), host.dir.join("channel/head.json"));
            let before = [file, &head].map(|path| fs::read(path).unwrap());
            host.ok(&["rotate", file.to_str().unwrap(), key, next]);
            fs::write(file, &before[0]).unwrap();
            if !signed {
                fs::write(head, &before[1]).unwrap();
            }
        };
        let try_advance = |key: &str| host.command().args(["advance", &file, key]).output();
        let quiet = || !fleet.says().contains("leads from this key");
        let copy = host.path("copy.json");
        fs::copy(&file, &copy).unwrap();
        assert!(quiet());
        for (key, next) in [(&first, &second), (&second, &third)] {
            changes(key, next);
            let out = try_advance(key).unwrap();
            let said = text(&out.stderr);
            assert!(!out.status.success(), "{said}");
            assert!(said.contains("Its last try began at 20"), "{said}");
            let roles = "Behind an hour the keeper of the channel makes it, or the second keeper where that one is absent";
            let fleet_says = fleet.says();
            let open = format!("`kit-store rotate '{file}' KEY NEW-KEY`");
            assert!(said.contains(roles), "{said}");
            assert!(
                fleet_says.contains(&open) && fleet_says.contains(roles),
                "{fleet_says}"
            );
            let done = runs_the_call(&fleet, &said);
            assert!(done.status.success(), "{said}: {done:?}");
            assert!(quiet());
            assert!(try_advance(next).unwrap().status.success());
        }
        // The records of both later keys contain the first one.
        let out = host.command().args(["advance", &copy, &first]).output();
        let said = text(&out.unwrap().stderr);
        let names = |path: &str| said.contains(&path.replace('\'', r"'\''"));
        assert!(names(&second) && !names(&third), "{said}");
        // A key file in another place is not guessed.
        fs::rename(&second, host.dir.join("second")).unwrap();
        let out = host.command().args(["advance", &copy, &first]).output();
        let said = text(&out.unwrap().stderr);
        assert!(
            said.contains(" NEW-KEY`") && !said.contains("last try"),
            "{said}"
        );
    }
}
