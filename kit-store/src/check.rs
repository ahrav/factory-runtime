//! The verifier that the store runs on each new release, and the store's own test of a new
//! program of itself.

use crate::attach::Laid;
use crate::channel::{make_key, Channel, Shipment};
use crate::deployment::{self, bundle, Subscription};
use crate::files::{self, At, Res};
use crate::head::Plan;
use crate::host::{remove, retired, setup, Config, Left, Top, HOST, NOTHING};
use crate::pass::{pass, told, State, STEP};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

#[derive(Deserialize)]
struct Instruction {
    subscription: Subscription,
    generation: u64,
    tree: PathBuf,
    checks: BTreeSet<String>,
    purpose: String,
}

/// Runs each check of the release in INSTRUCTION and writes the evidence. A check has the
/// campaign's test, the release's test or both, and one that has neither fails. Each test runs
/// in an empty directory with a cleared environment and gets the tree as TREE.
pub fn check(top: &Top, instruction: &Path, evidence: &Path) -> Res<()> {
    let asked: Instruction = files::read(instruction)?;
    if asked.purpose != "exercise" {
        return Err(format!("{}: expected an exercise", asked.purpose));
    }
    let Subscription { campaign, kit } = &asked.subscription;
    let own = top.checks(campaign, kit).join("own");
    let back: Option<u64> = files::optional(&top.checks(campaign, kit).join("back"))?;
    let spared: Option<(u64, BTreeSet<String>)> =
        files::optional(&top.checks(campaign, kit).join("spared"))?;
    let (revision, spared) = spared.unwrap_or_default();
    let scratch = top.at("tmp").join(format!("check-{}", std::process::id()));
    let home = std::env::var_os("HOME").unwrap_or_default();
    // A release that lacks a program which the campaign starts from it would send each start back to
    // the campaign's own.
    if campaign != HOST {
        let laid: Laid = files::read(&top.laid(campaign, kit))?;
        let join = laid.join.iter();
        for name in join.flat_map(|j| j.units.values().chain(j.programs.values())) {
            let found = files::seen(&asked.tree.join(name))?;
            if !found.is_some_and(|m| m.is_file() && m.permissions().mode() & 0o100 != 0) {
                return Err(format!(
                    "the release has no program {name}, which {campaign} starts"
                ));
            }
        }
    }
    // The campaign asked for the release that it ran, so no check of a new release stands in its way: one that compares it with what the
    // campaign holds now would refuse it for each file that the later release brought. `after` judges it in a `tree`.
    let backward = back == Some(asked.generation);
    let number = told(top, &asked.subscription, asked.generation);
    let digest = bundle::digest(&asked.tree).at("tree")?;
    let state = State::of(top);
    let part = format!("{campaign}/{kit}");
    let recall = state.recalls.get(&part);
    let ran = backward
        && recall.is_some_and(|last| last.to.generation == number / STEP)
        && (state.ran_here(&part, &digest)
            || files::read::<Laid>(&top.laid(campaign, kit))?
                .join
                .is_some_and(|join| join.tree.is_some()));
    let checks = asked.checks.iter().filter(|_| !ran);
    let done = checks.into_iter().try_for_each(|name| {
        let mut tests = Vec::new();
        for test in [own.join(name), asked.tree.join(".kit/checks").join(name)] {
            tests.extend(
                files::seen(&test)?
                    .filter(|seen| seen.is_file())
                    .map(|_| test),
            );
        }
        if tests.is_empty() && backward {
            // The stopped release brought this check, and the tree that ran ahead of it knows none.
            return Ok(());
        }
        // When `tests` is empty, the matching revision inherits its base's pass for checks in `spared`.
        if tests.is_empty() && revision == asked.generation && spared.contains(name) {
            return Ok(());
        }
        if tests.is_empty() {
            return Err(format!(
                "check {name}: neither the campaign nor the release has a test"
            ));
        }
        for test in tests {
            // A check that is stopped leaves its name here as the last line.
            let _ = writeln!(io::stdout(), "check {name}: {} begins", test.display());
            files::remove(&scratch)?;
            files::directory(&scratch)?;
            let status = Command::new(&test)
                .env_clear()
                .env("HOME", &home)
                .env("PATH", "/usr/local/bin:/usr/bin:/bin")
                .env("TREE", &asked.tree)
                .env("CAMPAIGN", campaign)
                .env("GENERATION", number.to_string())
                .envs(backward.then_some(("BACK", "1")))
                .current_dir(&scratch)
                .status()
                .at(test.display())?;
            if !status.success() {
                return Err(format!("check {name} ended with {status}"));
            }
        }
        Ok(())
    });
    files::remove(&scratch)?;
    done?;
    let proof = serde_json::json!({
        "subscription": asked.subscription,
        "generation": asked.generation,
        "loaded": digest,
        "passed": asked.checks,
    });
    fs::write(evidence, proof.to_string()).at(evidence.display())
}

