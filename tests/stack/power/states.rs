//! The replay of a record of `strace` on the update's directory, and the crash states that the
//! model of the least that `fsync(2)` promises names behind each op. The section "A loss of
//! power" of `docs/VERIFICATION.md` states the ops, the refusals and the model as this module
//! holds them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The calls that the recorder keeps: each that makes, writes, cuts, links, renames or removes a
/// file or a directory, or syncs one. [`op`] reads the names it knows and refuses every other
/// one that touches the update's directory, so each name it can meet stands here. A name marked
/// `?` is a legacy form that a platform may lack.
pub const TRACED: &str = "trace=openat,?open,?creat,mkdirat,?mkdir,write,writev,linkat,?link,\
                          unlinkat,?unlink,?rmdir,fsync,fdatasync,ftruncate,truncate,renameat2,\
                          ?renameat,?rename,symlinkat,?symlink,mknodat,?mknod,pwrite64,pwritev,\
                          pwritev2,fallocate,copy_file_range,sendfile,splice,sync_file_range";

/// The most bytes of one file that the case reads, of the record and of each file of the
/// update's directory, and of each content the model builds; a file above it fails the case by
/// its name. The recorded update's largest write is 1,061 bytes and its record about 1.4 MB.
pub const MOST: usize = 1 << 24;

/// A tree below the update's directory: each path relative to it, with a file's bytes, or
/// `None` for a directory.
pub type Tree = BTreeMap<String, Option<Vec<u8>>>;

/// A link to one of the names the replay was given: the bytes of the file it names at the link,
/// and the first crash point from which they stand in every state, the one behind the first
/// sync of its directory that follows the link, or the record's last where none does.
pub struct Publication {
    pub name: String,
    pub bytes: Vec<u8>,
    pub from: usize,
}

/// The crash states of one record.
pub struct Replay {
    /// Each op, with its paths relative to the update's directory and the process id in a
    /// staging file's name replaced.
    pub steps: Vec<String>,
    /// For each crash point, the states it names, as indices into `states`: point 0 stands
    /// ahead of the first op, point `k` behind op `k - 1`.
    pub points: Vec<Vec<usize>>,
    /// The distinct states.
    pub states: Vec<Tree>,
    pub published: Vec<Publication>,
}

/// One op of the record on the update's directory.
enum Op {
    MakeDir(String),
    Open {
        path: String,
        create: bool,
        cut: bool,
    },
    Append(String, Vec<u8>),
    Link(String, String),
    /// A rename of the first name onto the second, which it may replace where `replace` holds:
    /// two changes, the second name's and the first's, which are one choice where one
    /// directory holds both names.
    Rename {
        from: String,
        to: String,
        replace: bool,
    },
    Remove(String),
    /// A sync, by `fdatasync` where `data` holds, which makes no entry durable.
    Sync {
        path: String,
        data: bool,
    },
}

impl Op {
    fn paths(&self) -> Vec<&str> {
        match self {
            Op::Link(from, to) | Op::Rename { from, to, .. } => vec![from, to],
            Op::MakeDir(path)
            | Op::Open { path, .. }
            | Op::Append(path, _)
            | Op::Remove(path)
            | Op::Sync { path, .. } => vec![path],
        }
    }

    /// Whether `self` and `other` touch one entry: a path that both name, or a directory that
    /// one syncs and in which the other makes, links or removes a name.
    fn meets(&self, other: &Op) -> bool {
        let parent = |path: &str| path.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
        let changed = |op: &Op| match op {
            Op::MakeDir(path)
            | Op::Open {
                path, create: true, ..
            }
            | Op::Remove(path) => vec![path.clone()],
            Op::Link(_, to) => vec![to.clone()],
            Op::Rename { from, to, .. } => vec![from.clone(), to.clone()],
            _ => Vec::new(),
        };
        let syncs = |op: &Op, under: &Op| match op {
            Op::Sync { path, .. } => changed(under)
                .iter()
                .any(|name| !name.is_empty() && parent(name) == *path),
            _ => false,
        };
        let shared = self.paths().iter().any(|p| other.paths().contains(p));
        shared || syncs(self, other) || syncs(other, self)
    }
}

/// The record's lines on which a call started and ended, counted from 0.
type Lines = (usize, usize);

/// One whole call of the record: the lines on which it started and ended, its name, its
/// arguments and what it returned.
struct Call {
    lines: Lines,
    name: String,
    args: Vec<String>,
    ret: String,
}

/// Reads the record's calls, each split call joined at the line that ends it. Refuses, with its
/// line, what is no whole record: a line that is no call, signal or exit of a process id, a
/// resume of no call or of a call of another name, a call of a process ahead of its last one's
/// end, and a call that never ended.
fn calls(record: &str) -> Result<Vec<Call>, String> {
    let mut unfinished: HashMap<&str, (usize, String)> = HashMap::new();
    let mut calls = Vec::new();
    for (at, line) in record.lines().enumerate() {
        let refused = |what: &str| format!("line {}: {what}", at + 1);
        let (pid, text) = line.trim_start().split_once(' ').unwrap_or_default();
        let text = text.trim_start();
        if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
            return Err(refused("a line that is no call"));
        }
        let notice = |mark: &str| text.starts_with(mark) && text.ends_with(mark.trim_end());
        if notice("--- ") || notice("+++ ") {
            continue;
        }
        let resume = text.strip_prefix("<... ");
        if resume.is_none() && unfinished.contains_key(pid) {
            return Err(refused("a second start of one process"));
        }
        let (from, text) = if let Some(rest) = resume {
            let (name, rest) = rest.split_once(" resumed>").unwrap_or_default();
            let Some((from, head)) = unfinished.remove(pid) else {
                return Err(refused("a resume of no call"));
            };
            if head.split_once('(').map(|(started, _)| started) != Some(name) {
                return Err(refused("a resume of another call"));
            }
            (from, format!("{head}{rest}"))
        } else if let Some(head) = text.strip_suffix(" <unfinished ...>") {
            unfinished.insert(pid, (at, head.to_owned()));
            continue;
        } else {
            (at, text.to_owned())
        };
        let call = text.split_once('(').and_then(|(name, rest)| {
            let equals = rest.rfind(" = ")?;
            let args = split(rest[..equals].trim_end().strip_suffix(')')?)?;
            let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
            (!name.is_empty() && name.bytes().all(word)).then(|| Call {
                lines: (from, at),
                name: name.to_owned(),
                args,
                ret: rest[equals + 3..].trim().to_owned(),
            })
        });
        calls.push(call.ok_or_else(|| refused("a line that is no call"))?);
    }
    match unfinished.values().map(|(from, _)| from).min() {
        Some(from) => Err(format!("line {}: a call that never ended", from + 1)),
        None => Ok(calls),
    }
}

/// Splits a call's arguments at each comma outside a string and outside `<>`, `[]` and `{}`;
/// none where a string or a bracket does not close. Under `-xx` a string holds no quote of its
/// own, which `strace` writes as `\x22`; the `=>` between a value as it was given and as it
/// came back is no bracket.
fn split(args: &str) -> Option<Vec<String>> {
    let (mut parts, mut part) = (Vec::new(), String::new());
    let (mut depth, mut quoted) = (0i32, false);
    for c in args.chars() {
        match c {
            '"' => quoted = !quoted,
            '<' | '[' | '{' if !quoted => depth += 1,
            '>' if !quoted && part.ends_with('=') => {}
            '>' | ']' | '}' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push(std::mem::take(&mut part).trim().to_owned());
                continue;
            }
            _ => {}
        }
        if depth < 0 {
            return None;
        }
        part.push(c);
    }
    parts.push(part.trim().to_owned());
    (!quoted && depth == 0).then_some(parts)
}

/// The bytes of a string's body as `strace -xx` prints it, each byte as `\xHH`.
fn unescape(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let hex = rest.strip_prefix("\\x").and_then(|hex| hex.get(..2));
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                rest = &rest[4..];
            }
            None => {
                bytes.extend(c.to_string().as_bytes());
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    bytes
}

