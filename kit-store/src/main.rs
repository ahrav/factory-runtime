//! `kit-store`: brings each new release of a kit into the campaigns of a host.

mod attach;
mod channel;
mod check;
mod files;
mod host;
mod lay;
mod pass;

use channel::{Channel, Shipment};
use factory_runtime::deployment::{self, BrokenPipe, Subscription};
use factory_runtime::update::shown;
use files::{At, Res};
use host::{Config, Top};
use pass::State;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
On a campaign host:
  kit-store setup CHANNEL.json [JOIN.json ...]   lay the store, enroll the campaigns, take the newest releases
  kit-store join JOIN.json                       enroll one more campaign
  kit-store leave CAMPAIGN KIT                   give a campaign its own programs back
  kit-store remove                               give every campaign its own programs back and remove the store
  kit-store status [TOP] [--json]                what each campaign runs, and why where it is not the newest
  kit-store changed CAMPAIGN KIT DIRECTORY       copy the kit files that the campaign has changed
  kit-store revise CAMPAIGN KIT [TREE]           make them, or TREE, the campaign's own revision
  kit-store pass [TOP]                           one pass now
  kit-store run TOP CAMPAIGN KIT [--else OWN] PROGRAM [ARG ...]
At the publisher:
  kit-store key FILE                             make the private key FILE and print the public half
  kit-store ship CHANNEL.json KEY KIT CONTRACT TREE CHECK[,CHECK ...] [FROM [REVISION ...]]
                                                 sign TREE and lay it in the channel; it holds each REVISION
  kit-store fleet CHANNEL.json                   the last report of every host
The words --top DIR and --host NAME ahead of a command set another store and this host's name. The
word --no-units ahead of both lays a store that changes no unit, so its passes are yours to start.
A store stands in ~/.local/share/systemd/kit-store unless DIR says otherwise.";

fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

fn archive(top: &Top) -> Res<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let state = std::env::var_os("XDG_STATE_HOME")
        .map_or_else(|| Path::new(&home).join(".local/state"), PathBuf::from);
    Ok(state.join(top.unit()))
}

fn hostname() -> String {
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    name.trim().split('.').next().unwrap_or("host").to_owned()
}

fn status(top: &Top, json: bool) -> Res<ExitCode> {
    let state = State::of(top);
    let mut report = pass::report(top, &state)?;
    report["at"] = state.at.clone().into();
    if json {
        say(&report.to_string());
        // A program that reads the data judges the faults in it by itself.
        return Ok(ExitCode::SUCCESS);
    }
    say(&format!(
        "kit store {}: {}",
        top.path().display(),
        pass::pulse(&state.at, false)
    ));
    for line in report["lines"].as_array().into_iter().flatten() {
        say(&shown(line.as_str().unwrap_or_default()));
    }
    for (release, why) in &state.kept {
        say(&format!(
            "{}: kept: {why}",
            &release[..release.len().min(40)]
        ));
    }
    Ok(ExitCode::from(u8::from(!state.faults.is_empty())))
}

