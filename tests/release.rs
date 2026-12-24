//! The release's manifest, `release/contract-release.json`, held to the tree that holds it: each
//! part it names stands, its contract version is the `version` of each request that its fixtures
//! take, and the lock file reads at its sum. The records of a release's evidence, under
//! `release/evidence/`, are held to the table beside them, and the records that
//! `docs/ADOPTION.md` names to those tables. The table of what the project states of each release
//! today, `release/status.tsv`, is held to its form. The rules are what a release must hold, as
//! `docs/RELEASING.md` states them; the test reads the tree's own files alone and follows no
//! path out of the tree.

mod common;

use common::TempDir;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str = "release/contract-release.json";
/// The four parts, each a path in the tree.
const PARTS: [&str; 4] = [
    "contract",
    "fixtures",
    "reference_client",
    "conformance_tests",
];
/// The file whose sum pins the build.
const LOCK: &str = "Cargo.lock";
/// The requests that the readers take, under the directory that `fixtures` names.
const ACCEPTED: &str = "request/accepted";

/// The tree under test. The runtime `CARGO_MANIFEST_DIR` can select a test tree different from
/// the build tree. When the runtime variable is unset, `tree` uses the build-time value.
fn tree() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
        .canonicalize()
        .expect("the package's directory resolves")
}

/// The fault of a part's path, where it has one: a path that is not relative, or holds an empty
/// part or a part `.` or `..` anywhere, or resolves outside the tree, or names neither a regular
/// file nor a directory that holds one.
fn path_fault(tree: &Path, name: &str, value: &Value) -> Option<String> {
    let Some(path) = value.as_str() else {
        return Some(format!(
            "{name}: expected a path as a string, found {value}"
        ));
    };
    let plain = path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..");
    if !plain {
        return Some(format!(
            "{name}: {path:?} is not a relative path of plain parts: no leading /, no empty part, \
             no part . or .."
        ));
    }
    let resolved = match tree.join(path).canonicalize() {
        Ok(resolved) => resolved,
        Err(error) => return Some(format!("{name}: {path} names nothing in the tree: {error}")),
    };
    if !resolved.starts_with(tree) {
        return Some(format!("{name}: {path} resolves outside the tree"));
    }
    let holds_a_file = fs::read_dir(&resolved).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
    });
    (!resolved.is_file() && !holds_a_file)
        .then(|| format!("{name}: {path} is neither a file nor a directory that holds one"))
}

/// The members of `object` other than `names`, and the names that `object` lacks, each a fault.
fn member_faults(object: &Map<String, Value>, names: &[&str], at: &str) -> Vec<String> {
    let unknown = object
        .keys()
        .filter(|key| !names.contains(&key.as_str()))
        .map(|key| format!("{at}{key}: no member of the manifest"));
    let missing = names
        .iter()
        .filter(|name| !object.contains_key(**name))
        .map(|name| format!("{at}{name}: missing"));
    unknown.chain(missing).collect()
}

/// The `version` of each regular file of `dir`, as JSON writes it, and `none` for a file that
/// reads as no JSON object with a `version`. A link in `dir` is not followed.
fn versions(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| {
            fs::read_to_string(entry.path())
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|request| request.get("version").map(Value::to_string))
                .unwrap_or_else(|| "none".to_owned())
        })
        .collect()
}

/// The sum of the lock file in lower-case hex, as the program `sha256sum` prints it; the file is
/// named relative to the tree, so no character of the tree's own path reaches the output.
fn lock_sum(tree: &Path) -> String {
    let output = Command::new("sha256sum")
        .arg(LOCK)
        .current_dir(tree)
        .output()
        .expect("the program sha256sum, a prerequisite in the README, runs");
    assert!(output.status.success(), "sha256sum {LOCK}: {output:?}");
    let text = String::from_utf8(output.stdout).expect("sha256sum prints text");
    text.split_whitespace()
        .next()
        .expect("sha256sum prints a sum")
        .to_owned()
}

/// Whether `text` is `digits` lower-case hex digits, as `sha256sum` prints a sum and git a full
/// commit id.
fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Every fault of the manifest is listed, with the sum to write where the sum is the fault.
#[test]
fn the_manifest_names_parts_that_stand_and_the_lock_file_at_its_sum() {
    let tree = tree();
    // The sum comes first, so a manifest that does not parse still shows the sum to write.
    let sum = lock_sum(&tree);
    println!("the sum of {LOCK} to write in build.sha256: {sum}");
    let text = fs::read_to_string(tree.join(MANIFEST)).expect("the manifest reads");
    let manifest: Value = serde_json::from_str(&text).expect("the manifest is one JSON value");
    let manifest = manifest
        .as_object()
        .expect("the manifest is one JSON object");
    // The manifest's six members: the contract's version, the four parts and the pinned build.
    let members = [&["contract_version"][..], &PARTS, &["build"]].concat();
    let mut faults = member_faults(manifest, &members, "");

    let mut fixtures_stands = false;
    for part in PARTS {
        if let Some(value) = manifest.get(part) {
            let fault = path_fault(&tree, part, value);
            fixtures_stands |= part == "fixtures" && fault.is_none();
            faults.extend(fault);
        }
    }

    // The requests that the fixtures take are read only where their directory passed the rule
    // of a part, so no read leaves the tree.
    let accepted = manifest
        .get("fixtures")
        .and_then(Value::as_str)
        .filter(|_| fixtures_stands)
        .map(|fixtures| format!("{fixtures}/{ACCEPTED}"))
        .filter(|path| path_fault(&tree, "fixtures", &Value::String(path.clone())).is_none());
    let found = accepted.map_or_else(Vec::new, |path| versions(&tree.join(path)));
    match manifest.get("contract_version") {
        Some(Value::String(version))
            if !found.is_empty() && found.iter().all(|found| found == version) => {}
        version => faults.push(format!(
            "contract_version: {version:?} is not, as a string, the version of each request \
             under {ACCEPTED} of the directory that fixtures names, which read {found:?}"
        )),
    }

    match manifest.get("build").and_then(Value::as_object) {
        None => faults.push("build: expected an object of path and sha256".to_owned()),
        Some(build) => {
            faults.extend(member_faults(build, &["path", "sha256"], "build."));
            if build.get("path").and_then(Value::as_str) != Some(LOCK) {
                faults.push(format!("build.path: expected {LOCK:?}"));
            }
            match build.get("sha256").and_then(Value::as_str) {
                Some(written) if !is_hex(written, 64) => faults.push(format!(
                    "build.sha256: {written:?} is not 64 lower-case hex digits; write {sum}"
                )),
                Some(written) if written != sum => faults.push(format!(
                    "build.sha256: {LOCK} reads at {sum}, where the manifest holds {written}; \
                     write {sum}"
                )),
                Some(_) => {}
                None => faults.push(format!("build.sha256: expected a string; write {sum}")),
            }
        }
    }

    assert!(
        faults.is_empty(),
        "{MANIFEST} breaks the rules of a release:\n{}",
        faults.join("\n")
    );
}

/// The package's version, as the first `version` line of the tree's `Cargo.toml` states it.
fn package_version(tree: &Path) -> String {
    let text = fs::read_to_string(tree.join("Cargo.toml")).expect("Cargo.toml reads");
    text.lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("Cargo.toml states the package's version")
        .to_owned()
}

/// The files that a release holds by path, as `docs/RELEASING.md` lists them under "What a
/// release holds", stand in the tree, the notes of the package's version among them: a cut that
/// moves the version and leaves its notes unwritten fails here.
#[test]
fn the_files_of_a_release_stand_with_the_notes_of_the_packages_version() {
    let tree = tree();
    let notes = format!("release/notes/v{}.md", package_version(&tree));
    let files = [
        "README.md",
        "docs/contract/v0.md",
        "docs/RELEASING.md",
        "docs/VERSIONS.md",
        "check.sh",
        MANIFEST,
        "LICENSE",
        notes.as_str(),
    ];
    let missing: Vec<&str> = files
        .into_iter()
        .filter(|file| {
            // A link is no file of the release: its entry is read, and the link is not followed.
            let entry = tree.join(file).symlink_metadata();
            !entry.is_ok_and(|entry| entry.is_file())
        })
        .collect();
    assert!(
        missing.is_empty(),
        "a release holds these files, which do not stand: {missing:?}"
    );
}

/// The checkpoint's commands and its layout are placed in the release that first holds them: the
/// tag `v0.1.0` has none of them, so they come with the release after it. Rejects a README or a
/// part 7 that lists them among what stands in the first release.
#[test]
fn the_checkpoints_commands_are_placed_in_the_release_after_the_first() {
    let placed = "`export`, `next` and the checkpoint's layout stand on `main` behind the tag \
                  `v0.1.0` and come with the release after it";
    for document in ["README.md", "docs/contract/v0.md"] {
        let text = fs::read_to_string(tree().join(document)).expect("the document reads");
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(placed), "{document}");
    }
}

