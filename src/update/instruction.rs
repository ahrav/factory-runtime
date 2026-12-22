//! The instructions rendered from a request: the holder's assignment, and the applier's and the
//! verifier's, Markdown with one list whose items give the request, and the change where it is
//! asked for; an applier's and a verifier's give the target as well, and an assignment's the
//! authority version and the result.

use super::request::Request;

/// The version an instruction's text states in its first list item `- authority: <n>`, where it
/// states a whole number there.
pub(crate) fn stated_authority(text: &str) -> Option<u64> {
    let item = text
        .lines()
        .find_map(|line| line.strip_prefix("- authority: "));
    item.and_then(|n| n.parse().ok())
}

/// The instruction of `name`, the duty's holder under the authority version `version`: the
/// request, the change, the version in the list item `- authority: <n>`, the request's result's
/// path in the item `- result: <path>`, so that two requests of one id and change at two result
/// paths render two texts, and the command that answers in that name under that version.
pub fn assignment_instruction(request: &Request, name: &str, version: u64) -> String {
    format!(
        "# Assignment\n\nYou own the dashboard update of request {id}. Answer once you take the \
         duty; the update goes on behind your answer.\n\n- request: {id}\n- change: {change}\n\
         - authority: {version}\n- result: {result}\n\nThe answer:\n\n    factory-runtime answer \
         --request {id} --as {name} --authority {version}\n",
        id = request.id(),
        change = request.change(),
        result = request.result().display(),
    )
}

/// The applier's instruction under the authority version `version`: a heading, a paragraph of
/// three sentences, and the list `- request: <id>`, `- target: <absolute target directory>`,
/// `- change: <change>`, `- authority: <n>`, in that order, each value written verbatim from the
/// request. A command reads each value as the text after its prefix.
pub fn applier_instruction(request: &Request, version: u64) -> String {
    let opening = "# Apply the change\n\nApply the change to the dashboard target once. Your own \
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
