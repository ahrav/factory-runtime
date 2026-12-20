//! The instructions rendered from a request: the present owner's assignment, and the applier's
//! and the verifier's, Markdown with one list whose items give the request, the target and the
//! change.

use super::request::Request;

/// The instruction of `name`, the duty's present owner: the request, the change and the command
/// that answers in that name.
pub fn assignment_instruction(request: &Request, name: &str) -> String {
    format!(
        "# Assignment\n\nYou own the dashboard update of request {id}. Answer once you take the \
         duty; the update goes on behind your answer.\n\n- request: {id}\n- change: {change}\n\n\
         The answer:\n\n    factory-runtime answer --request {id} --as {name}\n",
        id = request.id(),
        change = request.change(),
    )
}

/// The applier's instruction.
pub fn applier_instruction(request: &Request) -> String {
    render(
        request,
        "# Apply the change\n\nApply the change to the dashboard target once. Write as \
         evidence what you changed, or that the target held the change already.",
    )
}

/// The verifier's instruction. It is rendered from the request alone, so it holds nothing of the
/// applier's evidence: the verifier reads the target itself.
pub fn verifier_instruction(request: &Request) -> String {
    render(
        request,
        "# Verify the change\n\nRead the dashboard target yourself and check that it holds the \
         change once. Write as evidence the line you read, and end above status 0 where the \
         check fails.",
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