/// The directory of a release's records, one directory `v<version>` a release.
const EVIDENCE: &str = "release/evidence";
/// The table of a directory of records, and its first line, the names of its columns.
const TABLE: &str = "records.tsv";
const COLUMNS: &str = "kind\tversion\tcommit\tplatform\trecord";
/// The five kinds whose records this repository writes, each with its record's file name: a row
/// names one of them, at most once, and the record of that kind's file.
const KINDS: [(&str, &str); 5] = [
    ("local checks", "checks.md"),
    ("recovery", "recovery.md"),
    ("rollback", "rollback.md"),
    ("budgets", "budgets.md"),
    ("rollback rehearsal", "rehearsal.md"),
];
/// The headings a record holds, each as a line `## <heading>`: the version stands under the
/// first and the commit under the second.
const HEADINGS: [&str; 5] = [
    "Release",
    "Run",
    "Commands",
    "Run it again",
    "What this record does not show",
];
/// The parts that put an absolute path under a home or a temporary directory, wherever in the
/// path they stand: `/home/<user>`, `/Users/<user>`, `/root`, `/tmp` and `/var/tmp` among them.
const PRIVATE: [&str; 4] = ["home", "Users", "root", "tmp"];
/// The document of uses, which names records by their paths.
const ADOPTION: &str = "docs/ADOPTION.md";

/// Whether `path` of `tree`, or a directory on the way to it, is a link.
fn linked(tree: &Path, path: &str) -> bool {
    let ways = path.match_indices('/').map(|(end, _)| &path[..end]);
    ways.chain([path]).any(|part| {
        let entry = tree.join(part).symlink_metadata();
        entry.is_ok_and(|entry| entry.file_type().is_symlink())
    })
}

/// Where `release/evidence` stands as anything but a directory reached through no link, its
/// fault: a link at `release` or at `release/evidence`, or an entry that is no directory. No
/// read follows a link.
fn evidence_fault(tree: &Path) -> Option<String> {
    if linked(tree, EVIDENCE) {
        return Some(format!("{EVIDENCE} is reached through a link"));
    }
    let entry = tree.join(EVIDENCE).symlink_metadata().ok()?;
    (!entry.is_dir()).then(|| format!("{EVIDENCE} is no directory"))
}

/// The entries of `release/evidence`, each by its name and whether it is a directory, in order;
/// none where it does not stand or has a fault, and the fault of [`listing`]. A link is not
/// followed.
fn evidence(tree: &Path) -> Result<Vec<(String, bool)>, String> {
    let absent = tree
        .join(EVIDENCE)
        .symlink_metadata()
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    if absent || evidence_fault(tree).is_some() {
        return Ok(Vec::new());
    }
    listing(tree, EVIDENCE)
}

/// The entries of the directory `at`, each by its name and whether it is a directory, in order;
/// the fault, which names `at`, where the listing or an entry does not read or a name is no UTF-8.
/// A link is not followed.
fn listing(tree: &Path, at: &str) -> Result<Vec<(String, bool)>, String> {
    let fault = |error: std::io::Error| format!("{at} does not list: {error}");
    let mut entries = Vec::new();
    for entry in fs::read_dir(tree.join(at)).map_err(fault)? {
        let entry = entry.map_err(fault)?;
        let name = (entry.file_name().into_string())
            .map_err(|name| format!("{at} holds {name:?}, a name that is no UTF-8"))?;
        entries.push((name, entry.file_type().map_err(fault)?.is_dir()));
    }
    entries.sort();
    Ok(entries)
}

/// The rows of the table of the directory `at`, each as its cells, behind its first line; the
/// fault where the table is no regular file, does not read or its first line is not the columns'
/// names. A link is not followed.
fn table(tree: &Path, at: &str) -> Result<Vec<Vec<String>>, String> {
    let path = format!("{at}/{TABLE}");
    if !tree
        .join(&path)
        .symlink_metadata()
        .is_ok_and(|entry| entry.is_file())
    {
        return Err(format!("{path} is no regular file"));
    }
    let text = fs::read_to_string(tree.join(&path)).map_err(|error| format!("{path}: {error}"))?;
    let mut lines = text.lines();
    if lines.next() != Some(COLUMNS) {
        return Err(format!("{path}: its first line is not {COLUMNS:?}"));
    }
    Ok(lines
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect())
}
/// Each line of `text`, with whether a fenced code block holds it: a fence opens at a line that
/// begins, behind its indent, with three or more backquotes or tildes, a run of backquotes with no
/// backquote behind it, and closes at a line that holds, behind its indent, the same character at
/// least as many times and nothing behind them but spaces or tabs.
fn fenced(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut fence = None::<(char, usize)>;
    text.lines().map(move |each| {
        let inside = fence.is_some();
        let mark = each.trim_start_matches([' ', '\t']);
        let rest = |c: char| mark.trim_start_matches(c);
        let length = |c: char| mark.len() - rest(c).len();
        match fence {
            Some((c, open))
                if length(c) >= open && rest(c).trim_matches([' ', '\t']).is_empty() =>
            {
                fence = None
            }
            None if length('`') >= 3 && !rest('`').contains('`') => {
                fence = Some(('`', length('`')))
            }
            None if length('~') >= 3 => fence = Some(('~', length('~'))),
            _ => {}
        }
        (each, inside)
    })
}

/// The text under the line `## <heading>`, up to the next heading of that level, where it stands.
/// A line inside a fenced code block is no heading.
fn section(text: &str, heading: &str) -> Option<String> {
    let line = format!("## {heading}");
    let mut found = None::<Vec<&str>>;
    for (each, inside) in fenced(text) {
        let is_heading = !inside && each.starts_with("## ");
        match &mut found {
            Some(_) if is_heading => break,
            Some(lines) => lines.push(each),
            None if is_heading && each == line => found = Some(Vec::new()),
            None => {}
        }
    }
    found.map(|lines| lines.join("\n"))
}

/// `words` treats whitespace, quotation marks, brackets, and `:`, `=`, `,`, `;`, and `|` as token
/// boundaries. It trims Markdown emphasis (`*`, `_`) and typographic quotes at a word's two ends,
/// and every trailing `.`, `!`, or `?`; `*` and typographic quotes also split a word that does not
/// begin with `/`, and nothing splits a word at `_`.
fn words(text: &str) -> impl Iterator<Item = &str> {
    let edge = |c: char| "*_\u{201c}\u{201d}\u{2018}\u{2019}".contains(c);
    text.split(|c: char| c.is_whitespace() || "`'\"()[]{}<>:=,;|".contains(c))
        .map(move |piece| piece.trim_start_matches(edge))
        .flat_map(move |piece| {
            let path = piece.starts_with('/');
            piece.split(move |c: char| !path && c != '_' && edge(c))
        })
        .map(move |word| {
            word.trim_start_matches(edge)
                .trim_end_matches(|c: char| edge(c) || ".!?".contains(c))
        })
}

/// `first_version` treats the first word of `text` starting with an ASCII digit, after one
/// optional leading `v`, as the version. It reads a word from behind its last `/` or `@`, and from
/// behind its last `-` where what follows, a leading `v` aside, begins with a digit and holds a `.`.
fn first_version(text: &str) -> Option<&str> {
    fn unv(word: &str) -> &str {
        word.strip_prefix('v').unwrap_or(word)
    }
    let digit = |word: &str| unv(word).starts_with(|c: char| c.is_ascii_digit());
    words(text)
        .map(|word| word.rsplit(['/', '@']).next().unwrap_or(word))
        .map(|word| match word.rsplit_once('-') {
            Some((_, tail)) if digit(tail) && tail.contains('.') => tail,
            _ => word,
        })
        .map(unv)
        .find(|word| digit(word))
}

/// `first_commit` reads the first run of 40 hex digits, in either case, between characters that
/// are not ASCII alphanumeric, so an id in a link or in rev syntax counts, and one in upper case
/// is read and fails a row's lower-case id.
fn first_commit(text: &str) -> Option<&str> {
    commits(text).next()
}

/// `commits` reads each run of 40 hex digits in `text`, in order, as `first_commit` reads one.
fn commits(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|piece| piece.len() == 40 && piece.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `private_paths` returns the absolute paths among the words of `text` with a slash-delimited
/// component equal to an entry in `PRIVATE`. For any word starting with `-`, or holding no ASCII
/// alphanumeric and no `.` ahead of its first `/`, it reads the path from the word's first `/`.
/// `private_paths` skips words that `url_rest` recognizes.
fn private_paths(text: &str) -> Vec<&str> {
    words(text)
        .filter(|word| !url_rest(text, word))
        .map(|word| match word.find('/') {
            Some(slash)
                if word.starts_with('-')
                    || !word[..slash].contains(|c: char| c.is_ascii_alphanumeric() || c == '.') =>
            {
                &word[slash..]
            }
            _ => word,
        })
        .filter(|word| word.starts_with('/'))
        .filter(|word| word.split('/').any(|part| PRIVATE.contains(&part)))
        .collect()
}

/// `url_rest` recognizes a URL token by exactly two leading slashes immediately after a scheme's
/// `:` in `text`: a scheme that begins with an ASCII letter, with no `/` and no `=` ahead of it
/// in its whitespace-delimited word. `private_paths` checks the tokens of the scheme `file`, in
/// any case, as paths.
fn url_rest(text: &str, word: &str) -> bool {
    let ahead = text
        .substr_range(word)
        .map_or("", |range| &text[..range.start]);
    let Some(ahead) = ahead.strip_suffix(':') else {
        return false;
    };
    let ahead = ahead.rsplit(char::is_whitespace).next().unwrap_or("");
    let scheme = ahead
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || "+-.".contains(c)))
        .next()
        .unwrap_or("");
    let before = &ahead[..ahead.len() - scheme.len()];
    word.starts_with("//")
        && !word.starts_with("///")
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && !before.contains(['/', '='])
        && !scheme.eq_ignore_ascii_case("file")
}

