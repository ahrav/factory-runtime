//! What this host saw of a release on trial. The host's report carries it, and the publisher moves the
//! release on by it. A quiet host is no evidence, so each word counts ordinary uses that ended well.

use crate::deployment::{self, INTERRUPTED_TRIES};
use crate::files::At;
use crate::head::Staged;
use crate::host::{systemctl, Config, Join, Top, HOST};
use crate::lay;
use crate::pass::{base_in, bases, earlier, key_of, observed, older, part_of, State, STEP};
use crate::text::rfc3339;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// A new program of the store that has entered no release proves itself by this time alone.
const PROVEN: Duration = Duration::from_secs(2 * 3600);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Verdict {
    Waits,
    Failed,
    Passed,
    /// The checks ran out of time here twice in a row. That says more on this host than on the release, so it holds only this host. An
    /// earlier build reads it as a wait.
    Slow,
}

impl From<String> for Verdict {
    fn from(word: String) -> Verdict {
        match word.as_str() {
            "failed" => Verdict::Failed,
            "passed" => Verdict::Passed,
            "slow" => Verdict::Slow,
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

/// Why a release has not passed: it waits, or it failed.
type Short = (Verdict, String);

fn waits(why: impl Into<String>) -> Short {
    (Verdict::Waits, why.into())
}

fn failed(why: impl Into<String>) -> Short {
    (Verdict::Failed, why.into())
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
        let mut trial = earlier.unwrap_or_else(|| Trial {
            kit: join.kit.clone(),
            release,
            verdict: Verdict::Waits,
            why: String::new(),
            at: String::new(),
            since: None,
            ended: BTreeSet::new(),
            entered: false,
            passed: None,
        });
        if trial.verdict != Verdict::Failed {
            let seen = self.in_use(join, release);
            let passed = trial.verdict == Verdict::Passed;
            if passed && matches!(seen, Ok(None)) {
                trial.passed.get_or_insert_with(|| trial.why.clone());
            }
            let keeps = passed && seen.is_ok();
            let later = "a later release is in use here, and this one waits for its end";
            let word = match seen.and_then(|seen| seen.ok_or_else(|| waits(later))) {
                Ok((generation, digest)) => {
                    self.used(join, staged, generation, &digest, &mut trial)
                }
                // The time and the uses without a fault begin anew behind this.
                Err(short) => {
                    (trial.since, trial.ended) = (None, BTreeSet::new());
                    Err(short)
                }
            };
            let word = match (word, &trial.passed) {
                (Err((Verdict::Waits, _)), Some(why)) if keeps => Ok(why.clone()),
                (word, _) => word,
            };
            let (verdict, why) = word.map_or_else(|short| short, |why| (Verdict::Passed, why));
            trial.verdict = verdict;
            trial.at = rfc3339(SystemTime::now());
            trial.why = why.replace('\n', " | ").chars().take(500).collect();
        }
        trial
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
                false => waits(&*left.why),
            });
        }
        let bases = bases(self.top, &key).map_err(waits)?;
        let mine = |generation: u64| base_in(&bases, generation) == release;
        let seen = observed(self.top, &key).map_err(waits)?;
        let held = lay::record(self.top, join)
            .map_err(waits)?
            .unwrap_or_default();
        let lacks = held.lacks();
        if lacks > 0 && mine(held.generation) {
            return Err(waits(format!(
                "{lacks} of its files are left out of the directory that the campaign went on to"
            )));
        }
        // The store judges the faults of its own program by itself.
        // Where nobody knows which directory the campaign runs in, no file of the release is known to stand there.
        if self.state.moves.contains_key(&part) {
            return Err(waits("the campaign has gone on to another directory"));
        }
        let place = format!("directory of {part}");
        let fault = self.state.faults.get(&part);
        let fault = fault.or_else(|| self.state.faults.get(&place));
        let fault = fault.filter(|_| join.campaign != HOST);
        let fault = fault.map_or(Ok(()), |(at, why)| {
            Err(waits(format!("a fault since {at}: {why}")))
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
            if other.is_some_and(|other| own(other.desired)) {
                return Err(waits(format!(
                    "the campaign runs its own revision of release {base}"
                )));
            }
            let fault = self.state.faults.get(&format!("channel for {part}"));
            let why = fault.map(|(_, why)| why).or(self.state.held.get(&part));
            return Err(waits(why.map_or("it has not arrived", String::as_str)));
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
                    0 if failure.interrupted => (
                        Verdict::Slow,
                        format!(
                            "its checks were cut {} times in a row: {why}",
                            failure.attempts
                        ),
                    ),
                    0 => failed(why),
                    1 => waits(format!(
                        "its checks ran out of time and are tried once more: {why}"
                    )),
                    times => (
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
            return Err(match refusal.waits || refusal.both {
                true => waits(format!("its files wait: {}", refusal.why)),
                false => failed(format!("its files were not laid: {}", refusal.why)),
            });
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
                Err(waits("its files are not laid"))
            }
            (Some(generation), Some(digest)) => Ok(Some((generation, digest))),
            _ => Err(waits("its checks have not ended")),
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
            let said = lay::used(self.top, join, &tree, generation, &since).map_err(waits)?;
            let said = said.map_err(failed)?;
            let last = said.lines().last().unwrap_or_default();
            (last.trim().parse()).map_err(|_| waits(format!("`used` printed no count: {last}")))?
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
            return Err(waits(said));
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
            return Err(waits(format!("a fault since {at} in {part}: {why}")));
        }
        if self.me.is_some_and(|me| me == digest) {
            trial.ended.insert(rfc3339(SystemTime::now()));
            trial.entered |= self.state.entered;
        }
        let count = trial.ended.len() as u64;
        if count >= uses && !trial.entered && !older(since, PROVEN) {
            return Err(waits(format!(
                "it has entered no release since {since}, and two hours without one count too"
            )));
        }
        Ok(count)
    }

    /// The starts from RELEASE that ended. The login keeps the end of a unit's last start alone, so of each unit that
    /// one counts, and it has to end well. A program that a launcher started leaves no word on how it ended.
    fn ends(&self, join: &Join, since: &str, release: u64) -> Result<Vec<String>, Short> {
        let store = self.top.store(&join.campaign, &join.kit);
        let bases = bases(self.top, &key_of(join)).map_err(waits)?;
        let starts = deployment::starts(&store, &key_of(join)).at("uses.jsonl");
        let mut starts = starts.map_err(waits)?;
        starts.retain(|start| start.at.as_str() >= since);
        if let Some(why) = starts.iter().find_map(|start| start.fallback.as_ref()) {
            return Err(failed(format!(
                "a start took the campaign's own program: {why}"
            )));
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
            let said = said.map_err(waits)?;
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
            "its join names no program `used` that counts the jobs on it, and its publisher named no --rest",
        ));
    };
    let said = format!(
        "its files stand since {since}, {minutes} minutes without a fault are asked, and nothing counts its uses"
    );
    if !older(since, Duration::from_secs(minutes * 60)) {
        return Err(waits(said));
    }
    Ok(said)
}