/// The bytes of every string in `arg`, in their order; a string that `strace` cut stands as far
/// as it printed it.
fn strings(arg: &str) -> Vec<u8> {
    arg.split('"')
        .skip(1)
        .step_by(2)
        .flat_map(unescape)
        .collect()
}

/// The path that `-y` shows for an fd, as in `3</a/b>` or `AT_FDCWD</a>`, also where the mark
/// `(deleted)` of a file whose name was removed stands behind it.
fn fd_path(arg: &str) -> Option<String> {
    let (_, path) = arg.split_once('<')?;
    let path = path.strip_suffix("(deleted)").unwrap_or(path);
    String::from_utf8(unescape(path.strip_suffix('>')?)).ok()
}

/// The path of the string argument `path`, read against the directory of `dirfd` where it is
/// relative; `None` for a relative path with no directory shown, and for a string that is no
/// UTF-8 text.
fn at(dirfd: &str, path: &str) -> Option<String> {
    against(dirfd, String::from_utf8(strings(path)).ok()?)
}

/// `path`, read against the directory of `dirfd` where it is relative; `None` where that shows
/// no directory.
fn against(dirfd: &str, path: String) -> Option<String> {
    if path.starts_with('/') {
        return Some(path);
    }
    Some(format!("{}/{path}", fd_path(dirfd)?))
}

/// `path`, read with its `.` and `..` taken as they are spelled, relative to `root`: `Some("")`
/// for the root itself and `None` outside it.
fn inside(root: &str, path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let path = format!("/{}", parts.join("/"));
    match path.strip_prefix(root)? {
        "" => Some(String::new()),
        rest => rest.strip_prefix('/').map(str::to_owned),
    }
}

/// The op of one call on the update's directory at `root`: none for a failed call. A call whose
/// return the record does not show, as of a process that ended inside it, may have run: it is
/// refused where it would be an op of the directory or cannot be placed. A sync or a rename that
/// returned other than 0 or a failure is refused wherever it lies: no such return is theirs.
fn op(call: &Call, root: &str) -> Result<Option<Op>, String> {
    let ret = call.ret.split(['<', ' ']).next().unwrap_or_default();
    let zero = ["fsync", "fdatasync", "rename", "renameat", "renameat2"];
    match ret.parse::<usize>() {
        Ok(count) if count > 0 && zero.contains(&call.name.as_str()) => {
            Err(format!("a call {} that returned {count}", call.name))
        }
        Ok(count) => placed(call, root, count),
        Err(_) if ret == "-1" => Ok(None),
        Err(_) => match placed(call, root, 0) {
            Ok(None) => Ok(None),
            _ => Err(format!(
                "a call {} whose return the record does not show",
                call.name
            )),
        },
    }
}

/// The op of one call that returned `count`: none for a call outside the directory, a copy out
/// of it and an open that neither makes nor cuts a file. A call that the replay does not know
/// and that touches the directory is refused, and so is a known one between the directory and
/// outside or on a path it cannot place, and a write into the directory whose bytes the record
/// cut.
fn placed(call: &Call, root: &str, count: usize) -> Result<Option<Op>, String> {
    let arg = |i: usize| call.args.get(i).map_or("", String::as_str);
    let name = call.name.as_str();
    let paths = match name {
        "openat" | "open" | "creat" => vec![fd_path(&call.ret)],
        "mkdirat" | "unlinkat" => vec![at(arg(0), arg(1))],
        "mkdir" | "unlink" | "rmdir" => vec![at("", arg(0))],
        "linkat" => vec![at(arg(0), arg(1)), at(arg(2), arg(3))],
        "link" => vec![at("", arg(0)), at("", arg(1))],
        "renameat2" if !matches!(arg(4), "0" | "RENAME_NOREPLACE") => return unknown(call, root),
        "renameat2" | "renameat" => vec![at(arg(0), arg(1)), at(arg(2), arg(3))],
        "rename" => vec![at("", arg(0)), at("", arg(1))],
        "write" | "writev" | "fsync" | "fdatasync" => vec![fd_path(arg(0))],
        "copy_file_range" | "splice" => return into(call, arg(2), root),
        "sendfile" | "ftruncate" | "fallocate" | "sync_file_range" | "pwrite64" | "pwritev"
        | "pwritev2" => return into(call, arg(0), root),
        _ => return unknown(call, root),
    };
    if paths.iter().any(Option::is_none) {
        return Err(format!("a call {name} on a path the replay cannot place"));
    }
    let rel: Vec<Option<String>> = paths.iter().flatten().map(|p| inside(root, p)).collect();
    if rel.iter().all(Option::is_none) {
        return Ok(None);
    }
    let gone = |arg: &String| arg.ends_with(">(deleted)");
    if call.args.iter().chain([&call.ret]).any(gone) {
        return Err(format!("a call {name} through a name that was removed"));
    }
    let Some(mut rel) = rel.into_iter().collect::<Option<Vec<String>>>() else {
        return Err(format!(
            "a call {name} between the update's directory and outside"
        ));
    };
    let path = rel.remove(0);
    Ok(Some(match name {
        "openat" | "open" | "creat" => {
            let flags = match name {
                "creat" => "O_CREAT|O_TRUNC",
                "open" => arg(1),
                _ => arg(2),
            };
            let (create, cut) = (flags.contains("O_CREAT"), flags.contains("O_TRUNC"));
            if !create && !cut {
                return Ok(None);
            }
            Op::Open { path, create, cut }
        }
        "mkdirat" | "mkdir" => Op::MakeDir(path),
        "unlinkat" | "unlink" | "rmdir" => Op::Remove(path),
        "linkat" | "link" => Op::Link(path, rel.remove(0)),
        "renameat2" | "renameat" | "rename" => Op::Rename {
            from: path,
            to: rel.remove(0),
            replace: arg(4) != "RENAME_NOREPLACE",
        },
        "write" | "writev" => {
            let mut bytes = strings(arg(1));
            if arg(1).contains("\"...") || bytes.len() < count {
                let at = public(&path);
                return Err(format!("a call {name} whose bytes the record cut, at {at}"));
            }
            bytes.truncate(count);
            Op::Append(path, bytes)
        }
        "fsync" | "fdatasync" => Op::Sync {
            path,
            data: name == "fdatasync",
        },
        _ => unreachable!("the call {name} has paths and no op"),
    }))
}

/// A call that the replay does not know and that changes the file of one fd, `to`, alone, as a
/// copy between two fds changes its destination: refused where that file lies in the update's
/// directory or cannot be placed, passed where it lies outside, whatever else the call names.
fn into(call: &Call, to: &str, root: &str) -> Result<Option<Op>, String> {
    let Some(to) = fd_path(to) else {
        return Err(format!(
            "a call {} on a path the replay cannot place",
            call.name
        ));
    };
    match inside(root, &to) {
        Some(to) => Err(format!(
            "a call {} into {} that the replay does not know",
            call.name,
            public(&to)
        )),
        None => Ok(None),
    }
}

/// Refuses a call that the replay does not know where an fd or a path it names lies in the
/// update's directory, or where it names a relative path with no directory shown, which reads
/// against the working directory: the worker's is the update's directory. An `AT_FDCWD` alone
/// does not count, since it is that directory. An fd whose shown path it cannot read is refused
/// as well, and a string that is no UTF-8 text is placed by its bytes as far as they are text.
fn unknown(call: &Call, root: &str) -> Result<Option<Op>, String> {
    let touches = call.args.iter().enumerate().any(|(i, arg)| {
        let path = match arg.as_bytes().first() {
            Some(b'"') => {
                let text = String::from_utf8_lossy(&strings(arg)).into_owned();
                let named = !text.is_empty();
                match against(i.checked_sub(1).map_or("", |i| &call.args[i]), text) {
                    Some(path) => path,
                    None => return named,
                }
            }
            _ if arg.starts_with("AT_FDCWD") => return false,
            _ => match fd_path(arg) {
                Some(path) => path,
                None => return arg.contains('<'),
            },
        };
        inside(root, &path).is_some()
    });
    match touches {
        true => Err(format!(
            "a call {} that the replay does not know",
            call.name
        )),
        false => Ok(None),
    }
}