/// `record_faults` validates the record named by a table row in `at`, against the row's version,
/// commit and platform. Its faults: a name that holds a `/` or does not end in `.md`; a record
/// that is no regular file, a link among them; one that does not read as text; those of
/// `text_faults`:
/// each heading it lacks, a first version under `Release` or a first commit under `Run` other
/// than the row's, each other full commit id under `Run it again`, each private path, and a NUL
/// byte anywhere, which the shell drops as the reader's check reads a record; and
/// those of `form_faults`: a platform or a table under `Commands` that is not in its form.
fn record_faults(
    tree: &Path,
    at: &str,
    record: &str,
    [version, commit, platform]: [&str; 3],
) -> Vec<String> {
    if record.contains('/') || !record.ends_with(".md") {
        return vec![format!("{record:?} is no name of a Markdown file in {at}")];
    }
    let path = tree.join(at).join(record);
    if !path.symlink_metadata().is_ok_and(|entry| entry.is_file()) {
        return vec![format!("{at}/{record} is no regular file")];
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return vec![format!("{at}/{record} does not read as text")];
    };
    let name = format!("{at}/{record}");
    let mut faults = text_faults(&text, &name, version, commit);
    faults.extend(form_faults(&text, &name, platform));
    faults
}

/// The architectures of the README's two platforms, Linux on arm64 and on amd64, as `uname -m`
/// prints them.
const ARCHITECTURES: [&str; 2] = ["aarch64", "x86_64"];

/// `form_faults` holds a record to its row's `platform`, two words with one space between, the
/// second one of `ARCHITECTURES`, and the first two words behind `The platform:` under `Run`; and
/// its `Commands` to one table of the form that `docs/RELEASING.md` states, in no fenced block.
fn form_faults(text: &str, name: &str, platform: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let stated = section(text, "Run").and_then(|run| {
        let words = words(run.split_once("The platform:")?.1).filter(|word| !word.is_empty());
        Some(words.take(2).collect::<Vec<_>>().join(" "))
    });
    if !matches!(platform.split(' ').collect::<Vec<_>>()[..],
        [kernel, machine] if !kernel.is_empty() && ARCHITECTURES.contains(&machine))
    {
        faults.push(format!(
            "{name}: the platform {platform:?} is not uname -s and uname -m"
        ));
    }
    if stated.as_deref() != Some(platform) {
        faults.push(format!(
            "{name}: The platform: under Run reads {stated:?}, not {platform:?}"
        ));
    }
    let commands = section(text, "Commands").unwrap_or_default();
    let mut lines = commands.lines().skip_while(|line| !line.starts_with('|'));
    let head = [lines.next(), lines.next()];
    let rest: Vec<&str> = lines.collect();
    let first = fenced(&commands).find(|(line, _)| line.starts_with('|'));
    if first.is_some_and(|(_, inside)| inside) {
        faults.push(format!(
            "{name}: the table of Commands stands in a fenced block"
        ));
    }
    let (rows, after) = rest.split_at(rest.iter().take_while(|l| l.starts_with('|')).count());
    if head != [Some("| Command | Status | Counts |"), Some("|---|---|---|")] || rows.is_empty() {
        faults.push(format!("{name}: Commands holds no table of its commands"));
    }
    let digits = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    // A group of counts, `<what>: <n> passed, <n> failed`, with `, <n> ignored` behind them.
    let group = |group: &str| {
        let Some((what, counts)) = group.split_once(": ") else {
            return false;
        };
        let labels = counts.split(", ").map(|count| match count.split_once(' ') {
            Some((n, label)) if digits(n) => label,
            _ => "",
        });
        let labels = labels.collect::<Vec<_>>();
        !what.trim().is_empty()
            && matches!(
                labels[..],
                ["passed", "failed"] | ["passed", "failed", "ignored"]
            )
    };
    for row in rows {
        // The blanks of a cell are those that the reader's check takes off it.
        let cells = row.split('|').map(|cell| cell.trim_matches([' ', '\t']));
        match cells.collect::<Vec<_>>()[..] {
            ["", command, status, counts, ""]
                if !command.trim().is_empty()
                    && digits(status)
                    && (counts.is_empty() || counts.split("; ").all(group)) => {}
            _ => faults.push(format!(
                "{name}: {row:?} is no command, bare status and counts"
            )),
        }
    }
    // The table ends at a blank line or at the section's end, and no other line begins with `|`.
    let ended = after.first().is_none_or(|line| line.trim().is_empty());
    if !ended || after.iter().any(|line| line.starts_with('|')) {
        faults.push(format!(
            "{name}: Commands holds a second table or no blank line behind it"
        ));
    }
    faults
}

/// `record_paths` returns the paths under `release/evidence` ending in `.md` that `text` names.
/// A path runs from `release/evidence` across ASCII letters, digits, `/`, `.`, `_` and `-`, and
/// ends ahead of every trailing `.` and `_`: a sentence's end and Markdown's underscore emphasis.
fn record_paths(text: &str) -> Vec<&str> {
    text.match_indices(EVIDENCE)
        .map(|(start, _)| {
            let rest = &text[start..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "/._-".contains(c)))
                .unwrap_or(rest.len());
            rest[..end].trim_end_matches(['.', '_'])
        })
        .filter(|path| path.ends_with(".md"))
        .collect()
}

/// `text_faults` validates the text of the record `name` against its row's version and commit.
fn text_faults(text: &str, name: &str, version: &str, commit: &str) -> Vec<String> {
    let sections = HEADINGS.map(|heading| section(text, heading));
    let mut faults: Vec<String> = HEADINGS
        .iter()
        .zip(&sections)
        .filter(|(_, found)| found.is_none())
        .map(|(heading, _)| format!("{name} lacks the heading \"## {heading}\""))
        .collect();
    let [release, run, _, again, _] = &sections;
    if release
        .as_deref()
        .is_some_and(|text| first_version(text) != Some(version))
    {
        faults.push(format!(
            "{name}: the first version under Release is not {version}"
        ));
    }
    if run
        .as_deref()
        .is_some_and(|text| first_commit(text) != Some(commit))
    {
        faults.push(format!(
            "{name}: the first commit under Run is not {commit}"
        ));
    }
    let again = again.as_deref().unwrap_or_default();
    for other in commits(again).filter(|id| *id != commit) {
        faults.push(format!(
            "{name}: the commit {other} under Run it again is not {commit}"
        ));
    }
    for private in private_paths(text) {
        faults.push(format!(
            "{name} holds {private:?}, a path under a home or a temporary directory"
        ));
    }
    if text.contains('\0') {
        faults.push(format!("{name} holds a NUL byte"));
    }
    faults
}
/// Each directory of records that stands is held to its table: each row names one of `KINDS`, at
/// most once, with that kind's file as its record, the directory's version, a commit of 40
/// lower-case hex digits and no private path; its record is a regular Markdown file beside it
/// with the five headings, the row's version first under `Release`, the row's commit first under
/// `Run` and as each full commit id under `Run it again`, and no private path; each other entry
/// of the directory is a record that a row names; and `release/evidence` holds directories alone
/// and is reached through no link. A tree with no directory of records, such as a cut's head
/// whose version has moved, passes.
#[test]
fn each_table_of_records_names_records_that_stand_with_its_version_and_commit() {
    let faults = evidence_faults(&tree());
    assert!(
        faults.is_empty(),
        "the records under {EVIDENCE} break the rules of a release:\n{}",
        faults.join("\n")
    );
}

/// The faults of the records under `release/evidence` of `tree`, as the first case reads them.
fn evidence_faults(tree: &Path) -> Vec<String> {
    let mut faults: Vec<String> = evidence_fault(tree).into_iter().collect();
    let dirs = evidence(tree).unwrap_or_else(|fault| {
        faults.push(fault);
        Vec::new()
    });
    for (dir, is_dir) in dirs {
        let at = format!("{EVIDENCE}/{dir}");
        if !is_dir {
            faults.push(format!("{at} is no directory of records"));
            continue;
        }
        let rows = match table(tree, &at) {
            Ok(rows) => rows,
            Err(fault) => {
                faults.push(fault);
                continue;
            }
        };
        let mut kinds: Vec<&str> = Vec::new();
        let mut named = vec![TABLE];
        for (number, cells) in rows.iter().enumerate() {
            let row = format!("{at}/{TABLE}, row {}", number + 1);
            let [kind, version, commit, platform, record] = cells.as_slice() else {
                faults.push(format!(
                    "{row}: expected 5 cells between tabs, found {}",
                    cells.len()
                ));
                continue;
            };
            match KINDS.iter().find(|(name, _)| name == kind) {
                None => faults.push(format!(
                    "{row}: {kind:?} is none of the kinds {:?}",
                    KINDS.map(|(name, _)| name)
                )),
                Some((_, file)) if file != record => faults.push(format!(
                    "{row}: the record of {kind:?} is {file:?}, where the row names {record:?}"
                )),
                Some(_) if kinds.contains(&kind.as_str()) => {
                    faults.push(format!("{row}: the kind {kind:?} stands in an earlier row"));
                }
                Some(_) => {}
            }
            kinds.push(kind);
            if format!("v{version}") != dir {
                faults.push(format!(
                    "{row}: the version {version:?} is not the directory's"
                ));
            }
            if !is_hex(commit, 40) {
                faults.push(format!("{row}: {commit:?} is not 40 lower-case hex digits"));
            }
            for private in private_paths(&cells.join("\t")) {
                faults.push(format!(
                    "{row}: {private:?} is a path under a home or a temporary directory"
                ));
            }
            if named.contains(&record.as_str()) {
                faults.push(format!(
                    "{row}: the record {record:?} is the table or named by an earlier row"
                ));
                continue;
            }
            named.push(record);
            let found = record_faults(tree, &at, record, [version, commit, platform]);
            faults.extend(found.into_iter().map(|fault| format!("{row}: {fault}")));
        }
        match listing(tree, &at) {
            Ok(entries) => faults.extend(
                entries
                    .into_iter()
                    .filter(|(name, _)| !named.contains(&name.as_str()))
                    .map(|(name, _)| format!("{at}/{name}: no row of {TABLE} names it")),
            ),
            Err(fault) => faults.push(fault),
        }
    }
    faults
}

