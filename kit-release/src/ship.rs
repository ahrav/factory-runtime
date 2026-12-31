//! The road of a release that passed each trial: the publisher ships it, the stages of the channel take it from host to host, and a bad look takes it back.

use crate::commits::{Commits, Health};
use crate::files::{self, clear};
use crate::road::{Next, Road, OPEN, PATIENCE};
use crate::state::{Candidate, Stage};
use crate::step::{self, End};
use crate::{clock, say, Res};
use std::fs;
use std::time::Duration;

/// So long a release may wait for the publisher ahead of a letter.
const READY_PATIENCE: u64 = 6 * 3600;
/// The stages take about six hours. A silent host can hold one of them.
const STAGES: u64 = 24 * 3600;
/// So many releases in a row give way to a newer one ahead of their shipment. The next one ships, so a day with many merges ships too.
const GIVES_WAY: u32 = 2;
/// A call that was cut off is made again so often. The release goes back then.
const CALLS: u32 = 3;
/// By this status the look says that the release stands at every host.
const STANDS: i32 = 10;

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
    /// Takes a release that passed each trial on from there.
    pub fn resume(&mut self, passed: Candidate) -> Res<()> {
        let mut now = Candidate::new(passed.release, Stage::Ready);
        now.sums = passed.sums;
        self.state.now = Some(now);
        self.save()
    }

    /// Reads whether somebody asked for the way back.
    pub fn asked_back(&mut self) -> Res<()> {
        let file = self.place.at("back");
        let why = match fs::read_to_string(&file) {
            Ok(why) => why.trim().to_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        say(&format!("the way back is asked for: {why}"));
        match self.stage() {
            Some(Stage::Back) => {}
            Some(Stage::Ship | Stage::Watch) => {
                self.turn_back("Its keeper asked for the way back")?
            }
            _ if self.state.before.is_some() => {
                let live = self.state.live.clone();
                self.state.now = Some(Candidate::new(live, Stage::Back));
                self.turn_back("Its keeper asked for the way back")?;
            }
            _ => say("no earlier release is known, so nothing goes back"),
        }
        clear(&file)
    }

    pub fn shipment(&mut self) -> Res<()> {
        if self.stage() == Some(Stage::Ready) && self.ready()? == Next::Rest {
            return Ok(());
        }
        if self.stage() == Some(Stage::Ship) && self.ship()? == Next::Rest {
            return Ok(());
        }
        if self.stage() == Some(Stage::Watch) && self.look()? == Next::Rest {
            return Ok(());
        }
        match self.stage() {
            Some(Stage::Back) => self.back(),
            _ => Ok(()),
        }
    }

    /// One call of the command NAME for the release at hand.
    fn act(&mut self, name: &str, stop: &dyn Fn() -> bool) -> Res<End> {
        let shipment = self.config.shipment.as_ref();
        let shipment = shipment.ok_or("the publisher's file has no `shipment`")?;
        let act = match name {
            "ready" => &shipment.ready,
            "ship" => &shipment.ship,
            "look" => &shipment.look,
            _ => &shipment.back,
        };
        let release = self.candidate().release.clone();
        let logs = self.dir(&release).join("logs");
        fs::create_dir_all(&logs).map_err(|e| format!("{}: {e}", logs.display()))?;
        let limit = Duration::from_secs(act.minutes * 60);
        let (more, log) = (self.words(&release), logs.join(format!("{name}.log")));
        let end = step::run(&act.command, &more, limit, &log, stop)?;
        say(&format!("{}: {name}: {end:?}", release.version));
        Ok(end)
    }

    fn ready(&mut self) -> Res<Next> {
        let commits = Commits::new(self.config, self.place);
        let release = self.candidate().release.clone();
        match commits.health_now(&self.state.live.commit, &release.commit)? {
            Health::Green => {}
            Health::Red => {
                self.state.passed = None;
                return self.fail("Its commit is not green on `main` any more");
            }
            Health::Open => return self.wait(PATIENCE, OPEN),
        }
        if self.state.gave_way < GIVES_WAY {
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
        if !self.whole(&self.state.now.clone().expect("a release is at hand"))? {
            self.state.passed = None;
            return self.fail("A program changed behind its build, so it is not shipped");
        }
        let place = self.place;
        match self.act("ready", &|| place.off().is_some())? {
            End::Well if place.off().is_none() => {
                let now = self.candidate();
                now.stage = Stage::Ship;
                (now.waits, now.told, now.tries) = (None, false, 0);
                self.save()?;
                Ok(Next::On)
            }
            End::Well | End::Stopped => {
                self.drop_candidate()?;
                Ok(Next::Rest)
            }
            _ => self.wait(
                READY_PATIENCE,
                "It passed each trial, and the publisher was not free to ship it for six hours. It is tried again in each pass",
            ),
        }
    }

    fn ship(&mut self) -> Res<Next> {
        let now = self.candidate();
        now.tries += 1;
        let calls = now.tries;
        self.save()?;
        if calls > CALLS {
            self.turn_back("The call that ships it was cut off again and again")?;
            return Ok(Next::On);
        }
        match self.act("ship", &|| false)? {
            End::Well => {
                let now = self.candidate();
                (now.stage, now.shipped) = (Stage::Watch, clock());
                self.state.gave_way = 0;
                self.save()?;
                // The first look comes with the next pass.
                Ok(Next::Rest)
            }
            End::Later => {
                self.candidate().stage = Stage::Ready;
                self.save()?;
                Ok(Next::Rest)
            }
            end => {
                self.turn_back(&format!("The call that ships it {}", end.why()))?;
                Ok(Next::On)
            }
        }
    }

    fn look(&mut self) -> Res<Next> {
        let end = self.act("look", &|| false)?;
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
                PATIENCE,
                "For an hour nothing says how it does at the hosts. It is on its way, and each pass looks again",
            );
        }
        let now = self.candidate();
        if now.waits.take().is_some() {
            now.told = false;
        }
        if clock().saturating_sub(now.shipped) >= STAGES && !now.told {
            now.told = true;
            self.tell("It is not at every host a day behind its shipment. It goes on, and each pass looks again");
        }
        self.save()?;
        Ok(Next::Rest)
    }

    fn stands(&mut self) -> Res<Next> {
        let release = self.candidate().release.clone();
        let (programs, sums) = (self.place.programs(&release), self.candidate().sums.clone());
        files::make_dirs(&self.config.state, &programs)?;
        for processor in self.config.processors() {
            let name = format!("kit-store-{processor}");
            let from = self.dir(&release).join("tree/bin").join(&name);
            files::copy_program(
                &from,
                &programs.join(&name),
                &sums[&format!("{processor}-1")],
            )?;
        }
        say(&format!("{} stands at every host", release.version));
        let state = &mut self.state;
        let gone = state.before.replace(state.live.clone());
        state.live = release;
        state.now = None;
        let why = format!("Release {} is at every host.", state.live.version);
        self.ends(&why);
        self.save()?;
        if let Some(gone) = gone {
            clear(&self.place.programs(&gone))?;
        }
        Ok(Next::Rest)
    }

    fn turn_back(&mut self, why: &str) -> Res<()> {
        let now = self.candidate();
        now.stage = Stage::Back;
        now.why = why.to_owned();
        (now.waits, now.told) = (None, false);
        say(&format!("{} goes back: {why}", now.release.version));
        self.save()
    }

    fn back(&mut self) -> Res<()> {
        let end = self.act("back", &|| false)?;
        let now = self.candidate();
        let why = now.why.clone();
        if end != End::Well {
            if !now.told {
                now.told = true;
                self.tell(&format!(
                    "{why}. **The way back {}.** Each pass tries it again",
                    end.why()
                ));
            }
            return self.save();
        }
        self.tell(&format!(
            "{why}. It is taken back, and the hosts go on with the release ahead of it"
        ));
        let now = self.state.now.take().expect("a release is at hand");
        let state = &mut self.state;
        if state.live == now.release {
            state.live = state.before.take().expect("the release ahead of it");
        }
        // The release at hand kept every other one away until here.
        (state.passed, state.held) = (None, true);
        self.save()
    }
}
