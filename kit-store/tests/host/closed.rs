//! From the first active release of a component on, its launchers start no program that the campaign had ahead of the store.

use super::*;

impl Fleet {
    /// The launcher of the campaign on host N.
    pub fn launcher(&self, n: u32) -> PathBuf {
        self.host.dir.join(format!("work-{n}/tool"))
    }

    pub fn starts(&self, n: u32) -> Output {
        Command::new(self.launcher(n)).arg("x").output().unwrap()
    }

    /// The drop-in of the unit of `with_unit`.
    pub fn drop_in(&self) -> PathBuf {
        let dir = self.host.dir.join("config/systemd/user");
        dir.join("made.service.d/50-store-1.conf")
    }

    /// Gives the campaign on host 1 the kit desk, which a unit starts, under a made `systemctl`. That one writes each of its calls into `calls`, and `ended`
    /// has what it says of the last job of the unit.
    pub fn with_unit(&self) {
        let dir = &self.host.dir;
        let own = self.host.path("work-1/desk");
        script(Path::new(&own), "echo own \"$@\"");
        let body = format!(
            "echo \"$*\" >>'{0}/calls'\ncase \"$*\" in\n*' cat made.service') echo '# /made.service'; echo 'ExecStart={own} now' ;;\n\
             *IgnoreSIGPIPE*) echo yes ;;\n*'-p Result '*) cat '{0}/ended' ;;\n*'-p ExecStart '*) cat '{1}' ;;\nesac",
            dir.display(),
            self.drop_in().display()
        );
        script(&dir.join("bin/systemctl"), &body);
        change(&dir.join("store-1/config.json"), |config| {
            config["units"] = true.into()
        });
        let join = json!({"campaign": "c1", "kit": "desk", "contract": "v1", "checks": {"says": "says"}, "units": {"made.service": "bin/tool"}});
        fs::write(dir.join("desk.json"), join.to_string()).unwrap();
        self.under_units(&["join", &self.host.path("desk.json")]);
    }

    /// WORDS to host 1, which finds that `systemctl`.
    pub fn under_units(&self, words: &[&str]) -> String {
        let out = self.with_units(words);
        assert!(out.status.code().is_some_and(|code| code < 2), "{out:?}");
        text(&out.stdout)
    }

    fn with_units(&self, words: &[&str]) -> Output {
        self.units(words).output().unwrap()
    }

    fn units(&self, words: &[&str]) -> Command {
        let (store, bin) = (self.host.path("store-1"), self.host.path("bin"));
        let path = format!("{bin}:{}", std::env::var("PATH").unwrap());
        let mut command = self.host.command();
        command
            .env("PATH", path)
            .env("XDG_CONFIG_HOME", self.host.dir.join("config"));
        command.args(["--top", &store, "--host", "h1"]).args(words);
        command
    }

    /// What the manager runs for the unit.
    pub fn unit_starts(&self) -> Command {
        let text = fs::read_to_string(self.drop_in()).unwrap();
        let line = text
            .lines()
            .filter_map(|line| line.strip_prefix("ExecStart="))
            .next_back()
            .unwrap();
        let mut command = Command::new("sh");
        // The manager starts the line itself, so its number is that of the program. Some shells keep a process of their own around the last command.
        command
            .arg("-c")
            .arg(format!("exec {}", line.replace("$$", "$")));
        command
    }

    /// Lets release 1 of desk stand.
    pub fn desk_stands(&self) {
        self.publish("sign", &[]);
        let first = self.draft_of("desk");
        self.publish("ship", &["desk", "v1", &first, "says", "--urgent", "made"]);
        self.head_with("desk", |row| {
            row["stands"] = row["staged"]["release"].take();
            row.as_object_mut().unwrap().remove("staged");
        });
    }
}