/// Each path under `release/evidence` ending in `.md` that `docs/ADOPTION.md` names is a record
/// that a row of its directory's table names, so the document names no record that has left; and
/// each full commit id on a line that names a record is the commit of that record's row.
#[test]
fn each_record_the_document_of_uses_names_is_one_a_table_names() {
    let tree = tree();
    let text = adoption(&tree).unwrap_or_else(|fault| panic!("{fault}"));
    let rows: Vec<(String, String)> = evidence(&tree)
        .unwrap_or_else(|fault| panic!("{fault}"))
        .into_iter()
        .filter(|(_, is_dir)| *is_dir)
        .flat_map(|(dir, _)| {
            let at = format!("{EVIDENCE}/{dir}");
            let rows = table(&tree, &at).unwrap_or_default();
            rows.into_iter()
                .filter_map(|cells| Some((format!("{at}/{}", cells.get(4)?), cells[2].clone())))
                .collect::<Vec<_>>()
        })
        .collect();
    let faults = document_faults(&text, &rows);
    assert!(
        faults.is_empty(),
        "{ADOPTION} breaks the rules of the records it names:\n{}",
        faults.join("\n")
    );
}

/// The text of `docs/ADOPTION.md` of `tree`, or its fault: a link at `docs` or at the document,
/// or a document that does not read. No read follows a link.
fn adoption(tree: &Path) -> Result<String, String> {
    if linked(tree, ADOPTION) {
        return Err(format!("{ADOPTION} is reached through a link"));
    }
    fs::read_to_string(tree.join(ADOPTION)).map_err(|error| format!("{ADOPTION}: {error}"))
}

/// The faults of `text`, a document that names records, against `rows`, each a record's path
/// with its row's commit: a record that no row names, and on a line that names a record, a full
/// commit id other than that record's row's.
fn document_faults(text: &str, rows: &[(String, String)]) -> Vec<String> {
    let mut faults = Vec::new();
    for line in text.lines() {
        for path in record_paths(line) {
            let Some((_, commit)) = rows.iter().find(|(record, _)| record == path) else {
                faults.push(format!(
                    "{path}: no row of a table under {EVIDENCE} names it"
                ));
                continue;
            };
            for other in commits(line).filter(|id| *id != commit.as_str()) {
                faults.push(format!(
                    "{path}: the line names {other}, where its table's row names {commit}"
                ));
            }
        }
    }
    faults
}

/// The rows of the table of kinds of `docs/ADOPTION.md` behind its two first lines, each as its
/// cells, and the version that its third column's name gives, as `Its record for v<version>`.
fn kinds_table(text: &str) -> (Option<String>, Vec<Vec<String>>) {
    let kinds = section(text, "The kinds of evidence").unwrap_or_default();
    let lines = kinds.lines().filter(|line| line.starts_with('|'));
    let cells = |line: &str| {
        line.split('|')
            .skip(1)
            .map(|cell| cell.trim().to_owned())
            .collect()
    };
    let rows: Vec<Vec<String>> = lines.map(cells).collect();
    let version = rows
        .first()
        .and_then(|head| Some(first_version(head.get(2)?)?.to_owned()));
    (version, rows.into_iter().skip(2).collect())
}

/// `use_faults` holds each kind that a use of `text` names, between `, ` and ` and ` behind the
/// use's `: `, to the first cell of exactly one row of the table of kinds. A use stands on one
/// line: a line right behind it that is neither blank nor a use is a fault, since a kind on it
/// would join no row.
/// The uses number four, and each but the one numbered 1 names a kind: its `none` joins no row.
fn use_faults(text: &str) -> Vec<String> {
    let (_, rows) = kinds_table(text);
    let uses = section(text, "The uses").unwrap_or_default();
    let is_use = |line: &str| line.starts_with(|c: char| c.is_ascii_digit());
    let items = uses.lines().filter(|line| is_use(line));
    let kinds: Vec<(&str, &str)> = items
        .flat_map(|item| {
            let list = item.split_once(": ").map_or("", |(_, list)| list);
            let list = list.trim_end_matches('.').split(", ");
            let kinds = list.flat_map(|part| part.split(" and "));
            kinds
                .filter(|kind| *kind != "none" || !item.starts_with("1. "))
                .map(move |kind| (item, kind))
        })
        .collect();
    let mut faults: Vec<String> = (kinds.iter())
        .filter_map(|(item, kind)| {
            let count = rows.iter().filter(|row| row[0] == *kind).count();
            let fault = format!("{kind:?} of the use {item:?} is the first cell of {count} rows");
            (count != 1).then_some(fault)
        })
        .collect();
    if uses.lines().filter(|line| is_use(line)).count() != 4 {
        faults.push("the uses are not four".to_owned());
    }
    for (item, next) in uses.lines().zip(uses.lines().skip(1)) {
        if is_use(item) && !is_use(next) && !next.trim().is_empty() {
            faults.push(format!("the use {item:?} goes on in the line {next:?}"));
        }
    }
    faults
}

/// `row_faults` holds each row of `rows`, of the table of records of the version that the table of
/// kinds of `text` names, to that table: the row of the row's kind names the row's record by its
/// path, so a row whose kind the document gives as having no record is a fault. The other way, each
/// record that a cell of that column names is that version's record of the row's kind.
fn row_faults(text: &str, rows: &[Vec<String>]) -> Vec<String> {
    let (Some(version), kinds) = kinds_table(text) else {
        return vec!["the table of kinds names no version".to_owned()];
    };
    let faults = rows.iter().filter_map(|cells| {
        let (kind, record) = (cells.first()?, cells.get(4)?);
        let path = format!("{EVIDENCE}/v{version}/{record}");
        let row = kinds.iter().find(|row| row[0] == *kind);
        let cell = row.and_then(|row| row.get(2));
        let fault = format!(
            "{kind}: the row names {path}, which the document's row of the kind does not name"
        );
        (!cell.is_some_and(|cell| record_paths(cell).contains(&path.as_str()))).then_some(fault)
    });
    let mut faults: Vec<String> = faults.collect();
    for row in &kinds {
        let file = KINDS.iter().find(|(kind, _)| *kind == row[0]);
        let own = file.map(|(_, file)| format!("{EVIDENCE}/v{version}/{file}"));
        for path in row.get(2).map_or(Vec::new(), |cell| record_paths(cell)) {
            if own.as_deref() != Some(path) {
                let kind = &row[0];
                faults.push(format!(
                    "{kind}: {path} is no record of the kind for v{version}"
                ));
            }
        }
    }
    faults
}

/// `newest_fault` holds the version that the table of kinds of `docs/ADOPTION.md` names to the
/// newest directory of records of `tree`, by its numbers: none where no directory stands. An older
/// directory is held to its own table alone, by `evidence_faults`. A directory whose name is no
/// version is the newest only where no other stands.
fn newest_fault(tree: &Path) -> Option<String> {
    let version = |dir: &str| {
        let numbers = dir.strip_prefix('v')?.split('.');
        numbers.map(|part| part.parse::<u32>().ok()).collect()
    };
    let dirs = evidence(tree).unwrap_or_else(|fault| panic!("{fault}"));
    let (newest, _) = (dirs.into_iter().filter(|(_, is_dir)| *is_dir))
        .max_by_key(|(dir, _)| -> Option<Vec<u32>> { version(dir) })?;
    let text = adoption(tree).unwrap_or_else(|fault| panic!("{fault}"));
    let version = kinds_table(&text).0;
    let named = version.map_or("no version".to_owned(), |version| format!("v{version}"));
    let fault = format!("the table of kinds is of {named}, and the newest records are {newest}'s");
    (named != newest).then_some(fault)
}

