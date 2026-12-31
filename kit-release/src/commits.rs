//! The commits of `main`: which one is green, whether it changes the program, and its version.

use crate::config::Config;
use crate::state::{Place, Release};
use crate::Res;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A change of one of these changes the program that ships. `build.sh` builds from them alone.
const PROGRAM: [&str; 6] = [
    "Cargo.lock",
    "Cargo.toml",
    "rust-toolchain.toml",
    "kit-store/Cargo.toml",
    "kit-store/build.sh",
    "kit-store/src",
];
/// The jobs that `.github/workflows/checks.yml` runs on `main`.
const JOBS: [&str; 2] = ["amd64", "checks"];
/// A queue of merges is far shorter than this.
const LOOKS: usize = 40;

pub struct Commits<'a> {
    config: &'a Config,
    dir: PathBuf,
}

impl<'a> Commits<'a> {
    pub fn new(config: &'a Config, place: &Place) -> Self {
        let dir = place.at("repository.git");
        Commits { config, dir }
    }

    fn git(&self, words: &[&str]) -> Res<(bool, String)> {
        let mut git = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.env("GIT_CONFIG_GLOBAL", "/dev/null");
        git.env("GIT_CONFIG_NOSYSTEM", "1");
        git.env("GIT_TERMINAL_PROMPT", "0");
        let out = git.arg("--git-dir").arg(&self.dir).args(words);
        let out = out.stdin(Stdio::null()).output();
        let out = out.map_err(|e| format!("git: {e}"))?;
        match out.status.code() {
            Some(0) => Ok((true, String::from_utf8_lossy(&out.stdout).trim().to_owned())),
            Some(1) => Ok((false, String::new())),
            _ => Err(format!(
                "git {}: {}",
                words[0],
                String::from_utf8_lossy(&out.stderr).trim()
            )),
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
        let words = ["fetch", "-q", "--no-tags", "--", &self.config.source, main];
        self.told(&words).map(|_| ())
    }

    pub fn release(&self, commit: &str) -> Res<Release> {
        let count = self.told(&["rev-list", "--count", "--first-parent", commit])?;
        Ok(Release {
            version: format!("0.3.{count}"),
            commit: commit.to_owned(),
        })
    }

    pub fn changes_program(&self, from: &str, to: &str) -> Res<bool> {
        let words = ["diff", "--quiet", from, to, "--"];
        Ok(!self.git(&[&words[..], &PROGRAM[..]].concat())?.0)
    }

    /// The newest green commit on the first-parent line of `main` behind LIVE.
    pub fn newest_green(&self, live: &str) -> Res<Option<String>> {
        let range = format!("{live}..refs/heads/main");
        let line = self.told(&["rev-list", "--first-parent", &range, "--"])?;
        for commit in line.lines().take(LOOKS) {
            if self.green(commit)? {
                return Ok(Some(commit.to_owned()));
            }
        }
        Ok(None)
    }

    /// Whether the last run of each job passed at COMMIT, and no other check of it failed.
    fn green(&self, commit: &str) -> Res<bool> {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?filter=latest&per_page=100",
            self.config.repository
        );
        let all: serde_json::Value = serde_json::from_str(&gh(&["api", &path], None)?)
            .map_err(|e| format!("the checks of {commit}: {e}"))?;
        let runs = all["check_runs"].as_array().cloned().unwrap_or_default();
        if all["total_count"].as_u64() != Some(runs.len() as u64) {
            return Err(format!("the checks of {commit} were not read whole"));
        }
        let passed = |run: &serde_json::Value, names: &[&str]| {
            run["conclusion"]
                .as_str()
                .is_some_and(|c| names.contains(&c))
        };
        let good = ["success", "neutral", "skipped"];
        let mut last = std::collections::BTreeMap::new();
        for run in &runs {
            let (name, id) = (run["name"].as_str().unwrap_or(""), run["id"].as_u64());
            let app = run["app"]["slug"].as_str().unwrap_or("");
            let entry = last.entry((app, name)).or_insert((id, run));
            if id > entry.0 {
                *entry = (id, run);
            }
        }
        Ok(last.values().all(|(_, run)| passed(run, &good))
            && JOBS.iter().all(|job| {
                last.get(&("github-actions", *job))
                    .is_some_and(|(_, run)| passed(run, &["success"]))
            }))
    }
}

/// What `gh WORDS` prints, with INPUT as its standard input.
pub fn gh(words: &[&str], input: Option<&str>) -> Res<String> {
    use std::io::Write;
    let mut gh = Command::new("timeout");
    gh.args(["60", "gh"])
        .args(words)
        .env("GH_PROMPT_DISABLED", "1");
    gh.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = gh.spawn().map_err(|e| format!("gh: {e}"))?;
    let mut pipe = child.stdin.take().expect("a pipe");
    // One that ends ahead of its input tells why by its status.
    let _ = pipe.write_all(input.unwrap_or("").as_bytes());
    drop(pipe);
    let out = child.wait_with_output().map_err(|e| format!("gh: {e}"))?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned()),
        false => Err(format!(
            "gh {}: {}",
            words[..2.min(words.len())].join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}
