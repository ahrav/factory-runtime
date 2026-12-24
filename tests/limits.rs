//! The limits' file, read by the one reader with no stack, against texts and field names written
//! here by hand.
//!
//! Group 1, the file (D3 of the specification of scaling): one JSON object of `version` 0 read by
//! the request's rules. Taken: the fields in another order, an empty list, a relative
//! `instructions` resolved against the file's directory, `spare_seconds` 0 and `ask_seconds` 1 with
//! 100 years of each, and a
//! name longer than a request's id may be. Refused, each by the field named: another version and
//! a missing one; an unknown field at the top and in an entry; a repeated field at both; a key
//! twice; each value missing; a bound of 0; a fraction, a string and a negative number where a
//! whole number stands; a name outside the rule of an id; `spare_seconds` or `ask_seconds` over 100
//! years, and `ask_seconds` 0; an
//! entry that is no object; and a text that is no JSON object, with no field named. Two texts
//! with the entries in another order, or with two spellings of one directory, are equal limits;
//! two that differ in one number or in `instructions` are not. Rejects a reader that takes a key
//! twice or a bound of 0, that names an entry's fault by the field alone, that reads
//! `instructions` against the working directory, that compares the entries as a list, that runs a
//! key's two names together, that sees a key twice only where its entries stand side by side, or
//! that takes a number with a fraction part or an exponent as a whole number.

use factory_runtime::allocation::{Limit, Limits};
use std::path::Path;

/// The path every case's file stands at.
const FILE: &str = "/factories/north/limits.json";

/// The text of a file with the instructions `instructions` and the entries `entries`.
fn file(instructions: &str, entries: &str) -> String {
    format!(r#"{{"version": 0, "instructions": "{instructions}", "limits": [{entries}]}}"#)
}

/// One entry of `scope` and `responsibility` with the limits 3, 2, 600 and 90.
fn entry(scope: &str, responsibility: &str) -> String {
    format!(
        r#"{{"scope": "{scope}", "responsibility": "{responsibility}", "leads_at_most": 3,
        "held_at_most": 2, "spare_seconds": 600, "ask_seconds": 90}}"#
    )
}

fn read(text: &str) -> Limits {
    Limits::parse(FILE, text).unwrap_or_else(|refused| panic!("{refused}: {text}"))
}

/// The field by which the reader refuses `text`.
fn refused(text: &str) -> String {
    match Limits::parse(FILE, text) {
        Ok(limits) => panic!("taken as {limits:?}: {text}"),
        Err(refusal) => refusal.field().unwrap_or("no field").to_owned(),
    }
}

const THREE_TWO_SIX: Limit = Limit {
    leads_at_most: 3,
    held_at_most: 2,
    spare_seconds: 600,
    ask_seconds: 90,
};

