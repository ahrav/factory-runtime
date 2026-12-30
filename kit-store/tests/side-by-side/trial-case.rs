
#[test]
fn review_after_collision_on_a_real_trial() {
    let f = Fleet::new();
    let h = &f.host;
    script(&h.dir.join("brief"), "sleep .25");
    script(&h.dir.join("other"), "if [ \"$GENERATION\" = 2000 ]; then mkdir \"$HOME/fixture-port\" || exit 9; sleep 1.8; rmdir \"$HOME/fixture-port\"; fi");
    script(&h.dir.join("after"), &format!("mkdir '{}' || exit 7; rmdir '{}'", h.path("fixture-port"), h.path("fixture-port")));
    let dir = h.dir.join("a-files"); directory(&dir).unwrap();
    let spec = json!({"campaign":"a","kit":"tool","contract":"v1","checks":{"says":"brief"},"tree":dir,"after":"after"});
    let file = h.dir.join("a.json"); fs::write(&file,spec.to_string()).unwrap();
    assert!(f.on(1,&["enroll",file.to_str().unwrap()]).status.success());
    review_slow_campaign(&f,"z","other"); f.pass(1);
    f.ship(2,"*"); f.pass(1);
    let state = h.dir.join("store-1/state.json");
    let show = || {
        let t = &json_at(&state)["trials"]["a/tool"];
        println!("OBS trial: {} {}; actual files: {}",t["verdict"],t["why"],text(&Command::new(dir.join("bin/tool")).output().unwrap().stdout));
    };
    show(); f.pass(1); show();
}