fn expect(ok: bool, what: &str) -> Res<()> {
    ok.then_some(()).ok_or_else(|| format!("self-test: {what}"))
}

/// True where a process that does not answer is all that keeps the trees in LEFT.
fn asleep(left: &Left) -> bool {
    left.unseen.is_empty()
        && left.faults.is_empty()
        && !left.kept.is_empty()
        && left.kept.values().all(|why| why == deployment::ASLEEP)
}

/// Takes a made campaign through the whole cycle in the new directory DIR, with no unit: a first
/// release, a start from it, a broken release that changes nothing, its successor, a cleanup and the
/// removal. With OTHER, each start and each pass is that program's, and this one judges the records.
pub fn self_test(dir: &Path, other: Option<&Path>) -> Res<()> {
    // The test deletes the directory at its end, so one that stands is refused.
    fs::create_dir(dir).at(dir.display())?;
    let dir = &fs::canonicalize(dir).at(dir.display())?;
    let me = fs::canonicalize("/proc/self/exe").at("the running program")?;
    let key = dir.join("key");
    let scratch = dir.join("scratch");
    files::directory(&scratch)?;
    files::directory(&dir.join("channel"))?;
    let channel = Channel {
        source: dir.join("channel").to_string_lossy().into_owned(),
        aws: Vec::new(),
        key: make_key(&key)?,
        least: None,
        file: None,
        records: Arc::default(),
    };
    let top = Top::new(&dir.join("made"))?;
    let config = Config {
        host: "made".into(),
        channel: channel.clone(),
        least: 0,
        keep_hours: 0,
        keep: 0,
        most: 0,
        units: false,
        archive: None,
    };
    setup(&top, config.clone(), None, &[])?;
    let script = |path: &Path, text: &str| files::write(path, text.as_bytes(), 0o755);
    script(&dir.join("own"), "#!/bin/sh\necho own $1\n")?;
    script(
        &dir.join("says"),
        "#!/bin/sh\n\"$TREE/bin/tool\" x | grep '^release [0-9]* x$'\n",
    )?;
    let file = dir.join("join.json");
    let made = serde_json::json!({"campaign":"made","kit":"tool","contract":"v1",
        "checks":{"says":"says"},"programs":{dir.join("own").to_string_lossy():"bin/tool"},
        "links":[dir.join("kit")]});
    files::save(&file, &made)?;
    setup(&top, config, None, &[&file.to_string_lossy()])?;
    if let Some(other) = other {
        files::link(other, &top.program())?;
    }
    let pass = |top: &Top| match other {
        None => pass(top),
        Some(other) => {
            let out = Command::new(other).arg("pass").arg(top.path()).output();
            let out = out.at(other.display())?;
            let said = String::from_utf8_lossy(&out.stderr);
            expect(
                out.status.success(),
                &format!("a pass by the new program ends well: {said}"),
            )
        }
    };
    let started = || -> Res<String> {
        let out = Command::new(dir.join("own")).arg("x").output().at("own")?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    expect(
        started()? == "own x",
        "an empty store starts the campaign's own program",
    )?;
    let ship = |n: u64, text: &str| -> Res<()> {
        let tree = dir.join(format!("tree-{n}"));
        files::directory(&tree.join("bin"))?;
        script(&tree.join("bin/tool"), text)?;
        // The path gives this test's tree a distinct digest.
        let mark = dir.to_string_lossy();
        files::write(&tree.join("mark"), mark.as_bytes(), 0o644)?;
        let wanted = Shipment {
            kit: "tool",
            contract: "v1",
            checks: BTreeSet::from(["says".to_owned()]),
            tree: &tree,
            // `files::directory` closes each directory of it.
            open: true,
            from: "self-test",
            holds: BTreeSet::new(),
            candidate: None,
            note: None,
            beside: &[],
            again: None,
            still: None,
        };
        channel
            .ship(&key, wanted, &Plan::default(), &scratch)
            .map(|_| ())
    };
    ship(1, "#!/bin/sh\necho release 1 $1\n")?;
    pass(&top)?;
    expect(started()? == "release 1 x", "the first release starts")?;
    ship(2, "#!/bin/sh\necho broken on purpose >&2; exit 3\n")?;
    pass(&top)?;
    expect(
        started()? == "release 1 x",
        "a broken release changes no start",
    )?;
    let key_made = Subscription {
        campaign: "made".into(),
        kit: "tool".into(),
    };
    let seen = deployment::inspect(&top.store("made", "tool"), &key_made).at("inspect")?;
    let why = seen.failure.map(|f| f.why).unwrap_or_default();
    expect(
        why.contains("broken on purpose"),
        "the reason holds the check's own words",
    )?;
    ship(3, "#!/bin/sh\necho release 3 $1\n")?;
    pass(&top)?;
    expect(started()? == "release 3 x", "the next release starts")?;
    ship(4, "#!/bin/sh\necho release 4 $1\n")?;
    pass(&top)?;
    pass(&top)?;
    expect(started()? == "release 4 x", "one more release starts")?;
    let kept = fs::read_dir(top.store("made", "tool").join("releases"))
        .at("releases")?
        .count();
    let state = State::of(&top);
    // A process of this host that does not answer keeps each cleanup from its removals, and says nothing on this program.
    let kept_here = state.kept.values().any(|why| why == deployment::ASLEEP);
    expect(
        kept < 4 || kept_here,
        "the cleanup removes a release that nothing needs",
    )?;
    expect(
        state.faults.is_empty(),
        &format!("no fault stands: {:?}", state.faults),
    )?;
    let stays = remove(&top)?.1;
    // Such a process keeps the trees from the removal too. A second look in the same run gives the same answer.
    if let Some(why) = &stays {
        if !asleep(&retired(&top, NOTHING)?) {
            return Err(why.clone());
        }
    }
    expect(
        started()? == "own x",
        "the campaign starts its own program behind the removal",
    )?;
    expect(
        stays.is_some() || !top.path().exists(),
        "the removal leaves no directory",
    )?;
    expect(
        me.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o100 != 0),
        "this program stands",
    )?;
    files::remove(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rejects a self-test that fails for a process of another job, and one that passes over any other reason.
    #[test]
    fn a_process_that_does_not_answer_is_no_fault_of_the_program() {
        let left = |why: &[&str]| Left {
            kept: why
                .iter()
                .map(|w| ((*w).to_owned(), (*w).to_owned()))
                .collect(),
            ..Left::default()
        };
        assert!(asleep(&left(&[deployment::ASLEEP])));
        assert!(!asleep(&left(&[])));
        assert!(!asleep(&left(&[
            deployment::ASLEEP,
            "a process refers to it"
        ])));
        let mut fault = left(&[deployment::ASLEEP]);
        fault.faults.push("a store does not read".into());
        assert!(!asleep(&fault));
        let mut unseen = left(&[deployment::ASLEEP]);
        unseen.unseen.insert("made/tool".into(), "no right".into());
        assert!(!asleep(&unseen));
    }
}
