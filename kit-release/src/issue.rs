//! The one issue that says why a release did not go out. Every reader of the code host sees its text, so the text has the version, the commit, the
//! name of a step and how it ended. What a step printed stays at the publisher.

use crate::commits::gh;
use crate::config::Config;
use crate::state::{Letter, Place, State};
use crate::Res;

const LABEL: &str = "kit-release";
const END: &str = "\n\n<sub>Written by the program `kit-release` under the shared login.</sub>\n";
const RISK: &str = "\n\n## How it goes on\n\nThe hosts keep the release that they have. The next green commit that changes the program is built and tried \
by itself, and the issue is closed once a release passes. Close it by hand to have the same commit tried again.\n\n## Risk\n\n\
- **The behavior at risk:** changes of `kit-store` wait in `main`.\n\
- **A plausible failure:** nobody cures the cause, and each later change waits behind it.\n\
- **The independent check:** the same steps on the next green commit.\n\
- **The performance budget:** none.\n";

/// Reads whether somebody closed the issue, and then tells it what waits. A letter stays until the code host has taken it.
pub fn tend(config: &Config, place: &Place, state: &mut State) -> Res<()> {
    let repository = ["-R", &config.repository];
    if let Some(number) = state.issue.map(|n| n.to_string()) {
        let words = [
            "issue", "view", &number, "--json", "state", "--jq", ".state",
        ];
        if gh(&[&words[..], &repository].concat(), None)? == "CLOSED" {
            state.issue = None;
            state.failed.clear();
            place.save(state)?;
        }
    }
    while let Some(letter) = state.letters.first().cloned() {
        if state.issue.is_none() && !letter.ends {
            // An answer that was lost ahead of this pass can have left the issue there.
            let words = ["issue", "list", "--state", "open", "--label", LABEL];
            let more = ["--json", "number", "--jq", ".[0].number // empty"];
            let open = gh(&[&words[..], &more, &repository].concat(), None)?;
            state.issue = open.parse().ok();
        }
        if letter.ends {
            if let Some(number) = state.issue.map(|n| n.to_string()) {
                let words = ["issue", "close", &number, "--comment", &letter.text];
                gh(&[&words[..], &repository].concat(), None)?;
            }
            state.issue = None;
            state.failed.clear();
            state.letters.remove(0);
            place.save(state)?;
            continue;
        }
        let number = match state.issue {
            Some(number) => {
                let (text, number) = (letter.text.clone() + END, number.to_string());
                let words = ["issue", "comment", &number, "--body-file", "-"];
                gh(&[&words[..], &repository].concat(), Some(&text))?;
                state.issue
            }
            None => open(config, &letter)?,
        };
        state.issue = number;
        state.letters.remove(0);
        place.save(state)?;
    }
    Ok(())
}

fn open(config: &Config, letter: &Letter) -> Res<Option<u64>> {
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
    let said = gh(
        &[&words[..], &["--body-file", "-"], &repository].concat(),
        Some(&text),
    )?;
    let number = said.rsplit('/').next().and_then(|n| n.parse().ok());
    number
        .map(Some)
        .ok_or_else(|| format!("the new issue has no number: {said}"))
}
