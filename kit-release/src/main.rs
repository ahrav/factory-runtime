//! `kit-release` takes a merge that changes `kit-store` from `main` to its release. README.md beside it has the words, the file of the publisher and
//! what each step gets.

mod commits;
mod config;
mod issue;
mod road;
mod state;
mod step;

use config::Config;
use state::{Place, Release, State};
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

const USAGE: &str = "kit-release CONFIG.json WORD
  init VERSION COMMIT PROGRAMS   the release that every host has, and the directory with its programs
  pass                           what a timer calls
  status                         what is live and what is at hand
  off WHY                        ends the build or the trial at hand, and begins no other one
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
        ["off", why] => turn_off(&place, why),
        ["on"] => match fs::remove_file(place.at("off")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("off: {e}")),
            _ => Ok(()),
        },
        _ => Err(USAGE.into()),
    }
}

fn turn_off(place: &Place, why: &str) -> Res<()> {
    let (file, next) = (place.at("off"), place.at("off.new"));
    let write = fs::write(&next, format!("{why}\n")).and_then(|()| fs::rename(&next, &file));
    write.map_err(|e| format!("{}: {e}", file.display()))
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
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{commit} is no whole commit"));
    }
    let live = place.at("live");
    fs::create_dir_all(&live).map_err(|e| format!("{}: {e}", live.display()))?;
    for processor in config.builds.iter().map(|b| &b.processor) {
        let name = format!("kit-store-{processor}");
        let from = Path::new(programs).join(&name);
        fs::copy(&from, live.join(&name)).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    let live = Release {
        version: version.into(),
        commit: commit.into(),
    };
    place.save(&State {
        live,
        ..State::default()
    })
}
