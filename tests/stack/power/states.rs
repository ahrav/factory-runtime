//! The replay of a record of file system calls on the update's directory, and the crash states
//! that the model of the least that `fsync(2)` promises names behind each call.
//!
//! The record is `strace`'s, with every fd shown with its path (`-y`). Its calls become ops on
//! the directory, in the record's order: a directory made, a file made or cut, a write taken as
//! an append, a link, a removal, a file's sync and a directory's sync. A call that another call's
//! line splits is joined, a failed call and a call outside the directory are dropped, and an open
//! that changes nothing is passed. A call that the replay does not know and that touches the
//! directory is refused, as are two calls on one entry that overlap, and a record that, replayed
//! whole, is not the directory as it stood behind the reply, byte for byte.
//!
//! The model: a file is one object with its content and its content as last synced, whatever
//! names it has. A change of an entry is open from its call until a sync of its directory behind
//! it, and a content is open while it differs from its content as last synced. A crash point
//! stands ahead of the first op and behind each, and its states are four ends (no open change or
//! every one, each with every content as synced or whole); for each open change the least end
//! with it and with the open changes that made the directories on its path, and the most end
//! without it; for each open content the least end with that file whole and the most end with it
//! as synced. A state is the tree reachable from the update's directory.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A tree below the update's directory: each path relative to it, with a file's bytes, or
/// `None` for a directory.
pub type Tree = BTreeMap<String, Option<Vec<u8>>>;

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
    /// Each publication: a link to one of the names the replay was given, the bytes of the file
    /// it names at the link, and the first crash point from which they stand in every state:
    /// the one behind the first sync of its directory that follows the link, or the record's
    /// last where none does.
    pub published: Vec<(String, Vec<u8>, usize)>,
}

/// One op of the record on the update's directory.
#[derive(Debug)]
enum Op {
    MakeDir(String),
    Open {
        path: String,
        create: bool,
        cut: bool,
    },
    Append(String, Vec<u8>),
    Cut(String, u64),
    Link(String, String),
    Remove(String),
    Sync(String),
}

/// One whole call of the record: the lines on which it started and ended, its name, its
/// arguments and what it returned.
struct Call {
    lines: (usize, usize),
    name: String,
    args: Vec<String>,
    ret: String,
}

/// Reads the record's calls, each split call joined at the line that ends it.
fn calls(record: &str) -> Vec<Call> {
    let mut unfinished: HashMap<&str, (usize, String)> = HashMap::new();
    let mut calls = Vec::new();
    for (at, line) in record.lines().enumerate() {
        let Some((pid, text)) = line.trim_start().split_once(' ') else {
            continue;
        };
        let text = text.trim_start();
        let (from, text) = if let Some(rest) = text.strip_prefix("<... ") {
            let Some((_, rest)) = rest.split_once(" resumed>") else {
                continue;
            };
            let Some((from, head)) = unfinished.remove(pid) else {
                continue;
            };
            (from, format!("{head}{rest}"))
        } else if let Some(head) = text.strip_suffix(" <unfinished ...>") {
            unfinished.insert(pid, (at, head.to_owned()));
            continue;
        } else {
            (at, text.to_owned())
        };
        let Some((name, rest)) = text.split_once('(') else {
            continue;
        };
        let Some(equals) = rest.rfind(" = ") else {
            continue;
        };
        let Some(args) = rest[..equals].trim_end().strip_suffix(')') else {
            continue;
        };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        calls.push(Call {
            lines: (from, at),
            name: name.to_owned(),
            args: split(args),
            ret: rest[equals + 3..].trim().to_owned(),
        });
    }
    calls
}

/// Splits a call's arguments at each comma outside a string and outside `<>`, `[]` and `{}`.
fn split(args: &str) -> Vec<String> {
    let (mut parts, mut part) = (Vec::new(), String::new());
    let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
    for c in args.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '<' | '[' | '{' if !quoted => depth += 1,
            '>' | ']' | '}' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push(std::mem::take(&mut part).trim().to_owned());
                continue;
            }
            _ => {}
        }
        part.push(c);
    }
    parts.push(part.trim().to_owned());
    parts
}

