//! `setup` installs the store's systemd user units. At the end of each successful pass, the running program updates
//! units that `as_laid` recognizes.

use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::host::{systemctl, unit_directory, Top};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PLACES: &str = "/usr/local/bin:/usr/bin:/bin";
const SEARCH: &str = "Environment=PATH=";
/// `as_laid` compares the digest after `SUM` on line 2 with the SHA-256 digest of the remaining bytes.
const SUM: &str = "# SHA-256 of the lines below: ";

fn mark(top: &Top) -> String {
    format!("# Laid by the kit store at {}.\n", top.path().display())
}

fn search_path() -> String {
    let found = std::env::var_os("PATH")
        .and_then(|all| std::env::split_paths(&all).find(|dir| dir.join("aws").is_file()));
    let dir = found.map(|dir| dir.to_string_lossy().into_owned());
    match dir.filter(|dir| !PLACES.split(':').any(|place| place == dir)) {
        Some(dir) if !dir.contains([' ', '%', '"']) => format!("{PLACES}:{dir}"),
        _ => PLACES.to_owned(),
    }
}

fn path_in(service: &str) -> &str {
    let found = service.lines().find_map(|line| line.strip_prefix(SEARCH));
    found.unwrap_or(PLACES)
}

fn sum(body: &str) -> Res<String> {
    sha256(body.as_bytes()).map(|(_, sum)| sum).at("unit")
}

/// With `renews` false, `texts` generates the mark-and-body layout for exact comparison by `as_laid`. With `renews`
/// true, each unit carries a body digest, and the service runs `undo` through `ExecStopPost` with a 600-second stop
/// timeout.
fn texts(top: &Top, path: &str, renews: bool) -> Res<Vec<(String, String)>> {
    let (name, at) = (top.unit(), top.path().display().to_string());
    let undo = match renews {
        true => format!("ExecStopPost=-{at}/program undo {at}\nTimeoutStopSec=600\n"),
        false => String::new(),
    };
    let service = format!(
        "[Unit]\nDescription=kit store: take the newest releases\n\
         OnFailure={name}-back.service\n[Service]\nType=oneshot\nTimeoutStartSec=1200\n\
         OOMPolicy=continue\nNice=5\n{SEARCH}{path}\n\
         ExecStart={at}/program pass {at}\n{undo}"
    );
    let back = format!(
        "[Unit]\nDescription=kit store: return to its previous program\n\
         ConditionPathExists={at}/previous\n[Service]\nType=oneshot\n\
         ExecStart={at}/previous back {at}\n"
    );
    let timer = "[Unit]\nDescription=kit store: a pass each minute\n[Timer]\nOnActiveSec=1\n\
                 OnBootSec=30\nOnUnitInactiveSec=60\nAccuracySec=1s\nRandomizedDelaySec=5\n\
                 [Install]\nWantedBy=timers.target\n";
    let bodies = [
        (".service", service),
        ("-back.service", back),
        (".timer", timer.to_owned()),
    ];
    let text = |(kind, body): (&str, String)| {
        let sum = match renews {
            true => format!("{SUM}{}\n", sum(&body)?),
            false => String::new(),
        };
        Ok((format!("{name}{kind}"), mark(top) + &sum + &body))
    };
    bodies.into_iter().map(text).collect()
}

fn as_laid(top: &Top, text: &str) -> bool {
    let Some(rest) = text.strip_prefix(&mark(top)) else {
        return false;
    };
    match rest
        .strip_prefix(SUM)
        .and_then(|rest| rest.split_once('\n'))
    {
        Some((named, body)) => sum(body).is_ok_and(|sum| sum == named),
        None => {
            let earlier = texts(top, path_in(text), false).unwrap_or_default();
            earlier.iter().any(|(_, earlier)| earlier == text)
        }
    }
}

/// For the `own-units` probe, exit status 0 identifies a program that calls `renew`; status 2 identifies an
/// unrecognized command.
pub fn renews(program: &Path) -> bool {
    let mut asked = Command::new(program);
    let asked = asked.arg("own-units").stdin(Stdio::null()).output();
    asked.is_ok_and(|out| out.status.success())
}

pub fn names(top: &Top) -> Vec<String> {
    let kinds = [".service", "-back.service", ".timer"];
    kinds.map(|kind| top.unit() + kind).to_vec()
}

/// `standing` groups existing unit names from `names(top)`: the first vector lists files beginning with `mark(top)`, and the second lists the rest.
pub fn standing(top: &Top) -> Res<(Vec<String>, Vec<String>)> {
    let (dir, mark) = (unit_directory()?, mark(top));
    let (mut own, mut strange) = (Vec::new(), Vec::new());
    for name in names(top) {
        let file = dir.join(&name);
        match fs::read(&file) {
            Err(why) if why.kind() == ErrorKind::NotFound => {
                strange.extend(file.is_symlink().then_some(name));
            }
            Ok(text) if text.starts_with(mark.as_bytes()) => own.push(name),
            Ok(_) => strange.push(name),
            Err(why) => return Err(format!("{name}: {why}")),
        }
    }
    Ok((own, strange))
}

pub fn turn() -> Res<fs::File> {
    let dir = unit_directory()?;
    files::directory(&dir)?;
    let turn = fs::File::open(&dir).at(dir.display())?;
    turn.lock().at(dir.display())?;
    Ok(turn)
}

pub fn lay(top: &Top, program: &Path) -> Res<()> {
    let dir = unit_directory()?;
    files::directory(&dir)?;
    for (name, text) in texts(top, &search_path(), renews(program))? {
        files::write(&dir.join(name), text.as_bytes(), 0o644)?;
    }
    systemctl(&["daemon-reload"]).map(|_| ())
}

pub fn renew(top: &Top, renews: bool) -> Res<()> {
    let dir = unit_directory()?;
    let stands = |name: &str| fs::read_to_string(dir.join(name)).ok();
    let service = stands(&format!("{}.service", top.unit())).unwrap_or_default();
    let mut stale = texts(top, path_in(&service), renews)?;
    stale.retain(|(name, text)| {
        stands(name).is_some_and(|stands| stands != *text && as_laid(top, &stands))
    });
    let open = reload_at(top);
    if stale.is_empty() && !open.exists() {
        return Ok(());
    }
    files::write(&open, b"", 0o600)?;
    for (name, text) in stale {
        files::write(&dir.join(name), text.as_bytes(), 0o644)?;
    }
    systemctl(&["daemon-reload"])?;
    files::remove(&open)
}

fn reload_at(top: &Top) -> PathBuf {
    top.at("joins").join("reload")
}

pub fn left(top: &Top) -> Vec<String> {
    let Ok(dir) = unit_directory() else {
        return Vec::new();
    };
    let laid = |name: &String| {
        let seen = fs::read_to_string(dir.join(name));
        seen.is_ok_and(|text| as_laid(top, &text))
    };
    let names = names(top).into_iter().filter(|name| !laid(name));
    names
        .map(|name| {
            format!(
                "{name} was changed by hand, so an update of the store leaves it; `setup` lays it anew"
            )
        })
        .collect()
}
