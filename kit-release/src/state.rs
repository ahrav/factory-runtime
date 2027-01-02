//! The record that one pass leaves to the next one, `state.json`. It is written ahead of each step, so a pass that was
//! killed is continued by the next one.

use crate::config::Shipment;
use crate::files;
use crate::{clock, Res};
use rustix::fs::{flock, FlockOperation};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub commit: String,
}

impl Release {
    /// The name of a directory for it. A `main` that was replaced can have two commits of one number.
    pub fn name(&self) -> String {
        format!("{}-{}", self.version, self.commit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Build,
    Trial,
    /// It passed each trial and waits for the publisher.
    Ready,
    /// The call that ships it has begun.
    Ship,
    /// It is on its way through the stages of the channel.
    Watch,
    /// It is taken back.
    Back,
}

impl Stage {
    /// Whether some host can have the release.
    pub fn out(self) -> bool {
        matches!(self, Stage::Ship | Stage::Watch | Stage::Back)
    }
}

/// The one commit that is on its way.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub release: Release,
    pub stage: Stage,
    /// The steps that ended well.
    #[serde(default)]
    pub done: BTreeSet<String>,
    /// The SHA-256 of each build, taken as it ended.
    #[serde(default)]
    pub sums: BTreeMap<String, String>,
    /// The builds and the trials of the publisher's file as this commit began.
    #[serde(default)]
    pub plan: String,
    /// How often each step failed since it last ended well.
    #[serde(default)]
    pub failures: BTreeMap<String, u32>,
    /// How often a step was begun. A step that picks a machine by this number gets another one each time.
    #[serde(default)]
    pub tries: u32,
    /// What it waits for now, by the name of that.
    #[serde(default)]
    pub waits: BTreeMap<String, Wait>,
    /// Why it is taken back.
    #[serde(default)]
    pub why: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wait {
    /// In seconds of the epoch.
    pub since: u64,
    /// The issue knows of it.
    pub told: bool,
}

impl Wait {
    pub fn begins(since: u64) -> Self {
        Wait { since, told: false }
    }
}

impl Candidate {
    pub fn new(release: Release, stage: Stage) -> Self {
        Candidate {
            release,
            stage,
            done: BTreeSet::new(),
            sums: BTreeMap::new(),
            plan: String::new(),
            failures: BTreeMap::new(),
            tries: 0,
            waits: BTreeMap::new(),
            why: String::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    /// OWNER/NAME, whose commits and whose issue the rest is about.
    pub repository: String,
    /// The release that every host has.
    pub live: Release,
    /// The one that they had ahead of it.
    #[serde(default)]
    pub before: Option<Release>,
    /// The SHA-256 of the program for each processor, for these two by their names.
    #[serde(default)]
    pub sums: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub now: Option<Candidate>,
    /// The four commands that a release went out by, by its name. They look at it and take it back, whatever the publisher's file says since.
    #[serde(default)]
    pub shipments: BTreeMap<String, Shipment>,
    /// The last commit that passed each trial.
    #[serde(default)]
    pub passed: Option<Candidate>,
    /// Commits whose build or trial failed. They rest until the issue is closed.
    #[serde(default)]
    pub failed: BTreeMap<String, Failed>,
    /// A release was taken back, and nothing is begun until its issue is closed.
    #[serde(default)]
    pub held: bool,
    /// Each commit that was taken back. It is built again only where it is the last one of `main`, and so is each commit ahead of it.
    #[serde(default)]
    pub rejected: BTreeSet<String>,
    /// How many tried releases in a row gave way to a newer one.
    #[serde(default)]
    pub gave_way: u32,
    /// The open issue, and what it still has to be told.
    #[serde(default)]
    pub issue: Option<u64>,
    #[serde(default)]
    pub letters: Vec<Letter>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Failed {
    /// In seconds of the epoch.
    pub at: u64,
    pub times: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    /// It stands in the text at the code host, so a letter whose answer was lost is found there.
    pub id: String,
    /// The commit that it is about.
    pub commit: String,
    pub title: String,
    pub text: String,
    /// The issue ends with this one. Where none is open, nobody gets it.
    #[serde(default)]
    pub ends: bool,
}

pub struct Place(PathBuf);

impl Place {
    pub fn new(dir: &Path) -> Self {
        Place(dir.to_owned())
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The directory with the programs of a release that hosts have, had or can get. It is a copy of its own beside the builds.
    pub fn programs(&self, release: &Release) -> PathBuf {
        self.at("programs").join(release.name())
    }

    /// The turn of a pass. None: another pass is at work.
    pub fn turn(&self) -> Res<Option<File>> {
        let mut make = DirBuilder::new();
        let made = make.recursive(true).mode(0o700).create(&self.0);
        let private = fs::Permissions::from_mode(0o700);
        made.and_then(|()| fs::set_permissions(&self.0, private))
            .map_err(|e| format!("{}: {e}", self.0.display()))?;
        let path = self.at("pass.lock");
        let mut open = OpenOptions::new();
        let file = open.create(true).truncate(false).write(true).open(&path);
        let file = file.map_err(|e| format!("{}: {e}", path.display()))?;
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(file)),
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn load(&self) -> Res<State> {
        let path = self.at("state.json");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, state: &State) -> Res<()> {
        let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())? + "\n";
        files::write(&self.at("state.json"), &text)
    }

    /// Until when and why somebody turned the program off. None: it is on. A file that does not read keeps it off.
    pub fn off(&self) -> Option<String> {
        let text = match fs::read_to_string(self.at("off")) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => return Some(format!("the file `off` does not read: {e}")),
        };
        let end = text.split(' ').next().and_then(|end| end.parse().ok());
        match end {
            Some(end) if clock() >= end => None,
            _ => Some(text.trim().to_owned()),
        }
    }
}