/// The table of kinds of `docs/ADOPTION.md` is of the newest release whose records stand. By hand,
/// on trees of the case: of records of 0.9.0 and of 0.10.0 the second are the newest, by number and
/// not by letter, whatever the document's table names, and a tree with no records passes. Of 0.10.2
/// and 0.10.10 the second are the newest, by the third number as by the second. A file under
/// `release/evidence` and a directory whose name is no version are no newer release's records, and
/// a table that names no version is of none, beside records that stand.
#[test]
fn the_table_of_kinds_is_of_the_newest_release_with_records() {
    assert_eq!(newest_fault(&tree()), None, "{ADOPTION}");
    let records = |dirs: &[&str], version: &str| {
        let scratch = TempDir::new();
        for dir in dirs {
            let dir = scratch.path().join(EVIDENCE).join(dir);
            fs::create_dir_all(dir).expect("a directory of records is made");
        }
        fs::create_dir(scratch.path().join("docs")).expect("the directory is made");
        scratch.write(ADOPTION, &KINDS_TABLE.replace("0.1.0", version));
        scratch
    };
    let fault = |dirs: &[&str], version: &str| newest_fault(records(dirs, version).path());
    let both = ["v0.9.0", "v0.10.0"];
    let due = "the table of kinds is of v0.9.0, and the newest records are v0.10.0's";
    assert_eq!(fault(&both, "0.9.0").as_deref(), Some(due));
    assert_eq!(fault(&both, "0.10.0"), None);
    assert_eq!(fault(&[], "0.9.0"), None);
    let third = ["v0.10.2", "v0.10.10"];
    let due = "the table of kinds is of v0.10.2, and the newest records are v0.10.10's";
    assert_eq!(fault(&third, "0.10.2").as_deref(), Some(due));
    assert_eq!(fault(&third, "0.10.10"), None);
    assert_eq!(fault(&["v0.10.0", "drafts"], "0.10.0"), None);
    let due = "the table of kinds is of no version, and the newest records are v0.10.0's";
    assert_eq!(fault(&["v0.10.0"], "").as_deref(), Some(due));
    let scratch = records(&both, "0.10.0");
    scratch.write(&format!("{EVIDENCE}/v0.11.0"), "No directory.\n");
    assert_eq!(newest_fault(scratch.path()), None);
}

/// The table of kinds of a document of uses written by hand, of the version 0.1.0.
const KINDS_TABLE: &str =
    "## The kinds of evidence\n| Kind | Who | Its record for v0.1.0 |\n|---|---|---|\n\
    | local checks | this repository | `release/evidence/v0.1.0/checks.md` |\n\
    | rollback rehearsal | this repository | no record yet |\n";

/// Each kind that a use of `docs/ADOPTION.md` names is the first cell of exactly one row of its
/// table of kinds, as the row writes it, so a reader joins the list of uses to the table by name.
#[test]
fn each_kind_a_use_names_is_the_first_cell_of_one_row_of_the_kinds() {
    let text = adoption(&tree()).unwrap_or_else(|fault| panic!("{fault}"));
    assert_eq!(use_faults(&text), Vec::<String>::new(), "{ADOPTION}");
    let uses = |item: &str, more: &str| {
        let behind = "3. One: rollback rehearsal.\n4. Wider: rollback rehearsal.\n";
        let text = format!("## The uses\n1. A: none.\n{item}\n{behind}{KINDS_TABLE}{more}");
        use_faults(&text)
    };
    let right = "2. Observe: local checks and rollback rehearsal.";
    assert_eq!(uses(right, ""), Vec::<String>::new());
    let item = "3. One live target: the rollback rehearsal.";
    let due = format!("\"the rollback rehearsal\" of the use {item:?} is the first cell of 0 rows");
    assert_eq!(uses(item, ""), [due]);
    assert_eq!(
        uses(right, "| local checks | the factory | `pending` |\n").len(),
        1
    );
    assert_eq!(
        uses("2. Observe: none.", ""),
        ["\"none\" of the use \"2. Observe: none.\" is the first cell of 0 rows"]
    );
    let three: Vec<_> = text.lines().filter(|l| !l.starts_with("4. ")).collect();
    assert_eq!(use_faults(&three.join("\n")), ["the uses are not four"]);
    let first = "2. Observe: local checks";
    for next in ["   and rollback drill.", "and rollback drill."] {
        let due = format!("the use {first:?} goes on in the line {next:?}");
        assert_eq!(uses(&format!("{first}\n{next}"), ""), [due]);
    }
}

/// Each row of the table of records of the version that the table of kinds of `docs/ADOPTION.md`
/// names is named by the row of its kind there.
#[test]
fn each_row_of_the_records_is_named_by_the_row_of_its_kind_in_the_document() {
    let tree = tree();
    let text = adoption(&tree).unwrap_or_else(|fault| panic!("{fault}"));
    let version = kinds_table(&text)
        .0
        .expect("the table of kinds names its version");
    let rows = table(&tree, &format!("{EVIDENCE}/v{version}")).unwrap_or_default();
    assert_eq!(row_faults(&text, &rows), Vec::<String>::new(), "{ADOPTION}");
    let faults = |kind: &str, record: &str| {
        let cells = [kind, "0.1.0", "c", "Linux aarch64", record].map(str::to_owned);
        row_faults(KINDS_TABLE, &[cells.to_vec()])
    };
    assert_eq!(faults("local checks", "checks.md"), Vec::<String>::new());
    for (kind, record) in [
        ("rollback rehearsal", "rehearsal.md"),
        ("recovery", "recovery.md"),
        ("local checks", "other.md"),
    ] {
        let due = format!(
            "{kind}: the row names release/evidence/v0.1.0/{record}, which the document's row of \
             the kind does not name"
        );
        assert_eq!(faults(kind, record), [due]);
    }
    // The document is of 0.2.0, which has a record of the rehearsal alone: a cell that still names
    // the record of 0.1.0 is stale, and one that names another kind's record is not its own.
    let row = [
        "rollback rehearsal",
        "0.2.0",
        "c",
        "Linux aarch64",
        "rehearsal.md",
    ];
    let newer = |stale: &str| {
        let text = KINDS_TABLE.replace("record for v0.1.0", "record for v0.2.0");
        let text = text.replace("no record yet", "release/evidence/v0.2.0/rehearsal.md");
        let text = text.replace("`release/evidence/v0.1.0/checks.md`", stale);
        row_faults(&text, &[row.map(str::to_owned).to_vec()])
    };
    assert_eq!(newer("no record yet"), Vec::<String>::new());
    for stale in [
        "release/evidence/v0.1.0/checks.md",
        "release/evidence/v0.2.0/rehearsal.md",
    ] {
        let due = format!("local checks: {stale} is no record of the kind for v0.2.0");
        // Each record that the cell names is held, also behind the kind's own.
        let two = format!("release/evidence/v0.2.0/checks.md and {stale}");
        assert_eq!(newer(&two), [due.as_str()]);
        assert_eq!(newer(stale), [due]);
    }
    // A kind that this repository writes no record of has none that its cell could name.
    let cell = "release/evidence/v0.1.0/checks.md";
    let text = format!("{KINDS_TABLE}| target compatibility | the factory | {cell} |\n");
    let due = format!("target compatibility: {cell} is no record of the kind for v0.1.0");
    assert_eq!(row_faults(&text, &[]), [due]);
}

/// A record's platform and its `Commands` read in one form: a right record passes, one of a run
/// that failed among them, and each other spelling of the platform or form of a command fails.
#[test]
fn a_records_platform_and_commands_read_in_one_form() {
    let record = |platform: &str, rows: &str| {
        let head = "| Command | Status | Counts |\n|---|---|---|";
        let run = format!("## Run\n- The platform: {platform}, 16 cores.\n");
        format!("{run}## Commands\nA run.\n\n{head}\n{rows}\n\nThe cases.\n")
    };
    let faults = |text: &str, platform: &str| form_faults(text, "checks.md", platform);
    let check =
        "| `./check.sh` | 0 | plain: 247 passed, 0 failed, 52 ignored; stack: 52 passed, 0 \
                 failed |";
    let right = record("Linux, aarch64", check);
    assert_eq!(faults(&right, "Linux aarch64"), Vec::<String>::new());
    let failed = record(
        "Linux, x86_64",
        "| `cargo build` | 0 | |\n| `cargo test` | 101 | tests: 9 passed, 1 failed |",
    );
    assert_eq!(faults(&failed, "Linux x86_64"), Vec::<String>::new());
    let due = [
        "checks.md: the platform \"linux/arm64\" is not uname -s and uname -m",
        "checks.md: The platform: under Run reads Some(\"Linux aarch64\"), not \"linux/arm64\"",
    ];
    assert_eq!(faults(&right, "linux/arm64"), due);
    for (platform, due) in [
        ("Linux amd64", 2),
        ("Linux  aarch64", 2),
        ("Linux x86_64", 1),
    ] {
        assert_eq!(faults(&right, platform).len(), due, "{platform:?}");
    }
    let list = "## Run\n- The platform: Linux, aarch64.\n## Commands\n- `./check.sh`: status 0.\n";
    // The table stands whole, with its blank line behind it, inside a fenced block.
    let fenced = right
        .replace("A run.\n", "```")
        .replace("The cases.", "```");
    let mut texts = vec![list.to_owned(), format!("{right}| `cargo build` | 0 | |\n")];
    texts.push(fenced);
    texts.extend(
        [
            "| `git checkout` and the three `export`s | 0 each | |",
            "| `./check.sh` | 0, with the last line `check.sh: passed` | |",
            "| `./check.sh` | 0 | 247 passed, 0 failed |",
            "| `./check.sh` | 0 | plain: 0 failed, 247 passed |",
            "| `./check.sh` | 0 | plain: 247 passed,failed |",
            "| `./check.sh` | 0 | |\n`sha256sum` | 1 | |",
            "| `./check.sh` | 0 |",
        ]
        .map(|rows| record("Linux, aarch64", rows)),
    );
    // A cell's blanks are the check's own, a space and a tab: a no-break space behind a status is
    // read there as a part of it.
    texts.push(record("Linux, aarch64", "| `./check.sh` | 0\u{a0} | |"));
    for text in texts {
        assert_eq!(faults(&text, "Linux aarch64").len(), 1, "{text:?}");
    }
}