#[test]
fn a_limits_file_is_taken_with_its_fields_in_any_order() {
    let two = format!(
        "{}, {}",
        entry("reports", "board"),
        entry("reports", "ledger")
    );
    let limits = read(&file("leads", &two));
    assert_eq!(limits.instructions(), Path::new("/factories/north/leads"));
    let keys: Vec<(&str, &str)> = limits.entries().map(|(key, _)| key).collect();
    assert_eq!(keys, [("reports", "board"), ("reports", "ledger")]);
    assert_eq!(limits.limit("reports", "board"), Some(&THREE_TWO_SIX));
    assert_eq!(limits.limit("reports", "ledger"), Some(&THREE_TWO_SIX));
    assert_eq!(limits.limit("reports", "other"), None);

    // A key is the scope and the responsibility together: one responsibility in two scopes is
    // two keys.
    let audits = r#"{"scope": "audits", "responsibility": "board", "leads_at_most": 1,
        "held_at_most": 1, "spare_seconds": 0, "ask_seconds": 1}"#;
    let both = read(&file(
        "leads",
        &format!("{}, {audits}", entry("reports", "board")),
    ));
    assert_eq!(both.limit("reports", "board"), Some(&THREE_TWO_SIX));
    let one = Limit {
        leads_at_most: 1,
        held_at_most: 1,
        spare_seconds: 0,
        ask_seconds: 1,
    };
    assert_eq!(both.limit("audits", "board"), Some(&one));
    assert_eq!(both.limit("audits", "ledger"), None);

    // The two names of a key stay apart: two keys whose names run together to one text, with a
    // `-`, a `_` or nothing between them, are two keys, listed by scope and then responsibility.
    for (scope, responsibility, short_scope, long_responsibility) in [
        ("north-west", "board", "north", "west-board"),
        ("north_west", "board", "north", "west_board"),
        ("northwest", "board", "north", "westboard"),
    ] {
        let two = format!(
            "{}, {}",
            entry(scope, responsibility),
            entry(short_scope, long_responsibility)
        );
        let apart = read(&file("leads", &two));
        let keys: Vec<(&str, &str)> = apart.entries().map(|(key, _)| key).collect();
        let listed = [(short_scope, long_responsibility), (scope, responsibility)];
        assert_eq!(keys, listed);
        assert_eq!(apart.limit(scope, responsibility), Some(&THREE_TWO_SIX));
        let found = apart.limit(short_scope, long_responsibility);
        assert_eq!(found, Some(&THREE_TWO_SIX));
    }

    let shuffled = r#"{"limits": [{"spare_seconds": 600, "ask_seconds": 90, "held_at_most": 2,
        "responsibility": "ledger", "leads_at_most": 3, "scope": "reports"},
        {"held_at_most": 2, "scope": "reports", "ask_seconds": 90, "spare_seconds": 600,
        "leads_at_most": 3,
        "responsibility": "board"}], "instructions": "leads", "version": 0}"#;
    assert_eq!(read(shuffled), limits);

    let empty = read(&file("/srv/leads", ""));
    assert_eq!(empty.instructions(), Path::new("/srv/leads"));
    assert_eq!(empty.entries().count(), 0);
    assert_eq!(empty.limit("reports", "board"), None);
}

/// `instructions` is read against the file's directory with its `.` parts, a repeated `/` and a
/// trailing `/` dropped and nothing read from the file system, so a relative spelling and the
/// absolute one of one directory are equal limits; a `..` stays as it is written. The file's own
/// path is absolute and free of NUL.
#[test]
fn instructions_are_read_against_the_files_directory() {
    let one = entry("reports", "board");
    let spellings = [
        "leads",
        "./leads/",
        ".//leads//",
        "/factories/north/leads",
        "/factories/./north/leads",
        "/factories//north/leads",
    ];
    for spelling in spellings {
        let limits = read(&file(spelling, &one));
        let text = limits.instructions().as_os_str();
        assert_eq!(text, "/factories/north/leads", "{spelling}");
        assert_eq!(limits, read(&file("leads", &one)), "{spelling}");
    }
    let up = read(&file("../north/leads", &one));
    assert_eq!(
        up.instructions().as_os_str(),
        "/factories/north/../north/leads"
    );
    assert_ne!(up, read(&file("leads", &one)));
    let relative = Limits::parse("limits.json", &file("leads", &one)).unwrap_err();
    assert_eq!(relative.field(), Some("path"));
    let nul = Limits::parse("/factories/nor\0th/limits.json", &file("leads", &one)).unwrap_err();
    assert_eq!(nul.field(), Some("path"));
}

