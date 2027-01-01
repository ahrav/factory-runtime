//! The commits of `main`: which one is green, whether it changes the program, and its version.

use crate::config::Config;
use crate::files::hex;
use crate::state::{Place, Release};
use crate::Res;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A change of one of these can change the program that ships or the script that lays it on a host. The tests, the texts and the rehearsals of
/// `kit-store` are left out.
const PROGRAM: [&str; 8] = [
    "Cargo.lock",
    "Cargo.toml",
    "rust-toolchain.toml",
    ".cargo",
    "kit-store",
    ":(exclude)kit-store/tests",
    ":(exclude,glob)kit-store/*.md",
    ":(exclude,glob)kit-store/rehearse*.sh",
];
/// The jobs that `.github/workflows/checks.yml` runs on `main`.
const JOBS: [&str; 2] = ["amd64", "checks"];
/// The end of a run that has none yet.
const WORKS: &str = "at work";
const MAIN: &str = "refs/heads/main";

/// What the code host says of a commit.
#[derive(Clone, Copy, PartialEq)]
pub enum Health {
    Green,
    Red,
    /// A check is at work.
    Open,
}

pub struct Commits<'a> {
    config: &'a Config,
    dir: PathBuf,
}

impl<'a> Commits<'a> {
    pub fn new(config: &'a Config, place: &Place) -> Self {
        let dir = place.at("repository.git");
        Commits { config, dir }
    }

    /// Whether `git WORDS` ended with 0 and what it printed. A status above 1 is an error.
    fn git(&self, words: &[&str]) -> Res<(bool, String)> {
        let mut git = Command::new("timeout");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.env("GIT_CONFIG_GLOBAL", "/dev/null");
        git.env("GIT_CONFIG_NOSYSTEM", "1");
        git.env("GIT_TERMINAL_PROMPT", "0");
        git.args(["-k", "5", "300", "git", "-c", "gc.auto=0", "--git-dir"])
            .arg(&self.dir);
        let out = git.args(words).stdin(Stdio::null()).output();
        let out = out.map_err(|e| format!("git: {e}"))?;
        let said = |text: &[u8]| String::from_utf8_lossy(text).trim().to_owned();
        match out.status.code() {
            Some(0) => Ok((true, said(&out.stdout))),
            Some(1) => Ok((false, String::new())),
            _ => Err(format!("git {}: {}", words[0], said(&out.stderr))),
        }
    }

    fn told(&self, words: &[&str]) -> Res<String> {
        match self.git(words)? {
            (true, said) => Ok(said),
            (false, _) => Err(format!("git {} ended with status 1", words[0])),
        }
    }

    pub fn fetch(&self) -> Res<()> {
        self.told(&["init", "-q", "--bare"])?;
        let main = "+refs/heads/main:refs/heads/main";
        self.told(&["fetch", "-q", "--no-tags", "--", &self.config.source, main])?;
        // `git fetch` can refuse the new tip with a warning and end with status 0.
        match self.told(&["rev-parse", "FETCH_HEAD"])? == self.told(&["rev-parse", MAIN])? {
            true => Ok(()),
            false => Err("the newest `main` was not taken over".into()),
        }
    }

    pub fn release(&self, commit: &str) -> Res<Release> {
        let count = self.told(&["rev-list", "--count", "--first-parent", commit])?;
        let count: u64 = count.parse().map_err(|_| format!("git counts {count}"))?;
        Ok(Release {
            version: format!("0.3.{count}"),
            commit: commit.to_owned(),
        })
    }

    pub fn changes_program(&self, from: &str, to: &str) -> Res<bool> {
        let words = ["diff", "--quiet", from, to, "--"];
        Ok(!self.git(&[&words[..], &PROGRAM[..]].concat())?.0)
    }

    /// The first-parent line of `main`, the newest commit first.
    fn line(&self) -> Res<Vec<String>> {
        let line = self.told(&["rev-list", "--first-parent", MAIN, "--"])?;
        let line: Vec<_> = line.lines().map(str::to_owned).collect();
        match line.iter().all(|commit| hex(commit, 40)) {
            true => Ok(line),
            false => Err("git names no whole commits".into()),
        }
    }

    /// Whether COMMIT is OF or one that OF was made from. A commit that the repository here does not have was made from none.
    pub fn within(&self, commit: &str, of: &str) -> Res<bool> {
        let known = self.git(&["cat-file", "-e", &format!("{of}^{{commit}}")]);
        Ok(known.is_ok_and(|(well, _)| well)
            && self.git(&["merge-base", "--is-ancestor", commit, of])?.0)
    }

    /// Whether COMMIT is the last one of `main`.
    pub fn ends_with(&self, commit: &str) -> Res<bool> {
        Ok(self.line()?.first().is_some_and(|last| last == commit))
    }

    pub fn on_line(&self, commit: &str) -> Res<bool> {
        Ok(self.line()?.iter().any(|c| c == commit))
    }

    /// Whether the repository here has the commit of RELEASE, whatever `main` leads to.
    pub fn has(&self, release: &Release) -> bool {
        let commit = format!("{}^{{commit}}", release.commit);
        self.git(&["cat-file", "-e", &commit])
            .is_ok_and(|(well, _)| well)
    }

