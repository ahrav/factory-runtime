//! The texts that the runtime writes for a request: the applier's and the verifier's instructions,
//! rendered from the request alone; the holder's assignment and the former holder's notice, rendered
//! from the request and the record's [`Terms`]; and [`own_file`], which tells a file that the
//! runtime laid for a holder from every other. Each text is Markdown with one list, whose first item
//! gives the request: an applier's gives the target, the change where it is asked for and the
//! authority version as well; a verifier's the target and the change; an assignment's those with
//! the authority version, the result and the moments that bind; and a notice's the version that the
//! duty moved to, the result and the moment the update ends.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::format::rfc3339;
use super::request::Request;

/// What a laying takes from the update's record beside the holder's name and version, as the
/// record stands at the task that opens the laying.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terms {
    /// The acceptance, from which both deadlines count.
    pub accepted_at: SystemTime,
    /// Whom the duty's deadline hands the duty to. A former holder's file can name it also where
    /// `answer_by` is false, so it stands in every laying's input.
    pub successor: String,
    /// Whether the duty's deadline binds the holder: no task has read it, and the successor is
    /// another name.
    pub answer_by: bool,
    /// Who held the duty ahead of this version, where a transfer or the handoff took it.
    pub former: Option<String>,
}

/// A file at the path of a name's instruction that is this request's own, with the version it
/// states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// The name's instruction under this version.
    Instruction(u64),
    /// The notice that the duty moved on from the name to this version.
    Notice(u64),
}

impl Own {
    pub fn version(self) -> u64 {
        match self {
            Own::Instruction(version) | Own::Notice(version) => version,
        }
    }
}

/// The prefix of the notice's item for the version that took the duty on.
const MOVED_TO: &str = "- moved to version: ";

/// The whole number that `text` states in its first line that begins with `prefix`, where it
/// states one there.
fn stated(text: &str, prefix: &str) -> Option<u64> {
    let item = text.lines().find_map(|line| line.strip_prefix(prefix));
    item.and_then(|n| n.parse().ok())
}

/// The version an instruction's text states in its first list item `- authority: <n>`, where it
/// states a whole number there. It tells nothing of whose the text is, as [`own_file`] does.
pub(crate) fn stated_authority(text: &str) -> Option<u64> {
    stated(text, "- authority: ")
}

/// What `bytes`, a file at the path of `name`'s instruction, are of this request's own: exactly
/// the text of `name`'s instruction, in either form of [`assignment_instruction`] or in either
/// wording of [`earlier_assignment`], or of its notice at the version that the file
/// states, or none. It is the one judgment of a standing file's bytes. It says nothing of what may
/// replace them. `terms` are those of any laying of the update: the acceptance and the successor.
pub fn own_file(request: &Request, name: &str, terms: &Terms, bytes: &[u8]) -> Option<Own> {
    let text = std::str::from_utf8(bytes).ok()?;
    if let Some(version) = stated_authority(text) {
        let own = [true, false].into_iter().any(|answer_by| {
            let form = Terms {
                answer_by,
                ..terms.clone()
            };
            assignment_instruction(request, name, version, &form) == text
        });
        let earlier = ["the update", "the dashboard update"]
            .into_iter()
            .any(|owned| earlier_assignment(request, name, version, owned) == text);
        return (own || earlier).then_some(Own::Instruction(version));
    }
    let version = stated(text, MOVED_TO)?;
    (moved_notice(request, name, version, terms) == text).then_some(Own::Notice(version))
}

/// The instruction of `name` as builds of `main` ahead of this text laid it, `owned` being "the
/// update" as at `2c316bbdd73d1a7ce9db05788886c29b60fdab47` or "the dashboard update" as at
/// `3f76aac0da333d472a51c8ce2aa794cdf1bced16`. It is frozen: its bytes are those commits', and no
/// later change of the words of [`assignment_instruction`] touches it.
fn earlier_assignment(request: &Request, name: &str, version: u64, owned: &str) -> String {
    format!(
        "# Assignment\n\nYou own {owned} of request {id}. Answer once you take the duty; the \
         update goes on behind your answer.\n\n- request: {id}\n- change: {change}\n\
         - authority: {version}\n- result: {result}\n\nThe answer:\n\n    factory-runtime answer \
         --request {id} --as {name} --authority {version}\n",
        id = request.id(),
        change = request.change(),
        result = request.result().display(),
    )
}

/// The notice that takes the place of `name`'s instruction once the instruction of `version`,
/// another name's, is laid: the request, that version, the result's path and the moment the update
/// ends, by which two requests of one id, at two results or accepted at two moments, have two
/// notices, and no command that answers. It names no holder,
/// since a later version can stand by the time it is read.
pub fn moved_notice(request: &Request, name: &str, version: u64, terms: &Terms) -> String {
    format!(
        "# Assignment moved on\n\nThe duty on the update of request {id} moved on from {name}, so \
         nothing is asked of you here and this file holds no command that answers.\n\n\
         - request: {id}\n{MOVED_TO}{version}\n- result: {result}\n- the update ends: {ends}\n\n\
         The record says who holds \
         the duty now, under which version, and what the update waits for:\n\n    \
         factory-runtime record --request {id} --out -\n\nThe command needs `TEMPORAL_ADDRESS` \
         and `TEMPORAL_NAMESPACE` of the installation whose worker laid this file. This file is \
         the runtime's: leave its bytes as laid and keep notes elsewhere. Where an instruction is \
         laid for {name} again, it takes this file's place.\n",
        id = request.id(),
        result = request.result().display(),
        ends = rfc3339(terms.accepted_at + Duration::from_secs(request.deadline_seconds())),
    )
}

