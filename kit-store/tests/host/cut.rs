//! The tests interrupt `setup` and `remove`, then check recovery with either command.

use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::symlink;
use std::sync::Mutex;

const UNFINISHED: &str = ".config.json";
const FEW_OPEN: &str = "ulimit -n 64";
const SMALL_FILES: &str = "ulimit -f 64; ulimit -c 0";
const ENDED_PROCESS: u32 = u32::MAX;

fn call(host: &Host, words: &[&str]) -> Command {
    let mut call = host.command();
    call.args(["--no-units", "--top", &host.path("store")])
        .args(["--host", "made-host"])
        .args(words);
    call
}

fn under(ahead: &[&str], call: &Command) -> Output {
    let mut all = Command::new(ahead[0]);
    let given = call.get_envs();
    all.args(&ahead[1..])
        .arg(call.get_program())
        .args(call.get_args())
        .envs(given.filter_map(|(name, value)| Some((name, value?))))
        .stdin(Stdio::null());
    all.output().unwrap()
}

fn limited(limits: &str, call: &Command) -> Output {
    // Children inherit an ignored SIGXFSZ disposition, so `limited` restores the default action.
    let ahead = ["env", "--default-signal=XFSZ", "sh", "-c"];
    let run = format!("{limits}; exec \"$@\"");
    under(&[&ahead[..], &[&run, "sh"]].concat(), call)
}

fn listing(dir: &Path) -> BTreeSet<String> {
    let mut find = Command::new("find");
    let out = find
        .arg(dir)
        .args(["-mindepth", "1", "-printf", "%P %y %s\n"]);
    let all = text(&out.output().unwrap().stdout);
    all.lines().map(str::to_owned).collect()
}

fn told(host: &Host) -> Value {
    json_at(&host.dir.join("channel/hosts/made-host.json"))
}

fn bare() -> Host {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    symlink("mine", host.dir.join("work/kit")).unwrap();
    host.ship("echo release one \"$@\"");
    host
}

fn empty() -> Host {
    let host = bare();
    host.top(&["setup", &host.path("channel.json")], 0);
    host
}

fn whole() -> Host {
    let host = empty();
    host.top(&["join", &host.path("made.json")], 0);
    directory(host.dir.join("said/made")).unwrap();
    symlink(host.path("said"), host.dir.join("store/words")).unwrap();
    let written = format!("store/.state.json.new-{ENDED_PROCESS}");
    fs::write(host.dir.join(written), "{").unwrap();
    host
}

fn cut_setup() -> Host {
    let host = bare();
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    let out = limited(SMALL_FILES, &call(&host, &["setup", &channel, &made]));
    assert!(!out.status.success(), "{out:?}");
    host
}

fn cut_removal(place: &str) -> Host {
    let host = whole();
    let store = host.dir.join("store");
    fs::write(store.join("notes"), "mine").unwrap();
    directory(store.join(place).join("d/".repeat(80))).unwrap();
    let out = limited(FEW_OPEN, &call(&host, &["remove"]));
    assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
    let said = text(&out.stderr);
    assert!(said.contains("Too many open files"), "{place}: {said}");
    host
}

#[test]
fn a_setup_that_was_cut_off_on_a_new_host_is_finished_by_setup_and_ended_by_remove() {
    let rows = [("ulimit -f 0; ulimit -c 0", false), (SMALL_FILES, true)];
    for (limits, marked) in rows {
        for next in ["setup", "remove"] {
            let host = bare();
            let store = host.dir.join("store");
            directory(&store).unwrap();
            fs::set_permissions(&store, Permissions::from_mode(0o777)).unwrap();
            let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
            let setup = ["setup", &channel, &made];
            let out = limited(limits, &call(&host, &setup));
            assert!(!out.status.success(), "{limits}: {out:?}");
            assert_eq!(store.join(UNFINISHED).exists(), marked, "{limits}");
            let mode = store.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
            let said = host.top(&["pass"], 1);
            assert!(said.contains("config.json: No such file"), "{said}");
            if marked {
                host.top(&["join", &made], 1);
            }
            assert_eq!(host.start(), "own x");
            if next == "remove" {
                host.top(&["remove"], i32::from(!marked));
                assert_eq!(store.exists(), !marked, "{limits}");
                assert_eq!(host.start(), "own x");
            }
            host.top(&setup, 0);
            assert!(!store.join(UNFINISHED).exists());
            assert_eq!(host.start(), "release one x");
        }
    }
}

