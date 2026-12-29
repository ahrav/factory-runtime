//! One answer of the bucket is lost: the call ran there or it did not, and whoever made it cannot tell.

use super::looked::passes;
use super::*;

/// An `aws` that takes the next number in the directory COUNT. Number LOST fails, SIDE of the real call: `ahead` of it, `behind` it, or `behind` it and
/// each later one too, which is `last`. The program reads the reports side by side, so a
/// number is a file that no other call has made.
const LOSSY: &str = r#"[ -n "$COUNT" ] || exec "${0%/*}/real" "$@"
n=1; set -C; until true > "$COUNT/$n"; do n=$((n + 1)); done 2>/dev/null; set +C
lost() { echo 'Read timeout on endpoint URL' >&2; exit 255; }
[ "$n $SIDE" != "$LOST ahead" ] || lost
[ "$SIDE" != last ] || [ "$n" -le "$LOST" ] || lost
"${0%/*}/real" "$@"; end=$?
case "$n $SIDE" in "$LOST behind" | "$LOST last") lost ;; esac
exit $end"#;

/// Release 1 stands for the campaign on host 1 of `channel.json`, and for the one on host 2 of `other.json` where there are two channels in one
/// made bucket.
struct Bucket {
    fleet: Fleet,
    files: Vec<&'static str>,
    key: String,
}

