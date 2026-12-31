//! The probes print pass output and store state for manual inspection.

use super::words::{spoken, three};
use super::*;

const P_URGENT: [&str; 2] = ["--urgent", "a made reason"];
const P_HARM: &str = "KIT-STORE-HARM-a.md";

fn p_busy(whole: &Whole) {
    let busy = whole.host.path("busy");
    fs::write(&busy, "").unwrap();
    let ready = format!("[ ! -e {busy} ] || {{ echo a build is at work; exit 1; }}");
    whole.test("ready", &ready);
}

fn p_quiet(whole: &Whole) {
    fs::remove_file(whole.host.dir.join("busy")).unwrap();
}

fn p_state(whole: &Whole) -> Value {
    json_at(&whole.host.dir.join("store/state.json"))
}

/// A pass that may end with any status, and the status text behind it.
fn p_pass(whole: &Whole) -> String {
    let out = whole
        .host
        .command()
        .args(["--no-units", "--top", &whole.host.path("store"), "--host", "made-host", "pass"])
        .output()
        .unwrap();
    let said = whole.host.command().args(["status", &whole.host.path("store")]).output().unwrap();
    format!(
        "pass ended {:?} {}\n{}",
        out.status.code(),
        text(&[out.stdout, out.stderr].concat()),
        text(&said.stdout)
    )
}

fn p_lines(said: &str) -> String {
    let lines = said.lines().filter(|line| line.contains("whole") || line.contains("pass ended"));
    lines.collect::<Vec<_>>().join("\n    ")
}

fn p_show(whole: &Whole, what: &str) {
    let state = p_state(whole);
    let back = fs::read_to_string(whole.host.dir.join("store/checks/whole/camp/back")).unwrap_or_default();
    let lay = json_at(&whole.host.dir.join("store/lays/whole.camp.json"));
    println!(
        "PROBE {what}: a={} b={} d={} laid={} back_file={} recall={} off={} left={}",
        whole.read("a"),
        whole.read("b"),
        whole.read("d"),
        lay["generation"],
        back.trim(),
        state["recalls"]["whole/camp"],
        state["off"]["whole/camp"],
        state["left"]["whole/camp"],
    );
}

fn p_modes(dir: &Path, mode: Option<&str>) -> String {
    match mode {
        Some(mode) => {
            let done = Command::new("find").arg(dir).args(["-type", "d", "-exec", "chmod", mode, "{}", "+"]).status();
            assert!(done.unwrap().success());
            String::new()
        }
        None => {
            let out = Command::new("find").arg(dir).args(["-maxdepth", "2", "-printf", "%m %y %P\n"]).output();
            text(&out.unwrap().stdout)
        }
    }
}

/// One failed call: the store of the join takes no write in the pass that publishes the way back. The campaign then takes its word away, and
/// release 4 is shipped.
#[test]
fn probe_1_a_publication_that_failed_then_the_call_off_then_release_4() {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    p_busy(&whole);
    let store = whole.host.dir.join("store/store/whole.camp");
    println!("PROBE 1 layout:\n{}", p_modes(&store, None));
    whole.say(P_HARM, "back: camp 2\n", 60);
    p_modes(&store, Some("a-w"));
    let said = p_pass(&whole);
    p_modes(&store, Some("u+w"));
    println!("PROBE 1 the pass with the failed write:\n    {}", p_lines(&said));
    p_show(&whole, "1 behind the failed write");
    fs::remove_file(whole.host.dir.join("said/whole").join(P_HARM)).unwrap();
    let said = p_pass(&whole);
    println!("PROBE 1 the pass behind the end of the word:\n    {}", p_lines(&said));
    p_show(&whole, "1 behind the end of the word");
    p_quiet(&whole);
    for _ in 0..3 {
        p_pass(&whole);
    }
    p_show(&whole, "1 quiet, ahead of release 4");
    whole.whole_of("4", &P_URGENT);
    let mut said = String::new();
    for _ in 0..std::env::var("PROBE_PASSES").ok().and_then(|n| n.parse().ok()).unwrap_or(4) {
        said = p_pass(&whole);
    }
    println!("PROBE 1 four passes behind release 4:\n    {}", p_lines(&said));
    p_show(&whole, "1 behind release 4");
    whole.whole_of("5", &P_URGENT);
    for _ in 0..4 {
        said = p_pass(&whole);
    }
    println!("PROBE 1 four passes behind release 5:\n    {}", p_lines(&said));
    p_show(&whole, "1 behind release 5");
}

