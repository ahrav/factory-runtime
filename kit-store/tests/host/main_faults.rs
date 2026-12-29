//! Nine claims about faults on `main`, each as one case that prints what every command says.

use super::edge::{said, words, BOTH, FIRST};
use super::*;

fn tell(what: &str, out: &Output) {
    println!("$ {what}\n  status {:?}", out.status.code());
    for line in text(&[&out.stdout[..], &out.stderr].concat()).lines() {
        println!("  | {line}");
    }
}

fn row(what: &str, row: &Value) {
    println!("$ {what}\n  | {row}");
}

impl Fleet {
    fn tells(&self, n: u32, words: &[&str]) -> Output {
        let out = self.on(n, words);
        tell(&format!("h{n}: {}", words.join(" ")), &out);
        out
    }

    fn launches(&self, n: u32) -> Option<i32> {
        let out = Command::new(self.launcher(n)).arg("x").output();
        match out {
            Ok(out) => {
                tell(&format!("launcher of c{n}"), &out);
                out.status.code()
            }
            Err(why) => {
                println!("$ launcher of c{n}\n  | {why}");
                None
            }
        }
    }

    fn rejoins(&self, n: u32, change_it: &dyn Fn(&mut Value)) {
        let file = self.host.dir.join(format!("c{n}.json"));
        change(&file, change_it);
        println!("  join file: {}", fs::read_to_string(&file).unwrap());
        self.tells(n, &["join", file.to_str().unwrap()]);
    }

    fn data(&self) -> Value {
        let mut command = self.host.command();
        let out = command
            .args(["fleet", &self.host.path("channel.json"), "--json"])
            .output()
            .unwrap();
        println!("$ fleet --json: status {:?}", out.status.code());
        serde_json::from_slice(&out.stdout).unwrap()
    }
}

/// The check `more` passes where `$TREE/bin/tool probe` prints a line that starts with `release 2`.
fn stricter(join: &mut Value) {
    join["checks"]["more"] = "newer".into();
}

fn further(join: &mut Value) {
    join["checks"]["more"] = "says".into();
}

fn contract(join: &mut Value) {
    join["contract"] = "v2".into();
}

#[test]
fn mf1_effective_behind_a_renewed_join() {
    for (name, by) in [
        ("contract", &contract as &dyn Fn(&mut Value)),
        ("checks", &further),
    ] {
        println!("==== 1 {name}");
        let fleet = Fleet::new();
        fleet.takes("tool", &said(BOTH, FIRST));
        fleet.launches(1);
        fleet.tells(1, &["effective", "c1", "tool"]);
        fleet.rejoins(1, by);
        fleet.launches(1);
        fleet.tells(1, &["effective", "c1", "tool"]);
        fleet.tells(1, &["pass"]);
        fleet.launches(1);
        fleet.tells(1, &["effective", "c1", "tool"]);
        fleet.tells(1, &["status"]);
    }
}

#[test]
fn mf2_effective_of_a_tree_ahead_of_its_first_lay() {
    for name in ["mode 000", "no JSON"] {
        println!("==== 2 {name}");
        let fleet = Fleet::new();
        fleet.takes("tool", &said(BOTH, FIRST));
        let dir = &fleet.host.dir;
        let words = dir.join("said/c9");
        directory(&words).unwrap();
        fs::write(words.join("KIT-STORE-HOLD"), "a long run\n").unwrap();
        open_all(&dir.join("said"));
        std::os::unix::fs::symlink(dir.join("said"), dir.join("store-1/words")).unwrap();
        directory(dir.join("files")).unwrap();
        let join = json!({"campaign": "c9", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
            "tree": fleet.host.path("files/tool")});
        let file = fleet.host.path("c9.json");
        fs::write(&file, join.to_string()).unwrap();
        fleet.tells(1, &["join", &file]);
        fleet.tells(1, &["pass"]);
        fleet.tells(1, &["status"]);
        let look = |when: &str| {
            println!("-- {when}");
            fleet.tells(1, &["effective", "c9", "tool"]);
            let out = fleet.on(1, &["effective", "c9", "tool", "--json"]);
            let said: Value = serde_json::from_slice(&out.stdout).unwrap();
            row("effective --json", &said);
            println!(
                "  names policy.json: {}",
                said.to_string().contains("policy")
            );
        };
        look("sound policy.json");
        let policy = dir.join("store-1/store/c9.tool/subscriptions/c9/tool/policy.json");
        if name == "no JSON" {
            fs::write(&policy, "{").unwrap();
        } else {
            fs::set_permissions(&policy, Permissions::from_mode(0)).unwrap();
        }
        look("policy.json broken, ahead of a pass");
        fleet.tells(1, &["pass"]);
        look("policy.json broken, behind a pass");
        fleet.tells(1, &["status"]);
        // The hold ends, and the same fault stays.
        fs::remove_file(words.join("KIT-STORE-HOLD")).unwrap();
        fleet.tells(1, &["pass"]);
        look("the hold has ended");
        println!("  laid: {}", dir.join("files/tool/bin/tool").exists());
    }
}