/// The bytes of a string's body as `strace` prints it: `\xHH`, `\n`, `\t`, `\r`, and a backslash
/// ahead of any other character for that character.
fn unescape(text: &str) -> Vec<u8> {
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        let (byte, width) = match (bytes[at], bytes.get(at + 1)) {
            (b'\\', Some(b'x')) => {
                let hex = text.get(at + 2..at + 4).unwrap_or("");
                (u8::from_str_radix(hex, 16).unwrap_or(b'?'), 4)
            }
            (b'\\', Some(b'n')) => (b'\n', 2),
            (b'\\', Some(b't')) => (b'\t', 2),
            (b'\\', Some(b'r')) => (b'\r', 2),
            (b'\\', Some(&other)) => (other, 2),
            (byte, _) => (byte, 1),
        };
        out.push(byte);
        at += width;
    }
    out
}

/// The bytes of every string in `arg`, in their order; a string that `strace` cut stands as far
/// as it printed it.
fn strings(arg: &str) -> Vec<u8> {
    let (mut out, mut body) = (Vec::new(), String::new());
    let (mut quoted, mut escaped) = (false, false);
    for c in arg.chars() {
        if quoted && (escaped || c != '"') {
            escaped = !escaped && c == '\\';
            body.push(c);
        } else if c == '"' {
            if quoted {
                out.extend(unescape(&std::mem::take(&mut body)));
            }
            quoted = !quoted;
        }
    }
    out
}

/// The path that `-y` shows for an fd, as in `3</a/b>` or `AT_FDCWD</a>`.
fn fd_path(arg: &str) -> Option<String> {
    let (_, path) = arg.split_once('<')?;
    String::from_utf8(unescape(path.strip_suffix('>')?)).ok()
}

/// The path of the string argument `path`, read against the directory of `dirfd` where it is
/// relative.
fn at(dirfd: &str, path: &str) -> Option<String> {
    let path = String::from_utf8(strings(path)).ok()?;
    if path.starts_with('/') {
        return Some(path);
    }
    Some(format!("{}/{path}", fd_path(dirfd)?))
}

/// `path` relative to `root`, with empty and `.` components left out: `Some("")` for the root
/// itself, and `None` outside it or through a `..`.
fn inside(root: &str, path: &str) -> Option<String> {
    let rest = path.strip_prefix(root)?;
    if !rest.is_empty() && !rest.starts_with('/') {
        return None;
    }
    let parts: Vec<&str> = rest
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    (!parts.contains(&"..")).then(|| parts.join("/"))
}

impl Op {
    fn paths(&self) -> Vec<&str> {
        match self {
            Op::Link(from, to) => vec![from, to],
            Op::MakeDir(path)
            | Op::Open { path, .. }
            | Op::Append(path, _)
            | Op::Cut(path, _)
            | Op::Remove(path)
            | Op::Sync(path) => vec![path],
        }
    }
}

/// The op of one call on the update's directory at `root`: none for a failed call, a call
/// outside the directory and an open that neither makes nor cuts a file. A call that the replay
/// does not know and that touches the directory is refused, and so is a known one between the
/// directory and outside or on a path it cannot place.
fn op(call: &Call, root: &str) -> Result<Option<Op>, String> {
    let count = call
        .ret
        .split(['<', ' '])
        .next()
        .and_then(|n| n.parse::<u64>().ok());
    let Some(count) = count else {
        return Ok(None);
    };
    let arg = |i: usize| call.args.get(i).map_or("", String::as_str);
    let name = call.name.as_str();
    let paths = match name {
        "openat" | "open" | "creat" => vec![fd_path(&call.ret)],
        "mkdirat" | "unlinkat" => vec![at(arg(0), arg(1))],
        "mkdir" | "unlink" | "rmdir" => vec![at("", arg(0))],
        "linkat" => vec![at(arg(0), arg(1)), at(arg(2), arg(3))],
        "link" => vec![at("", arg(0)), at("", arg(1))],
        "write" | "writev" | "fsync" | "fdatasync" | "ftruncate" => vec![fd_path(arg(0))],
        _ => return unknown(call, root),
    };
    let rel: Vec<Option<String>> = paths.iter().flatten().map(|p| inside(root, p)).collect();
    if rel.len() < paths.len() {
        return Err(format!("a call {name} on a path the replay cannot place"));
    }
    if rel.iter().all(Option::is_none) {
        return Ok(None);
    }
    let Some(rel) = rel.into_iter().collect::<Option<Vec<String>>>() else {
        return Err(format!(
            "a call {name} between the update's directory and outside"
        ));
    };
    let path = rel[0].clone();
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
        "linkat" | "link" => Op::Link(path, rel[1].clone()),
        "write" | "writev" => {
            let mut bytes = strings(arg(1));
            bytes.truncate(usize::try_from(count).unwrap_or(usize::MAX));
            Op::Append(path, bytes)
        }
        "ftruncate" => match arg(1).parse() {
            Ok(length) => Op::Cut(path, length),
            Err(_) => return Err(format!("a cut of {} to no length", public(&path))),
        },
        _ => Op::Sync(path),
    }))
}