/// A campaign writes a new file with the same line at each pass while the lay waits, and takes the file before it away.
#[test]
fn probe_2_a_new_file_at_each_pass() {
    let whole = three();
    p_busy(&whole);
    let long = "x".repeat(200);
    let size = |name: &str| fs::metadata(whole.host.dir.join(name)).map_or(0, |file| file.len());
    let most: u64 = std::env::var("PROBE_WORDS").ok().and_then(|n| n.parse().ok()).unwrap_or(30);
    let mut last: Option<PathBuf> = None;
    for at in 0..most {
        let name = format!("KIT-STORE-HARM-{at:04}-{long}.md");
        let file = whole.say(&name, "back: camp 2\n", 5000 - at);
        let said = p_pass(&whole);
        if let Some(last) = last.replace(file) {
            fs::remove_file(last).unwrap();
        }
        if at % 50 == 0 || at + 1 == most {
            let state = p_state(&whole);
            let before = state["recalls"]["whole/camp"]["before"].as_array().map_or(0, Vec::len);
            let report = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
            let told = report["recalls"]["whole/camp"]["before"].as_array().map_or(0, Vec::len);
            println!(
                "PROBE 2 word {at}: before={before} in the report={told} state.json={} report={} a={} faults={}",
                size("store/state.json"),
                size("channel/hosts/made-host.json"),
                whole.read("a"),
                said.lines().filter(|line| line.contains("fault") || line.contains("report")).collect::<Vec<_>>().join(" | "),
            );
        }
    }
    let files = fs::read_dir(whole.host.dir.join("said/whole")).unwrap().count();
    println!("PROBE 2 files of the campaign at the end: {files}");
    let (channel, key) = (whole.host.path("channel.json"), whole.host.path("key"));
    let out = whole.host.command().args(["advance", &channel, &key]).output().unwrap();
    let said = text(&[out.stdout, out.stderr].concat());
    println!("PROBE 2 advance ended {:?}: {}", out.status.code(), said.chars().take(1500).collect::<String>());
    let out = whole.host.command().args(["fleet", &channel]).output().unwrap();
    let said = text(&[out.stdout, out.stderr].concat());
    println!("PROBE 2 fleet ended {:?}: {}", out.status.code(), said.chars().take(1500).collect::<String>());
}

const P_USED: &str = "bad=$(awk -v s=\"$SINCE\" '$1 >= s && $2 == \"bad\"' jobs | wc -l)\n\
    [ \"$bad\" = 0 ] || { echo a job failed by the release; exit 1; }\n\
    awk -v s=\"$SINCE\" '$1 >= s && $2 == \"ok\"' jobs | wc -l";

fn p_job(whole: &Whole, how: &str) {
    let now = Command::new("date").args(["-u", "+%FT%T.%3NZ"]).output().unwrap();
    let line = format!("{} {how}\n", text(&now.stdout).trim());
    let mut all = fs::read_to_string(whole.at("jobs")).unwrap_or_default();
    all += &line;
    fs::write(whole.at("jobs"), all).unwrap();
    std::thread::sleep(Duration::from_millis(20));
}

fn p_trial(whole: &Whole) -> String {
    let state = p_state(whole);
    let trial = &state["trials"]["whole/camp"];
    format!("release {} {} since {}: {}", trial["release"], trial["verdict"], trial["since"], trial["why"])
}