/// Release 1 stands and release 2 comes, then the join refuses release 1 and release 2 is stopped.
fn refused_way_back(direct: bool, by_checks: bool) {
    println!("==== 3 and 4: direct {direct}, by checks {by_checks}");
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["build"] = "build 2".into();
    let first =
        body(&fleet.host.dir.join("channel/tool/releases/1.json"))["release"]["digest"].clone();
    let renew = |n: u32| match by_checks {
        true => fleet.rejoins(n, &stricter),
        false => fleet.rejoins(n, &contract),
    };
    script(
        &fleet.host.dir.join("newer"),
        "\"$TREE/bin/tool\" probe | grep -q '^release 2' || { echo it is older than release 2; exit 1; }",
    );
    let checks = if by_checks { "says,more" } else { "says" };
    // The contract changes with the release, so the joins go ahead of it.
    if !by_checks {
        (1..=5).for_each(renew);
    }
    let version = if by_checks { "v1" } else { "v2" };
    if direct {
        let made = fleet.component("tool", "2", &own);
        let mut call = made.words();
        script(&Path::new(call[5]).join(".kit/checks/more"), "exit 0");
        open_all(Path::new(call[5]));
        (call[4], call[6]) = (version, checks);
        fleet.checked("channel", &call);
        fleet.round();
        fleet.checked("channel", &words(&fleet.act("tool", &[])));
        fleet.round();
    } else {
        let two = fleet.tree("two", "echo release 2 \"$@\"");
        script(&Path::new(&two).join(".kit/checks/more"), "exit 0");
        open_all(Path::new(&two));
        fleet.publish("ship", &["tool", version, &two, checks, "--urgent", "made"]);
        fleet.settle();
    }
    if by_checks {
        (1..=5).for_each(renew);
        fleet.round();
    }
    println!("runs {:?}", fleet.runs());
    tell(
        "stop tool 2",
        &fleet.call("stop", &["tool", "2", "it loses rows"]),
    );
    fleet.round();
    (1..=5).for_each(|n| fleet.reports(n));
    println!("runs {:?}", fleet.runs());
    fleet.tells(1, &["status"]);
    println!("approved: the tree of release 1, {first}");
    fleet.expect(&[[
        "h1",
        "c1",
        owed::DAY,
        "tool",
        first.as_str().unwrap(),
        owed::DAY,
    ]]);
    let mut command = fleet.host.command();
    let out = command
        .args([
            "owed",
            &fleet.host.path("expected"),
            &fleet.host.path("channel.json"),
        ])
        .output()
        .unwrap();
    tell("owed", &out);
    row("owed --json", &fleet.owed(true)["c1"]);
    for stays in fleet.data()["channels"][0]["stays"].as_array().unwrap() {
        println!("  | {stays}");
    }
    tell("advance", &fleet.call("advance", &[]));
}

#[test]
fn mf3_mf4_the_refused_way_back() {
    refused_way_back(false, false);
    refused_way_back(false, true);
    refused_way_back(true, true);
}

