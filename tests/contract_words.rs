//! The instructions that the worker hands an applier, held to the words of
//! `docs/contract/v0.md`, part 4. The expected text is the document's own: each block of the
//! document that is indented by four spaces and opens with a Markdown heading is an instruction
//! as the contract states it, with `<id>`, `<target>`, `<change>` and `<n>` where the request's
//! id, its absolute target, its change and the authority version stand.
//!
//! An adopter writes an applier against that document and reads no source. So a list item or a
//! second instruction that the code hands the applier and the document does not state is a
//! fault of the release: an applier that reads the stated items alone fails where the other
//! instruction reaches it.

mod common;

use factory_runtime::update::{
    applier_instruction, install_instruction, verifier_instruction, Request,
};
use std::fs;

/// A file of the tree under test, by its path from the top directory.
fn tree(path: &str) -> std::path::PathBuf {
    common::tree().join(path)
}

/// Each instruction that the contract's document states: a run of lines indented by four
/// spaces whose first line is a heading, with the indentation taken off, the empty lines inside
/// it kept and one line feed at its end.
fn stated() -> Vec<String> {
    let text = fs::read_to_string(tree("docs/contract/v0.md")).expect("read the contract");
    let mut blocks = Vec::new();
    let mut block: Option<String> = None;
    for line in text.lines() {
        match (line.strip_prefix("    "), &mut block) {
            (Some(rest), None) if rest.starts_with("# ") => block = Some(format!("{rest}\n")),
            (Some(rest), Some(open)) => {
                open.push_str(rest);
                open.push('\n');
            }
            (None, Some(open)) if line.is_empty() => open.push('\n'),
            (None, Some(_)) => blocks.extend(block.take()),
            _ => {}
        }
    }
    blocks.extend(block);
    let whole = |block: String| format!("{}\n", block.trim_end());
    blocks.into_iter().map(whole).collect()
}

/// A stated instruction with the request's values and the version written in.
fn written(block: &str, request: &Request, version: u64) -> String {
    block
        .replace("<id>", request.id())
        .replace("<target>", &request.target().display().to_string())
        .replace("<change>", request.change())
        .replace("<n>", &version.to_string())
}

/// Whether the document states `rendered`, an instruction for `request` under `version`.
fn states(rendered: &str, request: &Request, version: u64) -> bool {
    stated()
        .iter()
        .any(|block| written(block, request, version) == rendered)
}

fn shipped_request() -> Request {
    Request::read(&tree("examples/dashboard-update/request.json")).expect("the request reads")
}

/// The instruction of an application, as the worker writes it into the attempt's
/// `instruction.md`, is a text of part 4. Rejects a document left as it was behind a change of
/// the instruction's list, such as a fourth item.
#[test]
fn the_contract_states_the_instruction_of_an_application() {
    let request = shipped_request();
    let rendered = applier_instruction(&request, 1);
    assert!(
        states(&rendered, &request, 1),
        "docs/contract/v0.md states no instruction equal to the one an application hands the \
         applier:\n{rendered}"
    );
}

/// The instruction of an install, which the worker hands the applier's command for each
/// version that a transfer or the handoff takes, is a text of part 4. Rejects a document that
/// states one instruction of the applier where the code writes two.
#[test]
fn the_contract_states_the_instruction_of_an_install() {
    let request = shipped_request();
    let rendered = install_instruction(&request, 2);
    assert!(
        states(&rendered, &request, 2),
        "docs/contract/v0.md states no instruction equal to the one an install hands the \
         applier:\n{rendered}"
    );
}

/// The heading and paragraph of a read's instruction, which the worker hands the verifier's
/// command ahead of the applier's list, are a text of part 4. The instruction quotes
/// `(request <id>)` as it stands, so both sides take the request's id there. Rejects a document
/// left as it was behind a change of the verifier's words, such as the side of the target that a
/// read of `- found: absent` must read.
#[test]
fn the_contract_states_the_instruction_of_a_read() {
    let request = shipped_request();
    let rendered = verifier_instruction(&request).replace("<id>", request.id());
    let (opening, _) = rendered
        .split_once("\n\n- request: ")
        .expect("the list follows");
    assert!(
        states(&format!("{opening}\n"), &request, 0),
        "docs/contract/v0.md states no heading and paragraph equal to the ones a read hands the \
         verifier:\n{opening}"
    );
}
