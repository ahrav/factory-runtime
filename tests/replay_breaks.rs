//! The form of the record of declared breaks of replay, `docs/REPLAY-BREAKS.md` (issue 185): one
//! table with its five columns, each row whole, keyed by an issue's number and ended by the one
//! word of the two-build case. The rule is held on made-up tables as well, each fault by the row
//! that has it. What a row says is read by a reviewer.

mod common;

use common::tree;

const HEAD: [&str; 5] = [
    "Issue",
    "Unit",
    "What does not cross",
    "What the one who upgrades does",
    "Two-build case",
];

/// The cells of a table's line, or none where `line` is no such line.
fn cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

/// The faults of the record `text`: no single table of the five columns, or none with a row, and
/// each row that lacks a cell, whose issue is no number or whose word is another than the two.
fn faults(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().filter(|line| line.starts_with('|')).collect();
    let rows = match lines.as_slice() {
        [head, rule, rows @ ..]
            if cells(head).is_some_and(|c| c == HEAD) && *rule == "|---|---|---|---|---|" =>
        {
            rows
        }
        _ => return vec!["the record's one table has no head of its five columns".to_owned()],
    };
    if rows.is_empty() {
        return vec!["the table holds no row".to_owned()];
    }
    let fault = |(at, line): (usize, &&str)| {
        let cells = cells(line).unwrap_or_default();
        let why = match cells.as_slice() {
            [issue, unit, what, act, word] => {
                let number = issue.parse::<u32>().is_ok_and(|n| n > 0) && !issue.starts_with('+');
                if !number {
                    "its issue is no number"
                } else if [unit, what, act].iter().any(|cell| cell.is_empty()) {
                    "a cell is empty"
                } else if !["refused", "unseen"].contains(word) {
                    "its word is neither refused nor unseen"
                } else {
                    return None;
                }
            }
            _ => "it has not five cells",
        };
        Some(format!("row {}: {why}", at + 1))
    };
    rows.iter().enumerate().filter_map(fault).collect()
}

#[test]
fn each_row_of_the_declared_breaks_holds_the_records_form() {
    let path = tree().join("docs/REPLAY-BREAKS.md");
    let text = std::fs::read_to_string(&path).expect("read the record of declared breaks");
    assert_eq!(faults(&text), [] as [String; 0]);
}

/// Two rows of one issue pass; each other table fails by the row at fault. Rejects a check that
/// reads the head alone, one that asks for a unique key, and one that passes a word of its own.
#[test]
fn a_record_that_breaks_the_form_is_refused_by_its_row() {
    let head = "| Issue | Unit | What does not cross | What the one who upgrades does | \
                Two-build case |\n|---|---|---|---|---|\n";
    let record = |rows: &str| faults(&format!("# A record\n\n{head}{rows}"));
    let whole = "| 7 | a | a history | ends the update | unseen |\n\
                 | 7 | b | a worker | stops it | refused |\n";
    assert_eq!(record(whole), [] as [String; 0]);
    let broken = [
        (
            "| #7 | a | a history | an act | unseen |",
            "row 1: its issue is no number",
        ),
        (
            "| 7 |  | a history | an act | unseen |",
            "row 1: a cell is empty",
        ),
        (
            "| 7 | a | a history |  | unseen |",
            "row 1: a cell is empty",
        ),
        (
            "| 7 | a | a history | unseen |",
            "row 1: it has not five cells",
        ),
        (
            "| 7 | a | a history | an act | unseen",
            "row 1: it has not five cells",
        ),
        (
            "| 7 | a | a history | an act | passes |",
            "row 1: its word is neither refused nor unseen",
        ),
        ("", "the table holds no row"),
    ];
    for (row, fault) in broken {
        assert_eq!(record(row), [fault], "{row}");
    }
    let behind = format!("{whole}| 8 | whole | a history | an act | |\n");
    assert_eq!(
        record(&behind),
        ["row 3: its word is neither refused nor unseen"]
    );
    let headless = "the record's one table has no head of its five columns";
    assert_eq!(faults("# A record\n"), [headless]);
}