#[test]
fn a_removal_that_was_cut_off_is_finished_by_remove_and_by_setup() {
    for place in ["store", "joins", "lays", "tmp", "checks", "bin"] {
        for next in ["remove", "setup"] {
            let host = cut_removal(place);
            let store = host.dir.join("store");
            assert_eq!(host.start(), "own x");
            let setup = ["setup", &host.path("channel.json"), &host.path("made.json")];
            let link = || fs::read_link(host.dir.join("work/kit")).unwrap();
            match next {
                "setup" => {
                    host.top(&setup, 0);
                    assert_eq!(host.start(), "release one x", "{place}");
                    assert_ne!(link(), Path::new("mine"));
                    assert!(!store.join(UNFINISHED).exists());
                }
                _ => {
                    host.top(&["remove"], 0);
                    assert_eq!(host.start(), "own x", "{place}");
                    assert_eq!(link(), Path::new("mine"));
                    assert_eq!(listing(&store), ["notes f 4".to_owned()].into());
                }
            }
            assert_eq!(fs::read_to_string(store.join("notes")).unwrap(), "mine");
        }
    }
}

#[test]
fn a_directory_of_another_hand_is_neither_taken_nor_emptied() {
    let made = whole();
    let read = |name: &str| fs::read_to_string(made.dir.join("store").join(name)).unwrap();
    let mark = format!("{UNFINISHED}={}", read("config.json"));
    let join = format!("joins/made.tool.json={}", read("joins/made.tool.json"));
    let part = |writer: &str| format!(".{UNFINISHED}.new-{writer}");
    let [ended, draft, signed, zero] = ["4294967295", "draft", "+1", "0"].map(part);
    let (to_lock, holds) = (format!("{ended}@pass.lock"), format!("{ended}/one=1"));
    let (other, pipe) = (format!("{UNFINISHED}=mine"), format!("{UNFINISHED}|"));
    let (link, to) = (
        format!("{UNFINISHED}@notes"),
        format!("notes={}", read("config.json")),
    );
    let (yes, no) = (Some(true), Some(false));
    let rows: [(&[&str], Option<bool>, Option<bool>); 23] = [
        (&[], yes, no),
        (&["pass.lock"], yes, no),
        (&["pass.lock=mine"], yes, no),
        (&["pass.lock", &ended], yes, no),
        (&["pass.lock", &mark, "bin/one=1", "notes=mine"], yes, yes),
        (&["pass.lock", &link, "bin/one=1", &to], yes, yes),
        (&["pass.lock", &mark, &join], no, no),
        (&["pass.lock", &mark, "joins/made.tool.json=mine"], no, no),
        (&["pass.lock", &mark, "joins=mine"], no, no),
        (&["pass.lock", &other, "bin/one=1"], no, no),
        (&["pass.lock", &pipe], no, no),
        (&[&mark, "bin/one=1"], no, no),
        (&[&ended], no, no),
        (&["pass.lock", &draft], no, no),
        (&["pass.lock", &signed], no, no),
        (&["pass.lock", &zero], no, no),
        (&["pass.lock", &to_lock], no, no),
        (&["pass.lock", &holds], no, no),
        (&["pass.lock", "store/one=1"], no, no),
        (&["pass.lock", "words=mine"], no, no),
        (&["pass.lock", "notes=mine"], no, no),
        (&["notes=mine"], no, no),
        (&["pass.lock|"], None, no),
    ];
    for (entries, setup, remove) in rows {
        for (word, taken) in [("setup", setup), ("remove", remove)] {
            let Some(taken) = taken else { continue };
            let host = Host::bare();
            let store = host.dir.join("store");
            directory(&store).unwrap();
            for entry in entries {
                let (name, bytes) = entry.split_once('=').unwrap_or((entry, ""));
                directory(store.join(name).parent().unwrap()).unwrap();
                match (name.strip_suffix('|'), name.split_once('@')) {
                    (Some(name), _) => {
                        let made = Command::new("mkfifo").arg(store.join(name)).status();
                        assert!(made.unwrap().success());
                    }
                    (_, Some((name, to))) => symlink(to, store.join(name)).unwrap(),
                    _ => fs::write(store.join(name), bytes).unwrap(),
                }
            }
            let before = listing(&store);
            let channel = host.path("channel.json");
            let words = if word == "setup" {
                &["setup", &channel][..]
            } else {
                &["remove"]
            };
            let out = under(&["timeout", "60"], &call(&host, words));
            let row = format!("{word} {entries:?}: {out:?}");
            assert_eq!(out.status.code(), Some(i32::from(!taken)), "{row}");
            let notes = |all: BTreeSet<String>| all.into_iter().filter(|e| e.starts_with("notes"));
            match (word, taken) {
                (_, false) => assert_eq!(listing(&store), before, "{row}"),
                ("remove", _) => assert!(listing(&store).into_iter().eq(notes(before)), "{row}"),
                _ => {
                    assert!(store.join("config.json").exists(), "{row}");
                    assert!(notes(listing(&store)).eq(notes(before)), "{row}");
                    assert!(!store.join("bin/one").exists(), "{row}");
                }
            }
        }
    }
}