/// The record's ops on the update's directory, in their order, each with the record's lines on
/// which it started and ended. Two calls on one entry that overlap are refused, and so is a
/// change or a write that began ahead of a sync's return and ended behind it, whatever the sync
/// names: it would be placed behind a sync that it may stand ahead of.
fn ops(record: &str, root: &str) -> Result<Vec<(Lines, Op)>, String> {
    let mut ops: Vec<(Lines, Op)> = Vec::new();
    for call in calls(record)? {
        let (from, to) = call.lines;
        let line = |error: String| format!("line {}: {error}", to + 1);
        let Some(op) = op(&call, root).map_err(line)? else {
            continue;
        };
        let change = !matches!(op, Op::Sync { .. });
        let overlaps = |((start, end), other): &(Lines, Op)| {
            let around = change && matches!(other, Op::Sync { .. });
            *start <= to && from <= *end && (around || other.meets(&op))
        };
        if let Some((_, other)) = ops.iter().find(|entry| overlaps(entry)) {
            let both = [&op, other].map(|op| {
                op.paths()
                    .iter()
                    .map(|p| public(p))
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            return Err(line(format!(
                "two calls overlap, on {} and on {}",
                both[0], both[1]
            )));
        }
        ops.push((call.lines, op));
    }
    Ok(ops)
}

/// `path` as the case prints it: `.` for the update's directory, and the process id in a
/// staging file's name replaced.
fn public(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let staging = ".result-staging-";
    let part = |part: &str| match part.strip_prefix(staging).and_then(|r| r.split_once('-')) {
        Some((_, n)) => format!("{staging}<pid>-{n}"),
        None => part.to_owned(),
    };
    path.split('/').map(part).collect::<Vec<_>>().join("/")
}

/// A node of the model: a directory, or a file with its content whole, as last synced, and each
/// content it held behind a cut or a write since, in order, the last whole.
#[derive(Default)]
struct Node {
    dir: bool,
    whole: Vec<u8>,
    synced: Vec<u8>,
    between: Vec<Vec<u8>>,
}

/// A change of an entry: the name `name` in the directory `dir` comes to name the node `to`, or
/// goes where `to` is none. It is open until a sync of its directory. `choice` is the change
/// whose choice it follows: itself, or the first of the two changes of a rename inside one
/// directory.
struct Change {
    dir: usize,
    name: String,
    to: Option<usize>,
    open: bool,
    choice: usize,
}

/// A crash point: how many changes were made ahead of it, the open ones, and each node's contents
/// there: as last synced, then each it held since, the last whole.
struct Point {
    made: usize,
    open: BTreeSet<usize>,
    contents: Vec<Vec<Vec<u8>>>,
}

/// The directory as the ops leave it: its nodes, node 0 its top, the names that stood ahead of
/// the first op, durable, the names now and the changes in their order.
struct Model {
    nodes: Vec<Node>,
    base: BTreeMap<(usize, String), usize>,
    names: BTreeMap<(usize, String), usize>,
    changes: Vec<Change>,
}

impl Model {
    fn new(before: &Tree) -> Result<Model, String> {
        let mut model = Model {
            nodes: Vec::new(),
            base: BTreeMap::new(),
            names: BTreeMap::new(),
            changes: Vec::new(),
        };
        model.add(true);
        for (path, file) in before {
            let (dir, name, _) = model.entry(path)?;
            let node = model.add(file.is_none());
            let content = file.clone().unwrap_or_default();
            model.nodes[node].whole = content.clone();
            model.nodes[node].synced = content;
            model.names.insert((dir, name), node);
        }
        model.base = model.names.clone();
        Ok(model)
    }

    /// The directory that holds `path`, the last name of `path`, and the node it names now.
    fn entry(&self, path: &str) -> Result<(usize, String, Option<usize>), String> {
        let mut dir = 0;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let node = self.names.get(&(dir, part.to_owned())).copied();
            if parts.peek().is_none() {
                return Ok((dir, part.to_owned(), node));
            }
            match node {
                Some(node) if self.nodes[node].dir => dir = node,
                _ => break,
            }
        }
        Err(format!("no directory on the path {}", public(path)))
    }

    fn node(&self, path: &str) -> Result<usize, String> {
        match path {
            "" => Ok(0),
            _ => self
                .entry(path)?
                .2
                .ok_or(format!("nothing at {}", public(path))),
        }
    }

    fn change(&mut self, dir: usize, name: String, to: Option<usize>) {
        match to {
            Some(node) => self.names.insert((dir, name.clone()), node),
            None => self.names.remove(&(dir, name.clone())),
        };
        self.changes.push(Change {
            dir,
            name,
            to,
            open: true,
            choice: self.changes.len(),
        });
    }

    fn add(&mut self, dir: bool) -> usize {
        let node = Node::default();
        self.nodes.push(Node { dir, ..node });
        self.nodes.len() - 1
    }

    /// Keeps the content that a cut or a write left as one the file held since its last sync.
    fn wrote(&mut self, node: usize) {
        let node = &mut self.nodes[node];
        node.between.push(node.whole.clone());
    }

    /// Applies `op`, and describes it where it changes the directory.
    fn apply(&mut self, op: &Op) -> Result<Option<String>, String> {
        let step = match op {
            Op::MakeDir(path) => {
                let (dir, name, None) = self.entry(path)? else {
                    return Err(format!("a directory made over {}", public(path)));
                };
                let node = self.add(true);
                self.change(dir, name, Some(node));
                format!("mkdir {}", public(path))
            }
            Op::Open { path, create, cut } => match self.entry(path)? {
                (_, _, Some(node)) if *cut && !self.nodes[node].dir => {
                    self.nodes[node].whole.clear();
                    self.wrote(node);
                    format!("cut {}", public(path))
                }
                (_, _, Some(_)) => return Ok(None),
                (dir, name, None) if *create => {
                    let node = self.add(false);
                    self.change(dir, name, Some(node));
                    format!("make {}", public(path))
                }
                _ => return Err(format!("an open of no file at {}", public(path))),
            },
            Op::Append(path, bytes) => {
                let node = self.file(path)?;
                if self.nodes[node].whole.len() + bytes.len() > MOST {
                    return Err(format!("a content of {} above {MOST} bytes", public(path)));
                }
                self.nodes[node].whole.extend(bytes);
                self.wrote(node);
                format!("write {}", public(path))
            }
            Op::Link(from, to) => {
                let node = self.file(from)?;
                let (dir, name, None) = self.entry(to)? else {
                    return Err(format!("a link over {}", public(to)));
                };
                self.change(dir, name, Some(node));
                format!("link {} {}", public(from), public(to))
            }
            Op::Rename { from, to, replace } => {
                let node = self.file(from)?;
                let (dir, name, old) = self.entry(to)?;
                match old {
                    // The kernel fails a rename that keeps a name that stands ahead of reading
                    // which file it names.
                    Some(old) if !*replace || self.nodes[old].dir => {
                        return Err(format!("a rename over {}", public(to)));
                    }
                    // A rename between two names of one file changes nothing.
                    Some(old) if old == node => return Ok(None),
                    _ => {}
                }
                let (from_dir, from_name, _) = self.entry(from)?;
                self.change(dir, name, Some(node));
                self.change(from_dir, from_name, None);
                if from_dir == dir {
                    let last = self.changes.len() - 1;
                    self.changes[last].choice = last - 1;
                }
                format!("rename {} {}", public(from), public(to))
            }
            Op::Remove(path) => {
                let (dir, name, Some(_)) = self.entry(path)? else {
                    return Err(format!("a removal of nothing at {}", public(path)));
                };
                self.change(dir, name, None);
                format!("remove {}", public(path))
            }
            Op::Sync { path, data } => {
                let node = self.node(path)?;
                if self.nodes[node].dir {
                    if *data {
                        return Err(format!("an fdatasync of the directory {}", public(path)));
                    }
                    for change in self.changes.iter_mut().filter(|c| c.dir == node) {
                        change.open = false;
                    }
                    format!("sync the directory {}", public(path))
                } else {
                    self.nodes[node].synced = self.nodes[node].whole.clone();
                    self.nodes[node].between.clear();
                    format!("sync {}", public(path))
                }
            }
        };
        Ok(Some(step))
    }

    fn file(&self, path: &str) -> Result<usize, String> {
        let node = self.node(path)?;
        match self.nodes[node].dir {
            true => Err(format!("a file's op on the directory {}", public(path))),
            false => Ok(node),
        }
    }

    /// The file whose content `op` writes, cuts, syncs or gives a further name, under whatever
    /// name.
    fn content(&self, op: &Op) -> Option<usize> {
        let (Op::Append(path, _)
        | Op::Open {
            path, cut: true, ..
        }
        | Op::Sync { path, .. }
        | Op::Link(path, _)
        | Op::Rename { from: path, .. }) = op
        else {
            return None;
        };
        self.file(path).ok()
    }

    fn point(&self) -> Point {
        Point {
            made: self.changes.len(),
            open: (0..self.changes.len())
                .filter(|&c| self.changes[c].open)
                .collect(),
            contents: self
                .nodes
                .iter()
                .map(|n| [&n.synced].into_iter().chain(&n.between).cloned().collect())
                .collect(),
        }
    }

    /// The tree at `point` with each closed change and each open one whose choice `with` takes,
    /// and each file with its content at the place `version` gives among its contents there, the
    /// last beyond them.
    fn tree(
        &self,
        point: &Point,
        with: &dyn Fn(usize) -> bool,
        version: &dyn Fn(usize) -> usize,
    ) -> Tree {
        let mut names = self.base.clone();
        for (at, change) in self.changes[..point.made].iter().enumerate() {
            if point.open.contains(&at) && !with(change.choice) {
                continue;
            }
            let key = (change.dir, change.name.clone());
            match change.to {
                Some(node) => names.insert(key, node),
                None => names.remove(&key),
            };
        }
        let (mut tree, mut dirs) = (Tree::new(), vec![(0, String::new())]);
        while let Some((dir, prefix)) = dirs.pop() {
            let entries = names
                .range((dir, String::new())..)
                .take_while(|(key, _)| key.0 == dir);
            for ((_, name), &node) in entries {
                let path = match prefix.as_str() {
                    "" => name.clone(),
                    _ => format!("{prefix}/{name}"),
                };
                let contents = &point.contents[node];
                let file = match self.nodes[node].dir {
                    true => {
                        dirs.push((node, path.clone()));
                        None
                    }
                    false => Some(contents[version(node).min(contents.len() - 1)].clone()),
                };
                tree.insert(path, file);
            }
        }
        tree
    }

    /// The states that the model names at `point`.
    fn states(&self, point: &Point) -> Vec<Tree> {
        let (none, all) = (|_| false, |_| true);
        let (synced, whole) = (|_| 0, |_| usize::MAX);
        let mut states = vec![
            self.tree(point, &none, &synced),
            self.tree(point, &none, &whole),
            self.tree(point, &all, &synced),
            self.tree(point, &all, &whole),
        ];
        for &open in point.open.iter().filter(|&&c| self.changes[c].choice == c) {
            let with = self.makers(point, open);
            states.push(self.tree(point, &|c| with.contains(&c), &synced));
            states.push(self.tree(point, &|c| c != open, &whole));
            // Less a rename inside one directory, and less its source's create where it is open.
            let source = self.changes[..point.made].get(open + 1);
            if let Some(s) = source.filter(|s| s.choice == open) {
                let key = |c: &Change| (c.dir, &c.name) == (s.dir, &s.name);
                let made = self.changes[..open].iter().rposition(key);
                let made = made.filter(|&m| self.changes[m].to.is_some());
                if let Some(m) = made.filter(|m| point.open.contains(m)) {
                    let choice = self.changes[m].choice;
                    states.push(self.tree(point, &|c| c != open && c != choice, &whole));
                }
            }
        }
        // Each content held since the last sync, on the least end and on the most end.
        for (node, contents) in point.contents.iter().enumerate() {
            for at in 1..contents.len() {
                let at = |n| if n == node { at } else { 0 };
                states.push(self.tree(point, &none, &at));
            }
            for at in 0..contents.len() - 1 {
                let at = |n| if n == node { at } else { usize::MAX };
                states.push(self.tree(point, &all, &at));
            }
        }
        states
    }

    /// The open choice `open` with the open changes at `point` that made the directories on its
    /// path.
    fn makers(&self, point: &Point, open: usize) -> BTreeSet<usize> {
        let (mut with, mut dir) = (BTreeSet::from([open]), self.changes[open].dir);
        let made = &self.changes[..point.made];
        while let Some(maker) = made.iter().position(|c| c.to == Some(dir)) {
            if point.open.contains(&maker) {
                with.insert(maker);
            }
            dir = made[maker].dir;
        }
        with
    }
}

/// Replays `record` on the update's directory at `root`, which stood as `before` ahead of the
/// first call, durable, and as `after` behind the reply; `names` are the names, relative to
/// `root`, whose links are publications. Refuses a record that does not replay to `after`.
pub fn replay(
    record: &str,
    root: &str,
    before: &Tree,
    after: &Tree,
    names: &[String],
) -> Result<Replay, String> {
    let mut model = Model::new(before)?;
    let (mut points, mut steps) = (vec![model.point()], Vec::new());
    let (mut links, mut syncs) = (Vec::new(), Vec::new());
    let mut ended: HashMap<usize, usize> = HashMap::new();
    for ((from, to), op) in ops(record, root)? {
        let line = |error: String| format!("line {}: {error}", to + 1);
        // The ops stand in the order of their ends, so two overlap where the later began ahead
        // of the earlier's end: on one file's content, the record does not order them.
        let content = model.content(&op).and_then(|node| ended.insert(node, to));
        if content.is_some_and(|end| from <= end) {
            let path = public(op.paths()[0]);
            return Err(line(format!("two calls overlap on the content of {path}")));
        }
        let Some(step) = model.apply(&op).map_err(line)? else {
            continue;
        };
        match &op {
            Op::Link(_, to) if names.contains(to) => {
                let bytes = model.nodes[model.node(to)?].whole.clone();
                links.push((to.clone(), bytes, model.entry(to)?.0, steps.len()));
            }
            Op::Sync { path, .. } => syncs.push((steps.len(), model.node(path)?)),
            _ => {}
        }
        steps.push(step);
        points.push(model.point());
    }
    let last = points.len() - 1;
    let replayed = model.tree(&points[last], &|_| true, &|_| usize::MAX);
    let differs = |path: &&String| replayed.get(*path) != after.get(*path);
    if let Some(path) = replayed.keys().chain(after.keys()).filter(differs).min() {
        let path = public(path);
        return Err(format!(
            "the record does not replay to the directory behind the reply at {path}"
        ));
    }
    let published = links.into_iter().map(|(name, bytes, dir, linked)| {
        let synced = syncs
            .iter()
            .find(|(step, node)| *step > linked && *node == dir);
        let from = synced.map_or(last, |(step, _)| step + 1);
        Publication { name, bytes, from }
    });
    let (mut ids, mut states, mut per_point) = (HashMap::new(), Vec::new(), Vec::new());
    for point in &points {
        let here = model.states(point).into_iter().map(|tree: Tree| {
            *ids.entry(tree.clone()).or_insert_with(|| {
                states.push(tree);
                states.len() - 1
            })
        });
        per_point.push(here.collect());
    }
    Ok(Replay {
        steps,
        points: per_point,
        states,
        published: published.collect(),
    })
}

/// A record written by hand in the form that `strace -f -y -xx` prints, of one process on the
/// update's directory `root`: relative paths for the calls with a directory's fd, absolute ones
/// for `mkdirat`, and each string's bytes as `\xHH`.
pub struct Hand {
    root: String,
    pub text: String,
}

/// The bytes of `text` as `strace -xx` prints a string.
fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("\\x{b:02x}")).collect()
}

