//! What this host saw of a release on trial. The host's report carries it, and the publisher moves the
//! release on by it. A quiet host is no evidence, so each word counts ordinary uses that ended well.

use crate::deployment::{self, INTERRUPTED_TRIES};
use crate::files::At;
use crate::head::Staged;
use crate::host::{systemctl, Config, Join, Top, HOST};
use crate::lay;
use crate::pass::{
    base_in, bases, earlier, key_of, observed, older, part_of, State, PATIENCE, STEP,
};
use crate::text::rfc3339;
use crate::waits::{self, Kind};
use crate::words;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// A new program of the store that has entered no release proves itself by this time alone.
const PROVEN: Duration = Duration::from_secs(2 * 3600);

/// The 36-hour window gives a nightly job time to register its next use before the count is considered stalled.
pub const STILL: Duration = Duration::from_secs(36 * 3600);

pub const UNENDED: &str = "its `join` here has not ended";
pub const LOST: &str = "the record of its `join` here is lost";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Verdict {
    Waits,
    Failed,
    Passed,
    /// The checks ran out of time here twice in a row. That says more on this host than on the release, so it holds only this host. An
    /// earlier build reads it as a wait.
    Slow,
    /// The campaign let the offer lapse. It says nothing on the release, so it holds no other host. An earlier build reads it as a wait.
    Lapsed,
}

