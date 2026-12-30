//! Each start of `aws` of one call is lost once. No decision of the call takes the lost answer for a word that nothing is there.

use super::*;
use std::process::Output;

/// Two channels in one made bucket. The first one has h1 with release 1 of `tool`, and the other one has h2.
struct Two {
    bucket: cost::Bucket,
    both: String,
}

/// `lose` has the number of the start that gets no answer, and `starts` has the number of the last one.
const LOSES: &str = r#"exec 8>>"$MADE_S3/lock-8"; flock 8; n=$(($(cat "$MADE_S3/starts" 2>/dev/null || echo 0) + 1)); echo "$n" > "$MADE_S3/starts"; exec 8>&-
[ "$n" != "$(cat "$MADE_S3/lose" 2>/dev/null)" ] || { echo "Timeout: a made one" >&2; exit 255; }"#;

impl Two {
    fn new() -> Two {
        let bucket = cost::Bucket::new();
        let dir = bucket.fleet.host.dir.clone();
        directory(dir.join("s3/made/other/hosts")).unwrap();
        let mut other = json_at(&dir.join("channel.json"));
        other["source"] = "s3://made/other".into();
        fs::write(dir.join("other.json"), other.to_string()).unwrap();
        let [first, file, key] =
            ["channel.json", "other.json", "key"].map(|name| bucket.fleet.host.path(name));
        let tree = bucket.fleet.tool("one");
        bucket.ok(&["ship", &file, &key, "tool", "v1", &tree, "says"]);
        bucket.ok(&["sign", &file, &key, "tool"]);
        let both = format!("{first},{file}");
        let two = Two { bucket, both };
        two.host(2, "other.json");
        two
    }

    /// Host N of the channel of FILE has the kit for its campaign.
    fn host(&self, n: u32, file: &str) {
        let host = &self.bucket.fleet.host;
        let own = host.dir.join(format!("work-{n}/tool"));
        script(&own, "echo own \"$@\"");
        let join = json!({"campaign": format!("c{n}"), "kit": "tool", "contract": "v1", "checks": {"says": "says"},
            "programs": {own.to_str().unwrap(): "bin/tool"}});
        let place = self.path(&format!("c{n}.json"));
        fs::write(&place, join.to_string()).unwrap();
        let [store, name] = [self.path(&format!("store-{n}")), format!("h{n}")];
        let words = [
            "--no-units",
            "--top",
            &store,
            "--host",
            &name,
            "setup",
            &self.path(file),
            &place,
        ];
        self.bucket.ok(&words);
    }

    fn path(&self, name: &str) -> String {
        self.bucket.fleet.host.path(name)
    }

    /// The tree NAME goes out by its stages in the channel of FILE.
    fn ships(&self, file: &str, name: &str, stages: &str) {
        let tree = self.bucket.fleet.tool(name);
        let words = [
            "ship",
            &self.path(file),
            &self.path("key"),
            "tool",
            "v1",
            &tree,
            "says",
        ];
        self.bucket
            .ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
    }

    fn row(&self, channel: &str) -> Value {
        let head = self
            .bucket
            .root
            .join("made")
            .join(channel)
            .join("head.json");
        body(&head)["kits"]["tool"].take()
    }

    /// Whether release 2 goes on in the other channel.
    fn lives(&self) -> bool {
        let row = self.row("other");
        let mut trials = row["earlier"]
            .as_array()
            .into_iter()
            .flatten()
            .chain([&row["staged"]]);
        trials.any(|staged| staged["release"]["generation"] == 2)
    }

    /// The call WORDS from one state each time, with no start lost and then with each one lost once. JUDGE gets the number of the lost one, 0 for none, and the answer.
    fn each_lost(&self, words: &[&str], judge: impl Fn(usize, &Output)) {
        let dir = &self.bucket.fleet.host.dir;
        cost::hook(&self.bucket.fleet, LOSES);
        let sh = |text: &str| {
            let out = Command::new("sh")
                .args(["-ec", text])
                .current_dir(dir)
                .output();
            assert!(out.as_ref().unwrap().status.success(), "{text}: {out:?}");
        };
        let files = "s3/made $(ls -d key?* channel.json?* other.json?* 2>/dev/null)";
        sh(&format!(
            "rm -rf kept; mkdir kept; cp -a --parents {files} kept"
        ));
        let run = |n: usize| {
            sh(&format!("rm -rf {files}; cp -a kept/. ."));
            sh(&format!("rm -f s3/starts; echo {n} > s3/lose"));
            let out = self.bucket.fleet.cloud(words);
            judge(n, &out);
        };
        run(0);
        let all = fs::read_to_string(dir.join("s3/starts")).unwrap();
        let all: usize = all.trim().parse().unwrap();
        assert!(all > 3, "{all}");
        (1..=all).for_each(run);
        sh(&format!("rm -f s3/lose; rm -rf {files}; cp -a kept/. ."));
    }
}