impl Hand {
    pub fn new(root: &str) -> Hand {
        let text = String::new();
        Hand {
            root: root.to_owned(),
            text,
        }
    }

    /// Adds `call` as a line of the record's one process.
    fn line(mut self, call: String) -> Hand {
        self.text.push_str(&format!("1 {call}\n"));
        self
    }

    fn at(&self, path: &str) -> String {
        match path {
            "" => hex(&self.root),
            _ => hex(&format!("{}/{path}", self.root)),
        }
    }

    pub fn make(self, path: &str) -> Hand {
        let (root, at, name) = (self.at(""), self.at(path), hex(path));
        self.line(format!(
            "openat(AT_FDCWD<{root}>, \"{name}\", O_WRONLY|O_CREAT|O_EXCL, 0666) = 3<{at}>"
        ))
    }

    pub fn mkdir(self, path: &str) -> Hand {
        let (root, at) = (self.at(""), self.at(path));
        self.line(format!("mkdirat(AT_FDCWD<{root}>, \"{at}\", 0777) = 0"))
    }

    pub fn write(self, path: &str, text: &str) -> Hand {
        let (at, bytes, n) = (self.at(path), hex(text), text.len());
        self.line(format!("write(3<{at}>, \"{bytes}\", {n}) = {n}"))
    }