impl From<String> for Verdict {
    fn from(word: String) -> Verdict {
        match word.as_str() {
            "failed" => Verdict::Failed,
            "passed" => Verdict::Passed,
            "slow" => Verdict::Slow,
            "lapsed" => Verdict::Lapsed,
            _ => Verdict::Waits,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Trial {
    pub kit: String,
    pub release: u64,
    pub verdict: Verdict,
    pub why: String,
    /// `kind` identifies who ends the wait. When the field is absent, `Trial::kind` infers it from `why`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<Kind>,
    /// A wait uses its supplied start time or, by default, the first observation time in the current run of matching `kind` values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    begun: Option<String>,
    /// `moved` pairs the highest observed use count with the time that count was first observed. A zero count uses the first `since`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    moved: Option<(u64, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<String>,
    /// The time of this word.
    #[serde(default)]
    at: String,
    /// The time since which the release is in use here.
    #[serde(default)]
    since: Option<String>,
    /// The starts that ended, or the passes of the store's new program.
    #[serde(default)]
    ended: BTreeSet<String>,
    /// The new program of the store has entered a release.
    #[serde(default)]
    entered: bool,
    /// The word of a release that passed here ahead of a later one, which was in use here since. Only a failure takes it
    /// back.
    #[serde(default)]
    passed: Option<String>,
}

impl Trial {
    fn new(kit: &str, release: u64) -> Trial {
        Trial {
            kit: kit.into(),
            release,
            verdict: Verdict::Waits,
            why: String::new(),
            kind: None,
            begun: None,
            moved: None,
            until: None,
            at: String::new(),
            since: None,
            ended: BTreeSet::new(),
            entered: false,
            passed: None,
        }
    }

    pub fn silent(kit: &str, release: u64, why: &str, last: Option<&Trial>) -> Trial {
        let failed = last.filter(|last| last.verdict == Verdict::Failed && why == LOST);
        if let Some(last) = failed {
            return last.clone();
        }
        let now = rfc3339(SystemTime::now());
        let last = last.filter(|last| last.why == why);
        let begun = last.and_then(|last| last.begun.clone());
        Trial {
            why: why.into(),
            kind: Some(Kind::Hand),
            begun: Some(begun.unwrap_or_else(|| now.clone())),
            at: now,
            ..Trial::new(kit, release)
        }
    }

    /// `at` is the timestamp of the report containing the trial.
    pub fn kind(&self, at: &str) -> Kind {
        let kind = self.kind.unwrap_or_else(|| waits::of(&self.why));
        match self.at.as_str() < at {
            true => kind.max(Kind::Channel),
            false => kind,
        }
    }

    pub fn begun(&self) -> Option<&str> {
        self.begun.as_deref().or_else(|| waits::begun(&self.why))
    }

    pub fn moved(&self) -> Option<&str> {
        self.moved.as_ref().map(|(_, at)| at.as_str())
    }

    pub fn until(&self) -> Option<String> {
        self.until.clone().or_else(|| waits::end(&self.why))
    }

    pub fn in_use(&self) -> bool {
        self.since.is_some()
    }
}

/// `Short` carries the outcome of one evaluation before the trial update resolves `begun` across passes.
struct Short {
    verdict: Verdict,
    why: String,
    kind: Option<Kind>,
    begun: Option<String>,
}

impl Short {
    fn of(verdict: Verdict, why: impl Into<String>) -> Short {
        Short {
            verdict,
            why: why.into(),
            kind: None,
            begun: None,
        }
    }

    fn since(self, at: &str) -> Short {
        let begun = Some(at.to_owned());
        Short { begun, ..self }
    }
}

fn waits(kind: Kind, why: impl Into<String>) -> Short {
    Short {
        kind: Some(kind),
        ..Short::of(Verdict::Waits, why)
    }
}

fn unread(why: String) -> Short {
    waits(Kind::Host, why)
}

fn failed(why: impl Into<String>) -> Short {
    Short::of(Verdict::Failed, why)
}

/// The end of a pass, from which it looks at each release on trial.
pub struct Look<'a> {
    pub top: &'a Top,
    pub config: &'a Config,
    pub state: &'a State,
    /// The program of the store that runs this pass.
    pub me: Option<&'a String>,
}

impl Look<'_> {
    /// The word of this pass on STAGED. One failure is the last word on a release.
    pub fn at(&self, join: &Join, staged: &Staged) -> Trial {
        let release = staged.release.generation;
        let earlier = self.state.trial(&part_of(join), release);
        // A failure under an earlier form of the join is no word on the release.
        let earlier =
            earlier.filter(|trial| !(trial.verdict == Verdict::Failed && trial.at < join.since));
        let earlier = earlier.cloned();
        let mut trial = earlier.unwrap_or_else(|| Trial::new(&join.kit, release));
        if trial.verdict != Verdict::Failed {
            let seen = self.in_use(join, release);
            let passed = trial.verdict == Verdict::Passed;
            if passed && matches!(seen, Ok(None)) {
                trial.passed.get_or_insert_with(|| trial.why.clone());
            }
            let keeps = passed && seen.is_ok();
            let later = "a later release is in use here, and this one waits for its end";
            let later = || waits(Kind::Release, later);
            let mut until = None;
            let word = match seen.and_then(|seen| seen.ok_or_else(later)) {
                Ok((generation, digest)) => {
                    self.used(join, staged, generation, &digest, &mut trial)
                }
                // The time and the uses without a fault begin anew behind this.
                Err(mut short) => {
                    let first = trial.since.take().map(|since| (0, since));
                    trial.moved = trial.moved.take().or(first).filter(|_| !passed);
                    trial.ended = BTreeSet::new();
                    if short.kind == Some(Kind::Time) {
                        let word = words::holds(self.top, join, release, false);
                        until = waits::end(word.as_ref().unwrap_or(&short.why));
                        short.kind = Some(self.next(join, release, word));
                    }
                    Err(short)
                }
            };
            let word = match (word, &trial.passed) {
                (Err(short), Some(why)) if keeps && short.verdict == Verdict::Waits => {
                    Ok(why.clone())
                }
                (word, _) => word,
            };
            let passed = |why| Short::of(Verdict::Passed, why);
            let short = word.map_or_else(|short| short, passed);
            let now = rfc3339(SystemTime::now());
            let last = trial.begun.take().filter(|_| trial.kind == short.kind);
            let begun = short.kind.map(|_| short.begun.or(last));
            trial.begun = begun.map(|begun| begun.unwrap_or_else(|| now.clone()));
            trial.kind = short.kind;
            trial.until = until;
            let long = trial.begun.as_ref().is_some_and(|at| older(at, PATIENCE));
            let anew = trial.kind.is_none_or(|kind| match kind.calm() {
                true => kind == Kind::Release,
                false => long,
            });
            if trial.since.is_none() && anew {
                trial.moved = None;
            }
            trial.verdict = short.verdict;
            trial.at = now;
            let why = short.why.replace('\n', " | ");
            trial.why = why.chars().take(500).collect();
        }
        trial
    }

    fn next(&self, join: &Join, release: u64, word: Option<String>) -> Kind {
        match word.map_or(Kind::Time, |why| waits::of_lay(&why)) {
            Kind::Time if words::stays(self.top, join, release) => Kind::Campaign,
            kind => kind,
        }
    }

    /// The generation and the digest of RELEASE as the campaign runs it with no fault. None: a later one is in use here.
    fn in_use(&self, join: &Join, release: u64) -> Result<Option<(u64, String)>, Short> {
        let (part, key) = (part_of(join), key_of(join));
        if let Some(why) = self.state.broken(join, release) {
            return Err(failed(why));
        }
        // The campaign left the release that ran here, and the word of others that it was given then is not known here.
        let left = self.state.recalls.get(&part);
        if let Some(left) = left.filter(|l| l.to.generation < release && release <= l.of) {
            return Err(match release == left.from {
                true => failed(&*left.why),
                false => waits(Kind::Publisher, &*left.why).since(&left.at),
            });
        }
        let bases = bases(self.top, &key).map_err(unread)?;
        let mine = |generation: u64| base_in(&bases, generation) == release;
        let seen = observed(self.top, &key).map_err(unread)?;
        let held = lay::record(self.top, join)
            .map_err(unread)?
            .unwrap_or_default();
        let lacks = held.lacks();
        if lacks > 0 && mine(held.generation) {
            let why = format!(
                "{lacks} of its files are left out of the directory that the campaign went on to"
            );
            return Err(waits(Kind::Publisher, why));
        }
        // The store judges the faults of its own program by itself.
        // Where nobody knows which directory the campaign runs in, no file of the release is known to stand there.
        if self.state.moves.contains_key(&part) {
            let why = "the campaign has gone on to another directory";
            return Err(waits(Kind::Time, why));
        }
        let place = format!("directory of {part}");
        let fault = self.state.faults.get(&part);
        let fault = fault.or_else(|| self.state.faults.get(&place));
        let fault = fault.filter(|_| join.campaign != HOST);
        let fault = fault.map_or(Ok(()), |(at, why)| {
            Err(waits(Kind::Hand, format!("a fault since {at}: {why}")).since(at))
        });
        let (seen, other) = match seen {
            Some(seen) if mine(seen.desired) => (Some(seen), None),
            other => (None, other),
        };
        let Some(seen) = seen else {
            let base = other.as_ref().map_or(0, |o| base_in(&bases, o.desired));
            if base > release {
                // The later one can still wait or have failed, and this one is what the campaign runs.
                let runs = match &join.tree {
                    Some(_) => Some((held.generation, held.digest)),
                    None => other.and_then(|o| Some((o.exercised?, o.exercised_digest?))),
                };
                // A fault that began under the later one says nothing on this one.
                return match runs.filter(|(generation, _)| mine(*generation)) {
                    None => Ok(None),
                    runs => fault.map(|()| runs),
                };
            }
            let own = |desired: u64| desired / STEP == release && !desired.is_multiple_of(STEP);
            let word = self.state.held.get(&part);
            if other.is_some_and(|other| own(other.desired)) {
                let kind = word.map_or(Kind::Time, |why| waits::of(why));
                let why = format!("the campaign runs its own revision of release {base}");
                return Err(waits(kind, why));
            }
            let fault = self.state.faults.get(&format!("channel for {part}"));
            return Err(match (fault, word) {
                (Some((at, why)), _) => waits(Kind::Channel, why).since(at),
                (None, Some(why)) => waits(waits::of(why), why),
                (None, None) => waits(Kind::Time, "it has not arrived"),
            });
        };
        if let Some(misfit) = seen.misfit {
            return Err(failed(misfit));
        }
        if let Some(failure) = seen
            .failure
            .filter(|f| mine(f.generation) && f.at >= join.since)
        {
            if !failure.interrupted || failure.attempts >= INTERRUPTED_TRIES {
                // Its last words name the check and its error.
                let long = failure.why.chars().count().saturating_sub(400);
                let why = failure.why.chars().skip(long).collect::<String>();
                return Err(match failure.slow {
                    // Its host ended each pass in the middle of the checks, so nobody has their answer. A release that ends the pass by itself
                    // does so at its first host too, and more slow hosts than passed ones stop it.
                    0 if failure.interrupted => Short::of(
                        Verdict::Slow,
                        format!(
                            "its checks were cut {} times in a row: {why}",
                            failure.attempts
                        ),
                    ),
                    0 => failed(why),
                    1 => waits(
                        Kind::Time,
                        format!("its checks ran out of time and are tried once more: {why}"),
                    )
                    .since(&failure.since),
                    times => Short::of(
                        Verdict::Slow,
                        format!("its checks ran out of time {times} times in a row: {why}"),
                    ),
                });
            }
        }
        if let Some(refusal) = held
            .refusal
            .filter(|r| mine(r.generation) && r.at >= join.since)
        {
            if let Some(why) = refusal.asks_for_go().and_then(|asks| asks.failed.as_ref()) {
                return Err(failed(format!("its files were not laid: {why}")));
            }
            if !refusal.waits && !refusal.both {
                return Err(failed(format!("its files were not laid: {}", refusal.why)));
            }
            if let Some(at) = refusal.lapsed() {
                let why = format!("its offer lapsed at {at}, since no word of the campaign came");
                return Err(Short::of(Verdict::Lapsed, why));
            }
            let kind = match (refusal.asks_for_go(), refusal.both) {
                (Some(_), _) => Kind::Campaign,
                (_, true) => Kind::Hand,
                _ => waits::of_lay(&refusal.why),
            };
            let asks = refusal.asks.as_ref().map(|asks| &asks.since);
            let since = asks.map_or(&refusal.since, |asks| asks.min(&refusal.since));
            return Err(waits(kind, format!("its files wait: {}", refusal.why)).since(since));
        }
        fault?;
        match (
            seen.exercised.filter(|generation| mine(*generation)),
            seen.exercised_digest,
        ) {
            // A pass that ended ahead of the lay leaves the files of the release before.
            (Some(_), Some(digest))
                if join.tree.is_some() && (held.digest != digest || lacks > 0) =>
            {
                Err(waits(Kind::Time, "its files are not laid"))
            }
            (Some(generation), Some(digest)) => Ok(Some((generation, digest))),
            _ => Err(waits(Kind::Time, "its checks have not ended")),
        }
    }

    /// Whether enough ordinary uses ended well since the release came into use, in words.
    fn used(
        &self,
        join: &Join,
        staged: &Staged,
        generation: u64,
        digest: &str,
        trial: &mut Trial,
    ) -> Result<String, Short> {
        let since = trial
            .since
            .get_or_insert_with(|| rfc3339(SystemTime::now()))
            .clone();
        let mut what = "uses";
        let count = if join.campaign == HOST {
            what = "passes";
            self.passes(digest, &since, staged.uses, trial)?
        } else if join.used.is_some() {
            let store = self.top.store(&join.campaign, &join.kit);
            let tree = store.join("releases").join(digest);
            let said = lay::used(self.top, join, &tree, generation, &since);
            let said = said.map_err(|why| waits(Kind::Hand, why))?;
            let said = said.map_err(failed)?;
            let last = said.lines().last().unwrap_or_default();
            let none = || waits(Kind::Hand, format!("`used` printed no count: {last}"));
            last.trim().parse().map_err(|_| none())?
        } else if join.tree.is_some() {
            return rested(&since, staged.rest);
        } else {
            trial
                .ended
                .extend(self.ends(join, &since, staged.release.generation)?);
            trial.ended.len() as u64
        };
        let uses = staged.uses;
        while trial.ended.len() as u64 > uses {
            trial.ended.pop_first();
        }
        let said = format!("{} of {uses} {what} since {since}", count.min(uses));
        if count < uses {
            let last = trial.moved.take().filter(|(most, _)| count <= *most);
            let (most, at) = last.unwrap_or_else(|| match count {
                0 => (0, since.clone()),
                _ => (count, rfc3339(SystemTime::now())),
            });
            let kind = match older(&at, STILL) {
                true => Kind::Publisher,
                false => Kind::Time,
            };
            trial.moved = Some((most, at));
            return Err(waits(kind, said).since(&since));
        }
        Ok(said)
    }

    /// The passes that the new program of the store ended well. It has to enter a release in one of them, or to run
    /// for two hours.
    fn passes(
        &self,
        digest: &str,
        since: &String,
        uses: u64,
        trial: &mut Trial,
    ) -> Result<u64, Short> {
        if earlier(self.top, digest) {
            return Err(waits(
                Kind::Publisher,
                "this host runs the program that its setup laid, a later build than this release",
            ));
        }
        if self.state.failed.contains_key(digest) {
            return Err(failed(
                "its first pass failed, and the program before it runs again",
            ));
        }
        // It can be the cause of any fault that began under it. A campaign that holds back a lay does so by its own
        // choice, and its wait is a day old when it becomes a fault.
        let new =
            self.state.faults.iter().find(|(part, (at, why))| {
                at >= since && !lay::waits_by_choice(self.top, part, why)
            });
        if let Some((part, (at, why))) = new {
            let kind = waits::of_fault(part);
            let why = format!("a fault since {at} in {part}: {why}");
            return Err(waits(kind, why).since(at));
        }
        if self.me.is_some_and(|me| me == digest) {
            trial.ended.insert(rfc3339(SystemTime::now()));
            trial.entered |= self.state.entered;
        }
        let count = trial.ended.len() as u64;
        if count >= uses && !trial.entered && !older(since, PROVEN) {
            let why = format!(
                "it has entered no release since {since}, and two hours without one count too"
            );
            return Err(waits(Kind::Time, why).since(since));
        }
        Ok(count)
    }

    /// The starts from RELEASE that ended. The login keeps the end of a unit's last start alone, so of each unit that
    /// one counts, and it has to end well. A program that a launcher started leaves no word on how it ended.
    fn ends(&self, join: &Join, since: &str, release: u64) -> Result<Vec<String>, Short> {
        let store = self.top.store(&join.campaign, &join.kit);
        let bases = bases(self.top, &key_of(join)).map_err(unread)?;
        let starts = deployment::starts(&store, &key_of(join)).at("uses.jsonl");
        let mut starts = starts.map_err(unread)?;
        starts.retain(|start| start.at.as_str() >= since);
        if let Some(why) = starts.iter().find_map(|start| start.fallback.as_ref()) {
            return Err(failed(deployment::fell("a start", why)));
        }
        starts.retain(|start| {
            start
                .generation
                .is_some_and(|generation| base_in(&bases, generation) == release)
                && !Path::new(&format!("/proc/{}", start.pid)).exists()
        });
        let mut last = BTreeMap::new();
        for unit in join.units.keys().filter(|_| self.config.units) {
            let said = systemctl(&["show", "-p", "ExecMainPID", "-p", "Result", unit]);
            let said = said.map_err(unread)?;
            let value = |name: &str| said.lines().find_map(|line| line.strip_prefix(name));
            let result = value("Result=").unwrap_or_default().to_owned();
            last.insert(
                value("ExecMainPID=").unwrap_or_default().to_owned(),
                (unit, result),
            );
        }
        let mut ended = Vec::new();
        for start in starts {
            match last.get(&start.pid.to_string()) {
                Some((unit, result)) if result != "success" => {
                    return Err(failed(format!("{unit} ended with the result {result}")))
                }
                None if join.units.values().any(|program| *program == start.program) => {}
                _ => ended.push(format!("{} {}", start.at, start.pid)),
            }
        }
        Ok(ended)
    }
}

/// The word on a join that lays files and counts no use of them: they stood for the time that the publisher named, and
/// nothing says that anyone read them.
fn rested(since: &str, rest: Option<u64>) -> Result<String, Short> {
    let Some(minutes) = rest else {
        return Err(waits(
            Kind::Publisher,
            "its join names no program `used` that counts the jobs on it, and its publisher named no --rest",
        ));
    };
    let said = format!(
        "its files stand since {since}, {minutes} minutes without a fault are asked, and nothing counts its uses"
    );
    if !older(since, Duration::from_secs(minutes * 60)) {
        return Err(waits(Kind::Time, said).since(since));
    }
    Ok(said)
}
