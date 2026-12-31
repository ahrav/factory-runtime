//! The road of one commit: it is chosen, built and tried.

use crate::commits::Commits;
use crate::config::{Config, Step};
use crate::state::{Candidate, Letter, Place, Release, Stage, State};
use crate::step::{self, End};
use crate::{clock, issue, say, Res};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long a step may find no machine ahead of a letter.
const PATIENCE: u64 = 3600;
/// The directories of the last commits stay, with what each step printed.
const KEPT: usize = 8;

pub struct Road<'a> {
    config: &'a Config,
    place: &'a Place,
    state: State,
}

/// What follows a step.
#[derive(PartialEq)]
enum Next {
    On,
    /// This pass is over. The state says how the next one goes on.
    Rest,
}

/// One pass: whatever can be done now for the commit at hand, or for the newest green one.
pub fn pass(config: &Config, place: &Place) -> Res<()> {
    let Some(_turn) = place.turn()? else {
        say("another pass is at work");
        return Ok(());
    };
    let state = place.load()?;
    let mut road = Road {
        config,
        place,
        state,
    };
    // The road goes on where the code host takes no letter. The pass fails then, so its keeper hears of it.
    let before = issue::tend(config, place, &mut road.state);
    let went = road.go();
    let behind = issue::tend(config, place, &mut road.state);
    went.and(behind).and(before)
}

