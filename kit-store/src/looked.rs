//! The check by two roles, ahead of an act of the publisher that no later call takes back. The call prints the text of its act and ends.
//! Two sessions look at that text, and each writes its result into a file. The same call with both files goes through while each channel
//! still reads as the text says. `docs/decisions/493-the-two-role-check.md` has the rule.

use crate::channel::{Channel, When, MAX_ENVELOPE};
use crate::durable::sha256;
use crate::files::{At, Res};
use crate::text::{rfc3339, shown};
use crate::urgent::{stamp, RECENT};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::SystemTime;

/// The harness gives each session of an agent its own.
const SESSION: &str = "PI_SESSION_ID";
/// The most bytes that one result takes in the object of the channel, where it is JSON inside a JSON string. Two of them fit one object.
const RESULT: usize = 24 * 1024;
/// The first line of a text that a role looks at.
const ASKED: &str = "asked by the session ";
/// The place of the results in the channel.
pub const PLACE: &str = "checks";
static TEXT: OnceLock<String> = OnceLock::new();

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    /// Verifies the proof.
    Proof,
    /// Tries to break the change.
    Break,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Proof => "proof",
            Role::Break => "break",
        }
    }
}

/// What one role found.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Look {
    /// The text that the call printed, without its first line.
    act: String,
    /// The session that made that call.
    asked: String,
    role: Role,
    passed: bool,
    session: String,
    at: String,
    /// What the session ran and what that printed.
    output: String,
}

/// Both results on one act, as the caller gave them.
#[derive(Debug)]
pub struct Passed([Look; 2]);

#[derive(Deserialize, Serialize)]
struct Entry {
    at: String,
    source: String,
    looks: [Look; 2],
}

fn session() -> Option<String> {
    let session = std::env::var(SESSION).ok()?;
    let session = shown(session.trim());
    (!session.is_empty()).then_some(session)
}