/// `spare_seconds` takes 0, `ask_seconds` 1, and both the 100 years of 365 days of a request's
/// deadline, 3153600000 seconds, and refuse a second more; a bound takes the greatest whole number
/// of the file's rules, 18446744073709551615; a scope or responsibility is an id of any length.
#[test]
fn the_bounds_take_their_edges() {
    let spans = |spare: &str, ask: &str| {
        file(
            "leads",
            &format!(
                r#"{{"scope": "reports", "responsibility": "board", "leads_at_most": 1,
                "held_at_most": 1, "spare_seconds": {spare}, "ask_seconds": {ask}}}"#
            ),
        )
    };
    let least = Limit {
        leads_at_most: 1,
        held_at_most: 1,
        spare_seconds: 0,
        ask_seconds: 1,
    };
    let read_as = |text: &str| read(text).limit("reports", "board").copied();
    assert_eq!(read_as(&spans("0", "1")), Some(least));
    let most = Limit {
        spare_seconds: 3_153_600_000,
        ask_seconds: 3_153_600_000,
        ..least
    };
    assert_eq!(read_as(&spans("3153600000", "3153600000")), Some(most));
    assert_eq!(
        refused(&spans("3153600001", "1")),
        "limits[0].spare_seconds"
    );
    assert_eq!(refused(&spans("0", "3153600001")), "limits[0].ask_seconds");
    assert_eq!(refused(&spans("0", "0")), "limits[0].ask_seconds");

    let greatest = Limit {
        leads_at_most: 18_446_744_073_709_551_615,
        held_at_most: 18_446_744_073_709_551_615,
        spare_seconds: 600,
        ask_seconds: 90,
    };
    let bounds = FIELDS.map(|(n, v)| match n {
        "leads_at_most" | "held_at_most" => (n, "18446744073709551615"),
        _ => (n, v),
    });
    assert_eq!(
        read(&second(&bounds)).limit("reports", "board"),
        Some(&greatest)
    );

    let (scope, responsibility) = ("r".repeat(201), format!("{}-2_B", "b".repeat(201)));
    let limits = read(&file("leads", &entry(&scope, &responsibility)));
    assert_eq!(limits.limit(&scope, &responsibility), Some(&THREE_TWO_SIX));
}