/// Release 3 is on trial. A job fails by it while the campaign's word stands, or no word is written at all.
#[test]
fn probe_3_a_job_that_failed_while_the_word_stood() {
    for word in [true, false] {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        fs::write(whole.at("jobs"), "").unwrap();
        whole.test("used", P_USED);
        p_busy(&whole);
        p_quiet(&whole);
        for a in ["2", "3"] {
            whole.whole_of(a, &[]);
            whole.host.pass();
        }
        p_job(&whole, "ok");
        whole.host.pass();
        println!("PROBE 3 word={word} on trial: a={} {}", whole.read("a"), p_trial(&whole));
        p_busy(&whole);
        if word {
            whole.say(P_HARM, "back: camp 2\n", 60);
            whole.host.pass();
            println!("PROBE 3 word={word} the word stands: a={} {}", whole.read("a"), p_trial(&whole));
        }
        p_job(&whole, "bad");
        whole.host.pass();
        println!("PROBE 3 word={word} a job failed: a={} {}", whole.read("a"), p_trial(&whole));
        if word {
            fs::remove_file(whole.host.dir.join("said/whole").join(P_HARM)).unwrap();
        }
        whole.host.pass();
        println!("PROBE 3 word={word} the word is gone: a={} {}", whole.read("a"), p_trial(&whole));
        p_quiet(&whole);
        for _ in 0..12 {
            p_job(&whole, "ok");
        }
        for _ in 0..3 {
            whole.host.pass();
        }
        println!("PROBE 3 word={word} twelve good jobs later: a={} {}", whole.read("a"), p_trial(&whole));
        let said = whole.publish(&["advance"]);
        println!("PROBE 3 word={word} advance: {}", said.trim().replace('\n', " | "));
        let head = body(&whole.host.dir.join("channel/head.json"));
        println!(
            "PROBE 3 word={word} head: stands={} staged={} stops={}",
            head["kits"]["camp"]["stands"]["generation"],
            head["kits"]["camp"]["staged"]["release"]["generation"],
            head["kits"]["camp"]["stops"]
        );
    }
}

#[test]
fn probe_4_channel_report_and_release_history() {
    let whole = three();
    p_busy(&whole);
    let name = format!("KIT-STORE-HARM-{}LABEL", "x".repeat(235));
    assert_eq!(name.len(), 255);
    let f = whole.say(&name, "back: camp 2\n", 60);
    p_pass(&whole);
    p_show(&whole, "4 pending");
    let report = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
    println!("PROBE 4 entire filename in report = {} ; entire filename in words = {}", report.to_string().contains(&name),report["words"].to_string().contains(&name));
    fs::remove_file(f).unwrap();
    p_quiet(&whole);
    for i in 0..4 { p_pass(&whole); p_show(&whole, &format!("4 quiet pass {i}")); }
}

#[test]
fn probe_5_next_publication_after_call_off() {
    let whole = three();
    let publication = || json_at(&whole.host.dir.join("store/store/whole.camp/publication-camp.json"));
    p_busy(&whole);
    let f = whole.say(P_HARM, "back: camp 2\n", 60);
    p_pass(&whole);
    println!("PROBE 5 pending: {}", publication());
    whole.whole_of("4", &P_URGENT);
    p_pass(&whole);
    println!("PROBE 5 while word stands: {}", publication());
    fs::remove_file(f).unwrap();
    p_pass(&whole);
    println!("PROBE 5 first publication on withdrawal: {}", publication());
    p_quiet(&whole); for _ in 0..4 {p_pass(&whole);}
    p_show(&whole, "5 settled");
}