/// The store gives no release at three moments. Rejects a launcher that is closed ahead of the activation, and one that starts the program of the
/// campaign behind it: with no store, with no release that fits, or once a `stop` led back.
#[test]
fn a_launcher_starts_nothing_beside_the_store_once_a_component_is_active() {
    let fleet = Fleet::new();
    let own = fleet.host.dir.join("work-1/tool.own");
    let program = fleet.host.dir.join("store-1/program");
    let away = fleet.host.dir.join("away");
    let without = |n: u32| {
        fs::rename(&program, &away).unwrap();
        let out = fleet.starts(n);
        fs::rename(&away, &program).unwrap();
        out
    };
    assert_eq!(text(&without(1).stdout), "own x");
    let first = fs::read(fleet.launcher(1)).unwrap();
    fleet.installs_all(2);
    assert!(fs::read(fleet.launcher(1)).unwrap() == first);
    fleet.activate("2");
    assert_eq!(text(&without(1).stdout), "own x");
    fleet.round();
    let mode = fs::metadata(fleet.launcher(1))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(
        (fleet.work(1, 1), mode & 0o111),
        ("release 2 x".into(), 0o111)
    );
    let out = without(1);
    assert_eq!(
        (out.status.code(), text(&out.stdout)),
        (Some(127), String::new())
    );
    let said = text(&out.stderr);
    assert!(
        said.contains("does not start, so tool of c1 starts nothing"),
        "{said}"
    );
    // No release here fits the campaign any more.
    let policy = fleet
        .host
        .dir
        .join("store-1/store/c1.tool/subscriptions/c1/tool/policy.json");
    let kept = fs::read(&policy).unwrap();
    change(&policy, |policy| policy["contract"] = "v2".into());
    let out = fleet.starts(1);
    assert_eq!(
        (out.status.code(), text(&out.stdout)),
        (Some(127), String::new()),
        "{out:?}"
    );
    fs::write(&policy, kept).unwrap();
    let said = text(&fleet.on(1, &["status"]).stdout);
    assert!(
        said.contains("c1 tool: runs release 2, the newest. But the last start started nothing: "),
        "{said}"
    );
    assert!(own.exists());
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 1 x");
    assert_eq!(text(&without(1).stdout), "");
    // A pass that has nothing to close writes nothing.
    let record = fleet.host.dir.join("store-1/joins/c1.tool.json");
    let before = fs::metadata(&record).unwrap().modified().unwrap();
    fleet.pass(1);
    assert_eq!(fs::metadata(&record).unwrap().modified().unwrap(), before);
}

/// Rejects a launcher that stays open where the pass ended between its record and the file, one that takes the place of what somebody wrote there, and
/// a changed one that nobody hears of.
#[test]
fn a_launcher_that_was_cut_off_or_changed_is_closed_or_named() {
    let fleet = Fleet::new();
    let open = fs::read_to_string(fleet.launcher(1)).unwrap();
    fleet.installs_all(2);
    fleet.activate("2");
    // The campaign on host 2 starts its own program again by hand.
    fs::copy(fleet.host.dir.join("work-2/tool.own"), fleet.launcher(2)).unwrap();
    fleet.round();
    let closed = fs::read_to_string(fleet.launcher(1)).unwrap();
    assert_ne!(open, closed);
    fs::write(fleet.launcher(1), &open).unwrap();
    let place = fleet.host.path("work-1/tool");
    change(&fleet.host.dir.join("store-1/joins/c1.tool.json"), |laid| {
        laid["programs"][&place]["closed"]["before"] = open.clone().into()
    });
    fleet.pass(1);
    assert_eq!(fs::read_to_string(fleet.launcher(1)).unwrap(), closed);
    assert_eq!(fleet.effective(1, &[]).0, 0);
    assert_eq!(text(&fleet.starts(2).stdout), "own x");
    let (status, said) = fleet.effective(2, &[]);
    let line = "work-2/tool was changed by hand, so the store no longer starts it";
    assert!(
        status == 1 && said["why"].to_string().contains(line),
        "{status} {said}"
    );
    change(&fleet.host.dir.join("store-2/state.json"), |state| {
        state["reported"] = Value::Null
    });
    fleet.pass(2);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 is active, and h2 has it for c2. ") && said.contains(line),
        "{said}"
    );
}