impl Road<'_> {
    fn go(&mut self) -> Res<()> {
        if let Some(why) = self.place.off() {
            say(&format!("off: {why}"));
            return self.drop_candidate();
        }
        if self.state.now.is_none() {
            self.choose()?;
        }
        if self.stage() == Some(Stage::Build) && self.build()? == Next::Rest {
            return Ok(());
        }
        if self.stage() == Some(Stage::Trial) {
            self.try_out()?;
        }
        Ok(())
    }

    fn stage(&self) -> Option<Stage> {
        self.state.now.as_ref().map(|now| now.stage)
    }

    fn candidate(&mut self) -> &mut Candidate {
        self.state.now.as_mut().expect("a commit is at hand")
    }

    fn save(&self) -> Res<()> {
        self.place.save(&self.state)
    }

    fn drop_candidate(&mut self) -> Res<()> {
        match self.state.now.take() {
            Some(now) => {
                say(&format!("{} is dropped", now.release.version));
                self.save()
            }
            None => Ok(()),
        }
    }

    /// Takes the newest green commit of `main` where the program differs there from the one that is live.
    fn choose(&mut self) -> Res<()> {
        let commits = Commits::new(self.config, self.place);
        commits.fetch()?;
        let live = &self.state.live;
        let Some(commit) = commits.newest_green(&live.commit)? else {
            return Ok(());
        };
        if self.state.failed.contains(&commit) || !commits.changes_program(&live.commit, &commit)? {
            return Ok(());
        }
        if let Some(passed) = &self.state.passed {
            if !commits.changes_program(&passed.commit, &commit)? {
                return Ok(());
            }
        }
        let release = commits.release(&commit)?;
        if number(&release) <= number(live) {
            let (new, live) = (&release.version, &live.version);
            return Err(format!("{commit} is {new}, and {live} is live"));
        }
        let dir = self.dir(&release);
        clear(&dir)?;
        for part in ["build", "logs", "tree/bin"] {
            fs::create_dir_all(dir.join(part)).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        say(&format!("{} is built from {commit}", release.version));
        self.state.now = Some(Candidate {
            release,
            stage: Stage::Build,
            done: Default::default(),
            failures: 0,
            tries: 0,
            waits: None,
            told: false,
        });
        self.save()?;
        self.sweep();
        Ok(())
    }

    fn dir(&self, release: &Release) -> PathBuf {
        self.place.at("runs").join(&release.version)
    }

    fn sweep(&self) {
        let Ok(all) = fs::read_dir(self.place.at("runs")) else {
            return;
        };
        let mut all: Vec<_> = all.flatten().map(|entry| entry.path()).collect();
        let age = |path: &PathBuf| fs::metadata(path).and_then(|m| m.modified()).ok();
        all.sort_by_key(|path| std::cmp::Reverse(age(path)));
        for old in all.iter().skip(KEPT) {
            if let Err(why) = clear(old) {
                say(&why);
            }
        }
    }

    fn build(&mut self) -> Res<Next> {
        let config = self.config;
        let release = self.candidate().release.clone();
        let dir = self.dir(&release);
        let mut made: Vec<(&str, PathBuf)> = Vec::new();
        for build in &config.builds {
            let processor = build.processor.as_str();
            let count = made.iter().filter(|(p, _)| *p == processor).count() + 1;
            let name = format!("{processor}-{count}");
            let out = dir.join("build").join(&name);
            let step = Step {
                name: format!("build-{name}"),
                minutes: build.minutes,
                command: build.command.clone(),
            };
            if self.step(&step, Some(&out))? == Next::Rest {
                return Ok(Next::Rest);
            }
            made.push((processor, out));
        }
        for (processor, out) in &made {
            let read = |path: &Path| fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
            let bytes = read(out)?;
            let same = |other: &Path| Ok::<_, String>(read(other)? == bytes);
            for (_, other) in made.iter().filter(|(p, _)| p == processor) {
                if !same(other)? {
                    return self.fail(&format!(
                        "Two builds for {processor} have two sums, so the program is not the work of its source alone"
                    ));
                }
            }
            let file = dir.join("tree/bin").join(format!("kit-store-{processor}"));
            let write = fs::write(&file, &bytes)
                .and_then(|()| fs::set_permissions(&file, fs::Permissions::from_mode(0o755)));
            write.map_err(|e| format!("{}: {e}", file.display()))?;
        }
        let now = self.candidate();
        now.stage = Stage::Trial;
        now.done.clear();
        self.save()?;
        Ok(Next::On)
    }

    fn try_out(&mut self) -> Res<()> {
        let config = self.config;
        for step in &config.trials {
            if self.step(step, None)? == Next::Rest {
                return Ok(());
            }
        }
        let release = self.candidate().release.clone();
        say(&format!("{} passed each trial", release.version));
        self.state.passed = Some(release.clone());
        self.state.now = None;
        self.state.letters.push(Letter {
            title: String::new(),
            text: format!("Release {} passed each trial.", release.version),
            ends: true,
        });
        self.save()
    }

    /// Runs STEP until it ends well once. A step that fails is run once more, by the next number of `KIT_RELEASE_TRY`, and the second failure is
    /// that of the commit. OUT is the file that it has to make.
    fn step(&mut self, step: &Step, out: Option<&Path>) -> Res<Next> {
        if self.candidate().done.contains(&step.name) {
            return Ok(Next::On);
        }
        loop {
            let now = self.candidate();
            now.tries += 1;
            let (release, tries) = (now.release.clone(), now.tries);
            self.save()?;
            let dir = self.dir(&release);
            let log = dir.join("logs").join(format!("{}-{tries}.log", step.name));
            let text = |path: PathBuf| path.display().to_string();
            let mut more = vec![
                ("KIT_RELEASE_VERSION", release.version.clone()),
                ("KIT_RELEASE_COMMIT", release.commit.clone()),
                (
                    "KIT_RELEASE_REPOSITORY",
                    text(self.place.at("repository.git")),
                ),
                ("KIT_RELEASE_TREE", text(dir.join("tree"))),
                ("KIT_RELEASE_LIVE", text(self.place.at("live"))),
                ("KIT_RELEASE_TRY", tries.to_string()),
            ];
            if let Some(out) = out {
                clear(out)?;
                more.push(("KIT_RELEASE_OUT", text(out.to_owned())));
            }
            say(&format!("{}: {}, try {tries}", release.version, step.name));
            let off = || self.place.off().is_some();
            let mut end = step::run(
                &step.command,
                &more,
                Duration::from_secs(step.minutes * 60),
                &log,
                &off,
            )?;
            if end == End::Well
                && out
                    .is_some_and(|out| !fs::metadata(out).is_ok_and(|m| m.is_file() && m.len() > 0))
            {
                end = End::Badly("ended well and made no program".into());
            }
            let now = self.candidate();
            match end {
                End::Well => {
                    now.done.insert(step.name.clone());
                    (now.failures, now.waits, now.told) = (0, None, false);
                    self.save()?;
                    return Ok(Next::On);
                }
                End::Stopped => {
                    say("turned off");
                    self.drop_candidate()?;
                    return Ok(Next::Rest);
                }
                End::Later => {
                    let since = *now.waits.get_or_insert(clock());
                    let late = clock().saturating_sub(since) >= PATIENCE && !now.told;
                    now.told |= late;
                    say(&format!("{} could not run", step.name));
                    if late {
                        self.tell(&format!(
                            "The step `{}` found no machine to run on for an hour. It is tried again in each pass",
                            step.name
                        ));
                    }
                    self.save()?;
                    return Ok(Next::Rest);
                }
                End::Badly(why) => {
                    now.failures += 1;
                    let failures = now.failures;
                    say(&format!("{} {why}", step.name));
                    self.save()?;
                    if failures >= 2 {
                        let tests = failed_tests(&log);
                        let name = &step.name;
                        return self.fail(&format!(
                            "The step `{name}` {why}, at its second try{tests}"
                        ));
                    }
                }
            }
        }
    }

    /// The commit at hand goes no further.
    fn fail(&mut self, why: &str) -> Res<Next> {
        self.tell(why);
        let now = self.state.now.take().expect("a commit is at hand");
        self.state.failed.insert(now.release.commit);
        self.save()?;
        Ok(Next::Rest)
    }

    fn tell(&mut self, why: &str) {
        let Release { version, commit } = self.candidate().release.clone();
        say(&format!("{version}: {why}"));
        self.state.letters.push(Letter {
            title: format!("kit-store: release {version} does not go out"),
            text: format!("{why}. This is release {version}, of commit {commit}."),
            ends: false,
        });
    }
}