/// The instruction of `name`, the duty's holder under the authority version `version`, for a
/// target of every kind. Its list gives the request, the target, the change, the version in the
/// item `- authority: <n>`, the request's result's path in the item `- result: <path>`, so that two
/// requests of one id and change at two result paths render two texts, and the moments that the
/// record counts from the acceptance: `- answer by: ` where the duty's deadline binds the holder,
/// and `- the update ends: ` always. So a version has two forms. Its fixed words send a holder who
/// comes late to the record ahead of the command that answers in that name under that version.
pub fn assignment_instruction(
    request: &Request,
    name: &str,
    version: u64,
    terms: &Terms,
) -> String {
    let moment = |seconds| rfc3339(terms.accepted_at + Duration::from_secs(seconds));
    let answer_by = match terms.answer_by {
        true => format!(
            "- answer by: {}, behind which the duty goes to {}\n",
            moment(request.duty_deadline_seconds()),
            terms.successor
        ),
        false => String::new(),
    };
    format!(
        "# Assignment\n\nYou own the update of request {id}. With your answer you take the duty; \
         the application of the change and its verification follow your answer.\n\n\
         - request: {id}\n- target: {target}\n- change: {change}\n- authority: {version}\n\
         - result: {result}\n{answer_by}- the update ends: {ends}\n\nWhere you come to this file \
         late, read the update's record first, ahead of the answer:\n\n    \
         factory-runtime record --request {id} --out -\n\nIt says who holds the duty (`holder`), \
         under which version (`authority_version`), and what the update waits for (`open`). \
         Where it names another holder, nothing is asked of you.\n\nThe answer:\n\n    \
         factory-runtime answer --request {id} --as {name} --authority {version}\n\nBoth \
         commands need `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` of the installation whose \
         worker laid this file. The record's `answers` hold each answer that counted and, of \
         those refused in your name since the duty first went to you, the last few, each with its \
         verdict, `counted` or `refused`, and the reason of a refusal; only a counted answer \
         starts the application. \
         Where no answer counts by the moment the update ends, the update fails, at \
         `assignment` where no application started.\n\nThis file is the runtime's: leave its \
         bytes as laid and keep notes \
         elsewhere. An instruction of this request under a higher version, here or at another \
         holder's path, takes this one's place. Where the duty comes back to you with an answer \
         due, its \
         instruction stands at this path under another `- authority: `; answer with the command \
         of the file as it then stands.\n",
        id = request.id(),
        target = request.target().display(),
        change = request.change(),
        result = request.result().display(),
        ends = moment(request.deadline_seconds()),
    )
}

/// The applier's instruction under the authority version `version`: a heading, a paragraph of
/// three sentences, and the list `- request: <id>`, `- target: <absolute target directory>`,
/// `- change: <change>`, `- authority: <n>`, in that order, each value written verbatim from the
/// request. A command reads each value as the text after its prefix.
pub fn applier_instruction(request: &Request, version: u64) -> String {
    let opening = "# Apply the change\n\nApply the change to the target once. Your own \
         look for the change's line, where you make one, is a look at the side of the target you \
         write to. Write as evidence what you changed, or that the target held the change \
         already.";
    format!("{}- authority: {version}\n", render(request, opening))
}

/// The install of the authority version `version` at the target: the list of
/// [`applier_instruction`] with no change, which the applier takes as an install.
pub fn install_instruction(request: &Request, version: u64) -> String {
    format!(
        "# Install the version\n\nStore the authority version for the request at the target, \
         and change nothing else. Write as evidence the version stored.\n\n- request: {}\n\
         - target: {}\n- authority: {version}\n",
        request.id(),
        request.target().display(),
    )
}

/// The verifier's instruction, with the list of [`applier_instruction`] and no version. It is
/// rendered from the request alone. The verifier reads the target directly.
pub fn verifier_instruction(request: &Request) -> String {
    render(
        request,
        "# Verify the change\n\nRead the target yourself and check that it holds the change \
         once. Write as evidence the line you read, and end above status 0 where the \
         check fails. State in the evidence the target's revision as a list item that begins \
         `- revision: `, only where your read gave one, and whether the target holds the change \
         as a list item: `- found: present` where the check passes, or `- found: absent` only \
         on a read that would show a change which an applier of this request handed to the \
         target, where a complete read of the target finds the change of this request \
         nowhere: in a target that marks a change's line as the example's does, no line that \
         ends with `(request <id>)`, the request's id in it; where the target's applier marks \
         nothing that your read can find, state no finding and end above status 0; over a side of \
         the target that can lag behind an applier's write, a read that does not show the \
         line states no finding and ends \
         above status 0, and passes once it shows the line; for every other reading state no \
         finding, and end above status 0. \
         Behind an application that ended `failed` or `unknown`, and in the update's close, a \
         read states the change present only where it passes with `present`, and \
         absent only where it fails with `absent`; any other such read is inconclusive, and a \
         read behind a completed application passes on its status alone. Write each line you \
         copy from the target behind `> `: a line of the evidence that begins `- revision: ` or \
         `- found: ` is read as that item, and the \
         first line that begins with each item's name counts, up to 256 bytes with the name and \
         the line's end; a first line longer than that states nothing, and no later line takes \
         its place.",
    )
}

fn render(request: &Request, opening: &str) -> String {
    format!(
        "{opening}\n\n- request: {}\n- target: {}\n- change: {}\n",
        request.id(),
        request.target().display(),
        request.change()
    )
}
