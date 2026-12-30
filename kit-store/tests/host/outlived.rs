//! When `KIT_STORE_REQUEST_HELD` matches the request path, `kit-store check` sends SIGKILL to its process group after acquiring a shared lock on the request.

use super::*;
use std::collections::BTreeMap;

const NAMES: [&str; 7] = [
    "service", "verifier", "check", "child", "orphan", "timed", "session",
];

fn pids(host: &Host) -> BTreeMap<String, String> {
    let begun = std::time::Instant::now();
    loop {
        let all = fs::read_to_string(host.dir.join("pids")).unwrap_or_default();
        let all = all.lines().filter_map(|line| line.split_once(' '));
        let all: BTreeMap<_, _> = all.map(|(name, pid)| (name.into(), pid.into())).collect();
        if all.len() == NAMES.len() {
            return all;
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "{all:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Process-group membership determines which processes survive: `orphan` dies in the verifier's group, while `service`, `timed`, and `session` survive in
/// separate groups.
#[test]
fn a_killed_pass_takes_the_process_group_of_its_checks_along() {
    let host = Host::new();
    let pids_at = host.path("pids");
    let one = |name: &str| format!("sh -c 'echo {name} $$ >>{pids_at}; exec sleep 600'");
    script(
        &host.dir.join("alpha"),
        &format!(
            "setsid {} >/dev/null 2>&1 &\nuntil grep -q service {pids_at}; do sleep 0.01; done",
            one("service")
        ),
    );
    script(
        &host.dir.join("says"),
        &format!(
            "echo verifier $PPID >>{pids_at}\necho check $$ >>{pids_at}\n{} &\n({} &)\ntimeout 600 {} &\nsetsid {} &\nwait",
            one("child"),
            one("orphan"),
            one("timed"),
            one("session")
        ),
    );
    host.join_file("made", "v1", &json!({"alpha": "alpha", "says": "says"}));
    host.top(&["join", &host.path("made.json")], 0);
    let out = host.ship_as("echo release 1 \"$@\"", "v1", "alpha,says");
    assert!(out.status.success(), "{out:?}");
    let mut pass = host.command();
    let mut pass = pass.args(["pass", &host.path("store")]).spawn().unwrap();
    let pids = pids(&host);
    pass.kill().unwrap();
    pass.wait().unwrap();
    let begun = std::time::Instant::now();
    let left = || NAMES.map(|name| runs(&pids[name]));
    while left() != [true, false, false, false, false, true, true] {
        assert!(begun.elapsed() < Duration::from_secs(20), "{:?}", left());
        std::thread::sleep(Duration::from_millis(5));
    }
    for name in ["service", "timed", "session"] {
        Command::new("kill").arg(&pids[name]).status().unwrap();
    }
}

#[test]
fn checks_go_on_unless_the_free_lock_is_the_one_of_their_own_request() {
    use std::os::unix::process::CommandExt;
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let dir = host
        .dir
        .join("store/store/made.tool/subscriptions/made/tool/checks/attempt-1");
    let request = dir.join("instruction.md");
    let evidence = host.dir.join("evidence");
    let checks = |held: Option<&Path>| {
        let _ = fs::remove_file(&evidence);
        let mut verify = Command::new(host.dir.join("store/checks/made/tool/verify"));
        verify.env_remove("KIT_STORE_REQUEST_HELD");
        verify.envs(held.map(|held| ("KIT_STORE_REQUEST_HELD", held)));
        let ended = verify.args([&request, &evidence]).process_group(0).status();
        (ended.unwrap(), evidence.exists())
    };
    for other in [None, Some(Path::new("1")), Some(dir.as_path())] {
        let (ended, passed) = checks(other);
        assert!(ended.success() && passed, "{other:?}: {ended:?}");
    }
    let (ended, passed) = checks(Some(&request));
    assert!(ended.signal() == Some(9) && !passed, "{ended:?}");
}
