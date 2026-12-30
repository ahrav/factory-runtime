
fn review_slow_campaign(fleet: &Fleet, name: &str, check: &str) {
    let host = &fleet.host;
    let program = host.dir.join(name).join("tool");
    script(&program, "echo original");
    let spec = json!({"campaign":name,"kit":"tool","contract":"v1","checks":{"says":check},"programs":{program.to_str().unwrap():"bin/tool"}});
    let path = host.dir.join(format!("fixture-{name}.json"));
    fs::write(&path, spec.to_string()).unwrap();
    let out = fleet.on(1, &["enroll",path.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
}

fn review_pass(fleet: &Fleet) -> Child {
    let path = fleet.host.path("store-1");
    fleet.host.command().args(["--no-units","--top",&path,"--host","h1","pass"]).stdout(Stdio::null()).spawn().unwrap()
}

fn review_wait(path: &Path) {
    let start = std::time::Instant::now();
    while !path.exists() {
        assert!(start.elapsed() < Duration::from_secs(40), "{path:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn review_first_activation_interrupted_at_later_campaign() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    fleet.activate("2");
    let original = fs::read(fleet.launcher(1)).unwrap();
    let h = &fleet.host;
    script(&h.dir.join("pause"), "touch \"$HOME/started-$CAMPAIGN\"; i=0; while [ ! -e \"$HOME/release-gate\" ] && [ $i -lt 1500 ]; do i=$((i+1)); sleep .02; done");
    for name in ["y","z"] { review_slow_campaign(&fleet, name, "pause"); }
    let mut p = review_pass(&fleet);
    review_wait(&h.dir.join("started-y"));
    let began = std::time::Instant::now();
    let selected = h.dir.join("store-1/store/c1.tool/subscriptions/c1/tool/selection.json");
    while json_at(&selected)["exercised"]["generation"] != 2000 {
        assert!(began.elapsed() < Duration::from_secs(40));
        std::thread::sleep(Duration::from_millis(5));
    }
    p.kill().unwrap();
    assert_eq!(p.wait().unwrap().signal(), Some(9));
    fs::write(h.dir.join("release-gate"), "").unwrap();
    println!("OBS activation: c1 exercised=2000; c1 launcher still original with --else: {}", fs::read(fleet.launcher(1)).unwrap() == original && String::from_utf8_lossy(&original).contains("--else"));
    let left = fleet.on(1, &["leave", "c1", "tool"]);
    println!("OBS leave: {} ; original path remains: {}", text(&left.stdout).lines().last().unwrap_or(""), fleet.launcher(1).exists());
    assert!(left.status.success());
    fleet.pass(1);
}

#[test]
fn review_channel_freeze_after_a_check_starts() {
    let fleet = Fleet::new();
    let h = &fleet.host;
    script(&h.dir.join("wait_for_freeze"), "echo \"$CAMPAIGN\" >> \"$HOME/started\"; i=0; while [ ! -e \"$HOME/release-gate\" ] && [ $i -lt 1500 ]; do i=$((i+1)); sleep .02; done");
    for name in ["t","u","v","w","x","y"] { review_slow_campaign(&fleet, name, "wait_for_freeze"); }
    fleet.ship(2,"*");
    let mut p = review_pass(&fleet);
    review_wait(&h.dir.join("started"));
    fleet.publish("freeze", &["during a pass"]);
    let count = fs::read_to_string(h.dir.join("started")).unwrap().lines().count();
    fs::write(h.dir.join("release-gate"), "").unwrap();
    assert!(p.wait().unwrap().success());
    let all = fs::read_to_string(h.dir.join("started")).unwrap().lines().count();
    let last = Command::new(h.dir.join("y/tool")).output().unwrap();
    println!("OBS freeze: {count} of {all} fixture checks had started when freeze returned; last campaign runs {}", text(&last.stdout));
}