/// The tests that LOG names as failed. Only names that Rust gives a test get into the text.
fn failed_tests(log: &Path) -> String {
    let text = fs::read(log).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b':';
    let names: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... FAILED"))
        .filter(|name| name.bytes().all(word))
        .take(10)
        .map(|name| format!("`{name}`"))
        .collect();
    match names.is_empty() {
        true => String::new(),
        false => format!(". These tests failed: {}", names.join(", ")),
    }
}

fn number(release: &Release) -> Vec<u64> {
    let parts = release.version.split('.');
    parts.map(|n| n.parse().unwrap_or(0)).collect()
}

fn clear(path: &Path) -> Res<()> {
    let gone = match fs::symlink_metadata(path) {
        Ok(at) if at.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    };
    gone.map_err(|e| format!("{}: {e}", path.display()))
}

pub fn status(place: &Place) -> Res<()> {
    let state = place.load()?;
    match place.off() {
        Some(why) => println!("off: {why}"),
        None => println!("on"),
    }
    println!("live: {} {}", state.live.version, state.live.commit);
    if let Some(now) = &state.now {
        let Release { version, commit } = &now.release;
        println!(
            "at hand: {version} {commit}, {:?}, try {}",
            now.stage, now.tries
        );
        println!(
            "  done: {}",
            now.done.iter().cloned().collect::<Vec<_>>().join(" ")
        );
        if let Some(since) = now.waits {
            println!(
                "  no machine for {} minutes",
                clock().saturating_sub(since) / 60
            );
        }
    }
    if let Some(passed) = &state.passed {
        println!("passed: {} {}", passed.version, passed.commit);
    }
    for commit in &state.failed {
        println!("failed: {commit}");
    }
    if let Some(issue) = state.issue {
        println!("issue: {issue}");
    }
    Ok(())
}