/// A line that names a record with its row's commit or with no commit passes; one that names it
/// with another full commit id fails by the record and both ids.
#[test]
fn the_document_of_uses_names_each_record_with_the_commit_of_its_row() {
    let checks = "release/evidence/v0.1.0/checks.md";
    let rows = [(
        checks.to_owned(),
        "521b75be2114ac6b7b60acac5163492b9ddc075e".to_owned(),
    )];
    for text in [
        "| local checks | `release/evidence/v0.1.0/checks.md`, from one run at \
         521b75be2114ac6b7b60acac5163492b9ddc075e |",
        "| A watch kept by hand | the timers | wider use | local checks, \
         `release/evidence/v0.1.0/checks.md` |\n521b75be2114ac6b7b60acac5163492b9ddc075f",
    ] {
        assert_eq!(
            document_faults(text, &rows),
            Vec::<String>::new(),
            "{text:?}"
        );
    }
    let text = "| local checks | `release/evidence/v0.1.0/checks.md`, from one run at \
                521b75be2114ac6b7b60acac5163492b9ddc075f |";
    assert_eq!(
        document_faults(text, &rows),
        ["release/evidence/v0.1.0/checks.md: the line names \
             521b75be2114ac6b7b60acac5163492b9ddc075f, where its table's row names \
             521b75be2114ac6b7b60acac5163492b9ddc075e"]
    );
}

#[test]
fn a_records_readers_find_its_private_paths_and_its_first_version_and_commit() {
    for text in [
        "Built in /home/ada/x.",
        "Built in **/home/ada/x**.",
        "Linked with -L/home/ada/lib.",
        "Built in \u{201c}/tmp/build\u{201d}.",
        "Built in \u{2018}/tmp\u{2019}.",
        "Listens on unix:///tmp/run/worker.sock.",
        "Built in /tmp**.",
        "Built in //tmp/build.",
        "CARGO_TARGET_DIR=/var/tmp/x",
        "Read file:///tmp/y.",
        "Read file://localhost/home/ada/x.",
        "Built in /Users/ada/x.",
        "Built in /root/x.",
        "Read FILE://localhost/home/ada/x.",
        "Built in _/home/ada/x_.",
        "cc @/tmp/x/linker-arguments",
        "+/home/ada/x",
        "PATH=/usr/bin://tmp/build",
        "Run 1://tmp/release-check",
        "/mnt/a*b/tmp/cargo",
        "/mnt/a\u{2019}b/tmp/cargo",
    ] {
        assert_eq!(
            private_paths(text).len(),
            1,
            "{text:?} holds one private path"
        );
    }
    for text in [
        "See https://example.com/home/x.",
        "[x](https://host/a/tmp)",
        "Built in target/tmp/x by ./check.sh.",
        "Built in ../tmp/x.",
    ] {
        assert!(
            private_paths(text).is_empty(),
            "{text:?} holds no private path"
        );
    }
    let (run, release) = ("a".repeat(40), "b".repeat(40));
    let text = format!("Commit {run}, a later commit; the release's commit is {release}.");
    assert_eq!(first_commit(&text), Some(run.as_str()));
    let link = format!("Ran at https://github.com/ahrav/factory-runtime/commit/{run}; {release}.");
    assert_eq!(first_commit(&link), Some(run.as_str()));
    assert_eq!(
        first_commit(&format!("'{run}^{{commit}}'")),
        Some(run.as_str())
    );
    assert_eq!(
        first_version("The tag refs/tags/v0.2.0, the release after v0.1.0."),
        Some("0.2.0")
    );
    assert_eq!(
        first_version("factory-runtime **v0.2.0**, after v0.1.0"),
        Some("0.2.0")
    );
    assert_eq!(first_version("v, the version"), None);
    assert_eq!(first_version("Built for x86-64, v0.1.0"), Some("0.1.0"));
    // A record of the five headings, whose row names version 0.1.0 and the commit `row`.
    let row = "c".repeat(40);
    let record = |release: &str, run: &str, commands: &str| {
        format!(
            "## Release\n{release}\n## Run\n{run}\n## Commands\n{commands}\n## Run it again\n\
             ## What this record does not show\n"
        )
    };
    let fenced = format!(
        "## Release\nv0.1.0\n## Commands\n```\n## Run\n{row}\n```\n## Run\n{release} {row}\n\
         ## Run it again\n## What this record does not show\n"
    );
    let upper = format!("{}, then {row}", "D".repeat(40));
    let faults = |text: &str| text_faults(text, "checks.md", "0.1.0", &row);
    assert_eq!(faults(&record("v0.1.0", &row, "")), Vec::<String>::new());
    for line in [
        "factory-runtime@0.2.0, after v0.1.0",
        "factory-runtime-0.2.0, after v0.1.0",
    ] {
        let text = record(line, &row, "");
        let later = text_faults(&text, "checks.md", "0.2.0", &row);
        assert_eq!(later, Vec::<String>::new(), "{line:?} names 0.2.0 first");
        assert_eq!(faults(&text).len(), 1, "{line:?} fails a record of 0.1.0");
    }
    for text in [
        record("__v0.2.0__, after v0.1.0", &row, ""),
        record("v0.1.0", &format!("__{release}__, then {row}"), ""),
        record("v0.1.0", &row, "Built in __/tmp__."),
        record("v0.1.0", &upper, ""),
        fenced,
    ] {
        assert_eq!(faults(&text).len(), 1, "{text:?} fails the record once");
    }
    // A fence closes only at its own character and length, with nothing behind its run: its
    // `## Run` is no heading.
    for (fence, inner) in [
        ("````", "```"),
        ("~~~", "```"),
        ("```", "```sh"),
        ("```", "\u{a0}```"),
    ] {
        let example = |run: &str| {
            format!(
                "## Release\nv0.1.0\n## Commands\n{fence}\n{inner}\n## Run\n{release}\n{inner}\n\
                 {fence}\n## Run\n{run}\n## Run it again\n## What this record does not show\n"
            )
        };
        assert_eq!(faults(&example(&row)), Vec::<String>::new(), "{fence}");
        let other = format!("checks.md: the first commit under Run is not {row}");
        assert_eq!(faults(&example(&release)), [other]);
    }
    // The shell drops a NUL byte as the reader's check reads a record, and this line is a fence
    // there: a failed row behind it would read `current`.
    let nul = record("v0.1.0", &format!("{row}\n\0```"), "");
    assert_eq!(faults(&nul), ["checks.md holds a NUL byte"]);
    // A line that begins with a span of three backquotes, closed on it, opens no fence.
    let span = format!("```cargo``` runs it.\n{}", record("v0.1.0", &row, ""));
    assert_eq!(faults(&span), Vec::<String>::new());
    // Each full commit id under `Run it again` is the row's; a command with no id passes.
    let again = |line: &str| {
        let tag = "521b75be2114ac6b7b60acac5163492b9ddc075e";
        let text = format!(
            "## Release\nv0.1.0\n## Run\n{tag}\n## Commands\n## Run it again\n    {line}\n\
             ## What this record does not show\n"
        );
        text_faults(&text, "checks.md", "0.1.0", tag)
    };
    for line in [
        "git checkout --detach 521b75be2114ac6b7b60acac5163492b9ddc075e",
        "git checkout --detach <commit>",
    ] {
        assert_eq!(again(line), Vec::<String>::new(), "{line:?}");
    }
    assert_eq!(
        again("git checkout --detach 521b75be2114ac6b7b60acac5163492b9ddc075f"),
        [
            "checks.md: the commit 521b75be2114ac6b7b60acac5163492b9ddc075f under Run it again \
          is not 521b75be2114ac6b7b60acac5163492b9ddc075e"
        ]
    );
}

#[test]
fn the_document_of_uses_names_a_record_in_plain_text_and_in_emphasis() {
    let checks = "release/evidence/v0.1.0/checks.md";
    for text in [
        "The run stands in release/evidence/v0.1.0/checks.md.",
        "| local checks | `release/evidence/v0.1.0/checks.md` |",
        "The run stands in *release/evidence/v0.1.0/checks.md*.",
        "The run stands in _release/evidence/v0.1.0/checks.md_.",
        "The run stands in __release/evidence/v0.1.0/checks.md__, behind the tag.",
    ] {
        assert_eq!(record_paths(text), [checks], "{text:?} names one record");
    }
    for text in [
        "The table is release/evidence/v0.1.0/records.tsv.",
        "Each cut writes release/evidence/v<version>/ once.",
    ] {
        assert!(record_paths(text).is_empty(), "{text:?} names no record");
    }
}