#[test]
fn mf5_two_campaigns_of_one_host_hold_a_stage() {
    // The hand is with the second campaign, and then with the first one.
    for (waits, hand) in [("one", "two"), ("two", "one")] {
        println!("==== 5: {waits} waits, {hand} needs a hand");
        let fleet = pages(&[&["one", "two"], &["three"]]);
        let everyone = ["--urgent", "made", "--rest", "1"];
        assert!(fleet.ship_page("first", &everyone).status.success());
        for _ in 0..2 {
            (1..=2).for_each(|n| drop(fleet.pass(n)));
            (1..=2).for_each(|n| fleet.age(n, 5));
        }
        (1..=2).for_each(|n| drop(fleet.pass(n)));
        println!("{}", fleet.advance());
        script(
            &fleet.host.dir.join("busy"),
            "echo a set is at work; exit 1",
        );
        let file = fleet.host.dir.join(format!("{waits}.json"));
        change(&file, |join| join["ready"] = "busy".into());
        fleet.tells(1, &["join", file.to_str().unwrap()]);
        fs::write(
            fleet.host.dir.join(format!("text/{hand}/page/PAGE.md")),
            "mine",
        )
        .unwrap();
        assert!(fleet
            .ship_page("second", &["--stages", "h1 / *", "--rest", "60"])
            .status
            .success());
        fleet.pass(1);
        fleet.reports(1);
        fleet.tells(1, &["status"]);
        tell("advance", &fleet.call("advance", &[]));
        println!("$ fleet\n{}", fleet.says());
        println!(
            "trials of h1: {}",
            json_at(&fleet.host.dir.join("channel/hosts/h1.json"))["trials"]
        );
        println!(
            "trials of fleet --json: {}",
            fleet.data()["channels"][0]["trials"]
        );
    }
}

#[test]
fn mf6_leave_and_join_behind_an_activation() {
    println!("==== 6 a campaign");
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.launches(1);
    fleet.tells(1, &["leave", "c1", "tool"]);
    println!("  launcher there: {}", fleet.launcher(1).exists());
    let file = fleet.host.path("c1.json");
    fleet.tells(1, &["join", &file]);
    fleet.launches(1);
    fleet.tells(1, &["pass"]);
    fleet.launches(1);
    fleet.tells(1, &["effective", "c1", "tool"]);
    println!("-- the same with `enroll`");
    fleet.tells(1, &["leave", "c1", "tool"]);
    fleet.tells(1, &["enroll", &file]);
    fleet.tells(1, &["pass"]);
    fleet.launches(1);
    println!("-- `join` while the channel has no head");
    fleet.tells(1, &["leave", "c1", "tool"]);
    let head = fleet.host.dir.join("channel/head.json");
    fs::rename(&head, head.with_extension("away")).unwrap();
    fleet.tells(1, &["join", &file]);
    println!("  launcher there: {}", fleet.launcher(1).exists());
    fs::rename(head.with_extension("away"), &head).unwrap();
    fleet.tells(1, &["join", &file]);
    fleet.launches(1);
}

fn leaves_itself(direct: bool) {
    println!("==== 6 the store's own kit, direct {direct}");
    let fleet = Fleet::new();
    let host = &fleet.host;
    let tree = host.dir.join("self");
    let own = tree.join(format!("bin/kit-store-{}", std::env::consts::ARCH));
    directory(own.parent().unwrap()).unwrap();
    copy_program(PROGRAM, &own);
    File::append(&own, b"one");
    host.mark(&tree);
    let words = [
        "kit-store",
        "v1",
        tree.to_str().unwrap(),
        "self-test",
        "--urgent",
        "made",
    ];
    println!("{}", fleet.publish("ship", &words));
    fleet.pass(1);
    fleet.pass(1);
    if direct {
        fleet.takes("tool", &said(BOTH, FIRST));
        let tool = fleet.row_of("tool");
        fleet.head_with("kit-store", |row| {
            println!("  row: {row}");
            // The publisher refuses `ship --direct kit-store`, so the head says it by hand.
            if row["stands"].is_null() {
                row["stands"] = row["staged"]["release"].take();
                row.as_object_mut().unwrap().remove("staged");
            }
            row["direct"] = tool["direct"].clone();
            row["direct"]["active"]["release"] = row["stands"].clone();
        });
        fleet.pass(1);
        println!("  row: {}", fleet.row_of("kit-store"));
        let out = fleet.author(
            &fleet
                .component("kit-store", "2", &said(BOTH, FIRST))
                .words(),
        );
        tell("ship --direct kit-store", &out);
    }
    let link = host.dir.join("store-1/program");
    let look = || {
        let to = fs::read_link(&link).unwrap();
        let below = to.strip_prefix(host.dir.join("store-1"));
        println!("  store/program -> {below:?}, stands: {}", to.exists());
    };
    look();
    fleet.tells(1, &["leave", "this-host", "kit-store"]);
    look();
    fleet.launches(1);
    fleet.tells(1, &["status"]);
    let unit = Command::new(&link)
        .args(["pass", &host.path("store-1")])
        .env("HOME", &host.dir)
        .output();
    println!("$ store/program pass\n  | {unit:?}");
    fleet.tells(1, &["pass"]);
    look();
    let file = host.path("channel.json");
    fleet.tells(1, &["setup", &file]);
    look();
    fleet.launches(1);
}

