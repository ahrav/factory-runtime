//! The two instructions rendered from a request: Markdown with one list whose items give the
//! request, the target and the change.

use super::request::Request;

/// The applier's instruction: a heading, a paragraph of two sentences, and the list
/// `- request: <id>`, `- target: <absolute target directory>`, `- change: <change>`, in that
/// order, each value written verbatim from the request. A command reads each value as the text
/// after its prefix.
pub fn applier_instruction(request: &Request) -> String {
    render(
        request,
        "# Apply the change\n\nApply the change to the dashboard target once. Write as \
         evidence what you changed, or that the target held the change already.",
    )
}

/// The verifier's instruction, with the list of [`applier_instruction`]. It is rendered from the
/// request alone. The verifier reads the target directly.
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