/// Release 2 of the first channel is another tree, which a `stop` ended there. The head names it, or a cure stood since and the word on that one
/// keeps the stop, or a `stop` ended the cure too. Release 2 of the other channel is sound, and it goes on whichever read of the same `stop` is lost.
#[test]
fn a_stop_over_two_channels_ends_no_sound_release_where_one_read_is_lost() {
    for cures in 0..3 {
        let two = Two::new();
        let key = two.path("key");
        // The check asks for a line that begins with `release `.
        let stands = |name: &str, n: u64| {
            two.ships("channel.json", name, "h1 / *");
            let job = two.bucket.fleet.host.dir.join("work-1/tool");
            for _ in 0..4 {
                two.bucket.on(&["pass"]);
                assert!(Command::new(&job).status().unwrap().success());
                two.bucket.on(&["pass"]);
                two.bucket.ok(&["advance", &two.path("channel.json"), &key]);
            }
            let row = two.row("channel");
            assert_eq!(row["stands"]["generation"], n, "{row}");
        };
        stands("release bad", 2);
        two.bucket.stops("2");
        if cures > 0 {
            two.bucket.on(&["pass"]);
            stands("release cure", 4);
        }
        if cures > 1 {
            two.bucket.stops("4");
        }
        two.ships("other.json", "sound", "h2 / *");
        let words = ["stop", &two.both, &key, "tool", "2", "it loses rows"];
        two.each_lost(&words, |n, out| {
            assert!(!out.status.success(), "{cures} cures, start {n}: {out:?}");
            assert!(two.lives(), "{cures} cures, start {n}: {out:?}");
        });
    }
}

/// The record of a stopped release of the first channel does not read. One `stop` over both channels asks for it once and ends nothing.
#[test]
fn a_record_that_does_not_read_is_asked_once_by_a_stop() {
    let two = Two::new();
    two.ships("channel.json", "bad", "h1 / *");
    two.bucket.stops("2");
    two.ships("other.json", "sound", "h2 / *");
    cost::hook(&two.bucket.fleet, "");
    let root = &two.bucket.root;
    fs::write(root.join("calls"), "").unwrap();
    fs::write(root.join("away"), "channel/tool/releases/2.json").unwrap();
    let key = two.path("key");
    let out = two
        .bucket
        .fleet
        .cloud(&["stop", &two.both, &key, "tool", "2", "it loses rows"]);
    stands::lacks(&out, "nothing is ended");
    let calls = fs::read_to_string(root.join("calls")).unwrap();
    let asked = calls.matches("channel/tool/releases/2.json").count();
    assert_eq!((asked, two.lives()), (1, true), "{calls}");
}

/// One harm is release 2 in both channels, and a `stop` reached the first one alone. The same call again says 0 where the harm has ended in the other one too.
#[test]
fn a_stop_that_says_it_is_done_has_ended_the_harm_where_one_read_is_lost() {
    let two = Two::new();
    let key = two.path("key");
    for (file, stages) in [("channel.json", "h1 / *"), ("other.json", "h2 / *")] {
        two.ships(file, "harm", stages);
    }
    two.bucket.stops("2");
    let words = ["stop", &two.both, &key, "tool", "2", "it loses rows"];
    two.each_lost(&words, |n, out| {
        assert!(!out.status.success() || !two.lives(), "start {n}: {out:?}");
        assert!(n > 0 || out.status.success(), "{out:?}");
    });
}

/// The harm was stopped as release 2 of the first channel, and the same tree went out as release 2 of the other one behind that. The `stop` with both files says 0 only where
/// it ended there too, whichever read is lost.
#[test]
fn a_stop_that_says_it_is_done_has_ended_a_harm_that_went_out_behind_the_first_stop() {
    let two = Two::new();
    let key = two.path("key");
    two.ships("channel.json", "harm", "h1 / *");
    two.bucket.stops("2");
    std::thread::sleep(Duration::from_millis(20));
    two.ships("other.json", "harm", "h2 / *");
    let words = ["stop", &two.both, &key, "tool", "2", "it loses rows"];
    two.each_lost(&words, |n, out| {
        assert!(!out.status.success() || !two.lives(), "start {n}: {out:?}");
        assert!(n > 0 || out.status.success(), "{out:?}");
    });
}

/// The offer lapsed at h1 of the first channel, and h2 of the other one has the same shipment on trial: it has no word yet, or it failed. The release goes to no other
/// host whichever read of `advance` is lost.
#[test]
fn a_lapse_waits_where_one_read_of_the_other_trial_is_lost() {
    for verdict in ["waits", "failed"] {
        let two = Two::new();
        let key = two.path("key");
        two.host(3, "channel.json");
        two.ships("channel.json", "two", "h1 / *");
        two.ships("other.json", "two", "h2 / *");
        for n in [1, 2, 3] {
            two.bucket
                .ok(&["--no-units", "pass", &two.path(&format!("store-{n}"))]);
        }
        for (place, says) in [("channel/hosts/h1", "lapsed"), ("other/hosts/h2", verdict)] {
            change(
                &two.bucket.root.join(format!("made/{place}.json")),
                |report| {
                    let trials = report["trials"].as_array_mut().unwrap();
                    let own = trials.iter_mut().find(|trial| trial["release"] == 2);
                    let own = own.unwrap();
                    (own["verdict"], own["why"]) = (says.into(), "a made word".into());
                },
            );
        }
        two.each_lost(&["advance", &two.both, &key], |n, out| {
            let said = format!("{verdict}, start {n}: {out:?}");
            assert!(
                !text(&out.stdout).contains("release 2 goes on to"),
                "{said}"
            );
        });
    }
}

/// The machine that stopped a tree has a clock ten minutes ahead. `ship --direct` of that tree gives no text for the two roles whichever read is lost.
#[test]
fn a_stopped_tree_gets_no_text_for_the_roles_where_one_read_is_lost() {
    let two = Two::new();
    let (n, _) = two.bucket.ships("bad");
    two.bucket.stops(&n);
    cost::stopped_ahead(&two.bucket);
    let again = two.bucket.component("bad");
    two.each_lost(&again.words(), |n, out| {
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "start {n}: {out:?}"
        );
    });
}
