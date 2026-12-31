//! The road of one commit: it is chosen, built and tried.

use crate::commits::Commits;
use crate::config::{Config, Step};
use crate::files::{self, clear};
use crate::state::{Candidate, Failed, Letter, Place, Release, Stage, State};
use crate::step::{self, End};
use crate::{clock, issue, say, Res};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long a step may find no machine ahead of a letter.
const PATIENCE: u64 = 3600;
/// A commit that failed is tried once more behind this time.
const REST: u64 = 6 * 3600;
/// The tests that failed stand at the end of a log.
const LAST: u64 = 1024 * 1024;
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
    // Behind an error the state at hand can differ from the one on the disk, and nobody hears of that one.
    road.go()?;
    issue::tend(config, place, &mut road.state).and(before)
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
        self.same_plan()?;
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
        let live = self.state.live.clone();
        let Some(commit) = commits.newest_green(&live.commit)? else {
            return Ok(());
        };
        if !commits.changes_program(&live.commit, &commit)? {
            return self.settle("`main` has the program again that every host has.");
        }
        if let Some(failed) = self.state.failed.get(&commit) {
            if failed.times > 1 || clock().saturating_sub(failed.at) < REST {
                return Ok(());
            }
        }
        if let Some(passed) = &self.state.passed {
            if !commits.changes_program(&passed.release.commit, &commit)? {
                return Ok(());
            }
        }
        let release = commits.release(&commit)?;
        if number(&release) <= number(&live) {
            let (new, live) = (&release.version, &live.version);
            return Err(format!("{commit} is {new}, and {live} is live"));
        }
        let dir = self.dir(&release);
        clear(&dir)?;
        for part in ["build", "logs", "tree/bin"] {
            fs::create_dir_all(dir.join(part)).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        say(&format!("{} is built from {commit}", release.version));
        self.begin(release)?;
        self.sweep();
        Ok(())
    }

    fn begin(&mut self, release: Release) -> Res<()> {
        let mut now = Candidate::new(release, Stage::Build);
        now.plan = self.config.plan();
        self.state.now = Some(now);
        self.save()
    }

    /// A step that ended well counts for the plan that it was a part of.
    fn same_plan(&mut self) -> Res<()> {
        if !matches!(self.stage(), Some(Stage::Build | Stage::Trial)) {
            return Ok(());
        }
        let plan = self.config.plan();
        if self.candidate().plan == plan {
            return Ok(());
        }
        say("the plan of the publisher changed, so the commit begins anew");
        let release = self.candidate().release.clone();
        self.begin(release)
    }

    /// Nothing is wrong any more, so an open issue about a build or a trial ends.
    fn settle(&mut self, why: &str) -> Res<()> {
        if self.state.issue.is_some() && self.state.letters.is_empty() {
            self.ends(why);
            self.save()?;
        }
        Ok(())
    }

    fn ends(&mut self, why: &str) {
        self.state.letters.push(Letter {
            title: String::new(),
            text: why.to_owned(),
            ends: true,
        });
    }

    fn dir(&self, release: &Release) -> PathBuf {
        self.place.at("runs").join(name(release))
    }

    fn sweep(&self) {
        let Ok(all) = fs::read_dir(self.place.at("runs")) else {
            return;
        };
        let mut all: Vec<_> = all.flatten().map(|entry| entry.path()).collect();
        let age = |path: &PathBuf| fs::metadata(path).and_then(|m| m.modified()).ok();
        all.sort_by_key(|path| std::cmp::Reverse(age(path)));
        let State { now, passed, .. } = &self.state;
        let needed = [now, passed].into_iter().flatten();
        let needed: Vec<_> = needed.map(|c| self.dir(&c.release)).collect();
        all.retain(|path| !needed.contains(path));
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
        let mut made: Vec<&str> = Vec::new();
        for build in &config.builds {
            let processor = build.processor.as_str();
            let count = made.iter().filter(|p| **p == processor).count() + 1;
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
            made.push(processor);
        }
        let sums = self.candidate().sums.clone();
        for processor in config.processors() {
            let first = format!("{processor}-1");
            let mut others = sums
                .iter()
                .filter(|(name, _)| name.rsplit_once('-').is_some_and(|(p, _)| p == processor));
            if others.any(|(_, sum)| *sum != sums[&first]) {
                return self.fail(&format!(
                    "Two builds for {processor} have two sums, so the program is not the work of its source alone"
                ));
            }
            let to = dir.join("tree/bin").join(format!("kit-store-{processor}"));
            files::copy_program(&dir.join("build").join(&first), &to, &sums[&first])?;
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
        let tried = self.candidate().clone();
        if !self.whole(&tried) {
            return self
                .fail("A trial changed the program that it tried")
                .map(drop);
        }
        let release = self.candidate().release.clone();
        let commits = Commits::new(self.config, self.place);
        if !commits.still_good(&self.state.live.commit, &release.commit)? {
            return self
                .fail("Its commit is not green on `main` any more")
                .map(drop);
        }
        say(&format!("{} passed each trial", release.version));
        let passed = self.candidate().clone();
        self.state.passed = Some(passed);
        self.state.now = None;
        if self.state.issue.is_some() {
            self.ends(&format!("Release {} passed each trial.", release.version));
        }
        self.save()?;
        Ok(())
    }

    /// Whether the kit of a release has the programs that its builds made.
    fn whole(&self, of: &Candidate) -> bool {
        let tree = self.dir(&of.release).join("tree/bin");
        self.config.processors().iter().all(|processor| {
            let sum = files::sum(&tree.join(format!("kit-store-{processor}"))).ok();
            sum.is_some() && sum.as_ref() == of.sums.get(&format!("{processor}-1"))
        })
    }

    /// What each command gets in its environment.
    fn words(&self, release: &Release) -> Vec<(&'static str, String)> {
        let live = &self.state.live;
        let text = |path: PathBuf| path.display().to_string();
        vec![
            ("KIT_RELEASE_VERSION", release.version.clone()),
            ("KIT_RELEASE_COMMIT", release.commit.clone()),
            (
                "KIT_RELEASE_REPOSITORY",
                text(self.place.at("repository.git")),
            ),
            ("KIT_RELEASE_TREE", text(self.dir(release).join("tree"))),
            ("KIT_RELEASE_LIVE", text(self.place.programs(live))),
        ]
    }

    /// Runs STEP until it ends well once. A step that fails is run once more, by the next number of `KIT_RELEASE_TRY`, and the second failure is
    /// that of the commit. OUT is the file that it has to make.
    fn step(&mut self, step: &Step, out: Option<&Path>) -> Res<Next> {
        let off = || self.place.off().is_some();
        let made = out.and_then(|out| Some((out, out.file_name()?.to_str()?.to_owned())));
        if self.candidate().done.contains(&step.name) {
            // A program that was lost behind its build is built again.
            let lost = made.as_ref().is_some_and(|(out, name)| {
                files::sum(out).ok().as_ref() != self.candidate().sums.get(name)
            });
            if !lost {
                return Ok(Next::On);
            }
        }
        loop {
            if off() {
                say("turned off");
                self.drop_candidate()?;
                return Ok(Next::Rest);
            }
            let now = self.candidate();
            now.tries += 1;
            let (release, tries) = (now.release.clone(), now.tries);
            self.save()?;
            let dir = self.dir(&release);
            let log = dir.join("logs").join(format!("{}-{tries}.log", step.name));
            let mut more = self.words(&release);
            more.push(("KIT_RELEASE_TRY", tries.to_string()));
            if let Some(out) = out {
                clear(out)?;
                more.push(("KIT_RELEASE_OUT", out.display().to_string()));
            }
            say(&format!("{}: {}, try {tries}", release.version, step.name));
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
                end = End::Empty;
            }
            if off() {
                end = End::Stopped;
            }
            let mut sum = None;
            if let (End::Well, Some((out, name))) = (&end, &made) {
                files::keep(out)?;
                sum = Some((name.clone(), files::sum(out)?));
            }
            let now = self.candidate();
            match end {
                End::Well => {
                    now.sums.extend(sum);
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
                    // The last such log stays, however many passes find no machine.
                    let kept = dir.join("logs").join(format!("{}-later.log", step.name));
                    let _ = fs::rename(&log, kept);
                    if late {
                        self.tell(&format!(
                            "The step `{}` could not run for an hour. It is tried again in each pass",
                            step.name
                        ));
                    }
                    self.save()?;
                    return Ok(Next::Rest);
                }
                End::Status(_) | End::Signal | End::Late | End::Empty => {
                    let why = end.why();
                    now.failures += 1;
                    (now.waits, now.told) = (None, false);
                    let failures = now.failures;
                    say(&format!("{} {why}", step.name));
                    if failures >= 2 {
                        let tests = self.failed_tests(&release, &log);
                        let name = &step.name;
                        return self.fail(&format!(
                            "The step `{name}` {why}, at its second try{tests}"
                        ));
                    }
                    self.save()?;
                }
            }
        }
    }

    /// The commit at hand goes no further.
    fn fail(&mut self, why: &str) -> Res<Next> {
        self.tell(why);
        let now = self.state.now.take().expect("a commit is at hand");
        let failed = self.state.failed.entry(now.release.commit);
        let failed = failed.or_insert(Failed { at: 0, times: 0 });
        (failed.at, failed.times) = (clock(), failed.times + 1);
        self.save()?;
        Ok(Next::Rest)
    }

    /// The tests that LOG names as failed. A name gets into the text where the commit has a test of it, since that one is public already.
    fn failed_tests(&self, release: &Release, log: &Path) -> String {
        let commits = Commits::new(self.config, self.place);
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b':';
        let names: Vec<_> = tail(log)
            .lines()
            .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... FAILED"))
            .filter(|name| name.len() <= 200 && name.bytes().all(word))
            .take(10)
            .filter(|name| commits.has_test(&release.commit, name))
            .map(|name| format!("`{name}`"))
            .collect();
        match names.is_empty() {
            true => String::new(),
            false => format!(". These tests failed: {}", names.join(", ")),
        }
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

/// The last part of the file at LOG.
fn tail(log: &Path) -> String {
    let mut bytes = Vec::new();
    let read = || {
        let mut file = fs::File::open(log)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(LAST)))?;
        file.take(LAST).read_to_end(&mut bytes)
    };
    let _ = { read }();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The name of a directory for RELEASE. A `main` that was replaced can have two commits of one number.
fn name(release: &Release) -> String {
    let commit = release.commit.get(..12).unwrap_or(&release.commit);
    format!("{}-{commit}", release.version)
}

fn number(release: &Release) -> Vec<u64> {
    let parts = release.version.split('.');
    parts.map(|n| n.parse().unwrap_or(0)).collect()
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
                "  could not run for {} minutes",
                clock().saturating_sub(since) / 60
            );
        }
    }
    if let Some(passed) = &state.passed {
        println!(
            "passed: {} {}",
            passed.release.version, passed.release.commit
        );
    }
    for commit in state.failed.keys() {
        println!("failed: {commit}");
    }
    if let Some(issue) = state.issue {
        println!("issue: {issue}");
    }
    Ok(())
}