/// The first case's reading on records written in the test's own scratch directory: a right table
/// passes, and each fault of a row, of its record or of a file that no row names reads its own
/// message.
#[test]
fn a_directory_of_records_reads_each_fault_of_a_row() {
    let tree = Path::new(env!("CARGO_TARGET_TMPDIR")).join("release-records");
    let at = tree.join(EVIDENCE).join("v0.1.0");
    // Writes the table of `rows` and, for each row of five cells, its record with the row's
    // version and commit; then removes `gone` and writes `extra`, and reads the tree's faults.
    let faults = |rows: &[&[&str]], gone: &str, extra: &str| {
        let _ = fs::remove_dir_all(&tree);
        fs::create_dir_all(&at).expect("the scratch directory is made");
        let lines: Vec<String> = rows.iter().map(|cells| cells.join("\t")).collect();
        let table = format!("{COLUMNS}\n{}\n", lines.join("\n"));
        fs::write(at.join(TABLE), table).expect("the table is written");
        for cells in rows {
            if let [_, version, commit, _, record] = cells[..] {
                let text = format!(
                    "## Release\nv{version}\n## Run\n{commit}\n- The platform: Linux, aarch64.\n\
                     ## Commands\n| Command | Status | Counts |\n|---|---|---|\n| `x` | 0 | |\n\
                     ## Run it again\n## What this record does not show\n"
                );
                fs::write(at.join(record), text).expect("the record is written");
            }
        }
        if !gone.is_empty() {
            fs::remove_file(at.join(gone)).expect("the record is removed");
        }
        if !extra.is_empty() {
            fs::write(at.join(extra), "").expect("the file is written");
        }
        evidence_faults(&tree)
    };
    let row = |n: u8, fault: &str| format!("release/evidence/v0.1.0/records.tsv, row {n}: {fault}");
    let (c, up) = ("c".repeat(40), "C".repeat(40));
    let checks = ["local checks", "0.1.0", &c, "Linux aarch64", "checks.md"];
    let recovery = ["recovery", "0.1.0", &c, "Linux aarch64", "recovery.md"];
    let upper_case = ["local checks", "0.1.0", &up, "Linux aarch64", "checks.md"];
    assert_eq!(faults(&[&checks, &recovery], "", ""), Vec::<String>::new());
    let cases: [(&[&[&str]], Vec<String>); 6] = [
        (
            &[&["local checks", "0.1.0", &c, "checks.md"]],
            vec![row(1, "expected 5 cells between tabs, found 4")],
        ),
        (
            &[&["observation", "0.1.0", &c, "Linux aarch64", "checks.md"]],
            vec![row(
                1,
                "\"observation\" is none of the kinds [\"local checks\", \"recovery\", \
                 \"rollback\", \"budgets\", \"rollback rehearsal\"]",
            )],
        ),
        (
            &[&["recovery", "0.1.0", &c, "Linux aarch64", "checks.md"]],
            vec![row(
                1,
                "the record of \"recovery\" is \"recovery.md\", where the row names \"checks.md\"",
            )],
        ),
        (
            &[&checks, &checks],
            vec![
                row(2, "the kind \"local checks\" stands in an earlier row"),
                row(
                    2,
                    "the record \"checks.md\" is the table or named by an earlier row",
                ),
            ],
        ),
        (
            &[&["local checks", "0.2.0", &c, "Linux aarch64", "checks.md"]],
            vec![row(1, "the version \"0.2.0\" is not the directory's")],
        ),
        (
            &[&upper_case],
            vec![row(1, &format!("\"{up}\" is not 40 lower-case hex digits"))],
        ),
    ];
    for (rows, due) in cases {
        assert_eq!(faults(rows, "", ""), due, "{rows:?}");
    }
    let gone = row(1, "release/evidence/v0.1.0/checks.md is no regular file");
    assert_eq!(faults(&[&checks], "checks.md", ""), [gone]);
    let extra = "release/evidence/v0.1.0/notes.md: no row of records.tsv names it";
    assert_eq!(faults(&[&checks], "", "notes.md"), [extra]);
    fs::remove_dir_all(&tree).expect("the scratch directory is removed");
}

/// A name that is no UTF-8, in `release/evidence` or in a version's directory, is a fault that
/// names its directory; where the file system refuses such a name, the case shows nothing.
#[test]
fn a_name_that_is_no_utf_8_is_a_fault_of_its_directory() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let tree = Path::new(env!("CARGO_TARGET_TMPDIR")).join("release-names");
    let at = tree.join(EVIDENCE).join("v0.1.0");
    let _ = fs::remove_dir_all(&tree);
    fs::create_dir_all(&at).expect("the scratch directory is made");
    fs::write(at.join(TABLE), format!("{COLUMNS}\n")).expect("the table is written");
    let dir = tree.join(EVIDENCE).join(OsStr::from_bytes(b"v0.2.\xff"));
    if fs::create_dir(&dir).is_ok() {
        let due = r#"release/evidence holds "v0.2.\xFF", a name that is no UTF-8"#;
        assert_eq!(evidence_faults(&tree), [due]);
        fs::remove_dir(&dir).expect("the directory is removed");
    }
    if fs::write(at.join(OsStr::from_bytes(b"\xff.md")), "").is_ok() {
        let due = r#"release/evidence/v0.1.0 holds "\xFF.md", a name that is no UTF-8"#;
        assert_eq!(evidence_faults(&tree), [due]);
    }
    fs::remove_dir_all(&tree).expect("the scratch directory is removed");
}

/// The document of uses is read through no link: a link at `docs` or at the document is its
/// fault, as one at `release` or at `release/evidence` is the records'.
#[test]
fn the_document_of_uses_is_read_through_no_link() {
    use std::os::unix::fs::symlink;
    let tree = Path::new(env!("CARGO_TARGET_TMPDIR")).join("release-links");
    let (elsewhere, docs) = (tree.join("elsewhere"), tree.join("docs"));
    let _ = fs::remove_dir_all(&tree);
    fs::create_dir_all(&elsewhere).expect("the scratch directory is made");
    fs::write(elsewhere.join("ADOPTION.md"), "# Adoption\n").expect("the document is written");
    let due = Err("docs/ADOPTION.md is reached through a link".to_owned());
    symlink("elsewhere", &docs).expect("the link is made");
    assert_eq!(adoption(&tree), due);
    fs::remove_file(&docs).expect("the link is removed");
    fs::create_dir(&docs).expect("the directory is made");
    symlink("../elsewhere/ADOPTION.md", tree.join(ADOPTION)).expect("the link is made");
    assert_eq!(adoption(&tree), due);
    fs::remove_file(tree.join(ADOPTION)).expect("the link is removed");
    fs::rename(elsewhere.join("ADOPTION.md"), tree.join(ADOPTION)).expect("the document moves");
    assert_eq!(adoption(&tree), Ok("# Adoption\n".to_owned()));
    fs::remove_dir_all(&tree).expect("the scratch directory is removed");
}

/// The table of what the project states of each release today, which stands on `main`, and its
/// first line, the names of its columns.
const STATUS: &str = "release/status.tsv";
const STATUS_COLUMNS: &str = "version\tcommit\tsubject\tstate\tissues";
/// The directory of the releases' notes, a file `v<version>.md` a release.
const NOTES: &str = "release/notes";

/// The faults of the status table of `tree`, by the rules that `docs/RELEASING.md` states under
/// "The status"; none where no table stands, as at a tag's tree. The table and the notes are read
/// through no link, and a listing of the notes that fails is a fault.
fn status_faults(tree: &Path) -> Vec<String> {
    if linked(tree, STATUS) {
        return vec![format!("{STATUS} is reached through a link")];
    }
    let text = match fs::read_to_string(tree.join(STATUS)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => return vec![format!("{STATUS}: {error}")],
    };
    if linked(tree, NOTES) {
        return vec![format!("{NOTES} is reached through a link")];
    }
    let entries = match listing(tree, NOTES) {
        Ok(entries) => entries,
        Err(fault) => return vec![fault],
    };
    let noted: Vec<&str> = entries
        .iter()
        .filter(|(name, is_dir)| !is_dir && !linked(tree, &format!("{NOTES}/{name}")))
        .filter_map(|(name, _)| name.strip_prefix('v')?.strip_suffix(".md"))
        .collect();
    status_row_faults(&text, &noted)
}

