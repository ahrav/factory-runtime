//! The one issue that says why a release did not go out. Every reader of the code host sees its text, so the text has the version, the commit, the
//! name of a step and how it ended. What a step printed stays at the publisher.

use crate::commits::{gh, json};
use crate::config::Config;
use crate::state::{Letter, Place, State};
use crate::Res;
use serde_json::Value;

const LABEL: &str = "kit-release";
const END: &str = "\n\n<sub>Written by the program `kit-release` under the shared login.</sub>\n";
const RISK: &str = "\n\n## How it goes on\n\nThe session that keeps `kit-store` finds the cause. Behind a build or a trial that failed the hosts keep the \
release that they have. The next green commit that changes the program is built and tried by itself, and the same commit once more behind six hours. \
Behind a release that was taken back nothing is built or shipped while this issue is open. The release that goes well closes the issue. Close it with \
the cure, or by hand to have the same commit tried again.\n\n## Risk\n\n\
- **The behavior at risk:** changes of `kit-store` wait in `main`.\n\
- **A plausible failure:** nobody cures the cause, and each later change waits behind it.\n\
- **The independent check:** the same steps on the next green commit.\n\
- **The performance budget:** none.\n";

/// Reads whether somebody closed the issue, and then tells it what waits. A letter stays until the code host has taken it.
pub fn tend(config: &Config, place: &Place, state: &mut State) -> Res<()> {
    let repository = ["-R", &config.repository];
    if let Some(number) = state.issue.map(|n| n.to_string()) {
        match seen(config, &number)?.as_str() {
            "OPEN" => {}
            "CLOSED" => {
                closed(state);
                place.save(state)?;
            }
            other => return Err(format!("the issue {number} is {other}")),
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
        {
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
        }
        state.letters.remove(0);
        place.save(state)?;
    }
    Ok(())
}

/// The state of the issue NUMBER.
fn seen(config: &Config, number: &str) -> Res<String> {
    let words = ["issue", "view", number, "--json", "state", "--jq", ".state"];
    gh(&[&words[..], &["-R", &config.repository]].concat(), None)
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
        now.waits.remove("back");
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

/// Adds LETTER to the issue NUMBER, unless it stands there. False: the issue is closed.
fn tell(config: &Config, number: u64, letter: &Letter) -> Res<bool> {
    let (number, repository) = (number.to_string(), ["-R", &config.repository]);
    let all = "[.body, .comments[].body] | join(\"\\n\")";
    let words = [
        "issue",
        "view",
        &number,
        "--json",
        "body,comments",
        "--jq",
        all,
    ];
    if gh(&[&words[..], &repository].concat(), None)?.contains(&letter.text) {
        return Ok(true);
    }
    let words = ["issue", "comment", &number, "--body-file", "-"];
    let text = letter.text.clone() + END;
    gh(&[&words[..], &repository].concat(), Some(&text))?;
    Ok(seen(config, &number)? != "CLOSED")
}

fn open(config: &Config, letter: &Letter) -> Res<u64> {
    let repository = ["-R", &config.repository];
    let about = [
        "--description",
        "A release of kit-store that did not go out",
    ];
    let words = ["label", "create", LABEL, "--force"];
    gh(&[&words[..], &about, &repository].concat(), None)?;
    let text = format!("{}{RISK}{END}", letter.text);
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