    pub fn sync(self, path: &str) -> Hand {
        let at = self.at(path);
        self.line(format!("fsync(3<{at}>) = 0"))
    }

    pub fn link(self, from: &str, to: &str) -> Hand {
        let (root, from, to) = (self.at(""), hex(from), hex(to));
        self.line(format!(
            "linkat(AT_FDCWD<{root}>, \"{from}\", AT_FDCWD<{root}>, \"{to}\", 0) = 0"
        ))
    }

    pub fn remove(self, path: &str) -> Hand {
        let (root, name) = (self.at(""), hex(path));
        self.line(format!("unlinkat(AT_FDCWD<{root}>, \"{name}\", 0) = 0"))
    }

    /// A rename of `from` onto `to`, with the flags `flags` of `renameat2`.
    pub fn rename(self, from: &str, to: &str, flags: &str) -> Hand {
        let (root, from, to) = (self.at(""), hex(from), hex(to));
        self.line(format!(
            "renameat2(AT_FDCWD<{root}>, \"{from}\", AT_FDCWD<{root}>, \"{to}\", {flags}) = 0"
        ))
    }

    /// The runtime's publication of `text` at `name`, by the staging file `staging`, synced or
    /// not ahead of its link.
    pub fn publish(self, staging: &str, name: &str, text: &str, synced: bool) -> Hand {
        let staged = self.make(staging).write(staging, text);
        let staged = if synced { staged.sync(staging) } else { staged };
        staged.link(staging, name).remove(staging)
    }
}

/// A tree of `entries`, each a path with a file's text, or `None` for a directory.
pub fn tree_of(entries: &[(&str, Option<&str>)]) -> Tree {
    let entry = |(path, text): &(&str, Option<&str>)| {
        (
            (*path).to_owned(),
            text.map(|text| text.as_bytes().to_vec()),
        )
    };
    entries.iter().map(entry).collect()
}

/// The model's own rules, the replay's joins and drops, and its refusals, on records written by
/// hand.
mod tests {
    use super::*;

    const ROOT: &str = "/u";

    /// The distinct states at crash point `point` of `hand`, the last where it is `None`, on a
    /// directory that stood as `before` ahead of it; `hand` replays to `after`.
    fn trees(hand: &Hand, before: &Tree, after: &Tree, point: Option<usize>) -> BTreeSet<Tree> {
        let replay = replay(&hand.text, ROOT, before, after, &[]).expect("it replays");
        let point = point.unwrap_or(replay.points.len() - 1);
        let states = replay.points[point].iter();
        states.map(|&state| replay.states[state].clone()).collect()
    }

    /// The states at crash point `point` of `hand`, the last where it is `None`; `hand` replays to
    /// `after` from nothing.
    fn states_at(hand: &Hand, after: &Tree, point: Option<usize>) -> Vec<Tree> {
        trees(hand, &Tree::new(), after, point)
            .into_iter()
            .collect()
    }

    /// A file's sync leaves its name open, and a directory's sync leaves the content open, closes
    /// no name ahead of its own call and none in a directory below it. Rejects a model that takes
    /// a file's sync for its name's, a directory's for its files' or for the directories' below
    /// it, and a sync for a crash point ahead of it.
    #[test]
    fn a_files_sync_makes_no_name_durable_and_a_directorys_sync_no_content() {
        let after = tree_of(&[("f", Some("x"))]);
        let made = || Hand::new(ROOT).make("f").write("f", "x");
        let by_file = states_at(&made().sync("f"), &after, None);
        let by_dir = made().sync("");
        let (ahead, behind) = (
            states_at(&by_dir, &after, Some(1)),
            states_at(&by_dir, &after, None),
        );
        assert!(by_file.iter().any(|state| !state.contains_key("f")));
        assert!(ahead.iter().any(|state| !state.contains_key("f")));
        assert!(behind.iter().all(|state| state.contains_key("f")));
        assert!(behind.iter().any(|state| state["f"] == Some(Vec::new())));
        let below = Hand::new(ROOT).mkdir("d").sync("").make("d/f").sync("");
        let after = tree_of(&[("d", None), ("d/f", Some(""))]);
        let below = states_at(&below, &after, None);
        assert!(below.iter().all(|state| state.contains_key("d")));
        assert!(below.iter().any(|state| !state.contains_key("d/f")));
    }

    /// A file whose name is durable is cut, written by two parts and synced by `fdatasync`: at
    /// each crash point it holds its content as last synced or any it held since there, so
    /// the cut leaves the old bytes or none, the write those or the new, and the sync
    /// the new alone. Rejects a model that reads each content as it stands at the record's end,
    /// a cut that forgets the synced bytes, a write that drops or swaps a part, and a model
    /// that keeps no content between, or takes equal bytes for synced (written again below).
    #[test]
    fn a_content_stands_at_a_crash_point_as_it_stood_there() {
        let record = "1 openat(AT_FDCWD</u>, \"f\", O_WRONLY|O_TRUNC) = 3</u/f>\n\
                      1 writev(3</u/f>, [{iov_base=\"\\x6e\", iov_len=1}, \
                      {iov_base=\"\\x65\\x77\", iov_len=2}], 2) = 3\n\
                      1 fdatasync(3</u/f>) = 0\n";
        let file = |text: &'static str| tree_of(&[("f", Some(text))]);
        let replayed = replay(record, ROOT, &file("old"), &file("new"), &[]).expect("it replays");
        assert_eq!(replayed.steps, ["cut f", "write f", "sync f"]);
        let states = |point: usize| -> BTreeSet<Tree> {
            let states = replayed.points[point].iter();
            states
                .map(|&state| replayed.states[state].clone())
                .collect()
        };
        assert_eq!(states(0), BTreeSet::from([file("old")]));
        assert_eq!(states(1), BTreeSet::from([file("old"), file("")]));
        assert_eq!(
            states(2),
            BTreeSet::from([file("old"), file(""), file("new")])
        );
        assert_eq!(states(3), BTreeSet::from([file("new")]));
        let again = "1 openat(AT_FDCWD</u>, \"f\", O_WRONLY|O_TRUNC) = 3</u/f>\n\
                     1 write(3</u/f>, \"\\x6f\\x6c\\x64\", 3) = 3\n";
        let again = replay(again, ROOT, &file("old"), &file("old"), &[]).expect("it replays");
        let last = again.points[2].iter().map(|&s| again.states[s].clone());
        assert_eq!(
            last.collect::<BTreeSet<_>>(),
            BTreeSet::from([file("old"), file("")])
        );
    }

