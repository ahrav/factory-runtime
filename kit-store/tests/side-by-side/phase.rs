
#[test]
fn review_post_steps_between_checks() {
    let f = Fleet::new(); let h = &f.host;
    f.installs_all(2); f.activate("2");
    let check = format!("if grep -q -- --else '{}'; then echo open; else echo closed; fi >> '{}'; exit 1", f.launcher(1).display(),h.path("phase"));
    script(&h.dir.join("phase-check"), &check);
    review_slow_campaign(&f,"y","phase-check");
    f.pass(1);
    let words = fs::read_to_string(h.dir.join("phase")).unwrap().replace('\n'," ");
    println!("OBS ordered c1 launcher as read by y's checks: {words}");
}
