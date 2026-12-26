//! The module produces one patch per release comparison.

use crate::files::{At, Res};
use crate::host::{Join, Top};
use crate::lay::{self, Entry, Open, Shown, META};
use crate::pass::{named, STEP};
use crate::text::rfc3339;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

pub struct Side<'a> {
    pub generation: u64,
    pub digest: &'a str,
    pub tree: &'a Path,
}

impl Side<'_> {
    fn name(&self) -> String {
        let short = &self.digest[..self.digest.len().min(12)];
        format!("{} ({short})", named(self.generation))
    }
}

fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

fn hunks(path: &str, was: Option<&Path>, now: Option<&Path>) -> Res<Vec<u8>> {
    let end = if path.contains(' ') { "\t" } else { "" };
    let side = |word: &str, tree: Option<&Path>| match tree {
        Some(tree) => (format!("{word}/{path}{end}"), tree.join(path)),
        None => ("/dev/null".to_owned(), "/dev/null".into()),
    };
    let ((old, was), (new, now)) = (side("old", was), side("new", now));
    let out = Command::new("diff")
        .env("LC_ALL", "C")
        .args(["-u", "-a", "--label", &old, "--label", &new])
        .args([was, now])
        .stdin(Stdio::null())
        .output()
        .at("diff")?;
    match out.status.code() {
        Some(0 | 1) => Ok(out.stdout),
        _ => {
            let said = String::from_utf8_lossy(&out.stderr);
            Err(format!("diff ended with {}: {}", out.status, said.trim()))
        }
    }
}

/// `write` compares `from` with `to`, writes one patch in `join.diff`, and returns the patch path.
pub fn write(top: &Top, join: &Join, from: &Side, to: &Side) -> Res<String> {
    let (Some(dir), Some(place)) = (&join.tree, &join.diff) else {
        return Err("the join names no `tree` with a `diff`".into());
    };
    let was = lay::whole(from.tree)?;
    let now = lay::whole(to.tree)?;
    let held = lay::record(top, join)?.unwrap_or_default();
    let open = Open::of(join, &held);
    let (mut head, mut unlaid, mut body) = (Vec::new(), Vec::new(), Vec::new());
    let mut count = 0;
    let paths: BTreeSet<_> = was.keys().chain(now.keys()).collect();
    for path in paths {
        let (old, new) = (was.get(path), now.get(path));
        if old == new {
            continue;
        }
        let laid = !path.starts_with(META);
        match lay::shown(&open, dir, path, old.is_some()) {
            Shown::Name if laid => {
                head.push(format!("{path}: closed by the campaign, so no text of it"));
                continue;
            }
            Shown::Count if laid => {
                count += 1;
                continue;
            }
            _ => {}
        }
        if !laid {
            unlaid.push(path.as_str());
        }
        let old_tree = old.map(|_| from.tree);
        let new_tree = new.map(|_| to.tree);
        let bytes = |tree: Option<&Path>| match tree {
            Some(tree) => fs::read(tree.join(path)).at(path),
            None => Ok(Vec::new()),
        };
        let texts = [bytes(old_tree)?, bytes(new_tree)?];
        if !texts.iter().all(|bytes| is_text(bytes)) {
            let sum = |entry: Option<&Entry>| entry.map_or("none", |entry| &entry.0).to_owned();
            head.push(format!("{path}: from {} to {}", sum(old), sum(new)));
            continue;
        }
        let program = |entry: Option<&Entry>| entry.is_some_and(|entry| entry.1);
        match (program(old), program(new)) {
            (false, true) => head.push(format!("{path}: a program from this release on")),
            (true, false) if new.is_some() => head.push(format!("{path}: no program any more")),
            _ => {}
        }
        if texts.iter().all(Vec::is_empty) {
            let word = if new.is_some() { "new" } else { "removed" };
            head.push(format!("{path}: {word}, an empty file"));
            continue;
        }
        body.extend(hunks(path, old_tree, new_tree)?);
    }
    if !unlaid.is_empty() {
        head.push(format!("the store alone keeps {}", unlaid.join(", ")));
    }
    if count > 0 {
        head.push(format!(
            "{count} more stand in the campaign, off its release or off its list of open files"
        ));
    }
    let mut text = format!(
        "# {} of {}: from {} to {}, written {}\n",
        join.kit,
        join.campaign,
        from.name(),
        to.name(),
        rfc3339(SystemTime::now())
    );
    for line in head {
        text += &format!("# {line}\n");
    }
    let mut text = text.into_bytes();
    text.extend(body);
    let mut file = format!(
        "{}.{}.release-{}",
        join.campaign,
        join.kit,
        to.generation / STEP
    );
    if !to.generation.is_multiple_of(STEP) {
        file += &format!("-revision-{}", to.generation % STEP);
    }
    file += ".patch";
    let made = top.scratch().join("patch");
    fs::write(&made, text).at(made.display())?;
    lay::hand(&made, place, &file)?;
    Ok(place.join(file).display().to_string())
}