/// Two limits are equal where `instructions` and the entries, as a set by key, are equal.
#[test]
fn limits_are_equal_as_a_set_by_key() {
    let (board, ledger) = (entry("reports", "board"), entry("reports", "ledger"));
    let forward = read(&file("leads", &format!("{board}, {ledger}")));
    let backward = read(&file("leads", &format!("{ledger}, {board}")));
    assert_eq!(forward, backward);
    for (number, other) in [
        (r#""leads_at_most": 3"#, r#""leads_at_most": 4"#),
        (r#""held_at_most": 2"#, r#""held_at_most": 4"#),
        (r#""spare_seconds": 600"#, r#""spare_seconds": 601"#),
        (r#""ask_seconds": 90"#, r#""ask_seconds": 91"#),
    ] {
        let other = read(&file(
            "leads",
            &format!("{}, {ledger}", board.replace(number, other)),
        ));
        assert_ne!(other, forward, "{number}");
    }
    assert_ne!(read(&file("asks", &format!("{board}, {ledger}"))), forward);
    assert_ne!(read(&file("leads", &board)), forward);
}

/// The fields of one entry of the limits 3, 2, 600 and 90, each with its JSON value.
const FIELDS: [(&str, &str); 6] = [
    ("scope", r#""reports""#),
    ("responsibility", r#""board""#),
    ("leads_at_most", "3"),
    ("held_at_most", "2"),
    ("spare_seconds", "600"),
    ("ask_seconds", "90"),
];

/// A file whose second entry holds `fields` in their order, behind one entry that is taken.
fn second(fields: &[(&str, &str)]) -> String {
    let fields: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!(r#""{n}": {v}"#))
        .collect();
    let object = format!("{{{}}}", fields.join(", "));
    file(
        "leads",
        &format!("{}, {object}", entry("reports", "ledger")),
    )
}

/// The second entry with the value of `name` set to `value`.
fn changed(name: &str, value: &str) -> String {
    let fields = FIELDS.map(|(n, v)| (n, if n == name { value } else { v }));
    second(&fields)
}

/// Each fault is refused by the field named here, a field of an entry as `limits[<n>].<field>`,
/// and a text that is no JSON object with no field named. Each case holds one fault.
#[test]
fn each_fault_is_refused_by_its_fields_name() {
    let top = |rest: &str| format!(r#"{{"version": 0, {rest}}}"#);
    let mut cases: Vec<(String, String)> = Vec::new();
    let mut case = |text: String, field: &str| cases.push((text, field.to_owned()));
    case(
        r#"{"version": 1, "instructions": "leads", "limits": []}"#.to_owned(),
        "version",
    );
    case(
        r#"{"version": "0", "instructions": "leads", "limits": []}"#.to_owned(),
        "version",
    );
    case(
        r#"{"instructions": "leads", "limits": []}"#.to_owned(),
        "version",
    );
    case(
        top(r#""instructions": "leads", "limits": [], "budget": 2"#),
        "budget",
    );
    case(
        top(r#""instructions": "a", "instructions": "b", "limits": []"#),
        "instructions",
    );
    case(top(r#""limits": []"#), "instructions");
    case(top(r#""instructions": 7, "limits": []"#), "instructions");
    case(top(r#""instructions": "", "limits": []"#), "instructions");
    case(
        top(r#""instructions": "lea\u0000ds", "limits": []"#),
        "instructions",
    );
    case(top(r#""instructions": "leads""#), "limits");
    case(top(r#""instructions": "leads", "limits": {}"#), "limits");
    case(top(r#""instructions": "leads", "limits": null"#), "limits");
    for no_object in ["4", "null", r#""board""#, "[]"] {
        let entries = format!("{}, {no_object}", entry("reports", "ledger"));
        case(file("leads", &entries), "limits[1]");
    }
    case(
        changed("responsibility", r#""ledger""#),
        "limits[1].responsibility",
    );
    let twice = FIELDS.map(|(n, v)| match n {
        "responsibility" => (n, r#""ledger""#),
        "held_at_most" => (n, "4"),
        _ => (n, v),
    });
    case(second(&twice), "limits[1].responsibility");
    let apart = [
        entry("reports", "ledger"),
        entry("reports", "board"),
        entry("reports", "ledger"),
    ];
    case(file("leads", &apart.join(", ")), "limits[2].responsibility");
    case(
        second(&[FIELDS.as_slice(), &[("note", "1")]].concat()),
        "limits[1].note",
    );
    case(
        second(&[&[("scope", r#""a""#)], FIELDS.as_slice()].concat()),
        "limits[1].scope",
    );
    case(changed("scope", r#""re ports""#), "limits[1].scope");
    case(changed("scope", r#""""#), "limits[1].scope");
    case(changed("scope", "5"), "limits[1].scope");
    case(
        changed("responsibility", r#""bo/ard""#),
        "limits[1].responsibility",
    );
    case(
        changed("responsibility", r#""böard""#),
        "limits[1].responsibility",
    );
    case("[]".to_owned(), "no field");
    case("not json".to_owned(), "no field");
    for (name, _) in FIELDS {
        let rest: Vec<(&str, &str)> = FIELDS.into_iter().filter(|(n, _)| *n != name).collect();
        case(second(&rest), &format!("limits[1].{name}"));
    }
    for name in ["leads_at_most", "held_at_most", "ask_seconds"] {
        // 18446744073709551616 is one past the greatest whole number of the file's rules.
        let over = "18446744073709551616";
        for bad in ["0", "1.5", r#""2""#, "-1", "null", "2.0", "1e0", over] {
            case(changed(name, bad), &format!("limits[1].{name}"));
        }
    }
    for bad in ["1.5", r#""600""#, "-1", "null", "600.0", "6e2"] {
        case(changed("spare_seconds", bad), "limits[1].spare_seconds");
    }
    for (text, field) in cases {
        assert_eq!(refused(&text), field, "{text}");
    }
}
