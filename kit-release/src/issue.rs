//! The one issue that says why a release did not go out. Every reader of the code host sees its text, so the text has the version, the commit, the
//! name of a step and how it ended. What a step printed stays at the publisher.

use crate::commits::{gh, json};
use crate::config::Config;
use crate::state::{Letter, Place, State};
use crate::Res;
use serde::Deserialize;
use serde_json::Value;

const LABEL: &str = "kit-release";
const END: &str = "\n<sub>Written by the program `kit-release` under the shared login.</sub>\n";
const RISK: &str = "\n\n## How it goes on\n\nThe session that keeps `kit-store` finds the cause. Behind a build or a trial that failed the hosts keep the \
release that they have. The next green commit that changes the program is built and tried by itself, and the same commit once more behind six hours. \
Behind a release that was taken back nothing is built or shipped while this issue is open. The release that goes well closes the issue. Close it with \
the cure, or by hand to have the same commit tried again where `main` has no later one.\n\n## Risk\n\n\
- **The behavior at risk:** changes of `kit-store` wait in `main`.\n\
- **A plausible failure:** nobody cures the cause, and each later change waits behind it.\n\
- **The independent check:** the same steps on the next green commit.\n\
- **The performance budget:** none.\n";

/// Reads whether somebody closed the issue, and then tells it what waits. A letter stays until the code host has taken it.
pub fn tend(config: &Config, place: &Place, state: &mut State) -> Res<()> {
    let repository = ["-R", &config.repository];
    if let Some(number) = state.issue.map(|n| n.to_string()) {
        let issue = Issue::read(config, &number)?;
        if issue.closed() {
            // The last letter can have come with an answer that was lost, and somebody closed the issue behind it.
            let told = |letter: &Letter| !letter.ends && issue.has(letter) == Some(true);
            state.letters.retain(|letter| !told(letter));
            closed(state);
            place.save(state)?;
        }
    }
    while let Some(letter) = state.letters.first().cloned() {
        if letter.ends {
            if let Some(number) = state.issue.map(|n| n.to_string()) {
                let words = ["issue", "close", &number, "--comment", &letter.text];
                gh(&[&words[..], &repository].concat(), None)?;
            }
            state.letters.remove(0);
            closed(state);
            place.save(state)?;
            continue;
        }
        if state.issue.is_none() {
            state.issue = found(config)?;
        }
        match state.issue {
            // Somebody closed it in this moment. The letter gets an issue of its own.
            Some(number) if !tell(config, number, &letter)? => {
                closed(state);
                place.save(state)?;
                continue;
            }
            Some(_) => {}
            None => state.issue = Some(open(config, &letter)?),
        }
        state.letters.remove(0);
        place.save(state)?;
    }
    Ok(())
}

/// The issue ended. A commit whose failure it was not told of still rests, and so does everything behind a release that was taken back, since the next
/// issue is about that one.
fn closed(state: &mut State) {
    let State {
        letters,
        failed,
        held,
        now,
        ..
    } = state;
    // A way back that still fails is told again.
    if let Some(now) = now {
        now.waits.retain(|what, _| !what.starts_with("back"));
    }
    failed.retain(|commit, _| letters.iter().any(|letter| letter.commit == *commit));
    *held &= !letters.is_empty();
    state.issue = None;
}

/// The issue that is open already. An answer that was lost can have left it there.
fn found(config: &Config) -> Res<Option<u64>> {
    let words = ["issue", "list", "--state", "open", "--label", LABEL];
    let more = ["--json", "number", "-R", &config.repository];
    let said: Vec<Value> = json(&gh(&[&words[..], &more].concat(), None)?)?;
    let Some(issue) = said.first() else {
        return Ok(None);
    };
    let number = issue["number"].as_u64();
    number
        .map(Some)
        .ok_or("the list of issues has no number".into())
}

/// What the code host has of an issue.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issue {
    state: String,
    closed_at: Option<String>,
    created_at: String,
    body: String,
    comments: Vec<Comment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    created_at: String,
    body: String,
}

impl Issue {
    fn read(config: &Config, number: &str) -> Res<Self> {
        let words = ["issue", "view", number, "--json"];
        let more = ["state,closedAt,createdAt,body,comments", "-R"];
        json(&gh(
            &[&words[..], &more, &[&config.repository]].concat(),
            None,
        )?)
    }

    fn closed(&self) -> bool {
        self.state == "CLOSED"
    }

    /// Whether LETTER came while the issue was open. The code host counts whole seconds, and where both fall into one the letter counts as late.
    fn has(&self, letter: &Letter) -> Option<bool> {
        let own = (&self.created_at, &self.body);
        let comments = self.comments.iter().map(|c| (&c.created_at, &c.body));
        let mut all = [own].into_iter().chain(comments);
        let (at, _) = all.find(|(_, text)| text.contains(&letter.id))?;
        Some(!self.closed() || self.closed_at.as_ref().is_some_and(|end| end > at))
    }
}

/// Adds LETTER to the issue NUMBER, unless it stands there. False: nobody was told, since the issue was closed ahead of it.
fn tell(config: &Config, number: u64, letter: &Letter) -> Res<bool> {
    let number = number.to_string();
    let issue = Issue::read(config, &number)?;
    if let Some(told) = issue.has(letter) {
        return Ok(told);
    }
    if issue.closed() {
        return Ok(false);
    }
    let words = ["issue", "comment", &number, "--body-file", "-"];
    let text = format!("{}\n\n<sub>{}</sub>{END}", letter.text, letter.id);
    let repository = ["-R", &config.repository];
    gh(&[&words[..], &repository].concat(), Some(&text))?;
    Ok(Issue::read(config, &number)?.has(letter).unwrap_or(false))
}

fn open(config: &Config, letter: &Letter) -> Res<u64> {
    let repository = ["-R", &config.repository];
    let about = [
        "--description",
        "A release of kit-store that did not go out",
    ];
    let words = ["label", "create", LABEL, "--force"];
    gh(&[&words[..], &about, &repository].concat(), None)?;
    let text = format!("{}{RISK}\n\n<sub>{}</sub>{END}", letter.text, letter.id);
    let words = [
        "issue",
        "create",
        "--label",
        LABEL,
        "--title",
        &letter.title,
    ];
    let more = ["--body-file", "-"];
    let said = gh(&[&words[..], &more, &repository].concat(), Some(&text))?;
    let place = format!("https://github.com/{}/issues/", config.repository);
    let number = said.strip_prefix(&place).and_then(|n| n.parse().ok());
    number.ok_or_else(|| format!("the new issue has no number: {said}"))
}