    /// Three open names give every subset of them, the ends, each alone and each pair; three
    /// open contents beside one open name give the ten states worked by hand below; and a name
    /// in a directory that is itself open stands in the least end with it, with that directory.
    /// Rejects an enumeration of the four ends alone, one without the most end without a change,
    /// without either state of a content or with a content's synced state on the least end of
    /// the names, and a least end without the directories on a name's path.
    #[test]
    fn a_crash_points_states_are_its_ends_and_one_choice_away_from_them() {
        let names = Hand::new(ROOT).make("a").make("b").make("c");
        let all = [("a", Some("")), ("b", Some("")), ("c", Some(""))];
        let states: BTreeSet<Tree> = states_at(&names, &tree_of(&all), None)
            .into_iter()
            .collect();
        // Of three open names, the ends, each alone and each pair: every subset.
        let subset = |bits: usize| {
            let kept = all.iter().enumerate().filter(|(i, _)| bits >> i & 1 == 1);
            tree_of(&kept.map(|(_, entry)| *entry).collect::<Vec<_>>())
        };
        assert_eq!(states, (0..8).map(subset).collect());
        let contents = Hand::new(ROOT)
            .make("a")
            .write("a", "1")
            .make("b")
            .write("b", "2");
        let contents = contents.make("c").write("c", "3").sync("").make("n");
        // Each file whole (1) or as synced (0), with the open name `n` or without it.
        let state = |whole: [u8; 3], named: bool| {
            let text = |i: usize, bytes: &'static str| if whole[i] == 1 { bytes } else { "" };
            let mut files = vec![
                ("a", Some(text(0, "1"))),
                ("b", Some(text(1, "2"))),
                ("c", Some(text(2, "3"))),
            ];
            files.extend(named.then_some(("n", Some(""))));
            tree_of(&files)
        };
        let states: BTreeSet<Tree> = states_at(&contents, &state([1, 1, 1], true), None)
            .into_iter()
            .collect();
        // The four ends; the least end with `n` and the most end without it; for each file, the
        // least end with it whole and the most end with it as synced.
        let expected = BTreeSet::from([
            state([0, 0, 0], false),
            state([1, 1, 1], false),
            state([0, 0, 0], true),
            state([1, 1, 1], true),
            state([1, 0, 0], false),
            state([0, 1, 0], false),
            state([0, 0, 1], false),
            state([0, 1, 1], true),
            state([1, 0, 1], true),
            state([1, 1, 0], true),
        ]);
        assert_eq!(states, expected);
        let under = Hand::new(ROOT).mkdir("d").make("d/f").make("g").make("h");
        let entries = [
            ("d", None),
            ("d/f", Some("")),
            ("g", Some("")),
            ("h", Some("")),
        ];
        let states = states_at(&under, &tree_of(&entries), None);
        assert!(states.contains(&tree_of(&entries[..2])), "{states:?}");
    }

    /// A file synced with its directory falls with that directory's open name, and stands in no
    /// state without it. Rejects a model that keeps a name whose directory fell.
    #[test]
    fn a_name_under_an_open_directory_falls_with_it() {
        let hand = Hand::new(ROOT).mkdir("d").make("d/f").write("d/f", "x");
        let after = tree_of(&[("d", None), ("d/f", Some("x"))]);
        let states = states_at(&hand.sync("d/f").sync("d"), &after, None);
        assert!(
            states.iter().any(Tree::is_empty),
            "the directory's name stood in each state"
        );
        assert!(
            states.iter().all(|s| s.is_empty() || *s == after),
            "{states:?}"
        );
    }

    /// Rejects a model that keeps the staging name, or that loses the link, behind the
    /// directory's sync.
    #[test]
    fn a_staging_file_its_link_and_its_removal_leave_one_file_under_one_name() {
        let hand = Hand::new(ROOT).publish(".s", "r", "r", true).sync("");
        let after = tree_of(&[("r", Some("r"))]);
        let states = states_at(&hand, &after, None);
        assert!(states.iter().all(|state| *state == after), "{states:?}");
    }

    /// A staged file renamed onto a durable name, as the example's applier replaces its
    /// dashboard: behind the rename and ahead of its directory's sync the tree is the old target
    /// alone, the staged file beside it, or the target with the new bytes, and behind the sync
    /// the last alone; where the staged name was durable, the old target alone is no state.
    /// Rejects a rename taken as a removal of the old name and a link, which loses the name, one
    /// that lays both names on the new file or loses the source alone, and one that keeps the
    /// staging name or the old file behind the sync.
    #[test]
    fn a_rename_leaves_the_name_it_replaces_as_it_was_or_as_renamed() {
        let (old, new) = (
            tree_of(&[("d", Some("old"))]),
            tree_of(&[("d", Some("new"))]),
        );
        let beside = tree_of(&[(".s", Some("new")), ("d", Some("old"))]);
        let staged = Hand::new(ROOT).make(".s").write(".s", "new").sync(".s");
        let hand = staged.rename(".s", "d", "0").sync("");
        let replayed = replay(&hand.text, ROOT, &old, &new, &[]).expect("it replays");
        assert_eq!(replayed.steps[3], "rename .s d");
        let ahead = BTreeSet::from([old.clone(), beside.clone(), new.clone()]);
        assert_eq!(trees(&hand, &old, &new, Some(4)), ahead);
        assert_eq!(
            trees(&hand, &old, &new, None),
            BTreeSet::from([new.clone()])
        );
        let durable = Hand::new(ROOT).rename(".s", "d", "0").sync("");
        let ahead = BTreeSet::from([beside.clone(), new.clone()]);
        assert_eq!(trees(&durable, &beside, &new, Some(1)), ahead);
    }

    /// A rename inside one directory is one change of it. Ahead of the directory's sync, a
    /// durable staged file renamed onto a durable target leaves the starting tree or the target
    /// with the new bytes alone, and behind two creates each subset of the creates with either
    /// tree. Rejects a rename replayed as two choices, which lays both names on the new file and
    /// the old target alone, and omits the tree that keeps both creates and loses the rename.
    #[test]
    fn a_rename_inside_one_directory_is_one_change() {
        let (start, renamed) = (
            [("d", Some("old")), ("s", Some("new"))],
            [("d", Some("new"))],
        );
        let hand = Hand::new(ROOT).rename("s", "d", "0");
        let states = trees(&hand, &tree_of(&start), &tree_of(&renamed), None);
        assert_eq!(states, BTreeSet::from([tree_of(&start), tree_of(&renamed)]));
        // The creates kept by the bits 1 and 2, with the rename's tree where the bit 4 stands.
        let subset = |bits: usize| {
            let mut entries = if bits & 4 == 0 {
                start.to_vec()
            } else {
                renamed.to_vec()
            };
            let made = [("a", Some("")), ("b", Some(""))].into_iter().enumerate();
            entries.extend(
                made.filter(|(i, _)| bits >> i & 1 == 1)
                    .map(|(_, entry)| entry),
            );
            tree_of(&entries)
        };
        let hand = Hand::new(ROOT).make("a").make("b").rename("s", "d", "0");
        let states = trees(&hand, &tree_of(&start), &subset(7), None);
        assert_eq!(states, (0..8).map(subset).collect());
    }

    /// Two creates and a staged file made and renamed onto a durable target, with no sync of the
    /// directory: behind the rename, the tree that keeps both creates and the old target and has
    /// no staged name stands, while no tree lays both names on the new file; where the staged
    /// name was durable, no tree loses it alone. Rejects a sampler that turns one choice from
    /// each end alone, which omits that tree, and one that drops a durable source's name.
    #[test]
    fn a_rename_of_an_open_name_leaves_the_tree_without_both() {
        let (old, made) = ([("d", Some("old"))], [("x", Some("")), ("y", Some(""))]);
        let after = tree_of(&[("d", Some("new")), made[0], made[1]]);
        let hand = Hand::new(ROOT).make("x").make("y").make(".s");
        let hand = hand.write(".s", "new").rename(".s", "d", "0");
        let states = trees(&hand, &tree_of(&old), &after, None);
        assert!(states.contains(&tree_of(&[old[0], made[0], made[1]])));
        let old = Some(b"old".to_vec());
        assert!(!states.iter().any(|s| s.contains_key(".s") && s["d"] != old));
        let durable = tree_of(&[("d", Some("old")), (".s", Some("new"))]);
        let hand = Hand::new(ROOT).make("x").make("y").rename(".s", "d", "0");
        let states = trees(&hand, &durable, &after, None);
        let lost = |s: &Tree| !s.contains_key(".s") && s["d"] == old;
        assert!(!states.iter().any(lost));
    }