/// The text at PATH, a pipe among them, which has no more than MOST bytes.
fn text(path: &Path, most: u64) -> Res<String> {
    let mut bytes = Vec::new();
    let mut file = File::open(path).at(path.display())?.take(most + 1);
    file.read_to_end(&mut bytes).at(path.display())?;
    if bytes.len() as u64 > most {
        return Err(format!("{}: it has more than {most} bytes", path.display()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The result of this session on the text at ACT. OUTPUT has what it ran and what that printed.
pub fn result(act: &Path, role: &str, passed: bool, output: &Path) -> Res<String> {
    let role = match role {
        "proof" => Role::Proof,
        "break" => Role::Break,
        other => return Err(format!("{other}: a role is `proof` or `break`")),
    };
    let session = session()
        .ok_or_else(|| format!("{SESSION} is unset, so nothing says which session looked"))?;
    let all = text(act, MAX_ENVELOPE)?;
    // A program around the call can have printed lines of its own ahead of the text.
    let start = match all.starts_with(ASKED) {
        true => Some(0),
        false => all.find(&format!("\n{ASKED}")).map(|at| at + 1),
    };
    let (asked, own) = start
        .and_then(|at| all[at + ASKED.len()..].split_once('\n'))
        .ok_or_else(|| {
            format!(
                "{}: it is no text that a call printed for the check",
                act.display()
            )
        })?;
    if asked.eq_ignore_ascii_case(&session) {
        return Err("this session asked for the check. Another one looks".into());
    }
    let look = Look {
        act: own.to_owned(),
        asked: asked.to_owned(),
        role,
        passed,
        session,
        at: rfc3339(SystemTime::now()),
        output: text(output, MAX_ENVELOPE)?,
    };
    if look.output.trim().is_empty() {
        return Err(format!("{}: it is empty", output.display()));
    }
    let look = serde_json::to_string(&look).at("the result")?;
    let bytes = serde_json::json!(look).to_string().len();
    if bytes > RESULT {
        return Err(format!(
            "the result would take {bytes} bytes in the channel, and {RESULT} is the most. Give the part of {} that decides",
            output.display()
        ));
    }
    Ok(look)
}

impl Passed {
    /// The two results in FILES, once both passed one act and come from two sessions of which neither asked for the check nor makes this call.
    pub fn read(files: [&str; 2]) -> Res<Passed> {
        let read = |file: &str| -> Res<Look> {
            serde_json::from_str(&text(Path::new(file), MAX_ENVELOPE)?)
                .map_err(|why| format!("{file}: it is no result of `looked`: {why}"))
        };
        let looks = [read(files[0])?, read(files[1])?];
        if let Some(look) = looks.iter().find(|look| !look.passed) {
            return Err(format!(
                "`{}` did not pass it, in the session {} at {}. Correct what it found, and name this result in the reason of the next call",
                look.role.name(),
                shown(&look.session),
                shown(&look.at)
            ));
        }
        let [one, two] = &looks;
        if one.act != two.act {
            return Err("the two results are on two acts".into());
        }
        if one.role == two.role {
            return Err(format!("both results are of `{}`", one.role.name()));
        }
        // The harness writes a name in small letters, and another spelling is no other session.
        if one.session.eq_ignore_ascii_case(&two.session) {
            return Err("one session gave both results".into());
        }
        if one.output == two.output {
            return Err("both roles handed in one output. Each runs its own work".into());
        }
        let own = session().ok_or_else(|| {
            format!(
                "this call goes by two results, and {SESSION} does not say which session makes it"
            )
        })?;
        for look in &looks {
            let is = |other: &String| look.session.eq_ignore_ascii_case(other);
            if is(&one.asked) || is(&two.asked) || is(&own) {
                return Err(format!(
                    "the session {} asked for the check or makes this call, and it gave a result too",
                    shown(&look.session)
                ));
            }
        }
        Ok(Passed(looks))
    }

    /// Refuses an act that is not the one of the results: WHAT is what the call does, and LINE how a channel reads now.
    pub fn covers(&self, what: &str, line: &str) -> Res<()> {
        let channels = self.0[0].act.strip_prefix(what);
        if channels.is_some_and(|all| all.lines().any(|own| own == line)) {
            return Ok(());
        }
        Err(match channels {
            None => "the two results are on another act. This call without them prints its own".into(),
            Some(_) => format!(
                "the two results are on an earlier state of the channel. It now reads: {line}. This call without them prints the text for a new \
                 check"
            ),
        })
    }

    /// Lays both results in CHANNEL under the signature of KEY, and gives the name of that object.
    pub fn lay(&self, channel: &Channel, key: &Path, scratch: &Path) -> Res<String> {
        let entry = Entry {
            at: rfc3339(SystemTime::now()),
            source: channel.source.clone(),
            looks: self.0.clone(),
        };
        let name = entry.name()?;
        if Channel::sealed_length(&entry)? > MAX_ENVELOPE {
            return Err(
                "the two results are too long for the channel, so nothing is changed".into(),
            );
        }
        let file = scratch.join("looked");
        channel.seal(key, &entry, &file)?;
        match channel.put(&file, &name, When::Absent)? {
            true => Ok(name),
            false => Err(format!("{name}: it stands already. Run this call again")),
        }
    }
}

impl Entry {
    fn name(&self) -> Res<String> {
        let (_, sum) = sha256(self.looks[0].act.as_bytes()).at("the check")?;
        Ok(format!("{PLACE}/{}-{}.json", stamp(&self.at), &sum[..12]))
    }
}

/// The text of the act for which this call takes the check. The program prints it once the turn of the key has ended, since the reader of its
/// output can be slow and a `stop` takes that turn.
pub fn asked() -> Option<&'static str> {
    TEXT.get().map(String::as_str)
}

/// Lets an act begin that two roles passed. WHAT says what the call does, in whole lines, and each of LINES how one channel reads.
/// Without the results the text of the act goes to `asked`.
pub fn takes(passed: Option<&Passed>, what: &str, lines: &[String]) -> Res<()> {
    if let Some(passed) = passed {
        return lines.iter().try_for_each(|line| passed.covers(what, line));
    }
    let session = session().ok_or_else(|| {
        format!(
            "this call takes the check by two roles, and {SESSION} does not say which session asks"
        )
    })?;
    let _ = TEXT.set(format!("{ASKED}{session}\n{what}{}", lines.join("\n")));
    Err(
        "nothing is changed. This call takes the check by two roles, and standard output has its text. Two sessions that had no part in it \
         look, apart from each other. One runs `kit-store looked TEXT proof passed OUTPUT > RESULT`, and one the same with `break`. Then make \
         this call again with --looked RESULT --looked RESULT"
            .into(),
    )
}

/// The lines NOW of an act, each of which begins with one of MARKS and names who goes without it. Where both roles passed each of these and more, the ones that they
/// passed stand: whoever is no longer without it voids no look. One line that they did not read does.
pub fn still(passed: Option<&Passed>, marks: &[&str], now: Vec<String>) -> String {
    let all = passed
        .into_iter()
        .flat_map(|passed| passed.0[0].act.lines());
    let was = all.filter(|line| marks.iter().any(|mark| line.starts_with(mark)));
    let was: Vec<_> = was.map(str::to_owned).collect();
    let all = match now.iter().all(|line| was.contains(line)) {
        true => was,
        false => now,
    };
    all.iter().map(|line| format!("{line}\n")).collect()
}

/// The line that begins with MARK in the text that both roles passed.
pub fn line<'a>(passed: Option<&'a Passed>, mark: &str) -> Option<&'a str> {
    let mut all = passed?.0[0].act.lines();
    all.find(|line| line.starts_with(mark))
}

/// The last text of the last 30 days in CHANNEL that both roles passed and that begins with WHAT, but for one that begins with BUT.
pub fn last(channel: &Channel, what: &str, but: &str, scratch: &Path) -> Option<String> {
    let after = stamp(&rfc3339(SystemTime::now() - RECENT));
    let names = channel.names(PLACE, &after).ok()?;
    names.iter().rev().find_map(|name| {
        let entry = channel.signed::<Entry>(&format!("{PLACE}/{name}"), "it", scratch);
        let (entry, _) = entry.ok()??;
        let act = &entry.looks[0].act;
        let own = entry.source == channel.source && act.starts_with(what) && !act.starts_with(but);
        own.then(|| act.clone())
    })
}

/// The results of the last 30 days in each channel.
pub fn recent(channels: &[Channel], scratch: &Path) -> Vec<String> {
    let after = stamp(&rfc3339(SystemTime::now() - RECENT));
    let mut said = Vec::new();
    for channel in channels {
        let source = &channel.source;
        let names = match channel.names(PLACE, &after) {
            Ok(names) => names,
            Err(why) => {
                said.push(format!("{source}: the checks by two roles: {why}"));
                continue;
            }
        };
        for name in names {
            let name = format!("{PLACE}/{name}");
            let entry = channel.signed::<Entry>(&name, "it", scratch);
            said.push(match entry {
                Ok(Some((entry, _)))
                    if entry.source == *source && entry.name().as_ref() == Ok(&name) =>
                {
                    let own = |look: &Look| {
                        let sum = sha256(look.output.as_bytes()).map_or("unknown".into(), |s| s.1);
                        let (role, session) = (look.role.name(), &look.session);
                        format!("`{role}` by {session} at {}, output {sum}", look.at)
                    };
                    let [one, two] = &entry.looks;
                    let act: Vec<_> = one.act.lines().collect();
                    let act = act.join("; ");
                    format!("{source}: {name}: {act}; {}; {}", own(one), own(two))
                }
                Ok(Some(_)) => format!("{source}: {name}: it is the copy of another entry"),
                Ok(None) => format!("{source}: {name}: it is gone"),
                Err(why) => format!("{source}: {name}: {why}"),
            });
        }
    }
    said
}