#[test]
fn probe_6_kill_before_enter() {
    let whole = three();
    p_busy(&whole);
    fs::write(whole.at("b"), "mine").unwrap();
    let f = whole.say(P_HARM, "back: camp 2\n", 60);
    fs::write(whole.host.dir.join("store/probe-crash"), "").unwrap();
    let out = whole.host.command().args(["pass", &whole.host.path("store")]).output().unwrap();
    println!("PROBE 6 crash: {:?} signal={:?}",out.status.code(), out.status.signal()); assert_eq!(out.status.signal(),Some(9));
    fs::remove_file(f).unwrap(); p_pass(&whole); p_quiet(&whole); for _ in 0..3 {p_pass(&whole);}
    whole.whole_of("4", &P_URGENT); for _ in 0..6 {p_pass(&whole);}
    p_show(&whole, "6 six quiet passes with release 4");
}

#[test]
fn probe_7_completed_revision() {
    let whole=spoken(); whole.publish(&["sign","camp"]); whole.test("used","echo 9");
    whole.whole_of("2", &P_URGENT);whole.host.pass();whole.publish(&["advance"]);
    fs::write(whole.at("b"),"own2").unwrap();let rev=whole.revise();whole.host.pass();
    whole.whole_of("3", &P_URGENT);whole.host.pass();whole.publish(&["advance"]);whole.host.pass();
    let f=whole.say(P_HARM,"back: camp 2\n",60);whole.host.pass();
    println!("PROBE 7 done: {} {} same revision={}",whole.read("a"),whole.read("b"),whole.revision()==rev);
    fs::remove_file(f).unwrap();for _ in 0..3{whole.host.pass();}
    println!("PROBE 7 file gone: {} {} same revision={}",whole.read("a"),whole.read("b"),whole.revision()==rev);
}

#[test]
fn probe_8_prior_and_intervening_failure() {
    for between in [true,false] {
        let whole = spoken(); whole.publish(&["sign","camp"]);
        fs::write(whole.at("jobs"), "").unwrap(); whole.test("used", P_USED);p_busy(&whole);p_quiet(&whole);
        for a in ["2","3"] {whole.whole_of(a,&[]);whole.host.pass();}
        fs::write(whole.host.dir.join("busy"),"").unwrap();
        if !between {p_job(&whole,"bad");whole.host.pass();println!("PROBE 8 recorded: {}",p_trial(&whole));}
        let f=whole.say(P_HARM, "back: camp 2\n", 60);p_pass(&whole);
        fs::remove_file(f).unwrap();
        if between {let a=whole.publish(&["advance"]);println!("PROBE 8 advance before pass: {}",a.replace('\n'," | "));}
        p_pass(&whole);p_quiet(&whole);for _ in 0..3{p_pass(&whole);}println!("PROBE 8 between={between} runs={} trial={}",whole.read("a"),p_trial(&whole));
    }
}

#[test]
fn probe_9_a_completed_rollback_releases_its_baseline() {
    let w=spoken(); w.publish(&["sign","camp"]); w.test("used","echo 0");
    w.host.config(0,0);for a in ["2","3"] {w.whole_of(a,&[]);w.host.pass();}
    let state=p_state(&w); let digest=state["ran"]["whole/camp"][1].as_str().unwrap().to_owned();
    let f=w.say(P_HARM,"back: camp 2\n",60);w.host.pass();fs::remove_file(f).unwrap();w.host.pass();
    for (i,a) in ["4","5","6"].iter().enumerate() {w.whole_of(a,&P_URGENT);super::words::last_stands(&w,4+i as u64);w.host.pass();}
    for _ in 0..3{w.host.pass();}
    let state=p_state(&w);let kept=&state["kept"][format!("whole/camp {digest}")];
    println!("PROBE 9 runs={} copy={} reason={} stored={} original={}", w.read("a"), w.host.dir.join("store/store/whole.camp/releases").join(&digest).exists(),kept,state["recalls"]["whole/camp"]["sent"],digest);
}

#[test]
fn probe_10_accepting_a_first_word() {
    let w=three();p_busy(&w);let file=w.host.dir.join("store/probe-log");fs::write(&file,"").unwrap();
    w.say(P_HARM,"back: camp 2\n",0);p_pass(&w);println!("PROBE 10 accepting a first pending word: {}",fs::read_to_string(file).unwrap().replace('\n',"; "));
}