/// Refuses a call that the replay does not know where an fd or a path it names lies in the
/// update's directory; the working directory alone does not count, since it is that directory.
fn unknown(call: &Call, root: &str) -> Result<Option<Op>, String> {
    let touches = call.args.iter().enumerate().any(|(i, arg)| {
        let path = match arg.as_bytes().first() {
            Some(b'"') => at(i.checked_sub(1).map_or("", |i| &call.args[i]), arg),
            _ if arg.starts_with("AT_FDCWD") => None,
            _ => fd_path(arg),
        };
        path.is_some_and(|path| inside(root, &path).is_some())
    });
    match touches {
        true => Err(format!(
            "a call {} that the replay does not know",
            call.name
        )),
        false => Ok(None),
    }
}

/// The record's ops on the update's directory, in their order, with two calls on one entry that
/// overlap refused.
fn ops(record: &str, root: &str) -> Result<Vec<Op>, String> {
    let mut ops: Vec<((usize, usize), Op)> = Vec::new();
    for call in calls(record) {
        let Some(op) = op(&call, root)? else {
            continue;
        };
        let (from, to) = call.lines;
        let overlapping = ops.iter().find_map(|((start, end), other)| {
            let shared = other.paths().into_iter().find(|p| op.paths().contains(p));
            shared.filter(|_| *start <= to && from <= *end)
        });
        if let Some(path) = overlapping {
            return Err(format!("two calls on {} overlap", public(path)));
        }
        ops.push((call.lines, op));
    }
    Ok(ops.into_iter().map(|(_, op)| op).collect())
}

/// `path` as the case prints it: `.` for the update's directory, and the process id in a
/// staging file's name replaced.
fn public(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let staging = ".result-staging-";
    let parts = path
        .split('/')
        .map(|part| match part.strip_prefix(staging) {
            Some(rest) => match rest.split_once('-') {
                Some((_, n)) => format!("{staging}<pid>-{n}"),
                None => part.to_owned(),
            },
            None => part.to_owned(),
        });
    parts.collect::<Vec<_>>().join("/")
}

/// A node of the model: a directory, or a file with its content whole and as last synced.
struct Node {
    dir: bool,
    whole: Vec<u8>,
    synced: Vec<u8>,
}

/// A change of an entry: the name `name` in the directory `dir` comes to name the node `to`, or
/// goes where `to` is none. It is open until a sync of its directory.
struct Change {
    dir: usize,
    name: String,
    to: Option<usize>,
    open: bool,
}

/// A crash point: how many changes were made ahead of it, the open ones, and each node's content
/// whole and as last synced.
struct Point {
    made: usize,
    open: BTreeSet<usize>,
    contents: Vec<(Vec<u8>, Vec<u8>)>,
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
        let top = Node {
            dir: true,
            whole: Vec::new(),
            synced: Vec::new(),
        };
        let mut model = Model {
            nodes: vec![top],
            base: BTreeMap::new(),
            names: BTreeMap::new(),
            changes: Vec::new(),
        };
        for (path, file) in before {
            let (dir, name, _) = model.entry(path)?;
            let content = file.clone().unwrap_or_default();
            model.names.insert((dir, name), model.nodes.len());
            model.nodes.push(Node {
                dir: file.is_none(),
                whole: content.clone(),
                synced: content,
            });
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
        let open = true;
        self.changes.push(Change {
            dir,
            name,
            to,
            open,
        });
    }