    /// A write that another process's lines split is joined and placed where it returned; a
    /// failed call, a call outside the directory, an open that only reads and a copy out of the
    /// directory make no op. Rejects a parser that drops the split write, which leaves `f`
    /// empty, and one that places it where it started.
    #[test]
    fn a_split_call_is_joined() {
        let record = r#"1 openat(AT_FDCWD</u>, "f", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</u/f>
1 write(3</u/f>, "\x61\x22b", 3 <unfinished ...>
2 openat(AT_FDCWD</u>, "g", O_WRONLY|O_CREAT, 0666) = 4</u/g>
2 unlinkat(AT_FDCWD</u>, "h", 0) = -1 ENOENT (No such file or directory)
2 write(1</elsewhere/log>, "x", 1) = 1
2 openat(AT_FDCWD</u>, "f", O_RDONLY|O_CLOEXEC) = 5</u/f>
2 copy_file_range(5</u/f>, NULL, 6</elsewhere/copy>, NULL, 3, 0) = 3
2 linkat(AT_FDCWD</u>, "./g", AT_FDCWD</u>, "../u/k", 0) = 0
2 --- SIGCHLD {si_signo=SIGCHLD} ---
1 <... write resumed>)          = 3
"#;
        let after = tree_of(&[("f", Some("a\"b")), ("g", Some("")), ("k", Some(""))]);
        let replayed = replay(record, ROOT, &Tree::new(), &after, &[]).expect("it replays");
        assert_eq!(replayed.steps, ["make f", "make g", "link g k", "write f"]);
    }

    /// What `record` is refused for on a directory that stands as `before` ahead of it and as
    /// `after` behind it, or `replayed`.
    fn refusal(
        record: &str,
        before: &[(&str, Option<&str>)],
        after: &[(&str, Option<&str>)],
    ) -> String {
        match replay(record, ROOT, &tree_of(before), &tree_of(after), &[]) {
            Ok(_) => String::from("replayed"),
            Err(refused) => refused,
        }
    }

    /// A record that is no whole record is refused with its line: each record below replays to
    /// the directory beside it where the parser passes over the line it cannot read, so each
    /// rejects a parser that drops a resume of no call, joins a resume to a call of another name,
    /// lets a process's second start take the place of its first, drops a call that never ended,
    /// or drops a line that is cut.
    #[test]
    fn the_replay_refuses_a_record_it_cannot_read() {
        let (empty, a, b) = ([("f", Some(""))], [("f", Some("a"))], [("f", Some("b"))]);
        let start = |byte: &str| format!("1 write(3</u/f>, \"{byte}\", 1 <unfinished ...>\n");
        let orphan = "1 <... write resumed>) = 1\n";
        assert_eq!(
            refusal(orphan, &empty, &empty),
            "line 1: a resume of no call"
        );
        let other = format!("{}1 <... fsync resumed>) = 1\n", start("a"));
        assert_eq!(
            refusal(&other, &empty, &a),
            "line 2: a resume of another call"
        );
        let twice = format!("{}{}1 <... write resumed>) = 1\n", start("a"), start("b"));
        assert_eq!(
            refusal(&twice, &empty, &b),
            "line 2: a second start of one process"
        );
        let ahead = "2 fsync(4</v/x>) = 0\n";
        let open = format!("{ahead}{}{ahead}", start("a"));
        assert_eq!(
            refusal(&open, &empty, &empty),
            "line 2: a call that never ended"
        );
        let cut = "1 write(3</u/f>, \"a\", 1\n";
        assert_eq!(
            refusal(cut, &empty, &empty),
            "line 1: a line that is no call"
        );
        // A whole call of a process whose last call has not ended, a line of no process id, a
        // signal's line that is cut, and arguments that do not close.
        let within = format!("{}{ahead}1 fsync(3</u/f>) = 0\n", start("a"));
        let within = format!("{within}1 <... write resumed>) = 1\n");
        assert_eq!(
            refusal(&within, &empty, &a),
            "line 3: a second start of one process"
        );
        let no_call = "line 1: a line that is no call";
        let nobody = "x write(3</u/f>, \"a\", 1) = 1\n";
        assert_eq!(refusal(nobody, &empty, &a), no_call);
        let signal = "1 --- SIGCHLD {si_signo=SIGCHLD\n";
        assert_eq!(refusal(signal, &empty, &empty), no_call);
        let unclosed = "1 openat(AT_FDCWD</u>, \"f\", O_RDONLY, {x) = 5</u/f>\n";
        assert_eq!(refusal(unclosed, &empty, &empty), no_call);
    }

    /// A call that the directory as replayed so far cannot take ends the replay: the kernel
    /// would have failed it there, so the record lacks a call ahead of it. Each record below
    /// replays to the directory beside it where the model takes the call as it comes. Rejects a
    /// model that makes or links over a name that stands, or renames over one where the call
    /// keeps it, a name of the same file among them, or removes, cuts, writes or syncs what does
    /// not stand.
    #[test]
    fn the_replay_refuses_a_call_that_the_directory_cannot_take() {
        let d = [("d", None)];
        let both = [("f", Some("")), ("g", Some(""))];
        let hand = || Hand::new(ROOT);
        assert!(refusal(&hand().mkdir("d").text, &d, &d).contains("a directory made over d"));
        assert!(refusal(&hand().link("f", "g").text, &both, &both).contains("a link over g"));
        let kept = hand().rename("f", "g", "RENAME_NOREPLACE").text;
        assert!(refusal(&kept, &both, &[("g", Some(""))]).contains("a rename over g"));
        // Onto a name of the same file: refused as well, while a rename onto itself replays.
        let f = [("f", Some(""))];
        let same = hand()
            .link("f", "g")
            .rename("f", "g", "RENAME_NOREPLACE")
            .text;
        assert!(refusal(&same, &f, &both).contains("a rename over g"));
        assert_eq!(
            refusal(&hand().rename("f", "f", "0").text, &f, &f),
            "replayed"
        );
        assert!(refusal(&hand().remove("f").text, &[], &[]).contains("a removal of nothing at f"));
        let cut = "1 openat(AT_FDCWD</u>, \"f\", O_WRONLY|O_TRUNC) = 3</u/f>\n";
        assert!(refusal(cut, &[], &[]).contains("an open of no file at f"));
        let written = [("f", Some("x"))];
        assert!(refusal(&hand().write("f", "x").text, &[], &written).contains("nothing at f"));
        assert!(refusal(&hand().sync("f").text, &[], &[]).contains("nothing at f"));
    }

