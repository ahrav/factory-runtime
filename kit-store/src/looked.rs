//! The check by two roles. A call that takes it names its act in one text, opens the check with that text, and goes through once two other
//! sessions have passed it. All of it stands in one file beside the key that only grows. `docs/decisions/493-the-two-role-check.md` has the rule.

use crate::channel::turn;
use crate::durable::sha256;
use crate::files::{At, Res};
use crate::text::{parse_rfc3339, rfc3339};
use crate::urgent;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A pass counts for this long. What it was about can have changed behind that.
const LASTS: Duration = Duration::from_secs(24 * 3600);
/// The most bytes of the output that a role hands in.
const OUTPUT: u64 = 64 * 1024;
/// The harness gives each session of an agent its own.
const SESSION: &str = "PI_SESSION_ID";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Verifies the proof.
    Proof,
    /// Tries to break the change.
    Break,
}

impl Role {
    pub fn named(name: &str) -> Res<Role> {
        let role = serde_json::from_value(name.into());
        role.map_err(|_| format!("{name}: a role is `proof` or `break`"))
    }

    fn name(self) -> &'static str {
        match self {
            Role::Proof => "proof",
            Role::Break => "break",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Word {
    /// The first call opened the check. TEXT is the act.
    Asked {
        text: String,
    },
    Looked(Looked),
    /// Both had passed it, and a call began the act.
    Began,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Looked {
    role: Role,
    passed: bool,
    /// The SHA-256 of `shown`, which this program computed.
    output: String,
    /// What the role ran and what that printed.
    shown: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Entry {
    at: String,
    /// The SHA-256 of the text of the act.
    act: String,
    session: String,
    word: Word,
}

fn file_at(key: &Path) -> PathBuf {
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    key.with_file_name(format!("{name}.checks.jsonl"))
}

fn sum(text: &str) -> Res<String> {
    sha256(text.as_bytes()).map(|(_, sum)| sum).at("the check")
}

fn session() -> Option<String> {
    let session = std::env::var(SESSION).ok()?;
    let session = session.trim();
    (!session.is_empty()).then(|| session.to_owned())
}

/// The entries of the file beside KEY. A line that a kill cut short is none: the call that wrote it never ended well.
fn entries(key: &Path) -> Res<Vec<Entry>> {
    let file = file_at(key);
    let text = match fs::read_to_string(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        text => text.at(file.display())?,
    };
    let entries = text.lines().map(serde_json::from_str);
    Ok(entries.filter_map(Result::ok).collect())
}

fn add(key: &Path, act: &str, session: String, word: Word) -> Res<()> {
    let entry = Entry {
        at: rfc3339(SystemTime::now()),
        act: act.to_owned(),
        session,
        word,
    };
    urgent::append(&file_at(key), &entry)
}

/// The two sessions that passed the act with the ENTRIES, or what it lacks.
fn passes(entries: &[Entry], asked: &str) -> Result<[String; 2], String> {
    let results = entries.iter().filter_map(|entry| match &entry.word {
        Word::Looked(looked) => Some((entry, looked)),
        _ => None,
    });
    let results: Vec<_> = results.collect();
    if let Some((entry, looked)) = results.iter().find(|(_, looked)| !looked.passed) {
        return Err(format!(
            "`{}` did not pass it at {}, in the session {}. Correct what it found. The call then has another tree or another WHY, and opens a \
             check of its own",
            looked.role.name(),
            entry.at,
            entry.session
        ));
    }
    let young = |at: &str| {
        let age = parse_rfc3339(at).and_then(|at| at.elapsed().ok());
        age.is_some_and(|age| age < LASTS)
    };
    let of = |role: Role| {
        let own = results
            .iter()
            .filter(move |(_, looked)| looked.role == role);
        own.filter(|(entry, _)| entry.session != asked && young(&entry.at))
    };
    for (proof, one) in of(Role::Proof) {
        for (other, two) in of(Role::Break) {
            if proof.session != other.session && one.output != two.output {
                return Ok([proof.session.clone(), other.session.clone()]);
            }
        }
    }
    let mut lacks = vec![Role::Proof, Role::Break];
    lacks.retain(|role| of(*role).next().is_none());
    let lacks: Vec<_> = lacks.into_iter().map(Role::name).collect();
    if lacks.is_empty() {
        return Err("both results are by one session, or they have one output".into());
    }
    Err(format!(
        "it waits for `{}`, each from another session and within {} hours",
        lacks.join("` and `"),
        LASTS.as_secs() / 3600
    ))
}

/// The entries of the act with the sum ACT, and the session that asked for its check.
fn of(key: &Path, act: &str) -> Res<Option<(Vec<Entry>, String)>> {
    let mut entries = entries(key)?;
    entries.retain(|entry| entry.act == act);
    let asked = entries
        .iter()
        .find(|entry| matches!(entry.word, Word::Asked { .. }));
    let asked = asked.map(|entry| entry.session.clone());
    Ok(asked.map(|asked| (entries, asked)))
}

/// Lets the act with this TEXT begin once both roles have passed it, and gives its sum. The first call opens the check. The caller has the
/// turn of KEY.
pub fn takes(key: &Path, text: &str) -> Res<String> {
    let act = sum(text)?;
    let how = || {
        format!(
            "This call takes the two-role check {act}. `kit-store looked {}` prints the text. Two sessions that had no part in it look, apart from \
             each other: one runs `kit-store looked {} {act} proof passed OUTPUT`, and one the same with `break`. Then make this same call again",
            key.display(),
            key.display()
        )
    };
    let Some((entries, asked)) = of(key, &act)? else {
        let session = session().ok_or_else(|| {
            format!("this call takes the two-role check, and {SESSION} does not say which session asks for it")
        })?;
        let text = text.to_owned();
        add(key, &act, session, Word::Asked { text })?;
        return Err(how());
    };
    passes(&entries, &asked).map_err(|why| format!("{why}. {}", how()))?;
    let session = session().unwrap_or_else(|| "unknown".into());
    add(key, &act, session, Word::Began)?;
    Ok(act)
}

/// Adds what ROLE found on ACT. The file at OUTPUT has what this session ran and what that printed.
pub fn add_result(key: &Path, act: &str, role: Role, passed: bool, output: &Path) -> Res<String> {
    let _turn = turn(key)?;
    let session = session()
        .ok_or_else(|| format!("{SESSION} is unset, so nothing says which session looked"))?;
    let (entries, asked) =
        of(key, act)?.ok_or_else(|| format!("no call asked for a check {act}"))?;
    if session == asked {
        return Err("this session asked for the check. Another one looks".into());
    }
    let length = output.metadata().at(output.display())?.len();
    if length > OUTPUT {
        return Err(format!(
            "{}: it has {length} bytes, and a result takes {OUTPUT}. Give what decides",
            output.display()
        ));
    }
    let shown = fs::read_to_string(output).at(output.display())?;
    if shown.trim().is_empty() {
        return Err(format!("{}: it is empty", output.display()));
    }
    let digest = sum(&shown)?;
    for entry in &entries {
        let Word::Looked(looked) = &entry.word else {
            continue;
        };
        if looked.role != role && entry.session == session {
            return Err(format!(
                "this session gave the result of `{}`",
                looked.role.name()
            ));
        }
        if looked.role != role && looked.output == digest {
            return Err("the other role handed in this very output. Each runs its own".into());
        }
    }
    let said = format!(
        "{} {}",
        role.name(),
        if passed { "passed" } else { "failed" }
    );
    let looked = Looked {
        role,
        passed,
        output: digest,
        shown,
    };
    add(key, act, session, Word::Looked(looked))?;
    Ok(format!("{act}: {said}"))
}

/// Each act that asked for the check beside KEY, with what became of it.
pub fn all(key: &Path) -> Res<Vec<String>> {
    let mut said = Vec::new();
    for entry in entries(key)? {
        let (at, act, session) = (&entry.at, &entry.act, &entry.session);
        match &entry.word {
            Word::Asked { text } => {
                said.push(format!("{at} {act} asked by {session}:"));
                said.extend(text.lines().map(|line| format!("  {line}")));
            }
            Word::Looked(looked) => said.push(format!(
                "{at} {act} {} by {session}: {}, output {}",
                looked.role.name(),
                if looked.passed { "passed" } else { "failed" },
                looked.output
            )),
            Word::Began => said.push(format!("{at} {act} began by {session}")),
        }
    }
    Ok(said)
}