#[test]
fn an_unfinished_file_with_the_process_number_of_the_call_keeps_no_directory() {
    let host = empty();
    let store = host.dir.join("store");
    host.top(&["leave", "this-host", "kit-store"], 0);
    fs::rename(store.join("config.json"), store.join(UNFINISHED)).unwrap();
    let file = format!("{}/.program.new-", store.display());
    let files = format!(": > '{file}'$$; : > '{file}+'$$");
    let out = limited(&files, &call(&host, &["remove"]));
    assert!(out.status.success(), "{out:?}");
    let left = listing(&store).into_iter().collect::<Vec<_>>();
    assert!(
        left.len() == 1 && left[0].starts_with(".program.new-+"),
        "{left:?}"
    );
}

#[test]
fn a_file_of_another_hand_in_a_directory_that_cannot_be_listed_stays() {
    let host = Host::bare();
    let store = host.dir.join("store");
    directory(&store).unwrap();
    fs::write(store.join("store"), "mine").unwrap();
    fs::set_permissions(&store, Permissions::from_mode(0o300)).unwrap();
    host.top(&["setup", &host.path("channel.json")], 1);
    host.top(&["remove"], 1);
    assert_eq!(fs::read_to_string(store.join("store")).unwrap(), "mine");
}

#[test]
fn a_store_that_cannot_be_listed_is_renewed_and_removed() {
    let host = whole();
    let store = host.dir.join("store");
    let close = || fs::set_permissions(&store, Permissions::from_mode(0o300)).unwrap();
    close();
    host.top(&["setup", &host.path("channel.json")], 0);
    let mode = store.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    directory(store.join(UNFINISHED).join("one")).unwrap();
    close();
    host.top(&["remove"], 0);
    assert!(!store.exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_removal_keeps_a_directory_of_words_and_tells_the_channel() {
    let host = empty();
    let store = host.dir.join("store");
    let words = store.join("words/made");
    directory(&words).unwrap();
    host.top(&["leave", "this-host", "kit-store"], 0);
    fs::copy(store.join("config.json"), store.join(UNFINISHED)).unwrap();
    let said = host.top(&["remove"], 0);
    assert!(
        said.contains("holds other files, which stay: words"),
        "{said}"
    );
    assert!(words.exists());
    assert!(told(&host)["removed"].is_string());
}

#[test]
fn a_removal_that_waited_for_a_setup_gives_the_programs_back() {
    let host = whole();
    let at = |name: &str| host.dir.join("store").join(name);
    fs::rename(at("joins"), host.dir.join("joins")).unwrap();
    fs::rename(at("config.json"), at(UNFINISHED)).unwrap();
    let turn = fs::File::open(at("pass.lock")).unwrap();
    turn.lock().unwrap();
    let mut remove = call(&host, &["remove"]);
    let mut remove = remove.stdout(Stdio::null()).spawn().unwrap();
    assert!(opens(&remove, &at("pass.lock")));
    fs::rename(host.dir.join("joins"), at("joins")).unwrap();
    fs::rename(at(UNFINISHED), at("config.json")).unwrap();
    drop(turn);
    assert!(remove.wait().unwrap().success());
    assert!(!host.dir.join("store").exists());
    assert!(!host.dir.join("work/tool.own").exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_store_that_lost_its_records_is_not_removed() {
    for lost in [&["joins"][..], &["joins", "store"]] {
        let host = whole();
        assert_eq!(host.start(), "release one x");
        let (store, aside) = (host.dir.join("store"), host.dir.join("aside"));
        directory(&aside).unwrap();
        for name in lost {
            fs::rename(store.join(name), aside.join(name)).unwrap();
        }
        let said = host.top(&["remove"], 1);
        assert!(said.contains("No such file"), "{said}");
        assert!(host.dir.join("work/tool.own").exists());
        assert!(!told(&host)["removed"].is_string());
        for name in lost {
            fs::rename(aside.join(name), store.join(name)).unwrap();
        }
        host.pass();
        assert_eq!(host.start(), "release one x");
        host.top(&["remove"], 0);
        assert_eq!(host.start(), "own x");
    }
}

#[test]
fn a_join_that_fails_at_its_second_link_is_undone_and_holds_up_no_removal() {
    let host = empty();
    host.top(&["join", &host.path("made.json")], 0);
    script(&host.dir.join("there/tool"), "echo there \"$@\"");
    fs::write(host.dir.join("there/notes"), "mine").unwrap();
    let file = host.dir.join("there.json");
    let links = ["there/kit", "there/notes"].map(|name| host.path(name));
    let join = json!({"campaign": "there", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {host.path("there/tool"): "bin/tool"}, "links": links});
    fs::write(&file, join.to_string()).unwrap();
    let words = ["join", file.to_str().unwrap()];
    let said = host.top(&words, 1);
    assert!(said.contains("nothing of this campaign changed"), "{said}");
    assert!(!host.dir.join("there/kit").is_symlink());
    assert!(!host.dir.join("there/tool.own").exists());
    let said = host.top(&["leave", "there", "tool"], 1);
    assert!(said.contains("has no join with"), "{said}");
    let state = host.dir.join("store/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    host.pass();
    assert_eq!(told(&host)["kits"], json!(["kit-store", "tool"]));
    change(&file, |join| join["links"] = json!([links[0]]));
    host.top(&words, 0);
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
    assert!(!host.dir.join("there/kit").is_symlink());
    let there = Command::new(host.dir.join("there/tool")).arg("x").output();
    assert_eq!(text(&there.unwrap().stdout), "there x");
}

#[test]
fn a_removal_ends_a_join_that_got_no_store() {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    host.top(&["setup", &channel, &made], 0);
    let store = host.dir.join("store");
    fs::remove_dir_all(store.join("store/made.tool")).unwrap();
    host.top(&["remove"], 0);
    assert!(!store.exists());
    assert_eq!(host.start(), "own x");
    assert!(!host.dir.join("work/tool.own").exists());
}

#[test]
fn a_leave_and_a_removal_that_could_not_give_a_program_back_can_be_called_again() {
    for words in [&["leave", "made", "tool"][..], &["remove"]] {
        let host = whole();
        let work = host.dir.join("work");
        let mode = |mode| fs::set_permissions(&work, Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        let said = host.top(words, 1);
        mode(0o700);
        assert!(said.contains("Permission denied"), "{said}");
        assert_eq!(host.start(), "release one x");
        host.top(words, 0);
        assert_eq!(host.start(), "own x");
        assert!(!work.join("tool.own").exists());
        let link = fs::read_link(work.join("kit")).unwrap();
        assert_eq!(link, Path::new("mine"));
    }
}

#[test]
fn a_removal_takes_the_records_that_a_cut_off_leave_had_begun_to_copy() {
    let host = whole();
    let uses = "store/store/made.tool/subscriptions/made/tool/uses.jsonl";
    fs::write(host.dir.join(uses), "x".repeat(1 << 20)).unwrap();
    let out = limited(SMALL_FILES, &call(&host, &["leave", "made", "tool"]));
    assert!(!out.status.success(), "{out:?}");
    let records = host.dir.join("state/store");
    let kept = fs::read_dir(&records).unwrap().next().unwrap().unwrap();
    assert!(kept.path().join("uses.jsonl").exists());
    fs::rename(kept.path(), records.join("made.tool.earlier")).unwrap();
    let said = host.top(&["remove"], 0);
    assert!(!said.contains("stay in"), "{said}");
    assert!(!records.exists() && !host.dir.join("store").exists());
    assert_eq!(host.start(), "own x");
}

const CHANGES: &str = "/^(openat|rename|link|symlink|unlink|rmdir|mkdir|fsync|fchmod|chmod|utimensat|ftruncate|write|copy_file|sendfile)";

fn run(host: &Host, word: &str, ahead: &[&str]) -> Output {
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    let setup = ["setup", &*channel, &*made];
    let words = if word == "setup" { &setup[..] } else { &[word] };
    under(&[&["env"], ahead].concat(), &call(host, words))
}

fn places(host: &Host, word: &str) -> Vec<(String, u32)> {
    let (log, trace) = (host.path("trace"), format!("trace={CHANGES}"));
    let out = run(host, word, &["strace", "-qq", "-o", &log, "-e", &trace]);
    assert!(out.status.success(), "{word}: {out:?}");
    // `strace` identifies a call by its system call name and its occurrence number within calls of that name.
    let mut seen = BTreeMap::<String, u32>::new();
    let mut places = Vec::new();
    for line in fs::read_to_string(log).unwrap().lines() {
        let Some((name, _)) = line.split_once('(') else {
            continue;
        };
        let n = seen.entry(name.to_owned()).or_default();
        *n += 1;
        if name != "openat" || line.contains("O_CREAT") {
            places.push((name.to_owned(), *n));
        }
    }
    places
}

fn kill(host: &Host, word: &str, (name, n): &(String, u32)) -> bool {
    let trace = format!("trace={CHANGES}");
    let fault = std::env::var("FAULT").unwrap_or("signal=KILL".into());
    let kill = format!("inject={name}:{fault}:when={n}");
    let ahead = ["strace", "-qq", "-o/dev/null", "-e", &trace, "-e", &kill];
    let out = run(host, word, &ahead);
    !out.status.success()
}

fn plain(host: &Host, said: &str) -> String {
    let said = said.replace(&host.path(""), "");
    let dated = |word: &&str| word.starts_with("20") && word.contains('T');
    let hex = |part: &str| part.len() >= 12 && part.chars().all(|c| c.is_ascii_hexdigit());
    let word = |word: &str| {
        let parts = word.trim_end_matches(':').split('/');
        let parts = parts.map(|part| if hex(part) { "TREE" } else { part });
        parts.collect::<Vec<_>>().join("/")
    };
    let words = said.split(' ').filter(|word| !dated(word)).map(word);
    words.collect::<Vec<_>>().join(" ")
}

fn end(host: &Host, then: &str) -> String {
    let mut failed = String::new();
    for word in then.split(' ') {
        let out = run(host, word, &[]);
        let said = text(&out.stderr);
        let gone = word == "remove" && said.contains("config.json: No such file");
        if !out.status.success() && !gone {
            failed += &format!("{word}: {}; ", plain(host, &said));
        }
    }
    let starts = host.start();
    let pass = run(host, "pass", &[]).status.code();
    let status = text(&run(host, "status", &[]).stdout);
    let status: Vec<_> = status
        .lines()
        .skip(1)
        .map(|line| plain(host, line))
        .collect();
    let told = fs::read(host.dir.join("channel/hosts/made-host.json")).unwrap_or_default();
    let told: Value = serde_json::from_slice(&told).unwrap_or_default();
    let lines = told["lines"].as_array().into_iter().flatten();
    let lines: Vec<_> = lines
        .map(|line| plain(host, line.as_str().unwrap()))
        .collect();
    let told = (lines, &told["kits"], told["removed"].is_string());
    let link = fs::read_link(host.dir.join("work/kit")).ok();
    let link = link.map(|link| plain(host, link.to_str().unwrap()));
    let mut names = BTreeSet::new();
    for dir in [
        "store",
        "store/joins",
        "store/store",
        "store/bin",
        "store/checks",
        "store/checks/made",
        "work",
    ] {
        for entry in fs::read_dir(host.dir.join(dir)).into_iter().flatten() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let hidden = dir == "work" && name.starts_with('.');
            let rest = name == "pass.lock" || name.starts_with(&format!(".{UNFINISHED}.new-"));
            names.extend((!hidden && !rest).then(|| format!("{dir}/{name}")));
        }
    }
    let kept = fs::read_dir(host.dir.join("state/store"));
    for dir in kept.into_iter().flatten().flatten() {
        for entry in fs::read_dir(dir.path()).unwrap().flatten() {
            let name = entry.file_name().into_string().unwrap();
            names.extend((!name.starts_with('.')).then(|| format!("state/{name}")));
        }
    }
    format!("{failed} | {starts} | {pass:?} | {status:?} | {told:?} | {link:?} | {names:?}")
}

type Made<'a> = &'a (dyn Fn() -> Host + Sync);

fn row(name: &str, made: Made, first: &str, then: &str) -> Vec<String> {
    let host = made();
    let places = places(&host, first);
    let right = [end(&made(), then), end(&host, then)];
    let [next, kills] = [(); 2].map(|()| AtomicU32::new(0));
    let wrong = Mutex::new(Vec::new());
    let work = || {
        while let Some(place) = places.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
            let host = made();
            kills.fetch_add(u32::from(kill(&host, first, place)), Ordering::Relaxed);
            let between = host.start();
            let end = end(&host, then);
            if !right.contains(&end) || !between.ends_with(" x") {
                let end = format!("{first} | {then} | {place:?} | {between} | {end}");
                wrong.lock().unwrap().push(end);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(work);
        }
    });
    let wrong = wrong.into_inner().unwrap();
    let (kills, all, bad) = (kills.into_inner(), places.len(), wrong.len());
    println!("{name} | {first} | {then} | {kills} kills at {all} places | {bad} wrong");
    if let Some(end) = wrong.first() {
        println!("right: {right:#?}\nthe first of the others: {end}");
    }
    wrong
}

#[test]
#[ignore = "it needs strace and takes minutes"]
fn count() {
    let back = || {
        let host = whole();
        host.ship("echo release two \"$@\"");
        host.pass();
        let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
        host.ok(&["sign", &channel, &key, "tool"]);
        host.top(&["go-back", "made", "tool", "1", "two is slow"], 0);
        host.pass();
        host
    };
    let noted = || {
        let host = empty();
        fs::write(host.dir.join("store/notes"), "mine").unwrap();
        host
    };
    let removal = || {
        let host = cut_removal("checks");
        fs::remove_file(host.dir.join("store/words")).unwrap();
        host
    };
    let rows: [(&str, Made, &str, &[&str]); 10] = [
        ("a new host", &bare, "setup", &["setup", "remove"]),
        ("a store", &whole, "setup", &["setup", "remove"]),
        ("no campaign", &empty, "remove", &["remove", "setup"]),
        ("notes", &noted, "remove", &["remove", "setup"]),
        ("a join", &whole, "remove", &["remove", "remove setup"]),
        ("a way back", &back, "remove", &["remove", "remove setup"]),
        ("a cut setup", &cut_setup, "setup", &["setup", "remove"]),
        ("a cut setup", &cut_setup, "remove", &["setup", "remove"]),
        ("a cut removal", &removal, "setup", &["setup", "remove"]),
        ("a cut removal", &removal, "remove", &["setup", "remove"]),
    ];
    let mut wrong = Vec::new();
    for (name, made, first, thens) in rows {
        for then in thens {
            wrong.extend(row(name, made, first, then));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