    /// The calls that the replay cannot account for are refused: an unknown call on the directory
    /// (an exchange of two names, a cut by a relative path, a copy into it), a copy whose
    /// destination cannot be placed, an `fdatasync` of a directory, calls that overlap (on one
    /// name, on a directory and a name in it, a change around a sync, on one file under two
    /// names), a write whose bytes the record cut, a call through a removed name, an operand that
    /// cannot be read, a call whose return the record does not show, and a record that does not
    /// replay to the directory behind it. The same calls outside the directory, a short write and
    /// a sync around a change of another entry replay. Rejects a parser that drops what it does
    /// not know.
    #[test]
    fn the_replay_refuses_what_it_cannot_account_for() {
        let (a, b, f) = ([("a", Some(""))], [("b", Some(""))], [("f", Some(""))]);
        let rename = "1 renameat2(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", RENAME_EXCHANGE) = 0\n";
        assert!(refusal(rename, &a, &b).contains("does not know"));
        let outside = "1 renameat2(AT_FDCWD</u>, \"/v/a\", AT_FDCWD</u>, \"/v/b\", 0) = 0\n";
        assert_eq!(refusal(outside, &[], &[]), "replayed");
        let cut = "1 truncate(\"f\", 0) = 0\n";
        assert!(refusal(cut, &f, &f).contains("does not know"));
        let copy = "1 copy_file_range(5</v/x>, NULL, 6</u/f>, NULL, 0, 0) = 0\n";
        assert!(refusal(copy, &f, &f).contains("does not know"));
        let out = "1 copy_file_range(5</u/f>, [0] => [1], 6</v/x>, NULL, 1, 0) = 1\n";
        assert_eq!(refusal(out, &f, &f), "replayed");
        let unplaced = "1 copy_file_range(5</v/x>, NULL, 6, NULL, 0, 0) = 0\n";
        assert!(refusal(unplaced, &[], &[]).contains("cannot place"));
        let sent = "1 sendfile(6</u/f>, 5</v/x>, NULL, 0) = 0\n";
        assert!(refusal(sent, &f, &f).contains("does not know"));
        let spliced = "1 splice(5</v/x>, NULL, 6</u/f>, NULL, 0, 0) = 0\n";
        assert!(refusal(spliced, &f, &f).contains("does not know"));
        let data = "1 fdatasync(3</u>) = 0\n";
        assert!(refusal(data, &[], &[]).contains("fdatasync of the directory"));
        let elsewhere = "1 pwrite64(7</v/db>, \"\\xff\", 1, 0) = 1\n";
        assert_eq!(refusal(elsewhere, &[], &[]), "replayed");
        let writes = "1 write(3</u/f>, \"a\", 1 <unfinished ...>\n2 write(4</u/f>, \"b\", 1) = 1\n\
                      1 <... write resumed>) = 1\n";
        assert!(refusal(writes, &f, &[("f", Some("ba"))]).contains("overlap"));
        // A removal around a make of the same name: the record does not say which came last.
        let name = "1 unlinkat(AT_FDCWD</u>, \"f\", 0 <unfinished ...>\n\
                    2 openat(AT_FDCWD</u>, \"f\", O_WRONLY|O_CREAT, 0666) = 4</u/f>\n\
                    1 <... unlinkat resumed>) = 0\n";
        assert!(refusal(name, &f, &[]).contains("line 3: two calls overlap, on f and on f"));
        let sync = "1 fsync(4</u> <unfinished ...>\n\
                    2 linkat(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", 0) = 0\n\
                    1 <... fsync resumed>) = 0\n";
        let linked = [("a", Some("")), ("b", Some(""))];
        assert!(refusal(sync, &a, &linked).contains("overlap"));
        // A link that began ahead of the return of another file's sync and ended behind it may
        // stand ahead of that sync; a sync that ends behind a change of another entry is placed
        // late, which promises less.
        let both = [("a", Some("")), ("e", Some(""))];
        let all = [("a", Some("")), ("b", Some("")), ("e", Some(""))];
        let link = "linkat(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", 0";
        let around = format!(
            "1 {link} <unfinished ...>\n2 fsync(4</u/e>) = 0\n1 <... linkat resumed>) = 0\n"
        );
        assert!(refusal(&around, &both, &all).contains("line 3: two calls overlap"));
        let within = format!(
            "1 fsync(4</u/e> <unfinished ...>\n2 {link}) = 0\n1 <... fsync resumed>) = 0\n"
        );
        assert_eq!(refusal(&within, &both, &all), "replayed");
        // A sync through one name of a file, around a write through its other name: the record
        // does not say that the sync holds the written byte.
        let names = "1 linkat(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", 0) = 0\n\
                     1 fsync(4</u/b> <unfinished ...>\n2 write(3</u/a>, \"x\", 1) = 1\n\
                     1 <... fsync resumed>) = 0\n";
        let written = [("a", Some("x")), ("b", Some("x"))];
        assert!(refusal(names, &a, &written).contains("line 4: two calls overlap on the content"));
        // A link of a file around a write through its other name: the record does not say
        // whether the name was given ahead of the byte.
        let link = |to: &str| format!("1 linkat(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"{to}\", 0");
        let named = format!(
            "{}) = 0\n{} <unfinished ...>\n2 write(3</u/b>, \"x\", 1) = 1\n\
             1 <... linkat resumed>) = 0\n",
            link("b"),
            link("c")
        );
        let written = [("a", Some("x")), ("b", Some("x")), ("c", Some("x"))];
        assert!(refusal(&named, &a, &written).contains("line 4: two calls overlap on the content"));
        let written = Hand::new(ROOT).make("f").write("f", "x");
        assert!(refusal(&written.text, &[], &[("f", Some("y"))]).contains("does not replay"));
        let most = "x".repeat(MOST);
        let big = "1 write(3</u/f>, \"\\x78\", 1) = 1\n";
        let refused = refusal(big, &[("f", Some(&most))], &[]);
        assert!(refused.contains("line 1: a content of f above"));
        // The round trip reads both directories: a name behind the reply that no call made, and
        // a name that a call made and that is gone behind the reply.
        assert!(refusal("", &[], &f).contains("does not replay"));
        let made = Hand::new(ROOT).make("f");
        assert!(refusal(&made.text, &[], &[]).contains("does not replay"));
        // A string that the tracer cut, behind a removal that hides it from the round trip: by its
        // length, and by its mark where a later part fills the count. A short write replays.
        let gone = "1 unlinkat(AT_FDCWD</u>, \"f\", 0) = 0\n";
        let cut = format!("1 write(3</u/f>, \"\\x61\", 2) = 2\n{gone}");
        assert!(refusal(&cut, &f, &[]).contains("line 1: a call write whose bytes"));
        let parts = "[{iov_base=\"\\x61\"..., iov_len=2}, {iov_base=\"\\x62\", iov_len=1}]";
        let cut = format!("1 writev(3</u/f>, {parts}, 2) = 2\n{gone}");
        assert!(refusal(&cut, &f, &[]).contains("line 1: a call writev whose bytes"));
        let short = "1 write(3</u/f>, \"\\x61\\x62\", 2) = 1\n";
        assert_eq!(refusal(short, &f, &[("f", Some("a"))]), "replayed");
        // A file whose name was removed, which the tracer marks behind its fd's path: outside it
        // is no op; in the directory a known call through it is refused, where its former name
        // would place it, and so is an unknown one. An fd's path and a path that are no text are
        // no proof that a call lies outside.
        let outside = "1 write(4</v/x>(deleted), \"\\x61\", 1) = 1\n";
        assert_eq!(refusal(outside, &[], &[]), "replayed");
        let through = "1 write(4</u/f>(deleted), \"\\x61\", 1) = 1\n";
        assert!(refusal(through, &f, &[("f", Some("a"))]).contains("was removed"));
        let cut = "1 ftruncate(4</u/f>(deleted), 0) = 0\n";
        assert!(refusal(cut, &f, &f).contains("does not know"));
        let unread = "1 symlinkat(\"/v/a\", 5<\\xff>, \"/v/b\") = 0\n";
        assert!(refusal(unread, &[], &[]).contains("does not know"));
        let unshown = "1 ftruncate(6, 0) = 0\n";
        assert!(refusal(unshown, &[], &[]).contains("cannot place"));
        let bytes = "1 mknodat(AT_FDCWD</u>, \"\\xff\", S_IFREG|0644) = 0\n";
        assert!(refusal(bytes, &[], &[]).contains("does not know"));
        // A call whose return the record does not show may have run: in the directory it is
        // refused, and outside it is no op.
        let unseen = "1 write(3</u/f>, \"\\x61\", 1) = ?\n";
        assert!(refusal(unseen, &f, &f).contains("line 1: a call write whose return"));
        let unseen = "1 write(3</v/x>, \"\\x61\", 1) = ?\n";
        assert_eq!(refusal(unseen, &[], &[]), "replayed");
    }

    /// A sync or a rename that returned above 0, which neither returns, is refused by its line, in
    /// the directory and outside it. Rejects a replay that takes any return of 0 or above for a
    /// sync or a rename, by which the first record would close the content of `f`.
    #[test]
    fn a_sync_or_a_rename_that_returned_above_0_is_refused() {
        let f = [("f", Some(""))];
        let synced = "1 fsync(3</u/f>) = 1\n";
        let refused = "line 1: a call fsync that returned 1";
        assert_eq!(refusal(synced, &f, &f), refused);
        let data = "1 write(1</v/log>, \"\\x61\", 1) = 1\n1 fdatasync(4</v/x>) = 2\n";
        let refused = "line 2: a call fdatasync that returned 2";
        assert_eq!(refusal(data, &[], &[]), refused);
        let renamed = "1 renameat2(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", 0) = 1\n";
        let refused = "line 1: a call renameat2 that returned 1";
        assert_eq!(
            refusal(renamed, &[("a", Some(""))], &[("b", Some(""))]),
            refused
        );
    }
}
