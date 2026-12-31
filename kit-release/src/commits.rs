//! The commits of `main`: which one is green, whether it changes the program, and its version.

use crate::config::Config;
use crate::files::hex;
use crate::state::{Place, Release};
use crate::Res;
use serde_json::Value;
use std::collections::BTreeMap;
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
const MAIN: &str = "refs/heads/main";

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
        git.args(["-k", "5", "300", "git", "--git-dir"])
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

    /// Whether `main` goes on from COMMIT.
    pub fn in_history(&self, commit: &str) -> Res<bool> {
        Ok(self.git(&["merge-base", "--is-ancestor", commit, MAIN])?.0)
    }

    /// The commits on the first-parent line of `main` that LIVE does not have, the newest first.
    fn line(&self, live: &str) -> Res<Vec<String>> {
        let range = format!("{live}..{MAIN}");
        let line = self.told(&["rev-list", "--first-parent", &range, "--"])?;
        let line: Vec<_> = line.lines().map(str::to_owned).collect();
        match line.iter().all(|commit| hex(commit, 40)) {
            true => Ok(line),
            false => Err("git names no whole commits".into()),
        }
    }

    /// The newest green commit on that line.
    pub fn newest_green(&self, live: &str) -> Res<Option<String>> {
        if !self.in_history(live)? {
            return Err(format!("`main` does not go on from {live}"));
        }
        for commit in self.line(live)? {
            if self.green(&commit)? {
                return Ok(Some(commit));
            }
        }
        Ok(None)
    }

    /// Whether COMMIT is on that line and green at this moment.
    pub fn still_good(&self, live: &str, commit: &str) -> Res<bool> {
        self.fetch()?;
        Ok(self.line(live)?.iter().any(|c| c == commit) && self.green(commit)?)
    }

    /// Whether the last run of both jobs passed at COMMIT and nothing else failed or is at work there.
    fn green(&self, commit: &str) -> Res<bool> {
        let at = format!("repos/{}/commits/{commit}", self.config.repository);
        let path = format!("{at}/check-runs?filter=latest&per_page=100");
        let odd = |what: &str| format!("the checks of {commit} {what}");
        let pages: Vec<Value> = json(&gh(&["api", "--paginate", "--slurp", &path], None)?)?;
        let mut runs = Vec::new();
        for page in &pages {
            runs.extend(page["check_runs"].as_array().ok_or(odd("do not read"))?);
        }
        let total = pages.first().and_then(|page| page["total_count"].as_u64());
        if total != Some(runs.len() as u64) {
            return Err(odd("were not read whole"));
        }
        let mut last: BTreeMap<(&str, &str), (u64, &str)> = BTreeMap::new();
        for run in runs {
            let words = (
                run["id"].as_u64(),
                run["name"].as_str(),
                run["app"]["slug"].as_str(),
            );
            let (Some(id), Some(name), Some(app)) = words else {
                return Err(odd("do not read"));
            };
            if run["head_sha"].as_str() != Some(commit) {
                return Err(odd("are those of another commit"));
            }
            let end = run["conclusion"].as_str().unwrap_or("at work");
            let entry = last.entry((app, name)).or_insert((id, end));
            if id > entry.0 {
                *entry = (id, end);
            }
        }
        let good = ["success", "neutral", "skipped"];
        let passed = |job: &&str| {
            let run = last.get(&("github-actions", *job));
            run.is_some_and(|(_, end)| *end == "success")
        };
        if !last.values().all(|(_, end)| good.contains(end)) || !JOBS.iter().all(passed) {
            return Ok(false);
        }
        let status: Value = json(&gh(&["api", &format!("{at}/status")], None)?)?;
        let words = (status["total_count"].as_u64(), status["state"].as_str());
        match words {
            (Some(0), Some(_)) => Ok(true),
            (Some(_), Some(state)) => Ok(state == "success"),
            _ => Err(odd("have no status that reads")),
        }
    }

    /// Whether the sources of COMMIT have a test or a rehearsal of this NAME, so that it is public already.
    pub fn has_test(&self, commit: &str, name: &str) -> bool {
        let last = name.rsplit("::").next().unwrap_or(name);
        let script = format!("{commit}:kit-store/{}.sh", name.replace('_', "-"));
        let test = format!("fn {last}(");
        let found = |words: &[&str]| self.git(words).is_ok_and(|(found, _)| found);
        found(&["grep", "-q", "-F", "-e", &test, commit, "--", "*.rs"])
            || found(&["cat-file", "-e", &script])
    }
}

fn json<T: serde::de::DeserializeOwned>(text: &str) -> Res<T> {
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
