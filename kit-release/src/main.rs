//! `kit-release` takes a merge that changes `kit-store` from `main` to its release. README.md beside it has the words, the file of the publisher and
//! what each step gets.

mod commits;
mod config;
mod files;
mod issue;
mod road;
mod state;
mod step;

use commits::Commits;
use config::Config;
use state::{Place, Release, State};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

const USAGE: &str = "kit-release CONFIG.json WORD
  init VERSION COMMIT PROGRAMS   the release that every host has, and the directory with its programs
  pass                           what a timer calls
  status                         what is live and what is at hand
  off HOURS WHY                  ends the build or the trial at hand, and begins no other one for so long
  on                             the end of that";

pub fn say(text: &str) {
    println!("{text}");
}

pub fn clock() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("kit-release: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Res<()> {
    let [file, rest @ ..] = words else {
        return Err(USAGE.into());
    };
    let config = Config::read(Path::new(file))?;
    let place = Place::new(&config.state);
    match rest {
        ["init", version, commit, programs] => init(&config, &place, version, commit, programs),
        ["pass"] => road::pass(&config, &place),
        ["status"] => road::status(&place),
        ["off", hours, why] => match hours.parse::<u64>() {
            Ok(hours @ 1..=168) => {
                let end = clock() + hours * 3600;
                files::write(&place.at("off"), &format!("{end} {why}\n"))
            }
            _ => Err("`off` holds for 1 to 168 hours".into()),
        },
        ["on"] => files::clear(&place.at("off")),
        _ => Err(USAGE.into()),
    }
}

fn init(config: &Config, place: &Place, version: &str, commit: &str, programs: &str) -> Res<()> {
    let Some(_turn) = place.turn()? else {
        return Err("a pass is at work".into());
    };
    if place.at("state.json").exists() {
        return Err("the state stands already".into());
    }
    let numbers: Vec<_> = version.split('.').map(str::parse::<u64>).collect();
    if numbers.len() != 3 || numbers.iter().any(Result::is_err) {
        return Err(format!("{version} is no version"));
    }
    let commits = Commits::new(config, place);
    commits.fetch()?;
    if !files::hex(commit, 40) || !commits.in_history(commit)? {
        return Err(format!("{commit} is no whole commit of `main`"));
    }
    let live = Release {
        version: version.into(),
        commit: commit.into(),
    };
    let names = fs::read_dir(programs).map_err(|e| format!("{programs}: {e}"))?;
    let names = names.flatten().map(|entry| entry.file_name());
    let names =
        names.filter_map(|name| Some(name.to_str()?.strip_prefix("kit-store-")?.to_owned()));
    let names: BTreeSet<_> = names.filter(|name| !name.contains('.')).collect();
    if names.iter().map(String::as_str).ne(config.processors()) {
        return Err(format!(
            "{programs} has programs for {names:?}, and the builds are for others"
        ));
    }
    for processor in &names {
        let name = format!("kit-store-{processor}");
        let from = Path::new(programs).join(&name);
        if fs::metadata(&from).map_or(0, |seen| seen.len()) == 0 {
            return Err(format!("{} is empty", from.display()));
        }
        let to = place.programs(&live).join(&name);
        files::copy_program(&from, &to, &files::sum(&from)?)?;
    }
    place.save(&State {
        live,
        ..State::default()
    })
}
