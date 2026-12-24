//! The instructions that the worker hands an applier and lays for a holder, held to the words of
//! `docs/contract/v0.md`, part 4. The expected text is the document's own: each block of the
//! document that is indented by four spaces and opens with a Markdown heading is an instruction
//! as the contract states it, with `<id>`, `<target>`, `<change>` and `<n>` where the request's
//! id, its absolute target, its change and the authority version stand, and in a holder's file
//! `<name>`, `<result>`, `<successor>` and each item's `<moment>`.
//!
//! An adopter writes an applier against that document and reads no source. So a list item or a
//! second instruction that the code hands the applier and the document does not state is a
//! fault of the release: an applier that reads the stated items alone fails where the other
//! instruction reaches it. A holder's reader takes its file's items and paragraphs the same way.
//!
//! Beside them, what `docs/UPGRADING.md` says of a laying that stands open where two builds
//! cross, held to the task queue that a worker of this build polls.

mod common;

use factory_runtime::update::{
    applier_instruction, assignment_instruction, install_instruction, moved_notice,
    verifier_instruction, Request, Terms,
};
use factory_runtime::workflow::TASK_QUEUE;
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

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

/// What a laying writes for a holder is a text of part 4: the instruction with its item
/// `- answer by: `, the same block with that item's line taken out, which is the version's other
/// form, and the former holder's notice. The two moments are the shipped request's 20 and 120
/// seconds behind the made acceptance, 1970's first moment, written by hand. Rejects a document
/// left as it was behind a change of an item, a paragraph or their order, and one that states one
/// of the three alone.
#[test]
fn the_contract_states_what_a_laying_writes_for_a_holder() {
    let request = shipped_request();
    let terms = |answer_by| Terms {
        accepted_at: UNIX_EPOCH + Duration::ZERO,
        successor: "lin".into(),
        answer_by,
        former: None,
    };
    let filled = |block: &String| {
        let block = block
            .replace("by: <moment>", "by: 1970-01-01T00:00:20.000Z")
            .replace("ends: <moment>", "ends: 1970-01-01T00:02:00.000Z")
            .replace("<successor>", "lin")
            .replace("<name>", "ada")
            .replace("<result>", &request.result().display().to_string());
        written(&block, &request, 2)
    };
    let mut blocks: Vec<String> = stated().iter().map(filled).collect();
    let unbound = |block: &String| {
        let lines = block.split_inclusive('\n');
        lines.filter(|l| !l.starts_with("- answer by: ")).collect()
    };
    blocks.extend(blocks.iter().map(unbound).collect::<Vec<String>>());
    for rendered in [
        assignment_instruction(&request, "ada", 2, &terms(true)),
        assignment_instruction(&request, "ada", 2, &terms(false)),
        moved_notice(&request, "ada", 2, &terms(true)),
    ] {
        assert!(
            blocks.contains(&rendered),
            "docs/contract/v0.md states no text equal to the one laid for a holder:\n{rendered}"
        );
    }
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

/// The upgrade guide gives a laying that stands open where two builds cross to no worker that
/// cannot take it. A worker of this build polls [`TASK_QUEUE`] alone for an update's tasks, and
/// v0.1.0 scheduled its layings on `factory-runtime-dashboard-update`, written here by hand from
/// that release's source, so no worker of a build that reads the laying's terms takes a laying of
/// v0.1.0. In the guide's paragraph on the laying's input, each sentence that names v0.1.0
/// therefore names the task queue that keeps its laying from a later build's worker, and one
/// does. Rejects a guide in which a later build's worker fails a laying that v0.1.0 scheduled,
/// or spends its tries, where the update waits with no failed task.
#[test]
fn the_upgrade_guide_gives_a_later_builds_worker_no_laying_of_another_queue() {
    let earlier = "factory-runtime-dashboard-update";
    assert_ne!(TASK_QUEUE, earlier, "both groups of builds poll one queue");
    let guide = fs::read_to_string(tree("docs/UPGRADING.md")).expect("read the upgrade guide");
    for queue in [TASK_QUEUE, earlier] {
        assert!(
            guide.contains(&format!("`{queue}`")),
            "docs/UPGRADING.md does not name the task queue {queue}"
        );
    }
    let paragraph = guide
        .split("\n\n")
        .find(|paragraph| paragraph.starts_with("Between those two builds the input of a laying"))
        .expect("the guide's paragraph on the laying's input");
    let paragraph = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
    let named: Vec<&str> = paragraph
        .split(". ")
        .filter(|sentence| sentence.contains("v0.1.0"))
        .collect();
    assert!(!named.is_empty(), "no sentence names v0.1.0: {paragraph}");
    for sentence in named {
        assert!(
            sentence.contains("task queue"),
            "docs/UPGRADING.md gives a laying of v0.1.0 to a later build's worker, which polls \
             {TASK_QUEUE} alone: {sentence}"
        );
    }
}
