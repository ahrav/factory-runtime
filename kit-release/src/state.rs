//! The record that one pass leaves to the next one, `state.json`. It is written ahead of each step, so a pass that was
//! killed is continued by the next one.

use crate::Res;
use rustix::fs::{flock, FlockOperation};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub commit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Build,
    Trial,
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
    /// How often the step at hand failed.
    #[serde(default)]
    pub failures: u32,
    /// How often a step was begun. A step that picks a machine by this number gets another one each time.
    #[serde(default)]
    pub tries: u32,
    /// Since when the step at hand could not run, in seconds of the epoch.
    #[serde(default)]
    pub waits: Option<u64>,
    #[serde(default)]
    pub told: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    /// The release that every host has.
    pub live: Release,
    #[serde(default)]
    pub now: Option<Candidate>,
    /// The last commit that passed each trial.
    #[serde(default)]
    pub passed: Option<Release>,
    /// Commits whose build or trial failed. They rest until the issue is closed.
    #[serde(default)]
    pub failed: BTreeSet<String>,
    /// The open issue, and what it still has to be told.
    #[serde(default)]
    pub issue: Option<u64>,
    #[serde(default)]
    pub letters: Vec<Letter>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letter {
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

    /// The turn of a pass. None: another pass is at work.
    pub fn turn(&self) -> Res<Option<File>> {
        fs::create_dir_all(&self.0).map_err(|e| format!("{}: {e}", self.0.display()))?;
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
        let (path, next) = (self.at("state.json"), self.at("state.json.new"));
        let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())? + "\n";
        let write = || {
            let mut file = File::create(&next)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&next, &path)?;
            File::open(&self.0)?.sync_all()
        };
        write().map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Why somebody turned the program off. None: it is on. A file that does not read keeps it off.
    pub fn off(&self) -> Option<String> {
        match fs::read_to_string(self.at("off")) {
            Ok(why) => Some(why.trim().to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("the file `off` does not read: {e}")),
        }
    }
}