#[test]
fn mf6_the_store_leaves_its_own_kit() {
    leaves_itself(false);
    leaves_itself(true);
}

#[test]
fn mf7_setup_without_the_directory_joins() {
    println!("==== 7");
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    println!("launcher: {}", host.start());
    fs::rename(host.dir.join("store/joins"), host.dir.join("joins-away")).unwrap();
    let look = || {
        let link = host.dir.join("work/kit");
        let there = |path: &str| host.dir.join(path).symlink_metadata().is_ok();
        println!(
            "  link stands: {}, leads somewhere: {}",
            there("work/kit"),
            link.exists()
        );
        println!(
            "  launcher stands: {}, store stands: {}",
            there("work/tool"),
            there("store")
        );
        let out = Command::new(host.dir.join("work/tool"))
            .arg("x")
            .output()
            .unwrap();
        tell("launcher", &out);
    };
    let run = |words: &[&str]| {
        let store = host.path("store");
        let all = [
            &["--no-units", "--top", &store, "--host", "made-host"],
            words,
        ]
        .concat();
        tell(
            &words.join(" "),
            &host.command().args(all).output().unwrap(),
        );
    };
    look();
    run(&["setup", &host.path("channel.json")]);
    run(&["status"]);
    look();
    run(&["remove"]);
    look();
}

#[test]
fn mf8_a_pass_where_tmp_is_a_link() {
    for by in ["pass", "setup"] {
        println!("==== 8 {by}");
        let host = Host::new();
        let other = host.dir.join("other");
        directory(other.join("deep")).unwrap();
        fs::write(other.join("one"), "mine").unwrap();
        fs::write(other.join("deep/two"), "mine").unwrap();
        fs::remove_dir_all(host.dir.join("store/tmp")).unwrap();
        std::os::unix::fs::symlink(&other, host.dir.join("store/tmp")).unwrap();
        let list = || {
            let mut names: Vec<_> = fs::read_dir(&other)
                .unwrap()
                .flatten()
                .map(|e| e.file_name())
                .collect();
            names.sort();
            println!("  the other directory holds {names:?}");
        };
        list();
        let store = host.path("store");
        let mut all = vec!["--no-units", "--top", &store, "--host", "made-host", by];
        let channel = host.path("channel.json");
        if by == "setup" {
            all.push(&channel);
        }
        tell(by, &host.command().args(all).output().unwrap());
        list();
        let tmp = host.dir.join("store/tmp").symlink_metadata().unwrap();
        println!("  store/tmp is a link still: {}", tmp.is_symlink());
    }
}

/// The number of the call by the first process that reads the directory `store` of the store, in what `strace -f -y` wrote.
fn first_look(trace: &str, dir: &str) -> usize {
    let calls = trace.lines().filter(|line| line.contains("getdents64("));
    let mine: Vec<_> = calls.collect();
    let at = mine
        .iter()
        .position(|line| line.contains(&format!("<{dir}>")))
        .expect("a look at the directory");
    let pid = mine[at].split_whitespace().next().unwrap();
    mine[..=at]
        .iter()
        .filter(|line| line.split_whitespace().next() == Some(pid))
        .count()
}