impl Bucket {
    fn new(files: &[&'static str]) -> Bucket {
        let (fleet, root) = limits::bucket(1000);
        let dir = fleet.host.dir.clone();
        fs::rename(dir.join("bin/aws"), dir.join("bin/real")).unwrap();
        script(&dir.join("bin/aws"), LOSSY);
        directory(root.join("made/other/hosts")).unwrap();
        let mut far = json_at(&dir.join("channel.json"));
        far["source"] = "s3://made/other".into();
        fs::write(dir.join("other.json"), far.to_string()).unwrap();
        let key = fleet.host.path("key");
        let own = Bucket {
            fleet,
            files: files.to_vec(),
            key,
        };
        let all = own.named(files);
        let first = own.fleet.draft_of("1");
        passes(
            &own.fleet
                .author(&["ship", &all, &own.key, "tool", "v1", &first, "says"]),
        );
        passes(&own.fleet.author(&["sign", &all, &own.key, "tool"]));
        for (n, file) in (1..).zip(files) {
            let tool = dir.join(format!("work-{n}/tool"));
            script(&tool, "echo own");
            let join = json!({"campaign": format!("c{n}"), "kit": "tool", "contract": "v1", "checks": {"says": "says"},
                "programs": {tool.to_str().unwrap(): "bin/tool"}});
            fs::write(dir.join(format!("c{n}.json")), join.to_string()).unwrap();
            own.on(
                n,
                &[
                    "setup",
                    &own.named(&[file]),
                    &own.fleet.host.path(&format!("c{n}.json")),
                ],
            );
        }
        own.round();
        own
    }

    fn named(&self, files: &[&str]) -> String {
        let path = |name: &&str| self.fleet.host.path(&format!("{name}.json"));
        files.iter().map(path).collect::<Vec<_>>().join(",")
    }

    fn on(&self, n: u32, given: &[&str]) {
        let (store, host) = (self.fleet.host.path(&format!("store-{n}")), format!("h{n}"));
        let own = ["--no-units", "--top", &store, "--host", &host];
        passes(&self.fleet.author(&[&own, given].concat()));
    }

    /// Each host takes what waits, and the next pass reports it.
    fn round(&self) {
        for (n, _) in (1..).zip(&self.files) {
            self.on(n, &["pass"]);
            let state = self.fleet.host.dir.join(format!("store-{n}/state.json"));
            change(&state, |state| state["reported"] = Value::Null);
            self.on(n, &["pass"]);
        }
    }

    /// The call WORDS behind the check of both roles.
    #[track_caller]
    fn passed(&self, words: &[&str]) {
        let out = self.fleet.author(words);
        looked::lacks(&out, "This call takes the check by two roles");
        let passed = self.fleet.pass_of(&text(&out.stdout));
        passes(&self.fleet.again(words, &passed));
    }

    /// What stands, waits and is active in each channel, and which kits are frozen there.
    fn now(&self) -> String {
        let one = |name: &&str| {
            let mut head = body(
                &self
                    .fleet
                    .host
                    .dir
                    .join(format!("s3/made/{name}/head.json")),
            );
            let direct = head["kits"]["tool"]["direct"].take();
            format!(
                "{} {} {} {}",
                head["kits"]["tool"]["stands"]["generation"],
                direct["installs"]["release"]["generation"],
                direct["active"]["release"]["generation"],
                head["frozen"]["kits"]
            )
        };
        self.files.iter().map(one).collect::<Vec<_>>().join(" | ")
    }

    /// The call WORDS, whose answer LOST is lost ahead of its run or behind it. The second value counts its calls to the bucket.
    fn loses(&self, words: &[&str], lost: usize, side: &str) -> (Output, usize) {
        let count = self.fleet.host.dir.join("count");
        let _ = fs::remove_dir_all(&count);
        directory(&count).unwrap();
        let mut call = self.fleet.as_session("the author", words);
        let call = call
            .env("COUNT", &count)
            .env("LOST", lost.to_string())
            .env("SIDE", side);
        let out = call.output().unwrap();
        (out, fs::read_dir(count).unwrap().count())
    }

    /// Runs the call WORDS from the same start with each answer lost in turn, on each of SIDES. LOOK gets the case, the output, and
    /// the start, the end of the undisturbed call and what this one left. The answer counts the cases.
    fn each(
        &self,
        words: &[&str],
        sides: &[&str],
        mut look: impl FnMut(&str, &Output, [&str; 3]),
    ) -> usize {
        let dir = self.fleet.host.dir.clone();
        let [kept, left] = ["kept", "left"].map(|name| dir.join(name));
        for dir in [&kept, &left] {
            directory(dir).unwrap();
        }
        activate::keep(&dir, &kept);
        let start = self.now();
        let (out, calls) = self.loses(words, 0, "");
        assert!(out.status.success(), "{out:?}");
        let end = self.now();
        assert_ne!(start, end);
        for (n, side) in (1..=calls).flat_map(|n| sides.iter().map(move |side| (n, side))) {
            activate::keep(&kept, &dir);
            let (out, _) = self.loses(words, n, side);
            let first = self.now();
            activate::keep(&dir, &left);
            look(&format!("{side} of call {n}"), &out, [&start, &end, &first]);
        }
        sides.len() * calls
    }
}

/// Release 2 is active in one of two channels and waits in the other. Each single answer of the bucket is lost in turn, with the two files in either
/// order. Rejects a `stop` that leaves the release where it was active behind the same call once more, an `advance` that leaves half of a `stop`
/// or does not name it, and one that begins what the `stop` did not.
#[test]
fn a_stop_with_one_lost_answer_ends_by_the_same_call_and_by_advance_alone() {
    let orders = [["channel", "other"], ["other", "channel"]];
    let layouts = orders
        .into_iter()
        .flat_map(|order| [("channel", order), ("other", order)]);
    std::thread::scope(|scope| {
        let start = |(active, order)| scope.spawn(move || stops(active, order));
        for run in layouts.map(start).collect::<Vec<_>>() {
            assert!(run.join().unwrap() >= 40);
        }
    });
}

fn stops(active: &str, order: [&'static str; 2]) -> usize {
    let own = Bucket::new(&["channel", "other"]);
    let fleet = &own.fleet;
    let mut tree = String::new();
    for (n, file) in [(1, "channel"), (2, "other")] {
        let mut said = direct::said(2);
        said["targets"]["hosts"] = json!({format!("h{n}"): [format!("c{n}")]});
        let made = fleet.component("tool", "2", &said);
        let (mut words, file) = (made.words(), own.named(&[file]));
        words[1] = &file;
        if tree.is_empty() {
            words[5].clone_into(&mut tree);
        }
        words[5] = &tree;
        own.passed(&words);
    }
    own.round();
    let mut act = fleet.activation("tool", "2");
    let later = if active == "other" {
        "channel"
    } else {
        "other"
    };
    act[1] = own.named(&[active, later]);
    own.passed(&act.iter().map(String::as_str).collect::<Vec<_>>());
    own.round();
    let files = own.named(&order);
    let stop = ["stop", &files, &own.key, "tool", "2", "it loses rows"];
    let mut half = 0;
    let runs = own.each(
        &stop,
        &["ahead", "behind"],
        |case, _, [start, end, first]| {
            let case = format!("active in {active}, {order:?}, {case}, which left {first}");
            let out = fleet.author(&["advance", &files, &own.key]);
            let done = if first == start { start } else { end };
            assert_eq!(own.now(), done, "{case}: {out:?}");
            if first != start && first != end {
                half += 1;
                let said = text(&out.stdout);
                assert!(said.contains("tool release 2"), "{case}: {said}");
            }
            activate::keep(&fleet.host.dir.join("left"), &fleet.host.dir);
            let out = fleet.author(&stop);
            assert_eq!(own.now(), end, "{case}: {out:?}");
            // The number is what a log of the stops goes by.
            let said = text(&out.stdout);
            let named = said
                .lines()
                .all(|line| line.contains(": tool release 2 is stopped"));
            assert!(out.status.code() == Some(1) || named, "{case}: {said}");
        },
    );
    assert!(half > 0, "no lost answer left half of the stop");
    runs
}

/// One answer is lost in an `activate`. Rejects a status 1 where the release is in force and nothing says that nobody knows it, a status other than
/// 1 where it is not, and a same call that does not finish it.
#[test]
fn an_activation_with_one_lost_answer_says_whether_it_is_in_force() {
    let own = Bucket::new(&["channel"]);
    let fleet = &own.fleet;
    let mut said = direct::said(2);
    said["targets"]["hosts"] = json!({"h1": ["c1"]});
    own.passed(&fleet.component("tool", "2", &said).words());
    own.round();
    let act = fleet.activation("tool", "2");
    let mut act: Vec<_> = act.iter().map(String::as_str).collect();
    let passed = fleet.pass_of(&text(&fleet.author(&act).stdout));
    act.extend(passed.iter().map(String::as_str));
    let newest = || {
        body(&fleet.host.dir.join("s3/made/channel/tool/latest.json"))["release"]["generation"]
            .clone()
    };
    let (mut short, mut unknown) = (0, 0);
    own.each(
        &act,
        &["ahead", "behind", "last"],
        |case, out, [start, end, first]| {
            let why = text(&out.stderr);
            let good = match out.status.code() {
                Some(1) => first == start || why.contains("nobody knows whether this is in force"),
                code => first == end && (code == Some(3) || newest() == 2),
            };
            unknown += usize::from(first == end && out.status.code() == Some(1));
            short +=
                usize::from(out.status.code() == Some(3) && why.contains("its answer was lost"));
            assert!(good, "{case}, which left {first}: {out:?}");
            let out = fleet.author(&act);
            let done = out.status.success() && own.now() == end && newest() == 2;
            assert!(done, "{case}: {out:?}");
        },
    );
    assert!(short > 0, "no lost answer left the release in force");
    assert!(unknown > 0, "the call knew it each time");
}

/// Host 2 has release 1, and 24 releases come. Rejects an `advance` that reads one more manifest for each release that this host is behind, since a
/// pass then runs out of its time, and one that reads any from the channel whose text the publisher has.
#[test]
fn the_calls_of_advance_do_not_grow_with_the_releases_that_a_host_is_behind() {
    let own = Bucket::new(&["channel"]);
    let fleet = &own.fleet;
    let hosts = fleet.host.dir.join("s3/made/channel/hosts");
    let first = json_at(&hosts.join("h1.json"));
    let calls = |behind: bool| {
        let files = own.named(&own.files);
        let words = ["advance", files.as_str(), own.key.as_str()];
        passes(&fleet.author(&words));
        let (out, calls) = own.loses(&words, 0, "");
        let said = text(&out.stdout).contains("h2 has release 1 for c1");
        assert_eq!(said, behind, "{out:?}");
        calls
    };
    let mut level = 0;
    for n in 2..=24 {
        let mut said = direct::said(1);
        said["targets"]["hosts"] = json!({"h1": ["c1"]});
        said["build"] = format!("build {n}").into();
        said["recovery"]["build"] = format!("build {}", n - 1).into();
        own.passed(&fleet.component("tool", &n.to_string(), &said).words());
        own.round();
        // It has the copy of each release and takes none.
        let mut away = json_at(&hosts.join("h1.json"));
        away["host"] = "h2".into();
        away["campaigns"] = first["campaigns"].clone();
        away["components"] = Value::Null;
        fs::write(hosts.join("h2.json"), away.to_string()).unwrap();
        let mut act = fleet.activation("tool", &n.to_string());
        act.extend(["--behind", "h2 it is away"].map(str::to_owned));
        own.passed(&act.iter().map(String::as_str).collect::<Vec<_>>());
        own.round();
        match n {
            4 => level = calls(true),
            24 => {
                assert_eq!(calls(true), level);
                let mut there = json_at(&hosts.join("h1.json"));
                there["host"] = "h2".into();
                fs::write(hosts.join("h2.json"), there.to_string()).unwrap();
                // Behind a release that a host does not have, one call asks for the word on its way back.
                assert_eq!(calls(false) + 1, level);
            }
            _ => {}
        }
    }
}
