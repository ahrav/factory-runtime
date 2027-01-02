//! The road of one commit: it is chosen, built and tried. `ship.rs` has the rest of it.

use crate::commits::{Commits, Health};
use crate::config::{Config, Step};
use crate::files::{self, clear};
use crate::state::{Candidate, Failed, Letter, Place, Release, Stage, State, Wait};
use crate::step::{self, End};
use crate::{clock, issue, say, Res};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long a step may find no machine ahead of a letter.
pub const PATIENCE: u64 = 3600;
/// A commit that failed is tried once more behind this time.
const REST: u64 = 6 * 3600;
/// The last words of the trials, where the checks of the commit were begun anew meanwhile.
pub const CHECKS: &str = "the checks";
pub const OPEN: &str =
    "It passed each trial, and for an hour a check of its commit is at work on `main`. Each pass looks again";
/// The tests that failed stand at the end of a log.
const LAST: u64 = 1024 * 1024;
/// The directories of the last commits stay, with what each step printed.
const KEPT: usize = 8;

pub struct Road<'a> {
    pub config: &'a Config,
    pub place: &'a Place,
    pub state: State,
}

/// What follows a step.
#[derive(PartialEq)]
pub enum Next {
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
    if state.repository != config.repository {
        let (of, now) = (&state.repository, &config.repository);
        return Err(format!(
            "the state is that of {of}, and the file names {now}"
        ));
    }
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
        self.asked_back()?;
        let off = self.place.off();
        if let Some(why) = &off {
            say(&format!("off: {why}"));
        }
        if self.out() {
            let commits = Commits::new(self.config, self.place);
            let release = &self.state.now.as_ref().expect("one is out").release;
            // The commands read files of both commits.
            if !commits.has(release) || !commits.has(self.target(release)) {
                commits.fetch()?;
            }
            return self.shipment();
        }
        if off.is_some() {
            return self.drop_candidate();
        }
        let of = self.state.sums.get(&self.state.live.name());
        let of: Vec<_> = of.into_iter().flatten().map(|(p, _)| p.as_str()).collect();
        if of.iter().copied().ne(self.config.processors()) {
            return Err(format!(
                "each host has a program for one of {of:?}, and the builds are for others"
            ));
        }
        if self.state.now.is_none() {
            self.choose()?;
        }
        self.same_plan()?;
        self.same_programs()?;
        if self.stage() == Some(Stage::Build) && self.build()? == Next::Rest {
            return Ok(());
        }
        if self.stage() == Some(Stage::Trial) && self.try_out()? == Next::Rest {
            return Ok(());
        }
        self.shipment()
    }

    pub fn stage(&self) -> Option<Stage> {
        self.state.now.as_ref().map(|now| now.stage)
    }

    pub fn candidate(&mut self) -> &mut Candidate {
        self.state.now.as_mut().expect("a commit is at hand")
    }

    pub fn save(&self) -> Res<()> {
        self.place.save(&self.state)
    }

    pub fn drop_candidate(&mut self) -> Res<()> {
        match self.state.now.take() {
            Some(now) => {
                say(&format!("{} is dropped", now.release.version));
                self.save()
            }
            None => Ok(()),
        }
    }

    /// Takes the newest green commit of `main` where the program differs there from the one that is live.
    pub fn choose(&mut self) -> Res<()> {
        if self.state.held {
            say("a release was taken back, and its issue is open");
            return Ok(());
        }
        self.sweep();
        let live = self.state.live.clone();
        let commits = Commits::new(self.config, self.place);
        commits.fetch()?;
        let line = commits.since(&live.commit)?;
        let Some(tip) = line.first() else {
            return self.settle("`main` is at the release again that every host has.");
        };
        let Some(commit) = commits.first_green(&line)? else {
            return Ok(());
        };
        // The issue of a release that was taken back closes as its cure lands, and the checks of the cure still run then.
        if self.rejected(&commits, &commit)? {
            say("a release was taken back, and no later commit of `main` is green yet");
            return Ok(());
        }
        if !commits.changes_program(&live.commit, &commit)? {
            return match commit == *tip {
                true => self.settle("`main` has the program again that every host has."),
                false => Ok(()),
            };
        }
        if let Some(failed) = self.state.failed.get(&commit) {
            if failed.times > 1 || clock().saturating_sub(failed.at) < REST {
                return Ok(());
            }
        }
        if let Some(passed) = &self.state.passed {
            if line.contains(&passed.release.commit)
                && passed.plan == self.config.plan()
                && !commits.changes_program(&passed.release.commit, &commit)?
                && self.whole(passed)?
            {
                if self.config.shipment.is_some() {
                    return self.resume(passed.clone());
                }
                return match commit == *tip {
                    true => self.settle("`main` has the program again that passed each trial."),
                    false => Ok(()),
                };
            }
        }
        let release = commits.release(&commit)?;
        if number(&release) <= number(&live) {
            let (new, live) = (&release.version, &live.version);
            return Err(format!("{commit} is {new}, and {live} is live"));
        }
        say(&format!("{} is built from {commit}", release.version));
        self.begin(release)
    }

    /// Whether COMMIT was taken back, or is one that such a commit was made from, and `main` has a later one.
    pub fn rejected(&self, commits: &Commits, commit: &str) -> Res<bool> {
        for rejected in &self.state.rejected {
            if commits.within(commit, rejected)? {
                return Ok(!commits.ends_with(commit)?);
            }
        }
        Ok(false)
    }

    /// Nothing of an earlier run of this commit counts.
    fn begin(&mut self, release: Release) -> Res<()> {
        let passed = self.state.passed.as_ref();
        if passed.is_some_and(|passed| passed.release == release) {
            self.state.passed = None;
        }
        // A pass that is killed ahead of the record finds the earlier one, and comes here again.
        let dir = self.dir(&release);
        clear(&dir)?;
        for part in ["build", "logs", "tree/bin"] {
            files::make_dirs(&self.config.state, &dir.join(part))?;
        }
        let mut now = Candidate::new(release, Stage::Build);
        now.plan = self.config.plan();
        self.state.now = Some(now);
        self.save()
    }

    /// A step that ended well counts for the plan that it was a part of.
    fn same_plan(&mut self) -> Res<()> {
        if !matches!(
            self.stage(),
            Some(Stage::Build | Stage::Trial | Stage::Ready)
        ) {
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

    /// The trials count for the programs that they ran with. Where those are lost or others, they are taken from the builds again, and each trial with them.
    fn same_programs(&mut self) -> Res<()> {
        if self.stage() != Some(Stage::Trial) {
            return Ok(());
        }
        let now = self.candidate().clone();
        if self.whole(&now)? {
            return Ok(());
        }
        say("the programs under trial are not whole, so each trial begins anew");
        let trials: Vec<_> = self.config.trials.iter().map(|t| &t.name).collect();
        let now = self.candidate();
        now.stage = Stage::Build;
        now.done.retain(|name| !trials.contains(&name));
        self.save()
    }

    /// Nothing is wrong any more, so an open issue about a build or a trial ends.
    fn settle(&mut self, why: &str) -> Res<()> {
        let last = self.state.letters.last();
        let nothing = last.is_none() && self.state.issue.is_none();
        if nothing || last.is_some_and(|letter| letter.ends) {
            return Ok(());
        }
        self.ends(why);
        self.save()
    }

    /// The issue ends with WHY, also where the letter that opens it still waits.
    pub fn ends(&mut self, why: &str) {
        if self.state.issue.is_none() && self.state.letters.is_empty() {
            return;
        }
        self.state.letters.push(Letter {
            commit: String::new(),
            id: String::new(),
            title: String::new(),
            text: why.to_owned(),
            ends: true,
        });
    }

    pub fn dir(&self, release: &Release) -> PathBuf {
        self.place.at("runs").join(release.name())
    }

    /// The directories of the last commits stay, and those of each release that something can lead back to.
    fn sweep(&self) {
        let State {
            live,
            before,
            now,
            passed,
            ..
        } = &self.state;
        let more = [now, passed].into_iter().flatten().map(|c| &c.release);
        let needed: BTreeSet<_> = [live].into_iter().chain(before).chain(more).collect();
        let all = |name: &str| {
            let all = fs::read_dir(self.place.at(name)).into_iter().flatten();
            let mut all: Vec<_> = all.flatten().map(|entry| entry.path()).collect();
            all.retain(|path| !needed.iter().any(|r| path.ends_with(r.name())));
            all
        };
        let mut runs = all("runs");
        let age = |path: &PathBuf| fs::metadata(path).and_then(|m| m.modified()).ok();
        runs.sort_by_key(|path| std::cmp::Reverse(age(path)));
        for old in runs.iter().skip(KEPT).chain(&all("programs")) {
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
                name: format!("build of {name}"),
                minutes: build.minutes,
                command: build.command.clone(),
            };
            if self.step(&step, Some(&out))? == Next::Rest {
                return Ok(Next::Rest);
            }
            made.push(processor);
        }
        let sums = self.candidate().sums.clone();
        // The kit has these programs and nothing else.
        let bin = dir.join("tree/bin");
        clear(&dir.join("tree"))?;
        files::make_kit_dir(&config.state, &dir.join("tree"))?;
        files::make_kit_dir(&config.state, &bin)?;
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
            let to = bin.join(format!("kit-store-{processor}"));
            files::copy_program(&dir.join("build").join(&first), &to, &sums[&first])?;
        }
        let now = self.candidate();
        now.stage = Stage::Trial;
        self.save()?;
        Ok(Next::On)
    }

    fn try_out(&mut self) -> Res<Next> {
        let config = self.config;
        for step in &config.trials {
            // A trial goes from the live release to this one, and an earlier step can have written to both.
            let live = &self.state.live;
            self.mend(live, &self.place.programs(live))?;
            if self.step(step, None)? == Next::Rest {
                return Ok(Next::Rest);
            }
        }
        let tried = self.candidate().clone();
        if !self.whole(&tried)? {
            return self.fail("A trial changed the program that it tried");
        }
        let release = self.candidate().release.clone();
        let commits = Commits::new(self.config, self.place);
        match commits.health_now(&self.state.live.commit, &release.commit)? {
            Health::Green => {}
            Health::Red => return self.fail("Its commit is not green on `main` any more"),
            Health::Open => return self.wait(CHECKS, PATIENCE, OPEN),
        }
        say(&format!("{} passed each trial", release.version));
        let passed = self.candidate().clone();
        self.state.passed = Some(passed.clone());
        if config.shipment.is_some() {
            self.resume(passed)?;
            return Ok(Next::On);
        }
        self.state.now = None;
        self.ends(&format!("Release {} passed each trial.", release.version));
        self.save()?;
        Ok(Next::Rest)
    }

    /// Whether the kit of a release has the programs that its builds made, and nothing else.
    pub fn whole(&self, of: &Candidate) -> Res<bool> {
        let tree = self.dir(&of.release).join("tree");
        Ok(files::kit_dir(&tree)
            && files::names(&tree)? == ["bin".to_owned()].into()
            && self.exact(&of.release, &tree.join("bin"))?)
    }

    /// Whether DIR has the program of RELEASE for each processor, as a build made it and for everybody to run, and nothing else.
    pub fn exact(&self, release: &Release, dir: &Path) -> Res<bool> {
        let sums = self.sums_of(release);
        if !files::kit_dir(dir) {
            return Ok(false);
        }
        let names = sums.keys().map(|p| format!("kit-store-{p}"));
        if sums.is_empty() || files::names(dir)? != names.collect() {
            return Ok(false);
        }
        for (processor, sum) in sums {
            let program = dir.join(format!("kit-store-{processor}"));
            let mode = fs::symlink_metadata(&program).map(|seen| seen.permissions().mode());
            if !files::plain(&program) || !mode.is_ok_and(|mode| mode & 0o7777 == files::KIT) {
                return Ok(false);
            }
            if files::sum(&program)? != sum {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The release that the hosts have without RELEASE. One that is live already goes back to the one ahead of it.
    pub fn target(&self, release: &Release) -> &Release {
        let State { live, before, .. } = &self.state;
        match before {
            Some(before) if live == release => before,
            _ => live,
        }
    }

    /// What each command gets in its environment.
    pub fn words(&self, release: &Release) -> Vec<(&'static str, String)> {
        let live = self.target(release);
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
            ("KIT_RELEASE_LIVE_VERSION", live.version.clone()),
            ("KIT_RELEASE_LIVE_COMMIT", live.commit.clone()),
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
            // A pass can be killed between the second failure and its letter.
            if self.failures(&step.name) > 1 {
                return self.fail(&format!("The step `{}` failed twice", step.name));
            }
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
            files::make_dirs(&self.config.state, &dir.join("logs"))?;
            let log = dir
                .join("logs")
                .join(format!("{}-{tries}.log", step.name.replace(' ', "-")));
            let mut more = self.words(&release);
            more.push(("KIT_RELEASE_TRY", tries.to_string()));
            if let Some(out) = out {
                let place = out.parent().expect("a file has a directory");
                files::make_dirs(&self.config.state, place)?;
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
                && out.is_some_and(|out| {
                    !files::plain(out) || fs::metadata(out).map_or(0, |seen| seen.len()) == 0
                })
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
                    now.failures.remove(&step.name);
                    now.waits.remove(&step.name);
                    self.save()?;
                    return Ok(Next::On);
                }
                End::Stopped => {
                    say("turned off");
                    self.drop_candidate()?;
                    return Ok(Next::Rest);
                }
                End::Later => {
                    say(&format!("{} could not run", step.name));
                    // The last such log stays, however many passes find no machine.
                    let kept = dir
                        .join("logs")
                        .join(format!("{}-later.log", step.name.replace(' ', "-")));
                    if let Err(why) = fs::rename(&log, &kept) {
                        say(&format!("{}: {why}", kept.display()));
                    }
                    return self.wait(
                        &step.name,
                        PATIENCE,
                        &format!(
                            "The step `{}` could not run for an hour. It is tried again in each pass",
                            step.name
                        ),
                    );
                }
                End::Status(_) | End::Signal | End::Late | End::Loud | End::Empty => {
                    let why = end.why();
                    *now.failures.entry(step.name.clone()).or_insert(0) += 1;
                    now.waits.remove(&step.name);
                    self.save()?;
                    say(&format!("{} {why}", step.name));
                    if self.failures(&step.name) > 1 {
                        let tests = self.failed_tests(&release, &log);
                        let name = &step.name;
                        return self.fail(&format!(
                            "The step `{name}` {why}, at its second try{tests}"
                        ));
                    }
                }
            }
        }
    }

    fn failures(&mut self, step: &str) -> u32 {
        let failures = self.candidate().failures.get(step);
        failures.copied().unwrap_or(0)
    }

    /// Ends this pass. WHAT keeps the commit, and WHY is told once where it does for longer than PATIENCE.
    pub fn wait(&mut self, what: &str, patience: u64, why: &str) -> Res<Next> {
        let waits = &mut self.candidate().waits;
        let wait = waits.entry(what.to_owned());
        let wait = wait.or_insert(Wait::begins(clock()));
        if clock().saturating_sub(wait.since) >= patience && !wait.told {
            wait.told = true;
            self.tell(why);
        }
        self.save()?;
        Ok(Next::Rest)
    }

    /// The commit at hand goes no further.
    pub fn fail(&mut self, why: &str) -> Res<Next> {
        self.tell(why);
        let now = self.state.now.take().expect("a commit is at hand");
        let failed = self.state.failed.entry(now.release.commit);
        let failed = failed.or_insert(Failed { at: 0, times: 0 });
        (failed.at, failed.times) = (clock(), failed.times + 1);
        self.save()?;
        Ok(Next::Rest)
    }

    /// The tests that LOG names as failed. The last part of a name gets into the text where the commit has a test of it, since that one is public already.
    fn failed_tests(&self, release: &Release, log: &Path) -> String {
        let commits = Commits::new(self.config, self.place);
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b':';
        let text = tail(log);
        let names = text
            .lines()
            .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... FAILED"))
            .filter(|name| name.len() <= 200 && name.bytes().all(word))
            .filter_map(|name| name.rsplit("::").next());
        let names: BTreeSet<_> = names.collect();
        let names: Vec<_> = names
            .into_iter()
            .take(100)
            .filter(|name| commits.has_test(&release.commit, name))
            .take(10)
            .map(|name| format!("`{name}`"))
            .collect();
        match names.is_empty() {
            true => String::new(),
            false => format!(". These tests failed: {}", names.join(", ")),
        }
    }

    pub fn tell(&mut self, why: &str) {
        let Release { version, commit } = self.candidate().release.clone();
        say(&format!("{version}: {why}"));
        self.state.letters.push(Letter {
            commit: commit.clone(),
            id: clock_id(),
            title: format!("kit-store: release {version} needs a look"),
            text: format!("{why}. This is release {version}, of commit {commit}."),
            ends: false,
        });
    }
}

/// A mark that no other letter has.
fn clock_id() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    format!("letter {}", since.map_or(0, |d| d.as_nanos()))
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
    if state.held {
        println!("held: a release was taken back, and nothing begins until its issue is closed");
    }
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
        for (what, wait) in &now.waits {
            let minutes = clock().saturating_sub(wait.since) / 60;
            println!("  {what}: for {minutes} minutes");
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