/// The faults of the status table's text, where `noted` are the versions whose notes stand: a
/// first line that is not the columns' names, and of each row its cells, its version, commit,
/// subject, state and issues, an earlier row of its subject for its version or at its commit, and a
/// kind's row that withdraws nothing or stands beside no row of its release at its commit.
fn status_row_faults(text: &str, noted: &[&str]) -> Vec<String> {
    let mut lines = text.split_terminator('\n');
    if lines.next() != Some(STATUS_COLUMNS) {
        return vec![format!(
            "{STATUS}: its first line is not {STATUS_COLUMNS:?}"
        )];
    }
    let rows: Vec<Vec<&str>> = lines.map(|line| line.split('\t').collect()).collect();
    let states = |rows: &[Vec<&str>], version: &str, subject: &str| {
        rows.iter()
            .any(|row| row.len() == 5 && row[0] == version && row[2] == subject)
    };
    let is_issue = |text: &str| {
        text.strip_prefix("issue ").is_some_and(|number| {
            !number.is_empty()
                && !number.starts_with('0')
                && number.bytes().all(|b| b.is_ascii_digit())
        })
    };
    let mut faults = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let mut fault = |text: String| faults.push(format!("{STATUS}, row {}: {text}", index + 1));
        let &[version, commit, subject, state, issues] = row.as_slice() else {
            let found = row.len();
            fault(format!("expected 5 cells between tabs, found {found}"));
            continue;
        };
        if !noted.contains(&version) {
            fault(format!("no notes stand for the version {version:?}"));
        }
        if !is_hex(commit, 40) {
            fault(format!("{commit:?} is not 40 lower-case hex digits"));
        }
        let of_release = subject == "release";
        if !of_release && !KINDS.iter().any(|(kind, _)| *kind == subject) {
            fault(format!("{subject:?} is neither \"release\" nor a kind"));
        }
        let at_commit = |row: &Vec<&str>| row[1..].starts_with(&[commit, subject]);
        if states(&rows[..index], version, subject) {
            fault(format!("an earlier row states {subject:?} of {version:?}"));
        } else if rows[..index].iter().any(at_commit) {
            fault(format!("an earlier row states {subject:?} at {commit:?}"));
        }
        let release = [version, commit, "release"];
        if !of_release && !rows.iter().any(|row| row.starts_with(&release)) {
            fault(format!("no row states release {version:?} at its commit"));
        }
        match state {
            "current" if !of_release => {
                fault("a kind's row stands only to withdraw its record".to_owned());
            }
            "current" if issues != "-" && !issues.split(", ").all(is_issue) => fault(format!(
                "a current row's issues are \"-\" or each `issue <number>`, not {issues:?}"
            )),
            "withdrawn" if !is_issue(issues) => fault(format!(
                "a withdrawn row's issues are one `issue <number>`, not {issues:?}"
            )),
            "current" | "withdrawn" => {}
            _ => fault(format!(
                "{state:?} is neither \"current\" nor \"withdrawn\""
            )),
        }
    }
    faults
}

/// The status table that stands in the tree holds to its form. A tree with no table passes, since
/// a tag's tree may hold none.
#[test]
fn the_status_table_states_releases_whose_notes_stand() {
    assert_eq!(status_faults(&tree()), Vec::<String>::new());
}

/// The reader's check holds a table to the column names and the kinds of this file: a kind that
/// the rules take and the check does not would have each reader's check read `missing`.
#[test]
fn the_readers_check_reads_the_columns_and_the_kinds_of_the_rules() {
    let check = fs::read_to_string(tree().join("release/status.sh")).expect("the check stands");
    let kinds = KINDS
        .map(|(kind, file)| format!("{kind}={file}\n"))
        .concat();
    let columns = STATUS_COLUMNS;
    for due in [
        format!("\nNAMES='{columns}'\nRECORD_NAMES='{COLUMNS}'\n"),
        format!("\nKINDS='\n{kinds}'\n"),
    ] {
        assert!(check.contains(&due), "release/status.sh lacks {due}");
    }
}

/// Rows inside the rules pass, and one planted row, listing or link against each rule reads its
/// fault, on a scratch tree that holds the notes of 0.1.0 and of 0.4.0 alone, a directory in the
/// place of the notes of 0.2.0 and a link in the place of the notes of 0.3.0.
#[test]
fn a_status_table_reads_each_fault_of_a_row() {
    use std::os::unix::fs::symlink;
    let scratch = TempDir::new();
    let tree = scratch.path();
    let notes = tree.join(NOTES);
    fs::create_dir_all(&notes).expect("the scratch directory is made");
    assert_eq!(status_faults(tree), Vec::<String>::new(), "no table");
    fs::write(notes.join("v0.1.0.md"), "").expect("the notes are written");
    fs::write(notes.join("v0.4.0.md"), "").expect("the notes are written");
    fs::create_dir(notes.join("v0.2.0.md")).expect("the directory is made");
    symlink("v0.1.0.md", notes.join("v0.3.0.md")).expect("the link is made");
    let text = |text: &str| {
        fs::write(tree.join(STATUS), text).expect("the table is written");
        status_faults(tree)
    };
    let faults = |rows: &[&[&str]]| {
        let lines: Vec<String> = rows.iter().map(|cells| cells.join("\t")).collect();
        text(&format!("{STATUS_COLUMNS}\n{}\n", lines.join("\n")))
    };
    let row = |n: u8, fault: &str| format!("release/status.tsv, row {n}: {fault}");
    let (c, up) = ("c".repeat(40), "C".repeat(40));
    let release = |state, issues| ["0.1.0", c.as_str(), "release", state, issues];
    let current = release("current", "-");
    let limited = release("current", "issue 12, issue 133");
    let withdrawn = release("withdrawn", "issue 133");
    let record = ["0.1.0", &c, "recovery", "withdrawn", "issue 133"];
    // Another release's rows, of a record as well: a row is told by its version and its subject.
    let d = "d".repeat(40);
    let later = ["0.4.0", &d, "release", "current", "-"];
    let other = ["0.4.0", &d, "recovery", "withdrawn", "issue 133"];
    let inside: [&[&[&str]]; 5] = [
        &[&current],
        &[&limited],
        &[&withdrawn],
        &[&current, &record],
        &[&current, &later, &record, &other],
    ];
    for rows in inside {
        assert_eq!(faults(rows), Vec::<String>::new(), "{rows:?}");
    }
    for issues in ["", "issue 1,issue 2", "issue 01", "-, issue 1"] {
        let due =
            format!("a current row's issues are \"-\" or each `issue <number>`, not {issues:?}");
        assert_eq!(faults(&[&release("current", issues)]), [row(1, &due)]);
    }
    for issues in ["-", "issue 12a", "issue ", "issue 1, issue 2"] {
        let due = format!("a withdrawn row's issues are one `issue <number>`, not {issues:?}");
        assert_eq!(faults(&[&release("withdrawn", issues)]), [row(1, &due)]);
    }
    let more = ["0.1.0", &c, "release", "current", "-", "more"];
    let cases: [(&[&str], &str); 8] = [
        (&current[..4], "expected 5 cells between tabs, found 4"),
        (&more, "expected 5 cells between tabs, found 6"),
        (
            &["0.2.0", &c, "release", "current", "-"],
            "no notes stand for the version \"0.2.0\"",
        ),
        (
            &["0.3.0", &c, "release", "current", "-"],
            "no notes stand for the version \"0.3.0\"",
        ),
        (
            &["0.1.0", &up, "release", "current", "-"],
            &format!("{up:?} is not 40 lower-case hex digits"),
        ),
        (
            &["0.1.0", &c[..39], "release", "current", "-"],
            &format!("{:?} is not 40 lower-case hex digits", &c[..39]),
        ),
        (
            &release("yanked", "-"),
            "\"yanked\" is neither \"current\" nor \"withdrawn\"",
        ),
        (&record, "no row states release \"0.1.0\" at its commit"),
    ];
    for (cells, due) in cases {
        assert_eq!(faults(&[cells]), [row(1, due)], "{cells:?}");
    }
    let kept = ["0.1.0", &c, "recovery", "current", "-"];
    let observed = ["0.1.0", &c, "observation", "withdrawn", "issue 1"];
    let elsewhere = ["0.1.0", &"d".repeat(40), "recovery", "withdrawn", "issue 1"];
    let second: [(&[&str], &str); 5] = [
        (&withdrawn, "an earlier row states \"release\" of \"0.1.0\""),
        (&kept, "a kind's row stands only to withdraw its record"),
        (&other, "no row states release \"0.4.0\" at its commit"),
        (&elsewhere, "no row states release \"0.1.0\" at its commit"),
        (
            &observed,
            "\"observation\" is neither \"release\" nor a kind",
        ),
    ];
    for (cells, due) in second {
        assert_eq!(faults(&[&current, cells]), [row(2, due)], "{cells:?}");
    }
    let same = ["0.4.0", &c, "release", "withdrawn", "issue 1"];
    let due = format!("an earlier row states \"release\" at {c:?}");
    assert_eq!(faults(&[&current, &same]), [row(2, &due)]);
    let first = format!("{STATUS}: its first line is not {STATUS_COLUMNS:?}");
    assert_eq!(text("version\tcommit\n"), [first]);

    // The table and the notes' directory are read through no link, and a listing of the notes that
    // fails is a fault.
    assert_eq!(faults(&[&current]), Vec::<String>::new());
    let elsewhere = tree.join("elsewhere");
    fs::rename(&notes, &elsewhere).expect("the notes move");
    let found = status_faults(tree);
    let unlisted = "release/notes does not list: ";
    assert!(
        found.len() == 1 && found[0].starts_with(unlisted),
        "{found:?}"
    );
    symlink("../elsewhere", &notes).expect("the link is made");
    let due = |at: &str| [format!("{at} is reached through a link")];
    assert_eq!(status_faults(tree), due("release/notes"));
    fs::rename(tree.join(STATUS), elsewhere.join("status.tsv")).expect("the table moves");
    symlink("../elsewhere/status.tsv", tree.join(STATUS)).expect("the link is made");
    assert_eq!(status_faults(tree), due("release/status.tsv"));
}
