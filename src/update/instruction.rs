//! The two instructions rendered from a request: Markdown with one list whose items give the
//! request, the target and the change.

use super::request::Request;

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
