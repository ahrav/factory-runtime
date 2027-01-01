//! The road of a release that passed each trial: the publisher ships it, the stages of the channel take it from host to host, and a bad look takes it back.

use crate::commits::{Commits, Health};
use crate::files::{self, clear};
use crate::road::{Next, Road, CHECKS, OPEN, PATIENCE};
use crate::state::{Candidate, Release, Stage, State, Wait};
use crate::step::{self, End};
use crate::{clock, say, Res};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long a release may wait for the publisher ahead of a letter.
const READY_PATIENCE: u64 = 6 * 3600;
const READY: &str = "It passed each trial, and the publisher was not free to ship it for six hours. It is tried again in each pass";
/// The stages take about six hours. A silent host can hold one of them.
const STAGES: u64 = 24 * 3600;
/// So many releases in a row give way to a newer one ahead of their shipment. The next one ships, so a day with many merges ships too.
const GIVES_WAY: u32 = 2;
/// A call that is cut off is made again until there were so many. The release goes back then.
const CALLS: u32 = 3;
/// By this status the look says that the release stands at every host.
const STANDS: i32 = 10;
/// A log that is longer gives its place to a new one, and the last one stays beside it.
const LONG: u64 = 4 * 1024 * 1024;

/// What the look can say against a release. Any other status says nothing about it.
fn against(status: i32) -> Option<&'static str> {
    Some(match status {
        20 => "The channel stopped it, since a host reported a failure",
        21 => "A machine of the publisher has another program than the one that was laid there",
        22 => "The publisher's own timer failed behind the shipment",
        23 => "The first host did not take it in its time",
        _ => return None,
    })
}