#[test]
fn mf9_the_first_remove_meets_the_error() {
    let mut at = 0;
    for fails in [false, true] {
        println!("==== 9 the first call, with the error: {fails}");
        let host = Host::new();
        host.ship("[ \"$1\" != wait ] || exec sleep 300\necho release one \"$@\"");
        host.pass();
        let mut job = Command::new(host.dir.join("work/tool"))
            .arg("wait")
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let (store, trace) = (host.path("store"), host.path("trace"));
        let inject = format!("inject=getdents64:error=EIO:when={at}");
        let mut command = Command::new("strace");
        command.args(["-f", "-y", "-o", &trace, "-e", "trace=getdents64"]);
        if fails {
            command.args(["-e", &inject]);
        }
        command.arg(PROGRAM).args([
            "--no-units",
            "--top",
            &store,
            "--host",
            "made-host",
            "remove",
        ]);
        command
            .env("HOME", &host.dir)
            .env("TMPDIR", &host.dir)
            .env("XDG_STATE_HOME", host.dir.join("state"));
        tell(
            "kit-store remove",
            &command.stdin(Stdio::null()).output().unwrap(),
        );
        println!("  the store stands: {}", Path::new(&store).exists());
        let said = fs::read_to_string(&trace).unwrap();
        said.lines()
            .filter(|line| line.contains("INJECTED"))
            .for_each(|line| println!("  {line}"));
        at = first_look(&said, &format!("{store}/store"));
        println!("  the first look at TOP/store is getdents64 number {at}");
        println!("  the job goes on: {}", job.try_wait().unwrap().is_none());
        job.kill().unwrap();
        job.wait().unwrap();
    }
}

#[test]
fn mf9_remove_while_a_job_reads_and_the_listing_fails() {
    for how in ["runs", "reads"] {
        println!("==== 9 a job {how} from a release");
        let host = Host::new();
        host.ship("[ \"$1\" != wait ] || exec sleep 300\necho release one \"$@\"");
        host.pass();
        let mut job = match how {
            "runs" => Command::new(host.dir.join("work/tool"))
                .arg("wait")
                .spawn()
                .unwrap(),
            _ => {
                let mark = fs::canonicalize(host.dir.join("work/kit"))
                    .unwrap()
                    .join("mark");
                Command::new("sleep")
                    .arg("300")
                    .stdin(fs::File::open(mark).unwrap())
                    .spawn()
                    .unwrap()
            }
        };
        std::thread::sleep(Duration::from_secs(2));
        let store = host.path("store");
        let trace = host.path("trace");
        let run = |options: &[&str]| {
            let mut command = Command::new("strace");
            command
                .args(["-f", "-y", "-o", &trace, "-e", "trace=getdents64"])
                .args(options);
            command.arg(PROGRAM).args([
                "--no-units",
                "--top",
                &store,
                "--host",
                "made-host",
                "remove",
            ]);
            command
                .env("HOME", &host.dir)
                .env("TMPDIR", &host.dir)
                .env("XDG_STATE_HOME", host.dir.join("state"));
            let out = command.stdin(Stdio::null()).output().unwrap();
            tell(
                &format!("strace {} kit-store remove", options.join(" ")),
                &out,
            );
            println!("  the store stands: {}", Path::new(&store).exists());
            out.status.code()
        };
        run(&[]);
        // The campaigns have left now, so this call is the same as the next one.
        run(&[]);
        let said = fs::read_to_string(&trace).unwrap();
        let n = first_look(&said, &format!("{store}/store"));
        println!("  the first look at TOP/store is getdents64 number {n}");
        run(&["-e", &format!("inject=getdents64:error=EIO:when={n}")]);
        let said = fs::read_to_string(&trace).unwrap();
        said.lines()
            .filter(|line| line.contains("INJECTED"))
            .for_each(|line| println!("  {line}"));
        println!("  the job goes on: {}", job.try_wait().unwrap().is_none());
        job.kill().unwrap();
        job.wait().unwrap();
    }
}