    fn add(&mut self, dir: bool) -> usize {
        let (whole, synced) = (Vec::new(), Vec::new());
        self.nodes.push(Node { dir, whole, synced });
        self.nodes.len() - 1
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
                self.nodes[node].whole.extend(bytes);
                format!("write {}", public(path))
            }
            Op::Cut(path, length) => {
                let node = self.file(path)?;
                let length = usize::try_from(*length).map_err(|e| e.to_string())?;
                self.nodes[node].whole.resize(length, 0);
                format!("cut {}", public(path))
            }
            Op::Link(from, to) => {
                let node = self.file(from)?;
                let (dir, name, None) = self.entry(to)? else {
                    return Err(format!("a link over {}", public(to)));
                };
                self.change(dir, name, Some(node));
                format!("link {} {}", public(from), public(to))
            }
            Op::Remove(path) => {
                let (dir, name, Some(_)) = self.entry(path)? else {
                    return Err(format!("a removal of nothing at {}", public(path)));
                };
                self.change(dir, name, None);
                format!("remove {}", public(path))
            }
            Op::Sync(path) => {
                let node = self.node(path)?;
                if self.nodes[node].dir {
                    for change in self.changes.iter_mut().filter(|c| c.dir == node) {
                        change.open = false;
                    }
                    format!("sync the directory {}", public(path))
                } else {
                    self.nodes[node].synced = self.nodes[node].whole.clone();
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

    fn point(&self) -> Point {
        Point {
            made: self.changes.len(),
            open: (0..self.changes.len())
                .filter(|&c| self.changes[c].open)
                .collect(),
            contents: self
                .nodes
                .iter()
                .map(|n| (n.whole.clone(), n.synced.clone()))
                .collect(),
        }
    }

    /// The tree at `point` with each closed change and each open one that `with` takes, and each
    /// file whole where `whole` takes it, else as last synced.
    fn tree(
        &self,
        point: &Point,
        with: &dyn Fn(usize) -> bool,
        whole: &dyn Fn(usize) -> bool,
    ) -> Tree {
        let mut names = self.base.clone();
        for (at, change) in self.changes[..point.made].iter().enumerate() {
            if point.open.contains(&at) && !with(at) {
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
                let (content, synced) = &point.contents[node];
                let file = match self.nodes[node].dir {
                    true => {
                        dirs.push((node, path.clone()));
                        None
                    }
                    false => Some(if whole(node) { content } else { synced }.clone()),
                };
                tree.insert(path, file);
            }
        }
        tree
    }

    /// The states that the model names at `point`.
    fn states(&self, point: &Point) -> Vec<Tree> {
        let (none, all) = (|_| false, |_| true);
        let mut states = vec![
            self.tree(point, &none, &none),
            self.tree(point, &none, &all),
            self.tree(point, &all, &none),
            self.tree(point, &all, &all),
        ];
        for &open in &point.open {
            let with = self.makers(point, open);
            states.push(self.tree(point, &|c| with.contains(&c), &none));
            states.push(self.tree(point, &|c| c != open, &all));
        }
        for (node, (content, synced)) in point.contents.iter().enumerate() {
            if content != synced {
                states.push(self.tree(point, &none, &|n| n == node));
                states.push(self.tree(point, &all, &|n| n != node));
            }
        }
        states
    }

    /// The open change `open` with the open changes at `point` that made the directories on its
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
    for op in ops(record, root)? {
        let Some(step) = model.apply(&op)? else {
            continue;
        };
        match &op {
            Op::Link(_, to) if names.contains(to) => {
                let bytes = model.nodes[model.node(to)?].whole.clone();
                links.push((to.clone(), bytes, model.entry(to)?.0, steps.len()));
            }
            Op::Sync(path) => syncs.push((steps.len(), model.node(path)?)),
            _ => {}
        }
        steps.push(step);
        points.push(model.point());
    }
    let last = points.len() - 1;
    let replayed = model.tree(&points[last], &|_| true, &|_| true);
    let differs = |path: &&String| replayed.get(*path) != after.get(*path);
    if let Some(path) = replayed.keys().chain(after.keys()).filter(differs).min() {
        let at = public(path);
        return Err(format!(
            "the record does not replay to the directory behind the reply at {at}"
        ));
    }
    let published = links.into_iter().map(|(name, bytes, dir, at)| {
        let synced = syncs.iter().find(|(step, node)| *step > at && *node == dir);
        (name, bytes, synced.map_or(last, |(step, _)| step + 1))
    });
    let (mut ids, mut states, mut at) = (HashMap::new(), Vec::new(), Vec::new());
    for point in &points {
        let here = model.states(point).into_iter().map(|tree: Tree| {
            *ids.entry(tree.clone()).or_insert_with(|| {
                states.push(tree);
                states.len() - 1
            })
        });
        at.push(here.collect());
    }
    Ok(Replay {
        steps,
        points: at,
        states,
        published: published.collect(),
    })
}

/// A record written by hand in the form that `strace -f -y` prints, of one process on the
/// update's directory `root`: relative paths for the calls with a directory's fd, absolute ones
/// for `mkdirat`.
pub struct Hand {
    root: String,
    pub text: String,
}

impl Hand {
    pub fn new(root: &str) -> Hand {
        let (root, text) = (root.to_owned(), String::new());
        Hand { root, text }
    }

    fn line(mut self, call: String) -> Hand {
        self.text.push_str(&format!("1 {call}\n"));
        self
    }

    fn at(&self, path: &str) -> String {
        match path {
            "" => self.root.clone(),
            _ => format!("{}/{path}", self.root),
        }
    }

    pub fn make(self, path: &str) -> Hand {
        let (root, at) = (&self.root, self.at(path));
        let call = format!(
            "openat(AT_FDCWD<{root}>, \"{path}\", O_WRONLY|O_CREAT|O_EXCL, 0666) = 3<{at}>"
        );
        self.line(call)
    }

    pub fn mkdir(self, path: &str) -> Hand {
        let call = format!(
            "mkdirat(AT_FDCWD<{}>, \"{}\", 0777) = 0",
            self.root,
            self.at(path)
        );
        self.line(call)
    }

    pub fn write(self, path: &str, text: &str) -> Hand {
        let escaped = text
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        let n = text.len();
        let call = format!("write(3<{}>, \"{escaped}\", {n}) = {n}", self.at(path));
        self.line(call)
    }

    pub fn sync(self, path: &str) -> Hand {
        let call = format!("fsync(3<{}>) = 0", self.at(path));
        self.line(call)
    }

    pub fn link(self, from: &str, to: &str) -> Hand {
        let root = &self.root;
        let call =
            format!("linkat(AT_FDCWD<{root}>, \"{from}\", AT_FDCWD<{root}>, \"{to}\", 0) = 0");
        self.line(call)
    }

    pub fn remove(self, path: &str) -> Hand {
        let call = format!("unlinkat(AT_FDCWD<{}>, \"{path}\", 0) = 0", self.root);
        self.line(call)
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
pub fn tree(entries: &[(&str, Option<&str>)]) -> Tree {
    let entry = |(path, text): &(&str, Option<&str>)| {
        (
            (*path).to_owned(),
            text.map(|text| text.as_bytes().to_vec()),
        )
    };
    entries.iter().map(entry).collect()
}

/// Groups 2 and 3 of the ticket: the model's own rules and the replay's refusals, on records
/// written by hand.
#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/u";

    /// The states at the last crash point of `hand`, which replays to `after` from nothing.
    fn at_end(hand: Hand, after: &Tree) -> Vec<Tree> {
        let replay = replay(&hand.text, ROOT, &Tree::new(), after, &[]).expect("it replays");
        let last = replay.points.last().expect("a crash point");
        last.iter()
            .map(|&state| replay.states[state].clone())
            .collect()
    }

    /// A file's sync leaves its name open, and a directory's sync leaves the content open.
    /// Rejects a model that takes a file's sync for its name's, or a directory's for its files'.
    #[test]
    fn a_files_sync_makes_no_name_durable_and_a_directorys_sync_no_content() {
        let after = tree(&[("f", Some("x"))]);
        let by_file = at_end(Hand::new(ROOT).make("f").write("f", "x").sync("f"), &after);
        let by_dir = at_end(Hand::new(ROOT).make("f").write("f", "x").sync(""), &after);
        assert!(by_file.iter().any(|state| !state.contains_key("f")));
        assert!(by_dir.iter().all(|state| state.contains_key("f")));
        assert!(by_dir.iter().any(|state| state["f"] == Some(Vec::new())));
    }

    /// A file synced with its directory falls with that directory's open name, and stands in no
    /// state without it. Rejects a model that keeps a name whose directory fell.
    #[test]
    fn a_name_under_an_open_directory_falls_with_it() {
        let hand = Hand::new(ROOT).mkdir("d").make("d/f").write("d/f", "x");
        let after = tree(&[("d", None), ("d/f", Some("x"))]);
        let states = at_end(hand.sync("d/f").sync("d"), &after);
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
        let after = tree(&[("r", Some("r"))]);
        let states = at_end(hand, &after);
        assert!(states.iter().all(|state| *state == after), "{states:?}");
    }

    /// A write that another process's lines split is joined and placed where it returned; a
    /// failed call, a call outside the directory and an open that only reads make no op. Rejects
    /// a parser that drops the split write, which leaves `f` empty.
    #[test]
    fn a_split_call_is_joined() {
        let record = r#"1 openat(AT_FDCWD</u>, "f", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</u/f>
1 write(3</u/f>, "\x61\"b", 3 <unfinished ...>
2 openat(AT_FDCWD</u>, "g", O_WRONLY|O_CREAT, 0666) = 4</u/g>
2 unlinkat(AT_FDCWD</u>, "h", 0) = -1 ENOENT (No such file or directory)
2 write(1</elsewhere/log>, "x", 1) = 1
2 openat(AT_FDCWD</u>, "f", O_RDONLY|O_CLOEXEC) = 5</u/f>
2 --- SIGCHLD {si_signo=SIGCHLD} ---
1 <... write resumed>)          = 3
"#;
        let after = tree(&[("f", Some("a\"b")), ("g", Some(""))]);
        let replayed = replay(record, ROOT, &Tree::new(), &after, &[]).expect("it replays");
        assert_eq!(replayed.steps, ["make f", "make g", "write f"]);
    }

    /// Group 3: an unknown call on the directory, two calls on one entry that overlap, and a
    /// record that does not replay to the directory behind it are refused; an unknown call
    /// outside the directory is dropped. Rejects a parser that drops what it does not know.
    #[test]
    fn the_replay_refuses_what_it_cannot_account_for() {
        let refusal = |record: &str, before: Tree, after: Tree| match replay(
            record,
            ROOT,
            &before,
            &after,
            &[],
        ) {
            Ok(_) => String::from("replayed"),
            Err(refused) => refused,
        };
        let rename = "1 renameat2(AT_FDCWD</u>, \"a\", AT_FDCWD</u>, \"b\", 0) = 0\n";
        let (a, b) = (tree(&[("a", Some(""))]), tree(&[("b", Some(""))]));
        assert!(refusal(rename, a, b).contains("does not know"));
        let outside = "1 renameat2(AT_FDCWD</u>, \"/v/a\", AT_FDCWD</u>, \"/v/b\", 0) = 0\n";
        assert_eq!(refusal(outside, Tree::new(), Tree::new()), "replayed");
        let overlap =
            "1 write(3</u/f>, \"a\", 1 <unfinished ...>\n2 write(4</u/f>, \"b\", 1) = 1\n\
                       1 <... write resumed>) = 1\n";
        let (empty, ba) = (tree(&[("f", Some(""))]), tree(&[("f", Some("ba"))]));
        assert!(refusal(overlap, empty, ba).contains("overlap"));
        let written = Hand::new(ROOT).make("f").write("f", "x");
        let other = tree(&[("f", Some("y"))]);
        assert!(refusal(&written.text, Tree::new(), other).contains("does not replay"));
    }
}