impl Road<'_> {
    /// Whether some host can have the release at hand.
    pub fn out(&self) -> bool {
        self.stage().is_some_and(Stage::out)
    }

    /// Takes a release that passed each trial on from there.
    pub fn resume(&mut self, passed: Candidate) -> Res<()> {
        let mut now = Candidate::new(passed.release, Stage::Ready);
        (now.sums, now.plan) = (passed.sums, passed.plan);
        self.state.now = Some(now);
        self.save()
    }

    /// Reads whether somebody asked for the way back. The file names the release that was meant.
    pub fn asked_back(&mut self) -> Res<()> {
        let file = self.place.at("back");
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let (name, why) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
        say(&format!("the way back of {name} is asked for: {why}"));
        let now = self.state.now.as_ref();
        if now.is_some_and(|now| now.release.name() == name) {
            match self.stage() {
                Some(Stage::Back) => {}
                Some(stage) if stage.out() => {
                    self.turn_back("Its keeper asked for the way back")?
                }
                // The call that shipped it changed nothing, and it is on no host. It stays here like one that was taken back.
                _ => {
                    self.tell("Its keeper took it back ahead of its shipment, and no host has it");
                    let commit = self.candidate().release.commit.clone();
                    self.state.rejected.insert(commit);
                    (self.state.now, self.state.passed) = (None, None);
                    self.state.held = true;
                    self.save()?;
                }
            }
        } else if self.state.live.name() == name && self.state.before.is_some() {
            if self.out() {
                // The later one goes first, and the file stays until then.
                if self.stage() != Some(Stage::Back) {
                    self.turn_back("Its keeper asked for the way back of the release ahead of it")?;
                }
                return Ok(());
            }
            let live = self.state.live.clone();
            let sums = self.sums_of(&live).into_iter();
            let mut now = Candidate::new(live, Stage::Back);
            now.sums = sums.map(|(p, sum)| (format!("{p}-1"), sum)).collect();
            self.state.now = Some(now);
            self.turn_back("Its keeper asked for the way back")?;
        } else {
            say("that one is not out, or no release ahead of it is known, so nothing goes back");
        }
        clear(&file)
    }

    pub fn shipment(&mut self) -> Res<()> {
        let mut next = match self.stage() {
            None => return Ok(()),
            // The release that passed goes no further where nothing ships it.
            Some(Stage::Ready) if self.config.shipment.is_none() => return self.drop_candidate(),
            Some(Stage::Ready) => self.ready()?,
            _ => Next::On,
        };
        if next == Next::On && matches!(self.stage(), Some(Stage::Ready | Stage::Ship)) {
            next = self.ship()?;
        }
        if next == Next::On && self.stage() == Some(Stage::Watch) {
            next = self.look()?;
        }
        match self.stage() {
            Some(Stage::Back) if next == Next::On => self.back(),
            _ => Ok(()),
        }
    }

    /// The SHA-256 of the program for each processor, as a build of this release made it.
    pub fn sums_of(&self, release: &Release) -> BTreeMap<String, String> {
        let State { now, passed, .. } = &self.state;
        let mut tried = [now, passed].into_iter().flatten();
        let Some(tried) = tried.find(|own| own.release == *release) else {
            let sums = self.state.sums.get(&release.name());
            return sums.cloned().unwrap_or_default();
        };
        let own = |(name, sum): (&String, &String)| {
            Some((name.strip_suffix("-1")?.to_owned(), sum.clone()))
        };
        tried.sums.iter().filter_map(own).collect()
    }

    /// A copy of each program of RELEASE that still has its sum, with its name and its sum. An error says that one is lost.
    fn copies(&self, release: &Release) -> Res<Vec<(PathBuf, String, String)>> {
        let (version, own) = (&release.version, self.dir(release));
        let places = [own.join("tree/bin"), self.place.programs(release)];
        let mut found = Vec::new();
        for (processor, sum) in self.sums_of(release) {
            let name = format!("kit-store-{processor}");
            let builds = files::names(&own.join("build"))
                .unwrap_or_default()
                .into_iter();
            let builds =
                builds.filter(|build| build.rsplit_once('-').is_some_and(|(p, _)| p == processor));
            let copies = builds.map(|build| own.join("build").join(build));
            let mut copies = copies.chain(places.iter().map(|place| place.join(&name)));
            let copy = copies.find(|copy| files::sum(copy).is_ok_and(|now| now == sum));
            let copy = copy.ok_or(format!("no whole copy of {name} {version} is left"))?;
            found.push((copy, name, sum));
        }
        match found.is_empty() {
            true => Err(format!("no sum of a program of {version} is known")),
            false => Ok(found),
        }
    }

    /// Makes DIR anew with the programs of RELEASE, where it has others or more, or does not read.
    pub fn mend(&self, release: &Release, dir: &Path) -> Res<()> {
        let part = PathBuf::from(format!("{}.part", dir.display()));
        if self.exact(release, dir).unwrap_or(false) {
            return clear(&part);
        }
        let (version, place) = (&release.version, dir.display());
        say(&format!(
            "the programs of {version} are put into {place} again"
        ));
        let copies = self.copies(release)?;
        clear(&part)?;
        files::make_kit_dir(&self.config.state, &part)?;
        for (copy, name, sum) in copies {
            files::copy_program(&copy, &part.join(name), &sum)?;
        }
        files::put(&part, dir)?;
        clear(&part)
    }

    /// The kit of the release at hand and a copy of its programs beside it are those that were tried, whatever happened to the disk.
    fn mend_own(&mut self) -> Res<()> {
        let now = self.candidate().clone();
        self.mend(&now.release, &self.place.programs(&now.release))?;
        if self.whole(&now).unwrap_or(false) {
            return Ok(());
        }
        let tree = self.dir(&now.release).join("tree");
        files::make_kit_dir(&self.config.state, &tree)?;
        self.mend(&now.release, &tree.join("bin"))?;
        for more in files::names(&tree)?.iter().filter(|name| *name != "bin") {
            clear(&tree.join(more))?;
        }
        Ok(())
    }

    /// The same for the programs that `back` leads to.
    fn mend_target(&mut self) -> Res<()> {
        let now = self.candidate().release.clone();
        let target = self.target(&now);
        self.mend(target, &self.place.programs(target))
    }

    /// The log of the command NAME, ready for a call of it.
    fn log(&mut self, name: &str) -> Res<PathBuf> {
        let release = self.candidate().release.clone();
        let logs = self.dir(&release).join("logs");
        files::make_dirs(&self.config.state, &logs)?;
        let log = logs.join(format!("{name}.log"));
        let at = |e: std::io::Error| format!("{}: {e}", log.display());
        if fs::metadata(&log).is_ok_and(|seen| seen.len() > LONG) {
            fs::rename(&log, logs.join(format!("{name}-before.log"))).map_err(at)?;
        }
        step::open(&log)?;
        Ok(log)
    }

    /// One call of the command NAME for the release at hand.
    fn act(&mut self, name: &str, stop: &dyn Fn() -> bool) -> Res<End> {
        let log = self.log(name)?;
        let release = self.candidate().release.clone();
        let shipment = match self.out() {
            true => self.state.shipments.get(&release.name()),
            false => self.config.shipment.as_ref(),
        };
        let shipment = shipment.ok_or("no command for a shipment is known")?;
        let act = match name {
            "ready" => &shipment.ready,
            "ship" => &shipment.ship,
            "look" => &shipment.look,
            _ => &shipment.back,
        }
        .clone();
        let limit = Duration::from_secs(act.minutes * 60);
        let end = step::run(&act.command, &self.words(&release), limit, &log, stop)?;
        say(&format!("{}: {name}: {end:?}", release.version));
        Ok(end)
    }

    /// Whether the release at hand is still the one to ship: no newer green one changes the program, and its commit is green at the end of all these questions.
    fn still_due(&mut self) -> Res<Next> {
        let commits = Commits::new(self.config, self.place);
        let release = self.candidate().release.clone();
        commits.fetch()?;
        if self.rejected(&commits, &release.commit)? {
            say(&format!(
                "{} was taken back before, and `main` has a later commit now",
                release.version
            ));
            (self.state.now, self.state.passed) = (None, None);
            self.save()?;
            return Ok(Next::Rest);
        }
        if self.state.gave_way < GIVES_WAY && commits.on_line(&release.commit)? {
            if let Some(newest) = commits.first_green(&commits.since(&release.commit)?)? {
                if commits.changes_program(&release.commit, &newest)? {
                    say(&format!("{} gives way to {newest}", release.version));
                    self.state.gave_way += 1;
                    self.state.now = None;
                    self.save()?;
                    return Ok(Next::Rest);
                }
            }
        }
        match commits.health_now(&self.state.live.commit, &release.commit)? {
            Health::Green => {
                self.candidate().waits.remove(CHECKS);
                Ok(Next::On)
            }
            Health::Red => {
                self.state.passed = None;
                self.fail("Its commit is not green on `main` any more")
            }
            Health::Open => self.wait(CHECKS, PATIENCE, OPEN),
        }
    }

    fn ready(&mut self) -> Res<Next> {
        if self.still_due()? == Next::Rest {
            return Ok(Next::Rest);
        }
        self.mend_target()?;
        let release = self.candidate().release.clone();
        if let Err(why) = self.copies(&release) {
            say(&format!("{why}. The commit is built and tried anew"));
            (self.state.now, self.state.passed) = (None, None);
            self.save()?;
            return Ok(Next::Rest);
        }
        self.mend_own()?;
        let place = self.place;
        match self.act("ready", &|| place.off().is_some())? {
            End::Well => drop(self.candidate().waits.remove("ready")),
            End::Stopped => {
                self.drop_candidate()?;
                return Ok(Next::Rest);
            }
            _ => return self.wait("ready", READY_PATIENCE, READY),
        }
        // That can have taken minutes. Nothing is out until here, and nothing else stands between these questions and the first call.
        self.mend_target()?;
        self.mend_own()?;
        self.log("ship")?;
        if self.still_due()? == Next::Rest {
            return Ok(Next::Rest);
        }
        if place.off().is_some() {
            self.drop_candidate()?;
            return Ok(Next::Rest);
        }
        if place.at("back").exists() {
            // The next pass reads which release was meant.
            return Ok(Next::Rest);
        }
        let name = self.candidate().release.name();
        let shipment = self.config.shipment.clone();
        self.state.shipments.extend(shipment.map(|own| (name, own)));
        Ok(Next::On)
    }

    /// From the first call on some host can have the release. So each end but the one of a first call that changed nothing goes on or goes back.
    fn ship(&mut self) -> Res<Next> {
        let first = self.stage() == Some(Stage::Ready);
        if !first {
            if self.candidate().tries >= CALLS {
                self.turn_back("The call that ships it was cut off again and again")?;
                return Ok(Next::On);
            }
            self.mend_target()?;
            self.mend_own()?;
            self.log("ship")?;
        }
        let now = self.candidate();
        now.stage = Stage::Ship;
        now.tries = if first { 1 } else { now.tries + 1 };
        self.save()?;
        match self.act("ship", &|| false)? {
            End::Well => {
                let now = self.candidate();
                now.stage = Stage::Watch;
                now.waits.clear();
                now.waits.insert("stages".into(), Wait::begins(clock()));
                self.state.gave_way = 0;
                self.save()?;
                // The first look comes with the next pass.
                Ok(Next::Rest)
            }
            End::Later if first => {
                self.candidate().stage = Stage::Ready;
                self.wait("refused", READY_PATIENCE, READY)
            }
            End::Later => {
                self.candidate().tries -= 1;
                self.wait("ship", PATIENCE, "The call that ships it was cut off, and for an hour it could not go on. Each pass tries it again")
            }
            end => {
                self.turn_back(&format!("The call that ships it {}", end.why()))?;
                Ok(Next::On)
            }
        }
    }

    fn look(&mut self) -> Res<Next> {
        // A look that compares with a spoiled program would speak against a good release.
        let mended = self.mend_target().and_then(|()| self.mend_own());
        let end = match mended {
            Ok(()) => self.act("look", &|| false)?,
            Err(why) => {
                say(&why);
                End::Later
            }
        };
        if let End::Status(status) = end {
            if status == STANDS {
                return self.stands();
            }
            if let Some(why) = against(status) {
                self.turn_back(why)?;
                return Ok(Next::On);
            }
        }
        if end != End::Well {
            return self.wait(
                "look",
                PATIENCE,
                "For an hour nothing says how it does at the hosts. It is on its way, and each pass looks again",
            );
        }
        self.candidate().waits.remove("look");
        self.wait(
            "stages",
            STAGES,
            "It is not at every host a day behind its shipment. It goes on, and each pass looks again",
        )
    }

    fn stands(&mut self) -> Res<Next> {
        let release = self.candidate().release.clone();
        say(&format!("{} stands at every host", release.version));
        let sums = self.sums_of(&release);
        let state = &mut self.state;
        state.sums.insert(release.name(), sums);
        let gone = state.before.replace(state.live.clone());
        state.live = release;
        state.now = None;
        let why = format!("Release {} is at every host.", state.live.version);
        self.ends(&why);
        self.forget(gone)?;
        Ok(Next::Rest)
    }

    /// Saves the state without the programs of a release that nothing leads back to any more.
    fn forget(&mut self, gone: Option<Release>) -> Res<()> {
        if let Some(gone) = &gone {
            self.state.sums.remove(&gone.name());
        }
        // One that never went out can have left its commands here.
        let State {
            live,
            before,
            shipments,
            ..
        } = &mut self.state;
        let known = |name: &String| {
            [&*live]
                .into_iter()
                .chain(before.as_ref())
                .any(|r| r.name() == *name)
        };
        shipments.retain(|name, _| known(name));
        self.save()?;
        gone.map_or(Ok(()), |gone| clear(&self.place.programs(&gone)))
    }

    fn turn_back(&mut self, why: &str) -> Res<()> {
        let now = self.candidate();
        now.stage = Stage::Back;
        now.why = why.to_owned();
        say(&format!("{} goes back: {why}", now.release.version));
        self.save()
    }

    fn back(&mut self) -> Res<()> {
        let why = self.candidate().why.clone();
        // The kit that goes says what to stop, and the one ahead of it is what the hosts and the publisher get.
        if let Err(lost) = self.mend_target().and_then(|()| self.mend_own()) {
            say(&lost);
            let why = format!(
                "{why}. **The way back has no whole program to lead to.** Each pass looks again"
            );
            return self.wait("back without programs", 0, &why).map(drop);
        }
        let end = self.act("back", &|| false)?;
        if end != End::Well {
            let why = format!(
                "{why}. **The way back {}.** Each pass tries it again",
                end.why()
            );
            return self.wait("back", 0, &why).map(drop);
        }
        self.tell(&format!(
            "{why}. It is taken back, and the hosts go on with the release ahead of it"
        ));
        let now = self.state.now.take().expect("a release is at hand");
        let state = &mut self.state;
        // The release at hand kept every other one away until here.
        (state.passed, state.held) = (None, true);
        state.rejected.insert(now.release.commit.clone());
        if state.live != now.release {
            return self.forget(Some(now.release));
        }
        state.live = state.before.take().expect("the release ahead of it");
        self.forget(Some(now.release))
    }
}