/// Rejects a `leave` that brings the unguarded program back behind an activation, one that loses it, and one that keeps it from a campaign whose
/// component was never active.
#[test]
fn a_leave_behind_an_activation_gives_no_unguarded_program_back() {
    let fleet = Fleet::new();
    fleet.installs_all(2);
    let leave = |n: u32| {
        let out = fleet.on(n, &["leave", &format!("c{n}"), "tool"]);
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    };
    assert!(leave(5).contains("c5 starts its own programs of tool again"));
    assert_eq!(text(&fleet.starts(5).stdout), "own x");
    fleet.shipped(61);
    fleet.activate("2");
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    let said = leave(1);
    assert!(
        said.contains("c1 starts nothing of tool from now on"),
        "{said}"
    );
    let line = said
        .lines()
        .find(|line| {
            line.contains(
                "is gone, since the campaign's own program speaks other messages than its peers",
            )
        })
        .unwrap();
    let kept = line.rsplit_once("That one is ").unwrap().1;
    assert!(!fleet.launcher(1).exists() && !fleet.host.dir.join("work-1/tool.own").exists());
    assert_eq!(
        text(&Command::new(kept).arg("x").output().unwrap().stdout),
        "own x"
    );
}

#[test]
fn a_leave_keeps_each_unit_where_the_file_of_one_does_not_read() {
    let fleet = Fleet::new();
    fleet.with_unit();
    let stub = fleet.host.dir.join("bin/systemctl");
    let body = fs::read_to_string(&stub).unwrap();
    script(&stub, &body.replace("' cat made.service')", "' cat '*)"));
    let join = fleet.host.path("desk.json");
    change(Path::new(&join), |join| {
        join["units"]["other.service"] = "bin/tool".into()
    });
    fleet.under_units(&["join", &join]);
    let made = fleet.drop_in();
    let other = made
        .parent()
        .unwrap()
        .with_file_name("other.service.d/50-store-1.conf");
    let texts = || [&made, &other].map(|file| fs::read(file).ok());
    let before = texts();
    assert!(before.iter().all(Option::is_some));
    let record = fleet.host.dir.join("store-1/joins/c1.desk.json");
    let mode = |mode| fs::set_permissions(&other, Permissions::from_mode(mode)).unwrap();
    mode(0o0);
    let out = fleet.with_units(&["leave", "c1", "desk"]);
    mode(0o644);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let why = format!("{}: Permission denied", other.display());
    assert!(text(&out.stderr).contains(&why), "{out:?}");
    assert!(record.exists() && texts() == before);
    let out = fleet.with_units(&["leave", "c1", "desk"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!record.exists() && texts() == [None, None]);
}

#[test]
fn a_leave_keeps_a_directory_in_the_place_of_a_units_file() {
    let fleet = Fleet::new();
    fleet.with_unit();
    let place = fleet.drop_in();
    fs::remove_file(&place).unwrap();
    fs::create_dir(&place).unwrap();
    fs::write(place.join("notes"), "mine").unwrap();
    let said = fleet.under_units(&["leave", "c1", "desk"]);
    assert!(said.contains("was changed by hand and stays"), "{said}");
    assert_eq!(fs::read(place.join("notes")).unwrap(), b"mine");
    assert!(!fleet.host.dir.join("store-1/joins/c1.desk.json").exists());
}

/// The campaign edits the file between the first look and the change. Rejects a `leave` that goes by the first look.
#[test]
fn a_leave_keeps_a_file_of_a_unit_that_changes_during_the_call() {
    let fleet = Fleet::new();
    fleet.with_unit();
    let [tool, new, join] = ["work-1/extra", "new", "desk.json"].map(|name| fleet.host.path(name));
    script(Path::new(&tool), "echo own \"$@\"");
    change(Path::new(&join), |join| {
        join["programs"] = json!({&tool: "bin/tool"})
    });
    fleet.under_units(&["join", &join]);
    fs::write(&new, "mine").unwrap();
    let place = fleet.drop_in();
    let faults = [
        // The last look ahead of the first change.
        format!("LOOK={tool}.own"),
        "ERRORS=-1".to_owned(),
        format!("FROM={new}"),
        format!("TO={}", place.display()),
    ];
    let leave = fleet.units(&["leave", "c1", "desk"]);
    let out = cut::behind(&faults, &fleet.host, &leave);
    assert!(cut::met(&out) && out.status.success(), "{out:?}");
    assert_eq!(fs::read(&place).unwrap(), b"mine", "{out:?}");
    let said = format!("{} was changed by hand and stays", place.display());
    assert!(text(&out.stdout).contains(&said), "{out:?}");
}

#[test]
fn a_leave_keeps_a_changed_file_of_a_unit_where_one_look_or_two_at_it_fail() {
    for second in ["", ",5"] {
        for turn in 1.. {
            let fleet = Fleet::new();
            fleet.with_unit();
            let place = fleet.drop_in();
            let mut mine = fs::read(&place).unwrap();
            *mine.last_mut().unwrap() = b'#';
            fs::write(&place, &mine).unwrap();
            let errors = format!("{}{second}", cut::nth(5, turn));
            let faults = [format!("LOOK={}", place.display()), errors];
            let leave = fleet.units(&["leave", "c1", "desk"]);
            let out = cut::behind(&faults, &fleet.host, &leave);
            let met = cut::met(&out);
            assert_eq!(fs::read(&place).ok(), Some(mine.clone()), "{out:?}");
            let lost = met && !second.is_empty();
            assert_eq!(out.status.code(), Some(i32::from(lost)), "{out:?}");
            let record = fleet.host.dir.join("store-1/joins/c1.desk.json");
            assert_eq!(record.exists(), lost, "{out:?}");
            if lost {
                let why = format!("{}: Input/output error", place.display());
                assert!(text(&out.stderr).contains(&why), "{out:?}");
                let again = fleet.units(&["leave", "c1", "desk"]).output().unwrap();
                assert!(again.status.success(), "{again:?}");
                assert_eq!(fs::read(&place).ok(), Some(mine), "{again:?}");
            }
            if !met {
                assert!(turn > 1);
                break;
            }
        }
    }
}

/// A unit of the campaign starts the component. Rejects a drop-in that falls back to the unit's own command behind the activation, one that systemd does
/// not read anew, and a `leave` that lets the unit start its own command.
#[test]
fn a_unit_of_a_component_starts_nothing_beside_the_store() {
    let fleet = Fleet::new();
    let dir = &fleet.host.dir;
    let calls = dir.join("calls");
    fleet.with_unit();
    let on = |words: &[&str]| fleet.under_units(words);
    let start = || fleet.unit_starts().output().unwrap();
    assert_eq!(super::text(&start().stdout), "own now");
    fleet.desk_stands();
    on(&["pass"]);
    let mut said = direct::said(2);
    said["targets"]["hosts"] = json!({"h1": ["c1"]});
    fleet.checked("channel", &fleet.component("desk", "2", &said).words());
    on(&["pass"]);
    let words = fleet.activation("desk", "2");
    fleet.checked(
        "channel",
        &words.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let reloads = || {
        fs::read_to_string(&calls)
            .unwrap()
            .matches("daemon-reload")
            .count()
    };
    let before = reloads();
    on(&["pass"]);
    assert_eq!(super::text(&start().stdout), "release 2 now");
    assert_eq!(reloads(), before + 1);
    on(&["pass"]);
    assert_eq!(reloads(), before + 1);
    fs::rename(dir.join("store-1/program"), dir.join("away")).unwrap();
    let out = start();
    assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
    fs::rename(dir.join("away"), dir.join("store-1/program")).unwrap();
    let said = on(&["leave", "c1", "desk"]);
    assert!(said.contains("stays and starts nothing, since the unit's own command speaks other messages than its peers"), "{said}");
    let out = start();
    assert!(
        out.status.code() == Some(127) && out.stdout.is_empty(),
        "{out:?}"
    );
    assert!(
        super::text(&out.stderr).contains("keeps this unit from its own command"),
        "{out:?}"
    );
}
