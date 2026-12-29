//! `ship --urgent` requires both a line in the file beside the key and a signed channel object before shipping.

use crate::channel::{Channel, Release, When};
use crate::files::{self, At, Res};
use crate::text::rfc3339;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

pub const RECENT: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Deserialize, Serialize)]
struct Entry {
    at: String,
    login: String,
    host: String,
    source: String,
    kit: String,
    release: u64,
    digest: String,
    why: String,
    /// The object of the channel with the results of the two roles. An earlier build asks for none.
    #[serde(default)]
    check: String,
}

pub fn stamp(at: &str) -> String {
    at.replace(':', "")
}

impl Entry {
    fn name(&self) -> String {
        format!("{}-{}-{}.json", stamp(&self.at), self.kit, self.release)
    }
}

fn file_at(key: &Path) -> PathBuf {
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    key.with_file_name(format!("{name}.urgent.jsonl"))
}

fn login() -> Res<String> {
    let ask = |word| Command::new("id").arg(word).output().at("id");
    let mut out = ask("-un")?;
    if !out.status.success() {
        out = ask("-u")?;
    }
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    match name.is_empty() {
        true => Err("id: it names no login".into()),
        false => Ok(name),
    }
}

fn append(path: &Path, entry: &Entry) -> Res<()> {
    let mut file = File::options()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
        .at(path.display())?;
    let mut line = serde_json::to_string(entry).at("entry")? + "\n";
    // If the last write was cut short, the new entry still starts on its own line.
    if file.metadata().at(path.display())?.len() > 0 {
        let mut last = [0];
        file.seek(SeekFrom::End(-1)).at(path.display())?;
        file.read_exact(&mut last).at(path.display())?;
        if last != *b"\n" {
            line.insert(0, '\n');
        }
    }
    file.write_all(line.as_bytes()).at(path.display())?;
    file.sync_all().at(path.display())?;
    let dir = files::directory_of(path);
    let synced = File::open(dir).and_then(|dir| dir.sync_all());
    synced.at(dir.display())
}

pub fn log(
    channel: &Channel,
    key: &Path,
    release: &Release,
    (why, check): (&str, &str),
    scratch: &Path,
) -> Res<()> {
    let write = || {
        let entry = Entry {
            at: rfc3339(SystemTime::now()),
            login: login()?,
            host: crate::hostname(),
            source: channel.source.clone(),
            kit: release.kit.clone(),
            release: release.generation,
            digest: release.digest.clone(),
            why: why.to_owned(),
            check: check.to_owned(),
        };
        let sealed = scratch.join("urgent");
        channel.seal(key, &entry, &sealed)?;
        append(&file_at(key), &entry)?;
        let object = format!("urgent/{}", entry.name());
        match channel.put(&sealed, &object, When::Absent)? {
            true => Ok(()),
            false => Err(format!("{object}: it stands already")),
        }
    };
    write().map_err(|why: String| {
        let kit = &release.kit;
        format!("{kit}: the urgent release cannot be logged, so nothing is shipped: {why}")
    })
}

pub fn recent(channels: &[Channel], scratch: &Path) -> Vec<String> {
    let after = stamp(&rfc3339(SystemTime::now() - RECENT));
    let mut said = Vec::new();
    for channel in channels {
        let source = &channel.source;
        let names = match channel.names("urgent", &after) {
            Ok(names) => names,
            Err(why) => {
                said.push(format!("{source}: the log of urgent releases: {why}"));
                continue;
            }
        };
        for name in names {
            let object = format!("urgent/{name}");
            let entry = channel.signed::<Entry>(&object, "it", scratch);
            said.push(match entry {
                // A channel writer can copy a signed entry to another name or another channel.
                Ok(Some((entry, _))) if entry.name() == name && entry.source == *source => {
                    let check = match &*entry.check {
                        "" => "with no check".to_owned(),
                        check => format!("behind {check}"),
                    };
                    format!(
                        "{source}: urgent at {} by {} on {}: {} release {}, {}, {check}: {}",
                        entry.at,
                        entry.login,
                        entry.host,
                        entry.kit,
                        entry.release,
                        entry.digest,
                        entry.why
                    )
                }
                Ok(Some(_)) => format!("{source}: {object}: it is the copy of another entry"),
                Ok(None) => format!("{source}: {object}: it is gone"),
                Err(why) => format!("{source}: {object}: {why}"),
            });
        }
    }
    if !said.is_empty() {
        said.push(
            "Each entry was written ahead of its release. A call that ended between the two left an entry without a \
             release."
                .into(),
        );
    }
    said
}
