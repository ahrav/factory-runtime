//! What the publisher's machine tells this program: where it keeps its state and which commands do the work.

use crate::Res;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// OWNER/NAME at the code host, for the checks of a commit and for the issue.
    pub repository: String,
    /// What `git fetch` reads.
    pub source: String,
    pub state: PathBuf,
    pub builds: Vec<Build>,
    pub trials: Vec<Step>,
    /// Without it a release that passed each trial goes no further.
    pub shipment: Option<Shipment>,
}

/// One build of the program for one processor. The command writes it to the path in `KIT_RELEASE_OUT`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub processor: String,
    pub minutes: u64,
    pub command: Vec<String>,
}

/// The four commands of the publisher on the live channel. README.md says what each of their statuses means.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shipment {
    pub ready: Act,
    pub ship: Act,
    pub look: Act,
    pub back: Act,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Act {
    pub minutes: u64,
    pub command: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The issue names a step that failed, and every reader of the issue sees the name.
    pub name: String,
    pub minutes: u64,
    pub command: Vec<String>,
}

/// The longest step has a day. A longer name makes no file for its log.
const MINUTES: std::ops::RangeInclusive<u64> = 1..=1440;
const NAME: usize = 40;

impl Config {
    /// What a commit has to pass, as one text. A commit at hand begins anew where it changes.
    pub fn plan(&self) -> String {
        serde_json::json!([self.builds, self.trials]).to_string()
    }

    pub fn processors(&self) -> BTreeSet<&str> {
        self.builds.iter().map(|b| b.processor.as_str()).collect()
    }

    /// The directory of the state in TEXT alone, so a file with an error in its steps can still be turned off.
    pub fn state(text: &str) -> Res<PathBuf> {
        #[derive(Deserialize)]
        struct Part {
            state: PathBuf,
        }
        let part: Part = serde_json::from_str(text).map_err(|e| e.to_string())?;
        match part.state.is_absolute() {
            true => Ok(part.state),
            false => Err("`state` is no absolute path".into()),
        }
    }

    pub fn read(text: &str) -> Res<Self> {
        let config: Config = serde_json::from_str(text).map_err(|e| e.to_string())?;
        config.check()?;
        Ok(config)
    }

    fn check(&self) -> Res<()> {
        let mut builds = BTreeMap::new();
        for build in &self.builds {
            plain(&build.processor)?;
            *builds.entry(&build.processor).or_insert(0) += 1;
        }
        if builds.is_empty() || builds.values().any(|n| *n < 2) {
            return Err("each processor needs two builds, whose sums are compared".into());
        }
        if self.trials.is_empty() {
            return Err("no trial is named".into());
        }
        let mut names: Vec<_> = self.trials.iter().map(|step| &step.name).collect();
        names.iter().try_for_each(|name| plain(name))?;
        names.sort();
        names.dedup();
        if names.len() != self.trials.len() {
            return Err("two trials have one name".into());
        }
        let steps = self.trials.iter().map(|s| (&s.command, s.minutes));
        let builds = self.builds.iter().map(|b| (&b.command, b.minutes));
        let acts = self
            .shipment
            .iter()
            .flat_map(|s| [&s.ready, &s.ship, &s.look, &s.back]);
        let acts = acts.map(|act| (&act.command, act.minutes));
        match steps
            .chain(builds)
            .chain(acts)
            .any(|(c, m)| c.is_empty() || !MINUTES.contains(&m))
        {
            true => Err("a step has no command, or its minutes are not 1 to 1440".into()),
            false => Ok(()),
        }
    }
}

fn plain(name: &str) -> Res<()> {
    let fits = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b);
    match !name.is_empty() && name.len() <= NAME && name.bytes().all(fits) {
        true => Ok(()),
        false => Err(format!("`{name}` is no name of a step")),
    }
}