    /// The commits of that line behind LIVE.
    pub fn since(&self, live: &str) -> Res<Vec<String>> {
        let mut line = self.line()?;
        let at = line.iter().position(|commit| commit == live);
        line.truncate(at.ok_or(format!("the line of `main` does not go through {live}"))?);
        Ok(line)
    }

    /// The first green one of COMMITS.
    pub fn first_green(&self, commits: &[String]) -> Res<Option<String>> {
        for commit in commits {
            if self.health(commit)? == Health::Green {
                return Ok(Some(commit.clone()));
            }
        }
        Ok(None)
    }

    /// How COMMIT is at this moment. One that left the line behind LIVE is red.
    pub fn health_now(&self, live: &str, commit: &str) -> Res<Health> {
        self.fetch()?;
        match self.since(live)?.iter().any(|c| c == commit) {
            true => self.health(commit),
            false => Ok(Health::Red),
        }
    }

    /// A commit is green where the last run of both jobs passed in one suite and nothing else failed or is at work there. A job that is run again stays in its suite.
    fn health(&self, commit: &str) -> Res<Health> {
        let at = format!("repos/{}/commits/{commit}", self.config.repository);
        let path = format!("{at}/check-runs?filter=latest&per_page=100");
        let odd = |what: &str| format!("the checks of {commit} {what}");
        let pages: Vec<Value> = json(&gh(&["api", "--paginate", "--slurp", &path], None)?)?;
        let mut runs = Vec::new();
        for page in &pages {
            runs.extend(page["check_runs"].as_array().ok_or(odd("do not read"))?);
        }
        let whole = |page: &Value| page["total_count"].as_u64() == Some(runs.len() as u64);
        if pages.is_empty() || !pages.iter().all(whole) {
            return Err(odd("were not read whole"));
        }
        let mut ids = BTreeSet::new();
        let mut last: BTreeMap<(&str, &str, u64), (u64, &str)> = BTreeMap::new();
        for run in runs {
            let words = (
                run["id"].as_u64(),
                run["name"].as_str(),
                run["app"]["slug"].as_str(),
                run["check_suite"]["id"].as_u64(),
            );
            let (Some(id), Some(name), Some(app), Some(suite)) = words else {
                return Err(odd("do not read"));
            };
            if !ids.insert(id) {
                return Err(odd("name one run twice"));
            }
            if run["head_sha"].as_str() != Some(commit) {
                return Err(odd("are those of another commit"));
            }
            let end = match run["status"].as_str() {
                Some("completed") => run["conclusion"].as_str().unwrap_or("nothing"),
                _ => WORKS,
            };
            let entry = last.entry((app, name, suite)).or_insert((id, end));
            if id > entry.0 {
                *entry = (id, end);
            }
        }
        let ends = |end: &str| last.values().any(|(_, e)| *e == end);
        let good = ["success", "neutral", "skipped", WORKS];
        let passed = |suite: u64| {
            JOBS.iter().all(|job| {
                let end = last.get(&("github-actions", *job, suite));
                end.is_some_and(|(_, end)| *end == "success")
            })
        };
        if !last.values().all(|(_, end)| good.contains(end)) {
            return Ok(Health::Red);
        }
        if ends(WORKS) {
            return Ok(Health::Open);
        }
        if !last.keys().any(|(_, _, suite)| passed(*suite)) {
            return Ok(Health::Red);
        }
        let status: Value = json(&gh(&["api", &format!("{at}/status")], None)?)?;
        let (count, state) = (status["total_count"].as_u64(), status["state"].as_str());
        if status["sha"].as_str() != Some(commit) {
            return Err(odd("have no status that reads"));
        }
        match (count, state) {
            // Without any status the code host says `pending`.
            (Some(0), Some("pending")) | (Some(_), Some("success")) => Ok(Health::Green),
            (Some(_), Some("pending")) => Ok(Health::Open),
            (Some(_), Some(_)) => Ok(Health::Red),
            _ => Err(odd("have no status that reads")),
        }
    }

    /// Whether the sources of COMMIT have a test or a rehearsal of this NAME, so that it is public already.
    pub fn has_test(&self, commit: &str, name: &str) -> bool {
        let script = format!("{commit}:kit-store/{}.sh", name.replace('_', "-"));
        let test = format!("fn {name}(");
        let found = |words: &[&str]| self.git(words).is_ok_and(|(found, _)| found);
        found(&["grep", "-q", "-F", "-e", &test, commit, "--", "*.rs"])
            || found(&["cat-file", "-e", &script])
    }
}

pub fn json<T: serde::de::DeserializeOwned>(text: &str) -> Res<T> {
    serde_json::from_str(text).map_err(|e| format!("gh: {e}"))
}

/// What `gh WORDS` prints, with INPUT as its standard input.
pub fn gh(words: &[&str], input: Option<&str>) -> Res<String> {
    let mut gh = Command::new("timeout");
    gh.args(["-k", "5", "60", "gh"]).args(words);
    gh.env("GH_PROMPT_DISABLED", "1");
    gh.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = gh.spawn().map_err(|e| format!("gh: {e}"))?;
    let mut pipe = child.stdin.take().expect("a pipe");
    let gave = pipe.write_all(input.unwrap_or("").as_bytes());
    drop(pipe);
    let out = child.wait_with_output().map_err(|e| format!("gh: {e}"))?;
    let name = words[..2.min(words.len())].join(" ");
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("gh {name}: {}", why.trim()));
    }
    gave.map_err(|e| format!("gh {name} did not read its input: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
