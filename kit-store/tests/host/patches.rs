use super::cut::{faulty, met, nth};
use super::*;

const LEAD: (&str, &str) = ("LEAD.md", "read this\n");
const OPS: (&str, &str) = ("ops/tick", TICK);

/// `calls()` reports only release 2 hook calls. Each entry records `DIFF` on hook entry, before `ready` runs `more`.
struct Asked(Whole);

impl Asked {
    fn new(more: &str, search: bool) -> Self {
        let whole = Whole::new();
        whole.renew(&[("diff", whole.host.path("notes").into())]);
        if search {
            let readers = whole.host.dir.join("readers");
            directory(&readers).unwrap();
            whole.renew(&[("search", json!({"places": [readers]}))]);
        }
        let says = |name| format!("echo \"{name} ${{DIFF-none}}\" >> ../asked");
        whole.test("ready", &format!("{}{more}", says("ready")));
        whole.test("after", &says("after"));
        whole.ship(&[LEAD, OPS, ("a", "1")]);
        whole.host.pass();
        fs::write(whole.host.dir.join("asked"), "").unwrap();
        whole.ship(&[LEAD, OPS, ("a", "2")]);
        Asked(whole)
    }

    fn patch(&self) -> String {
        self.0.host.path("notes/whole.camp.release-2.patch")
    }

    fn calls(&self) -> String {
        let asked = fs::read_to_string(self.0.host.dir.join("asked")).unwrap();
        asked.replace(&self.patch(), "patch")
    }
}

/// Tests append this fragment to `ready`'s command to change the patch path before the next lookup.
fn takes(more: &str) -> String {
    format!("; [ -z \"${{DIFF-}}\" ] || {{ rm \"$DIFF\"{more}; }}")
}

#[test]
fn no_later_call_gets_the_path_of_a_patch_that_ready_took_away() {
    let makes = " && mkdir \"$DIFF\"";
    let twice = "ready patch\nready none\nafter none\n";
    let once = "ready patch\nafter none\n";
    for (more, search, calls) in [
        ("", false, once),
        ("", true, twice),
        (makes, false, once),
        (&format!("{makes} && false"), false, twice),
    ] {
        let asked = Asked::new(&takes(more), search);
        asked.0.host.pass();
        asked.0.host.pass();
        assert_eq!(asked.calls(), calls, "{more} {search}");
        assert!(!Path::new(&asked.patch()).is_file());
        assert_eq!(asked.0.read("a"), "2");
    }
}

#[test]
fn one_failed_lookup_of_a_patch_costs_no_call_its_path() {
    let with = |more: &str, error, turn| {
        let asked = Asked::new(more, false);
        let fault = [format!("LOOK={}", asked.patch()), nth(error, turn)];
        let out = faulty(&fault, &asked.0.host, &["pass"]);
        (asked.calls(), met(&out))
    };
    let both = "ready patch\nafter patch\n".to_owned();
    for (error, turn) in [(2, 1), (2, 2), (5, 1), (5, 2)] {
        assert_eq!(with("", error, turn), (both.clone(), true));
    }
    assert_eq!(with("", 5, 3), (both, false));
    // One lookup finds the patch for `ready`, and two find none for `after`.
    let gone = "ready patch\nafter none\n".to_owned();
    assert_eq!(with(&takes(""), 5, 3), (gone.clone(), true));
    assert_eq!(with(&takes(""), 5, 4), (gone, false));
}

#[test]
fn the_patch_of_a_way_back_has_the_number_of_the_revision_that_comes() {
    let whole = driven();
    whole.ship(&[LEAD, OPS, ("a", "1\n"), ("b", "1\n")]);
    whole.go();
    whole.publish(&["sign", "camp"]);
    whole.ship(&[LEAD, OPS, ("a", "2\n"), ("b", "1\n")]);
    whole.go();
    fs::write(whole.at("b"), "mine\n").unwrap();
    whole.revise();
    whole.go();
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    let said = whole.host.pass();
    let name = "notes/whole.camp.release-1-revision-2.patch";
    assert!(said.contains(&whole.host.path(name)), "{said}");
    let patch = whole.patch("release-1-revision-2");
    assert!(patch.contains("-2\n+1\n"), "{patch}");
}
