//! `kit-release` takes a merge that changes `kit-store` from `main` to its release. README.md beside it has the words, the file of the publisher and
//! what each step gets.

mod commits;
mod config;
mod files;
mod issue;
mod road;
mod ship;
mod state;
mod step;

use commits::Commits;
use config::Config;
use state::{Place, Release, State};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

const USAGE: &str = "kit-release CONFIG.json WORD
  init VERSION COMMIT PROGRAMS   the release that every host has, and the directory with its programs
  pass                           what a timer calls
  status                         what is live and what is at hand
  off HOURS WHY                  ends the build or the trial at hand, and begins and ships no other one for so long
  on                             the end of that
  back WHY                       takes back the release that is on its way, or else the one that every host has";

pub fn say(text: &str) {
    println!("{text}");
}

pub fn clock() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

fn main() -> ExitCode {
    // The gates of the publisher read the modes of the kit, so these do not come from the caller. Its records lie below a directory of its login alone.
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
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
    let at = |why: String| format!("{file}: {why}");
    // The file is read once, so one call goes by one plan.
    let text = fs::read_to_string(file).map_err(|e| at(e.to_string()))?;
    let place = Place::new(&Config::state(&text).map_err(at)?);
    let config = || Config::read(&text).map_err(at);
    match rest {
        ["init", version, commit, programs] => init(&config()?, &place, version, commit, programs),
        ["pass"] => road::pass(&config()?, &place),
        ["status"] => road::status(&place),
        ["off", hours, why] => match hours.parse::<u64>() {
            Ok(hours @ 1..=168) => {
                let end = clock() + hours * 3600;
                files::write(&place.at("off"), &format!("{end} {why}\n"))
            }
            _ => Err("`off` holds for 1 to 168 hours".into()),
        },
        ["back", why] => {
            let file = place.at("back");
            if file.exists() {
                return Err("a way back is asked for already, and the next pass makes it".into());
            }
            let state = place.load()?;
            let release = match &state.now {
                Some(now) if now.stage.out() => &now.release,
                _ => &state.live,
            };
            files::write(&file, &format!("{} {why}\n", release.name()))
        }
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
    if !files::hex(commit, 40) || !commits.on_line(commit)? {
        return Err(format!("{commit} is no whole commit of `main`"));
    }
    let live = Release {
        version: version.into(),
        commit: commit.into(),
    };
    let programs = Path::new(programs);
    let inside = fs::canonicalize(programs)
        .and_then(|own| Ok(own.starts_with(fs::canonicalize(&config.state)?)));
    if inside.map_err(|e| format!("{}: {e}", programs.display()))? {
        return Err("the programs lie in the state itself".into());
    }
    let names = files::processors(programs)?;
    if names.iter().map(String::as_str).ne(config.processors()) {
        return Err(format!(
            "{} has programs for {names:?}, and the builds are for others",
            programs.display()
        ));
    }
    // A call that was cut off can have left a part of them.
    let to = place.programs(&live);
    files::clear(&to)?;
    files::make_dirs(&config.state, &to)?;
    let mut sums = BTreeMap::new();
    for processor in &names {
        let name = format!("kit-store-{processor}");
        let from = programs.join(&name);
        if fs::metadata(&from).map_or(0, |seen| seen.len()) == 0 {
            return Err(format!("{} is empty", from.display()));
        }
        let sum = files::sum(&from)?;
        files::copy_program(&from, &to.join(&name), &sum)?;
        sums.insert(processor.clone(), sum);
    }
    place.save(&State {
        repository: config.repository.clone(),
        sums: [(live.name(), sums)].into(),
        live,
        ..State::default()
    })
}