/// A directory of this process alone below the shared temporary one. A name that stands is refused.
fn work() -> Res<PathBuf> {
    let place = std::env::temp_dir().join(format!("kit-store-{}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&place)
        .at(place.display())?;
    Ok(place)
}

fn fleet(channel: &Channel) -> Res<ExitCode> {
    let scratch = work()?;
    let seen = channel.reports(&scratch);
    files::remove(&scratch)?;
    for report in seen? {
        let report = match report {
            Ok(report) => report,
            Err(why) => {
                say(&shown(&format!("a report that does not read: {why}")));
                continue;
            }
        };
        let text = |name: &str| report[name].as_str().unwrap_or("none").to_owned();
        let program = text("program").chars().take(12).collect::<String>();
        say(&shown(&format!(
            "{}: {}, program {program}",
            text("host"),
            pass::pulse(&text("at"), true)
        )));
        for line in report["lines"].as_array().into_iter().flatten() {
            say(&format!("  {}", shown(line.as_str().unwrap_or_default())));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run(args: &[&str]) -> Res<ExitCode> {
    let mut args = args;
    let mut top = None;
    let mut name = None;
    let mut units = true;
    if let ["--no-units", rest @ ..] = args {
        units = false;
        args = rest;
    }
    while let [flag @ ("--top" | "--host"), value, rest @ ..] = args {
        match *flag {
            "--top" => top = Some(PathBuf::from(value)),
            _ => name = Some((*value).to_owned()),
        }
        args = rest;
    }
    let given =
        |path: Option<PathBuf>| -> Res<Top> { Top::new(&path.map_or_else(Top::default_path, Ok)?) };
    match args {
        ["version"] => say(env!("CARGO_PKG_VERSION")),
        ["setup", channel, joins @ ..] => {
            let channel: Channel = files::read(Path::new(channel))?;
            let top = given(top)?;
            let config = Config {
                host: name.unwrap_or_else(hostname),
                channel,
                keep_hours: 7 * 24,
                keep: 2,
                most: host::MOST,
                units,
                archive: Some(archive(&top)?),
            };
            host::setup(&top, &config, joins)?;
            pass::pass(&top)?;
            return status(&top, false);
        }
        ["join", file] => {
            let top = given(top)?;
            {
                let _turn = top.turn()?;
                host::join(&top, Path::new(file))?;
            }
            pass::pass(&top)?;
            return status(&top, false);
        }
        ["leave", campaign, kit] => {
            let top = given(top)?;
            let _turn = top.turn()?;
            for line in host::leave(&top, campaign, kit)? {
                say(&line);
            }
            say(&format!(
                "{campaign} starts its own programs of {kit} again"
            ));
        }
        ["changed", campaign, kit, to] => {
            let top = given(top)?;
            let _turn = top.turn()?;
            let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
            let join = laid.join.ok_or("the join did not finish")?;
            for path in lay::changed(&top, &join, Path::new(to))? {
                say(&path);
            }
        }
        ["revise", campaign, kit, tree @ ..] if tree.len() < 2 => {
            let top = given(top)?;
            {
                let _turn = top.turn()?;
                top.sweep()?;
                let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
                let join = laid.join.ok_or("the join did not finish")?;
                say(&pass::revise(&top, &join, tree.first().map(Path::new))?);
            }
            pass::pass(&top)?;
            return status(&top, false);
        }
        ["remove"] => {
            let top = given(top)?;
            for line in host::remove(&top)? {
                say(&line);
            }
            say(&format!("{} is removed", top.path().display()));
        }
        ["pass", rest @ ..] if rest.len() < 2 => {
            pass::pass(&given(rest.first().map(PathBuf::from).or(top))?)?;
        }
        ["status", rest @ ..] => {
            let json = rest.contains(&"--json");
            let path = rest.iter().find(|word| **word != "--json");
            return status(&given(path.map(PathBuf::from).or(top))?, json);
        }
        ["records", at] => say(&pass::records(&given(Some(PathBuf::from(at)))?)?),
        ["back", at] => say(&pass::back(&given(Some(PathBuf::from(at)))?)?),
        ["check", at, instruction, evidence] => check::check(
            &given(Some(PathBuf::from(at)))?,
            Path::new(instruction),
            Path::new(evidence),
        )?,
        ["self-test", dir, other @ ..] if other.len() < 2 => {
            check::self_test(Path::new(dir), other.first().map(Path::new))?
        }
        ["key", file] => say(&channel::make_key(Path::new(file))?),
        ["ship", channel, key, kit, contract, tree, checks, from @ ..] => {
            let channel: Channel = files::read(Path::new(channel))?;
            channel.check()?;
            let scratch = work()?;
            let wanted = Shipment {
                kit,
                contract,
                checks: checks
                    .split(',')
                    .map(str::to_owned)
                    .collect::<BTreeSet<_>>(),
                tree: Path::new(tree),
                from: from.first().copied().unwrap_or(""),
                holds: from.iter().skip(1).map(|d| (*d).to_owned()).collect(),
            };
            let shipped = channel.ship(Path::new(key), wanted, &scratch);
            files::remove(&scratch)?;
            let (release, new) = shipped?;
            let word = if new { "shipped" } else { "already the newest" };
            say(&format!(
                "{kit} release {} {word}: {}",
                release.generation, release.digest
            ));
        }
        ["fleet", channel] => return fleet(&files::read(Path::new(channel))?),
        ["help" | "--help" | "-h"] => say(USAGE),
        _ => return usage(),
    }
    let _ = io::stdout().flush();
    Ok(ExitCode::SUCCESS)
}

/// Becomes a program of the release. The words for that program pass as they are, in any encoding.
fn start(words: &[OsString]) -> Res<ExitCode> {
    let (words, pipe) = match words.split_first() {
        Some((first, rest)) if first == "--ignore-pipe" => (rest, BrokenPipe::IsAnError),
        _ => (words, BrokenPipe::Ends),
    };
    let text = |at: usize| words.get(at).and_then(|w| w.to_str());
    let (Some(top), Some(campaign), Some(kit)) = (words.first(), text(1), text(2)) else {
        return usage();
    };
    let (own, at) = match text(3) {
        Some("--else") => (words.get(4).map(Path::new), 5),
        _ => (None, 3),
    };
    let Some(program) = text(at) else {
        return usage();
    };
    let key = Subscription {
        campaign: campaign.to_owned(),
        kit: kit.to_owned(),
    };
    let store = Path::new(top)
        .join("store")
        .join(format!("{campaign}.{kit}"));
    let args = &words[at + 1..];
    let mut why = deployment::start(&store, &key, own, program, args, pipe);
    if let Some(back) = own.and_then(attach::given_back) {
        why = deployment::start(&store, &key, Some(&back), program, args, pipe);
    }
    let _ = writeln!(io::stderr(), "{}", shown(&format!("kit-store: {why}")));
    Ok(ExitCode::from(127))
}

fn usage() -> Res<ExitCode> {
    let _ = writeln!(io::stderr(), "{USAGE}");
    Ok(ExitCode::from(2))
}

fn main() -> ExitCode {
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some((first, rest)) = words.split_first() {
        if first == "run" {
            return start(rest).unwrap_or(ExitCode::FAILURE);
        }
    }
    let words: Res<Vec<&str>> = words
        .iter()
        .map(|w| {
            w.to_str()
                .ok_or_else(|| "an argument is not UTF-8".to_owned())
        })
        .collect();
    words.and_then(|w| run(&w)).unwrap_or_else(|why| {
        let _ = writeln!(io::stderr(), "{}", shown(&format!("kit-store: {why}")));
        ExitCode::FAILURE
    })
}
