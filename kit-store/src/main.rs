//! `kit-store`: brings each new release of a kit into the campaigns of a host.

mod ahead;
mod attach;
mod back;
mod channel;
mod check;
mod deployment;
mod diff;
mod direct;
mod door;
mod durable;
mod earlier;
mod facts;
mod files;
mod gate;
mod go;
mod head;
mod host;
mod lapse;
mod late;
mod lay;
mod looked;
mod mail;
mod modes;
mod owed;
mod owner_rows;
mod pass;
mod procs;
mod rotate;
mod search;
mod text;
mod trees;
mod trial;
mod units;
mod urgent;
mod waits;
mod words;

use channel::{Channel, Shipment};
use deployment::{BrokenPipe, Subscription};
use files::{At, Res};
use host::{Config, Top};
use looked::Passed;
use pass::State;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{self, Write};
use std::num::NonZeroU64;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};
use text::shown;

const USAGE: &str = "usage:
On a campaign host:
  kit-store setup CHANNEL.json [JOIN.json ...]   lay the store, enroll the campaigns, take the newest releases
  kit-store join JOIN.json                       enroll one more campaign
  kit-store enroll JOIN.json                     the same, or renew a join, on a host that stands. It runs no pass, takes no
                                                 release that waits for any campaign, and asks systemd for nothing. It
                                                 changes nothing while no head of the channel reads
  kit-store leave CAMPAIGN KIT                   give a campaign its own programs back
  kit-store remove                               give every campaign its own programs back and remove the store
  kit-store status [TOP] [--json]                what each campaign runs, and why where it is not the newest
  kit-store effective CAMPAIGN KIT [--json] [--pid PID]
                                                 whether the next start of a communication component gets the active
                                                 release, and whether process PID runs it. 1: no, and why. 2: a fact
                                                 that decides is not known here. A yes also names what changes nothing
                                                 on it, as a job that failed. --json gives each fact by itself
  kit-store offers [CAMPAIGN]                    each release that waits for a campaign's go, and the line that gives it
  kit-store changed CAMPAIGN KIT DIRECTORY       copy the kit files that the campaign has changed
  kit-store go-back CAMPAIGN KIT [RELEASE] WHY   take this campaign alone back to RELEASE, or to what it ran before
  kit-store revise CAMPAIGN KIT [TREE]           make them, or TREE, the campaign's own revision
  kit-store forget-paths CAMPAIGN KIT FILE       open the paths in FILE no more, and lay and remove none of them
  kit-store holds PLACE ...                      whether a file or directory PLACE has a word that holds each lay for some
                                                 hours; the program `ready` of a join asks this. 1: it does, and why
  kit-store pass [TOP]                           one pass now
  kit-store run TOP CAMPAIGN KIT [--else OWN] PROGRAM [ARG ...]
At the publisher:
  kit-store key FILE                             make the private key FILE and print the public half
  kit-store sign CHANNEL.json KEY [KIT ...] [--over-head-of OTHER-KEY --why WHY RESULTS]
                                                 sign the channel's head; each new KIT stands at its newest release.
                                                 --over-head-of lays it in the place of a head by OTHER-KEY
  kit-store ship CHANNEL.json KEY KIT CONTRACT TREE CHECK[,CHECK ...] [FROM [REVISION ...]]
                 [--stages 'HOST / HOST ... / *' | --urgent WHY RESULTS] [--uses N] [--rest MINUTES]
                 [--open-closed-files]           sign TREE and lay it in the channel; it holds each REVISION.
                                                 Where a head stands, it goes on trial at the first stage, which
                                                 is one host. --urgent sends it to every host at once and logs WHY.
                                                 --open-closed-files ships entries that are closed to other logins
  kit-store ship --direct SAID.json CHANNEL.json KEY KIT CONTRACT TREE CHECK[,CHECK ...] FROM RESULTS
                 [--fence 'HOST WHY' ...] [--open-closed-files]
                                                 the final release of a communication component. Each host with the kit
                                                 installs it, and nothing runs it. SAID.json is what its author says of it.
                                                 HOST goes without it
  kit-store activate CHANNEL.json[,OTHER.json ...] KEY KIT RELEASE WHY RESULTS
                 [--behind 'HOST WHY' ...] [--behind 'HOST/CAMPAIGN WHY' ...]
                                                 the installed direct RELEASE stands at every host. It goes to the first
                                                 channel, and has to understand what stands in each other one. Name each
                                                 channel that has KIT, or it refuses. `stop` with its number leads back. It
                                                 refuses while a `stop` has not reached one of these channels, and while
                                                 no report proves that a host or a campaign hears it, and --behind leaves
                                                 that one behind.
                                                 This one and `ship --direct` end at 3 where the release is in force and
                                                 something behind it is not written. The same call writes it
  kit-store looked TEXT proof|break passed|failed OUTPUT
                                                 print what this session found on an act that takes the check by two
                                                 roles; OUTPUT has what it ran and what that printed. Such a call
                                                 prints TEXT and ends. RESULTS are --looked FILE --looked FILE, one of
                                                 each role, and the same call goes through with them. The calls are
                                                 `ship` with `--urgent` or `--direct`, `activate`,
                                                 `sign --over-head-of`, `rotate` without a host, `withdraw` of a release that a head has
                                                 named, and `lift` behind a `freeze --over-head-of`
  kit-store hand-in INBOX KIT CONTRACT TREE CHECK[,CHECK ...] [FROM [REVISION ...]]
                 [--stages ...] [--uses N] [--rest MINUTES] [--open-closed-files]
                                                 lay a copy of TREE in INBOX for the gate; it needs no key
  kit-store stage MAIL.json KEY INBOX KIT DIGEST [--ask FORM]
                                                 lay the tree that waits in INBOX in the trusted runner's bucket, and ask
                                                 for a play of FORM. It signs and ships nothing
  kit-store gate INBOX CHANNEL.json KEY [--expected FILE] [--check PROGRAM [--within SECONDS]]
                                                 ship each candidate that nothing holds, and write the outcome beside
                                                 it; a timer calls this. It hands in the approved trees of FILE that
                                                 are younger than the last release. PROGRAM gets the directory of each
                                                 candidate that would ship: 0 ships it, 1 refuses it with the words of
                                                 PROGRAM, and any other end waits. SECONDS is 120 unless given
  kit-store advance CHANNEL.json KEY             move each release on, or take it back; a timer calls this
  kit-store stop CHANNEL.json KEY KIT [N] WHY    take release N back, which is on trial or stands. One that stands gives
                                                 way to the release that stood ahead of it. Where none is
                                                 left, the call freezes KIT and ends with status 1. The same call again goes
                                                 on where a channel did not answer, and ends with 0 where nothing is left
  kit-store way-back CHANNEL.json [KEY WHY KIT=N ...]
                                                 note that release N of KIT stood ahead of the one that stands, where an
                                                 earlier build left no word on that. A `stop` leads there. Without KEY it
                                                 names each kit that lacks the word, with its earlier releases
  kit-store freeze CHANNEL.json KEY WHY [KIT ...]  no host takes a new release of KIT, or of any kit
                                                 `stop` and `freeze` take --over-head-of OTHER-KEY, for a head of the
                                                 channel by a key that is not yours. The fault of the call names it. Every kit
                                                 is frozen then, until a `lift` behind the check by two roles
  kit-store lift CHANNEL.json KEY [KIT ...] [--right WHY] [RESULTS]
                                                 end the freeze, or that of KIT. A kit whose `stop` found no way back
                                                 stays frozen until a `lift` names it
  kit-store rotate CHANNEL.json KEY NEW-KEY [--gone 'HOST ...' --why WHY RESULTS] [--stolen]
                                                 put the channel under NEW-KEY, which `key` made; KEY vouches for it.
                                                 --stolen vouches for nothing, and `setup` brings each host the new key
  kit-store rotate CHANNEL.json NEW-KEY --lost [--gone 'HOST ...' --why WHY RESULTS]
                                                 the same where KEY is lost: the head in the channel says what is in
                                                 force, and `setup` brings each host the new key
  kit-store fleet CHANNEL.json [--json]          what is in force, the urgent releases and the checks by two roles
                                                 of the last 30 days, and the last report of every host
  kit-store digest TREE                          the digest of TREE, as an approval and a release name it
  kit-store owed EXPECTED CHANNEL.json [--before EARLIER] [--json]
                                                 one state for each campaign and kit of the file EXPECTED; a row that
                                                 EARLIER has and EXPECTED lost stays in the list
  kit-store forget CHANNEL.json KEY HOST WHY [--gone]
                                                 count a host no more that reports no more; its next report undoes it.
                                                 An `activate` still names it, unless --gone says that it is gone for good
  kit-store withdraw CHANNEL.json KEY KIT RELEASE WHY [RESULTS]
                                                 delete the archive of a release in every version; its record stays
  kit-store serial CHANNEL.json                  the serial of the channel's head, for a new host's `least`
Each of these takes several channels as one word, with a comma between their files.
The words --top DIR and --host NAME ahead of a command set another store and this host's name. The
word --no-units ahead of both lays a store that changes no unit, so its passes are yours to start.
A store stands in ~/.local/share/systemd/kit-store unless DIR says otherwise.";

fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

fn archive(top: &Top) -> Res<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let state = std::env::var_os("XDG_STATE_HOME")
        .map_or_else(|| Path::new(&home).join(".local/state"), PathBuf::from);
    Ok(state.join(top.unit()))
}

fn hostname() -> String {
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    name.trim().split('.').next().unwrap_or("host").to_owned()
}

fn status(top: &Top, state: &State, json: bool) -> Res<ExitCode> {
    let mut report = pass::report(top, state)?;
    report["at"] = state.at.clone().into();
    if json {
        say(&report.to_string());
        // A program that reads the data judges the faults in it by itself.
        return Ok(ExitCode::SUCCESS);
    }
    say(&format!(
        "kit store {}: {}",
        top.path().display(),
        pass::pulse(&state.at, false)
    ));
    for line in report["lines"].as_array().into_iter().flatten() {
        say(&shown(line.as_str().unwrap_or_default()));
    }
    for row in report["directories"].as_array().into_iter().flatten() {
        let let_go = row["let_go"].as_array().into_iter().flatten();
        let let_go: Vec<_> = let_go.filter_map(serde_json::Value::as_str).collect();
        if let_go.len() > lay::NAMED {
            let (campaign, kit) = (row["campaign"].as_str(), row["kit"].as_str());
            let name = format!(
                "{} {}",
                campaign.unwrap_or_default(),
                kit.unwrap_or_default()
            );
            for path in let_go {
                say(&shown(&format!("{name}: stays with the campaign: {path}")));
            }
        }
    }
    // One line for each reason of a join, since a store can hold many trees.
    let mut kept = BTreeMap::<_, Vec<_>>::new();
    for (tree, why) in &state.kept {
        let (part, tree) = tree.split_once(' ').unwrap_or(("the store", tree));
        let short: String = tree
            .rsplit('/')
            .next()
            .unwrap_or(tree)
            .chars()
            .take(12)
            .collect();
        kept.entry((part, why)).or_default().push(short);
    }
    for ((part, why), trees) in kept {
        say(&format!("{part} keeps {}: {why}", trees.join(" ")));
    }
    Ok(ExitCode::from(u8::from(!state.faults.is_empty())))
}

/// The status behind a `setup` or a `join`, and in its last line how the call ended. A fault of the store itself or of one of
/// JOINED (`CAMPAIGN/KIT`) fails it. One of another join does not: this call has changed nothing there.
fn ended(top: &Top, joined: &[String]) -> Res<ExitCode> {
    // A pass of the timer can come at any moment. The lines and the status speak of one and the same pass.
    let state = State::of(top);
    status(top, &state, false)?;
    // The name of a fault ends with its join, such as `channel for CAMPAIGN/KIT`. One of the store itself has no such word.
    let itself = format!("{}/{}", host::HOST, host::SELF);
    let elsewhere = |name: &String| {
        let part = name.rsplit(' ').next().unwrap_or(name);
        part.contains('/') && part != itself && !joined.iter().any(|own| own == part)
    };
    let (besides, own): (Vec<_>, Vec<_>) =
        (state.faults.iter()).partition(|(name, _)| elsewhere(name));
    let told = |faults: &[(&String, &(String, String))]| {
        let told = faults
            .iter()
            .map(|(name, (_, why))| format!("{name}: {why}"));
        shown(&told.collect::<Vec<_>>().join("; ").replace('\n', " | "))
    };
    if !besides.is_empty() {
        say(&format!("not of this call: {}", told(&besides)));
    }
    let what = match joined {
        [] => "the store stands".to_owned(),
        _ => format!("the store stands, with {}", joined.join(", ")),
    };
    say(&match own.is_empty() {
        true => format!("done: {what}"),
        false => format!("{what}, and this call FAILED: {}", told(&own)),
    });
    Ok(ExitCode::from(u8::from(!own.is_empty())))
}

/// A directory of this process alone below the shared temporary one. A name that stands is refused.
fn work() -> Res<PathBuf> {
    let place = std::env::temp_dir().join(format!("kit-store-{}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&place)
        .at(place.display())?;
    Ok(place)
}

fn channels(files: &str) -> Res<Vec<Channel>> {
    let read = |file| {
        let channel = Channel::given(Path::new(file))?;
        channel.check().map(|()| channel)
    };
    files.split(',').map(read).collect()
}

/// Runs ACT with a directory of its own.
fn within<T>(act: impl FnOnce(&Path) -> Res<T>) -> Res<T> {
    let scratch = work()?;
    let done = act(&scratch);
    files::remove(&scratch)?;
    done
}

/// Takes the option NAME and its value out of WORDS.
fn option<'a>(words: &mut Vec<&'a str>, name: &str) -> Res<Option<&'a str>> {
    let Some(at) = words.iter().position(|word| *word == name) else {
        return Ok(None);
    };
    if at + 1 >= words.len() {
        return Err(format!("{name}: it needs a value"));
    }
    Ok(words.drain(at..at + 2).next_back())
}

/// Takes the results of both roles out of WORDS.
fn results(words: &mut Vec<&str>) -> Res<Option<Passed>> {
    match (option(words, "--looked")?, option(words, "--looked")?) {
        (None, _) => Ok(None),
        (Some(one), Some(two)) => Passed::read([one, two]).map(Some),
        _ => Err("--looked: the check by two roles takes the results of both".into()),
    }
}

/// The key whose head in the channel gives way to a `stop` or a `freeze`, and to a `sign` behind the check by two roles.
const PAST: &str = "--over-head-of";

/// Whether WORDS have the option NAME, which has no value. It is taken out.
fn flag(words: &mut Vec<&str>, name: &str) -> bool {
    let at = words.iter().position(|word| *word == name);
    at.map(|at| words.remove(at)).is_some()
}

/// The number behind the option NAME, which is above zero.
fn count(words: &mut Vec<&str>, name: &str) -> Res<Option<u64>> {
    let text = option(words, name)?;
    let number = |text: &str| text.parse().map(NonZeroU64::get).at(name);
    text.map(number).transpose()
}

/// Takes each place of the option NAME and its value out of WORDS.
fn options<'a>(words: &mut Vec<&'a str>, name: &str) -> Res<Vec<&'a str>> {
    let mut found = Vec::new();
    while let Some(value) = option(words, name)? {
        found.push(value);
    }
    Ok(found)
}

/// The final release of a communication component, by the DRAFT of its author.
fn ship_direct(mut words: Vec<&str>, draft: &str) -> Res<ExitCode> {
    let passed = results(&mut words)?;
    let fenced = direct::fences("--fence", &options(&mut words, "--fence")?)?;
    let open = flag(&mut words, "--open-closed-files");
    if let Some(word) = words.iter().find(|word| word.starts_with("--")) {
        return Err(format!("{word}: --direct takes no such option"));
    }
    let [file, key, kit, contract, tree, checks, from] = words[..] else {
        return Err(
            "a direct release takes one text on where it comes from, and it holds no revision"
                .into(),
        );
    };
    let [channel] = &channels(file)?[..] else {
        return Err(
            "a manifest names its channel, so a direct release goes to one channel by each call"
                .into(),
        );
    };
    let asked = direct::Asked {
        kit,
        contract,
        checks: checks.split(',').map(str::to_owned).collect(),
        tree: Path::new(tree),
        from,
        said: files::read(Path::new(draft))?,
        fenced,
        open,
    };
    finished(&within(|scratch| {
        direct::ship(channel, Path::new(key), asked, passed.as_ref(), scratch)
    })?)
}

fn ship(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    if let Some(draft) = option(&mut words, "--direct")? {
        return ship_direct(words, draft);
    }
    let stages = option(&mut words, "--stages")?;
    let uses = count(&mut words, "--uses")?;
    let rest = count(&mut words, "--rest")?;
    let open = flag(&mut words, "--open-closed-files");
    let passed = results(&mut words)?;
    let urgent = option(&mut words, "--urgent")?;
    if urgent.is_some_and(|why| why.trim().is_empty()) {
        return Err("--urgent: it needs the reason".into());
    }
    if urgent.is_some() && stages.is_some() {
        return Err("--urgent goes to every host at once and takes no --stages".into());
    }
    if urgent.is_none() && passed.is_some() {
        return Err("--looked goes with --urgent alone".into());
    }
    // As the name of a revision it would let the tree out by the usual road.
    if let Some(word) = words.iter().find(|word| word.starts_with("--")) {
        return Err(format!(
            "{word}: `ship` has no such option, so nothing is shipped"
        ));
    }
    let [files, key, kit, contract, tree, checks, from @ ..] = &words[..] else {
        return usage();
    };
    let channels = channels(files)?;
    let asked = head::Wanted {
        stages,
        urgent,
        uses,
        rest,
    };
    let checks: BTreeSet<_> = checks.split(',').map(str::to_owned).collect();
    let (mut rows, mut digest) = (Vec::new(), String::new());
    let mut plan = within(|scratch| {
        let look = |channel| head::look_with(channel, Path::new(key), scratch);
        let seen = channels.iter().map(look).collect::<Res<Vec<_>>>()?;
        let all: Vec<_> = seen.iter().collect();
        let plan = head::plan(
            &channels.iter().collect::<Vec<_>>(),
            &all,
            kit,
            &asked,
            scratch,
        )?;
        if urgent.is_some() {
            channel::admits(kit, contract, &checks)?;
            let place = std::fs::canonicalize(tree).at(tree)?;
            digest = channel::may_ship(&place, Path::new(key), open)?;
        }
        for channel in channels.iter().filter(|_| urgent.is_some()) {
            // The call that ships reads the publisher's own copy of the head too, where that is the later one.
            let (head, _) = head::current(channel, Path::new(key), scratch)?;
            let refusal = |head: &head::Head| {
                let harm = head.harmful(kit, &digest);
                harm.or_else(|| head.refusal(kit, "ship"))
            };
            if let Some(why) = head.as_ref().and_then(refusal) {
                return Err(format!("{kit}: {why}"));
            }
            rows.push(head::row(channel, head.as_ref(), kit, scratch)?);
        }
        Ok(plan)
    })?;
    if let Some(why) = urgent {
        let words = |words: &[&str]| shown(&words.join(" "));
        let names: Vec<_> = checks.iter().map(String::as_str).collect();
        let mut act = format!(
            "ship --urgent {}: it goes to every host with the kit at its next pass\nthe tree {digest}\nthe contract {} with the checks {}\n",
            words(&[kit]),
            words(&[contract]),
            words(&names)
        );
        if let [from, holds @ ..] = from {
            act += &format!("from {}, and it holds: {}\n", words(&[from]), words(holds));
        }
        let count = |n: Option<u64>| n.map_or("the usual number of".to_owned(), |n| n.to_string());
        act += &format!(
            "it stands behind {} uses and {} minutes of rest\n",
            count(uses),
            count(rest)
        );
        if open {
            act += "its files that are closed to other logins go with it\n";
        }
        act += &format!("for: {}\n", words(&[why]));
        // A call that ended between two channels finds the first one done.
        let done = |row: &head::Row| row.gives(&digest);
        let lines = channels.iter().zip(&rows);
        let lines = lines.filter(|(_, row)| passed.is_none() || !done(row));
        let lines: Vec<_> = lines
            .map(|(channel, row)| row.state(&channel.source))
            .collect();
        looked::takes(passed.as_ref(), &act, &lines)?;
        plan.check = passed.map(|passed| head::Check {
            passed,
            act,
            tree: digest,
        });
    }
    for channel in &channels {
        let wanted = Shipment {
            kit,
            contract,
            checks: checks.clone(),
            tree: Path::new(tree),
            open,
            from: from.first().copied().unwrap_or(""),
            holds: from.iter().skip(1).map(|d| (*d).to_owned()).collect(),
            candidate: None,
            note: None,
            beside: &[],
            again: None,
            still: None,
        };
        let (release, word) =
            within(|scratch| channel.ship(Path::new(key), wanted, &plan, scratch))?;
        say(&format!(
            "{kit} release {} {word}: {}",
            release.generation, release.digest
        ));
    }
    Ok(ExitCode::SUCCESS)
}

fn hand_in(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let stages = option(&mut words, "--stages")?.map(str::to_owned);
    let uses = count(&mut words, "--uses")?;
    let rest = count(&mut words, "--rest")?;
    let open = flag(&mut words, "--open-closed-files");
    let [inbox, kit, contract, tree, checks, from @ ..] = &words[..] else {
        return usage();
    };
    let candidate = gate::Candidate {
        kit: (*kit).to_owned(),
        contract: (*contract).to_owned(),
        checks: checks.split(',').map(str::to_owned).collect(),
        from: from.first().copied().unwrap_or("").to_owned(),
        holds: from.iter().skip(1).map(|d| (*d).to_owned()).collect(),
        stages,
        uses,
        rest,
        digest: String::new(),
        at: String::new(),
        owed: false,
    };
    let place = gate::hand_in_as(Path::new(inbox), Path::new(tree), candidate, open)?;
    say(&place.display().to_string());
    Ok(ExitCode::SUCCESS)
}

fn stage(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let form = option(&mut words, "--ask")?;
    let [mail, key, inbox, kit, digest] = words[..] else {
        return usage();
    };
    let mail = files::read(Path::new(mail))?;
    let (key, inbox) = (Path::new(key), Path::new(inbox));
    for line in within(|scratch| mail::stage(mail, key, inbox, (kit, digest), form, scratch))? {
        say(&line);
    }
    Ok(ExitCode::SUCCESS)
}

fn gate(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let expected = option(&mut words, "--expected")?.map(Path::new);
    let seconds = count(&mut words, "--within")?;
    let check = option(&mut words, "--check")?;
    let [inbox, files, key] = words[..] else {
        return usage();
    };
    if seconds.is_some() && check.is_none() {
        return Err("--within is the time of a --check, and this call has none".into());
    }
    let check = check.map(|program| -> Res<_> {
        Ok(gate::Check {
            program: std::path::absolute(program).at("--check")?,
            within: seconds.map_or(gate::WITHIN, Duration::from_secs),
        })
    });
    let check = check.transpose()?;
    let channels = channels(files)?;
    let (inbox, key) = (Path::new(inbox), Path::new(key));
    let check = check.as_ref();
    each(gate::pass(inbox, &channels, key, expected, check)?)?;
    Ok(ExitCode::SUCCESS)
}

fn sign(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let passed = results(&mut words)?;
    let past = option(&mut words, PAST)?;
    let why = option(&mut words, "--why")?.unwrap_or_default();
    let [files, key, kits @ ..] = &words[..] else {
        return usage();
    };
    if past.is_some() && why.trim().is_empty() {
        return Err(format!("{PAST}: it needs the reason in --why"));
    }
    let (channels, key) = (
        channels(files)?,
        (Path::new(key), past.map(|past| (past, why))),
    );
    tell(&within(|scratch| {
        head::begin(&channels, key, kits, passed.as_ref(), scratch)
    })?);
    Ok(ExitCode::SUCCESS)
}

fn rotate(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let passed = results(&mut words)?;
    let why = option(&mut words, "--why")?.unwrap_or_default();
    let gone = option(&mut words, "--gone")?.unwrap_or_default();
    let stolen = flag(&mut words, "--stolen");
    let lost = flag(&mut words, "--lost");
    let (files, key, new) = match words[..] {
        [files, new] if lost && !stolen => (files, None, new),
        [files, key, new] if !lost => (files, Some(Path::new(key)), new),
        _ => return usage(),
    };
    let wanted = rotate::Wanted {
        files: files.split(',').collect(),
        key,
        new: Path::new(new),
        stolen,
        gone: gone.split_whitespace().map(str::to_owned).collect(),
        why,
        passed,
    };
    each(within(|scratch| rotate::rotate(&wanted, scratch))?)?;
    Ok(ExitCode::SUCCESS)
}

/// Says what a call did in each channel, and ends with the channels that did not go.
fn each((said, faults): (Vec<String>, Vec<String>)) -> Res<()> {
    tell(&said);
    match faults.is_empty() {
        true => Ok(()),
        false => Err(faults.join("; ")),
    }
}

fn tell(lines: &[String]) {
    for line in lines {
        say(&shown(line));
    }
}

fn fleet(channels: &[Channel]) -> Res<ExitCode> {
    tell(&within(|scratch| Ok(head::sentences(channels, scratch)))?);
    tell(&within(|scratch| Ok(urgent::recent(channels, scratch)))?);
    tell(&within(|scratch| Ok(looked::recent(channels, scratch)))?);
    let mut seen = Vec::new();
    for channel in channels {
        let reports = within(|scratch| channel.reports(scratch))?;
        let row = |(host, report)| (channel, host, report);
        seen.extend(reports.into_iter().map(row));
    }
    let reports = seen
        .iter()
        .filter_map(|(_, _, report)| report.as_ref().ok());
    let mut late: Vec<_> = reports
        .filter(|report| !report["removed"].is_string())
        .flat_map(late::lays)
        .collect();
    late.sort();
    tell(&late.iter().map(late::Lay::line).collect::<Vec<_>>());
    for (channel, host, report) in seen {
        let report = match report {
            Ok(report) => report,
            Err(why) => {
                let last = channel.last(&host);
                let last = last.as_ref().and_then(|last| last["at"].as_str());
                let last = last.map(|at| format!(". The last whole one is of {at}"));
                let last = last.unwrap_or_default();
                say(&shown(&format!(
                    "{host}: its report does not read: {why}{last}"
                )));
                continue;
            }
        };
        let text = |name: &str| report[name].as_str().unwrap_or("none").to_owned();
        if report["removed"].is_string() {
            let (host, at) = (text("host"), text("removed"));
            say(&shown(&match report["forgotten"].as_str() {
                Some(why) if report["gone"] == true => {
                    format!("{host}: gone for good since {at}, by the publisher: {why}")
                }
                Some(why) => format!("{host}: the publisher forgot it at {at}: {why}"),
                None => format!("{host}: its store was removed at {at}"),
            }));
            continue;
        }
        let program = text("program").chars().take(12).collect::<String>();
        let on = match report["key"].as_str() {
            Some(on) if on == channel.key => "on the present key".to_owned(),
            Some(on) => format!("NOT ON THE PRESENT KEY but on {}", rotate::short(on)),
            None => "an earlier build that names no key".to_owned(),
        };
        say(&shown(&format!(
            "{}: {}, program {program}, {on}",
            text("host"),
            pass::pulse(&text("at"), true)
        )));
        for line in report["lines"].as_array().into_iter().flatten() {
            say(&format!("  {}", shown(line.as_str().unwrap_or_default())));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn owed(words: &[&str]) -> Res<ExitCode> {
    let mut words = words.to_vec();
    let before = option(&mut words, "--before")?.map(Path::new);
    let json = flag(&mut words, "--json");
    let [file, files] = words[..] else {
        return usage();
    };
    let (mut read, mut unread) = (Vec::new(), Vec::new());
    for file in files.split(',') {
        match channels(file) {
            Ok(channel) => read.extend(channel),
            Err(why) => unread.push(why),
        }
    }
    let file = Path::new(file);
    let owed = within(|scratch| Ok(owed::owed(&read, None, &unread, file, before, scratch)))?;
    if json {
        say(&serde_json::to_string(&owed).at("owed")?);
    } else {
        tell(&owed.sentences());
    }
    match owed.complete {
        true => Ok(ExitCode::SUCCESS),
        false => Err(format!(
            "this list is INCOMPLETE: {}",
            owed.faults.join("; ")
        )),
    }
}

fn run(args: &[&str]) -> Res<ExitCode> {
    let mut args = args;
    let mut top = None;
    let mut name = None;
    let mut units = true;
    if let ["--no-units", rest @ ..] = args {
        units = false;
        args = rest;
    }
    while let [flag @ ("--top" | "--host"), value, rest @ ..] = args {
        match *flag {
            "--top" => top = Some(PathBuf::from(value)),
            _ => name = Some((*value).to_owned()),
        }
        args = rest;
    }
    let given =
        |path: Option<PathBuf>| -> Res<Top> { Top::new(&path.map_or_else(Top::default_path, Ok)?) };
    match args {
        ["version"] => say(host::VERSION),
        ["setup", channel, joins @ ..] => {
            let mut channel = Channel::given(Path::new(channel))?;
            let top = given(top)?;
            let config = Config {
                host: hostname(),
                least: channel.least.take().unwrap_or(0),
                channel,
                keep_hours: 7 * 24,
                keep: 2,
                most: host::MOST,
                units,
                archive: Some(archive(&top)?),
            };
            let joined = host::setup(&top, config, name, joins)?;
            pass::pass_anew(&top)?;
            return ended(&top, &joined);
        }
        ["join", file] => {
            let top = given(top)?;
            let joined = {
                let _turn = top.turn()?;
                host::join(&top, Path::new(file))?
            };
            pass::pass(&top)?;
            return ended(&top, &[pass::part_of(&joined)]);
        }
        ["enroll", file] => {
            let top = given(top)?;
            let _turn = {
                // A turn makes its file, so this comes ahead of it where no store stands.
                top.config()?;
                top.turn()?
            };
            let name = host::enroll(&top, Path::new(file))?;
            say(&format!(
                "{name} is enrolled. The next pass of this store's timer looks for its release, and this call took none that waits here"
            ));
        }
        ["leave", host::HOST, host::SELF] => {
            return Err(
                "the store's own program stays for as long as the store. `remove` ends both".into(),
            );
        }
        ["leave", campaign, kit] => {
            let top = given(top)?;
            let _turn = top.turn()?;
            let laid = files::optional::<attach::Laid>(&top.laid(campaign, kit))?;
            for line in host::leave(&top, campaign, kit)? {
                say(&line);
            }
            pass::left(&top, campaign, kit)?;
            say(&match laid.is_some_and(|laid| laid.is_closed()) {
                true => format!("{campaign} starts nothing of {kit} from now on"),
                false => format!("{campaign} starts its own programs of {kit} again"),
            });
        }
        ["changed", campaign, kit, to] => {
            let top = given(top)?;
            let _turn = top.turn()?;
            let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
            let join = laid.join.ok_or("the join did not finish")?;
            for path in lay::changed(&top, &join, Path::new(to), true, None)? {
                say(&path);
            }
        }
        ["go-back", campaign, kit, release @ .., why] if release.len() < 2 => {
            let top = given(top)?;
            let number = |n: &&str| n.parse().map_err(|_| format!("{n}: expected a number"));
            let release = release.first().map(number).transpose()?;
            if why.parse::<u64>().is_ok() {
                return Err(format!("{why}: give the reason behind the release"));
            }
            {
                let _turn = top.turn()?;
                top.sweep()?;
                let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
                let join = laid.join.ok_or("the join did not finish")?;
                say(&pass::go_back(&top, &join, release, why)?);
            }
            pass::pass(&top)?;
            return status(&top, &State::of(&top), false);
        }
        ["revise", campaign, kit, tree @ ..] if tree.len() < 2 => {
            let top = given(top)?;
            {
                let _turn = top.turn()?;
                top.sweep()?;
                let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
                let join = laid.join.ok_or("the join did not finish")?;
                say(&pass::revise(&top, &join, tree.first().map(Path::new))?);
            }
            pass::pass(&top)?;
            return status(&top, &State::of(&top), false);
        }
        ["forget-paths", campaign, kit, file] => {
            let top = given(top)?;
            let _turn = top.turn()?;
            let laid: attach::Laid = files::read(&top.laid(campaign, kit))?;
            let join = laid.join.ok_or("the join did not finish")?;
            let paths = host::listed(&std::fs::read(file).at(file)?)?;
            let all = lay::forget_paths(&top, &join, paths)?;
            say(&format!(
                "{campaign}: the store opens {all} files of {kit} no more. Nothing was written in the campaign"
            ));
        }
        ["remove"] => {
            let top = given(top)?;
            let (said, held, _) = host::remove(&top)?;
            for line in said {
                say(&line);
            }
            held.map_or(Ok(()), Err)?;
        }
        ["pass", rest @ ..] if rest.len() < 2 => {
            pass::pass(&given(rest.first().map(PathBuf::from).or(top))?)?;
        }
        ["holds", places @ ..] if !places.is_empty() => {
            let places: Vec<_> = places.iter().map(Path::new).collect();
            // The store names the paths that the release changes in a file, for the program that it asks ahead of a lay.
            let file = std::env::var_os("CHANGES").map(PathBuf::from);
            let all = file.map(|file| std::fs::read_to_string(&file).at(file.display()));
            let all = all.transpose()?;
            let changes = |name: &str| {
                let mut paths = all.iter().flat_map(|all| all.lines());
                paths.any(|path| words::means(name, path)) || !lay::stands_here(name)
            };
            let changes: words::Changes = &changes;
            // A store at another place than the usual one names itself to the program that it asks.
            let top = top.or_else(|| std::env::var_os("KIT_STORE_TOP").map(PathBuf::from));
            let since = given(top).map_or(SystemTime::UNIX_EPOCH, |top| words::since(&top));
            let held = words::holding(&places, all.as_ref().map(|_| changes), since)?;
            if let Some(why) = &held {
                say(why);
            }
            return Ok(ExitCode::from(u8::from(held.is_some())));
        }
        ["status", rest @ ..] => {
            let json = rest.contains(&"--json");
            let path = rest.iter().find(|word| **word != "--json");
            let top = given(path.map(PathBuf::from).or(top))?;
            return status(&top, &State::of(&top), json);
        }
        ["effective", campaign, kit, rest @ ..] => {
            let mut rest = rest.to_vec();
            let pid = option(&mut rest, "--pid")?;
            let pid = pid.map(|pid| pid.parse().at("--pid")).transpose()?;
            let json = flag(&mut rest, "--json");
            if !rest.is_empty() {
                return usage();
            }
            let (status, row) = facts::effective(&given(top)?, campaign, kit, pid)?;
            if json {
                say(&row.to_string());
            } else {
                let why = ["why", "beside"].map(|name| row[name].as_array());
                let why = why.into_iter().flatten().flatten();
                let why: Vec<_> = why.filter_map(serde_json::Value::as_str).collect();
                let active = &row["published"]["active"]["release"];
                say(&shown(&format!(
                    "{campaign} {kit}: {}, release {active} is active. {}",
                    row["answer"].as_str().unwrap_or_default(),
                    why.join(". ")
                )));
            }
            return Ok(ExitCode::from(status));
        }
        ["offers", campaign @ ..] if campaign.len() < 2 => {
            let top = given(top)?;
            for line in go::offers(&top, campaign.first().copied())? {
                say(&shown(&line));
            }
        }
        ["undo", at] => pass::undo(&given(Some(PathBuf::from(at)))?)?,
        ["own-units"] => {}
        ["records", at] => say(&pass::records(&given(Some(PathBuf::from(at)))?)?),
        ["back", at] => say(&pass::back(&given(Some(PathBuf::from(at)))?)?),
        ["check", at, instruction, evidence] => check::check(
            &given(Some(PathBuf::from(at)))?,
            Path::new(instruction),
            Path::new(evidence),
        )?,
        ["self-test", dir, other @ ..] if other.len() < 2 => {
            check::self_test(Path::new(dir), other.first().map(Path::new))?
        }
        ["key", file] => say(&channel::make_key(Path::new(file))?),
        ["ship", rest @ ..] => return ship(rest),
        ["looked", act, role, word @ ("passed" | "failed"), output] => {
            let (act, output) = (Path::new(act), Path::new(output));
            say(&looked::result(act, role, *word == "passed", output)?);
        }
        ["sign", rest @ ..] => return sign(rest),
        ["advance", files, key] => {
            let channels = channels(files)?;
            each(within(|scratch| {
                head::advance(&channels, Path::new(key), scratch)
            })?)?;
        }
        ["freeze", rest @ ..] => {
            let mut words = rest.to_vec();
            let past = option(&mut words, PAST)?;
            let [files, key, why, kits @ ..] = &words[..] else {
                return usage();
            };
            let (channels, key) = (channels(files)?, (Path::new(key), past));
            each(within(|scratch| {
                head::freeze(
                    &channels,
                    key,
                    head::Freeze::Begins(why),
                    kits,
                    None,
                    scratch,
                )
            })?)?;
        }
        ["lift", rest @ ..] => {
            let mut words = rest.to_vec();
            let passed = results(&mut words)?;
            let right = option(&mut words, "--right")?;
            let [files, key, kits @ ..] = &words[..] else {
                return usage();
            };
            let act = right.map_or(head::Freeze::Ends, head::Freeze::Right);
            if right.is_some_and(|why| why.trim().is_empty() || kits.is_empty()) {
                return Err(
                    "--right: it needs the kit whose release is right, and how you know that"
                        .into(),
                );
            }
            let channels = channels(files)?;
            let key = (Path::new(key), None);
            each(within(|scratch| {
                head::freeze(&channels, key, act, kits, passed.as_ref(), scratch)
            })?)?;
        }
        ["rotate", rest @ ..] => return rotate(rest),
        ["activate", rest @ ..] => {
            let mut words = rest.to_vec();
            let passed = results(&mut words)?;
            let behind = direct::fences("--behind", &options(&mut words, "--behind")?)?;
            if let Some(word) = words.iter().find(|word| word.starts_with("--")) {
                return Err(format!("{word}: `activate` has no such option"));
            }
            let [file, key, kit, release, why] = words[..] else {
                return usage();
            };
            let channels = channels(file)?;
            let act = (kit, release.parse().at("RELEASE")?, why);
            let done = within(|scratch| {
                let key = Path::new(key);
                direct::activate(&channels, key, act, &behind, passed.as_ref(), scratch)
            });
            return finished(&done?);
        }
        ["stop", rest @ ..] => {
            let mut words = rest.to_vec();
            let past = option(&mut words, PAST)?;
            let (files, key, kit, release, why) = match words[..] {
                [files, key, kit, why] => (files, key, kit, None, why),
                [files, key, kit, release, why] => (files, key, kit, Some(release), why),
                _ => return usage(),
            };
            let (channels, key) = (channels(files)?, (Path::new(key), past));
            let release = release.map(|n| n.parse().at("RELEASE"));
            let of = (kit, release.transpose()?);
            let done = within(|scratch| head::stop(&channels, key, of, why, scratch))?;
            // The reports of the hosts can take long, and the caller has the word on the stop by then.
            tell(&done.said);
            for fault in &done.faults {
                let _ = writeln!(io::stderr(), "{}", shown(&format!("kit-store: {fault}")));
            }
            tell(&within(|scratch| Ok(done.stay(&channels, kit, scratch)))?);
            return Ok(ExitCode::from(u8::from(!done.faults.is_empty())));
        }
        ["way-back", files] => {
            let channels = channels(files)?;
            each(within(|scratch| back::lacking(&channels, scratch))?)?;
        }
        ["way-back", files, key, why, pairs @ ..] if !pairs.is_empty() => {
            let channels = channels(files)?;
            let [channel] = &channels[..] else {
                return Err(
                    "way-back: each channel counts its releases by itself, so name the file of one"
                        .into(),
                );
            };
            let pair = |pair: &&str| -> Res<_> {
                let (kit, n) = pair
                    .split_once("=")
                    .ok_or_else(|| format!("{pair}: expected KIT=RELEASE"))?;
                Ok((kit.to_owned(), n.parse::<u64>().at(pair)?))
            };
            let pairs = pairs.iter().map(pair).collect::<Res<Vec<_>>>()?;
            let pairs: Vec<_> = pairs.iter().map(|(kit, n)| (&**kit, *n)).collect();
            tell(&within(|scratch| {
                back::lead(channel, Path::new(key), why, &pairs, scratch)
            })?);
        }
        ["forget", files, key, host, why, ref more @ ..] if matches!(more, [] | ["--gone"]) => {
            let channels = channels(files)?;
            let host = (*host, !more.is_empty());
            each(within(|scratch| {
                head::forget(&channels, Path::new(key), host, why, scratch)
            })?)?;
        }
        ["withdraw", rest @ ..] => {
            let mut words = rest.to_vec();
            let passed = results(&mut words)?;
            let [files, key, kit, release, why] = words[..] else {
                return usage();
            };
            let channels = channels(files)?;
            let of = (kit, release.parse().at("RELEASE")?);
            each(within(|scratch| {
                head::withdraw(&channels, Path::new(key), of, why, passed.as_ref(), scratch)
            })?)?;
        }
        ["serial", file] => {
            let channel = Channel::given(Path::new(file))?;
            let head = within(|scratch| head::read(&channel, scratch))?;
            say(&head.map_or(0, |(head, _)| head.serial).to_string());
        }
        ["fleet", files] => return fleet(&channels(files)?),
        ["fleet", files, "--json"] => {
            let channels = channels(files)?;
            let (said, faults) = within(|scratch| Ok(head::data(&channels, scratch)))?;
            let whole = serde_json::json!({"complete": faults.is_empty(), "faults": faults, "channels": said});
            say(&whole.to_string());
            return Ok(ExitCode::from(u8::from(!faults.is_empty())));
        }
        ["owed", rest @ ..] => return owed(rest),
        ["digest", tree] => {
            let tree = std::fs::canonicalize(tree).at(tree)?;
            say(&deployment::bundle::digest(&tree).at(tree.display())?);
        }
        ["owner-rows-check", kit, digest] => return Ok(owner_rows::command(kit, digest)),
        ["owner-rows-mode"] => say(if owner_rows::active() {
            owner_rows::ROOT
        } else {
            "disabled"
        }),
        ["hand-in", rest @ ..] => return hand_in(rest),
        ["stage", rest @ ..] => return stage(rest),
        ["gate", rest @ ..] => return gate(rest),
        ["help" | "--help" | "-h"] => say(USAGE),
        _ => return usage(),
    }
    let _ = io::stdout().flush();
    Ok(ExitCode::SUCCESS)
}

/// Becomes a program of the release. The words for that program pass as they are, in any encoding.
fn start(words: &[OsString]) -> Res<ExitCode> {
    // `--ignore-pipe` reports that the caller ignores SIGPIPE; otherwise `start` checks the inherited SIGPIPE disposition.
    let (words, pipe) = match words.split_first() {
        Some((first, rest)) if first == "--ignore-pipe" => (rest, BrokenPipe::IsAnError),
        _ => (words, BrokenPipe::of_the_caller()),
    };
    let text = |at: usize| words.get(at).and_then(|w| w.to_str());
    let (Some(top), Some(campaign), Some(kit)) = (words.first(), text(1), text(2)) else {
        return usage();
    };
    let (own, at) = match text(3) {
        Some("--else") => (words.get(4).map(Path::new), 5),
        _ => (None, 3),
    };
    let Some(program) = text(at) else {
        return usage();
    };
    let key = Subscription {
        campaign: campaign.to_owned(),
        kit: kit.to_owned(),
    };
    let store = Path::new(top)
        .join("store")
        .join(format!("{campaign}.{kit}"));
    let args = &words[at + 1..];
    let mut why = deployment::start(&store, &key, own, program, args, pipe);
    if let Some(back) = own.and_then(attach::given_back) {
        why = deployment::start(&store, &key, Some(&back), program, args, pipe);
    }
    let _ = writeln!(io::stderr(), "{}", shown(&format!("kit-store: {why}")));
    Ok(ExitCode::from(127))
}

/// The status of a call that is in force, where it did not write all that lies behind the head.
const SHORT: u8 = 3;

/// Tells what a direct act did, and its status.
fn finished(done: &direct::Done) -> Res<ExitCode> {
    tell(&done.said);
    let Some(why) = &done.short else {
        return Ok(ExitCode::SUCCESS);
    };
    let line = format!(
        "kit-store: it is in force, and this is open: {why}. The same call again writes it"
    );
    let _ = writeln!(io::stderr(), "{}", shown(&line));
    Ok(ExitCode::from(SHORT))
}

fn usage() -> Res<ExitCode> {
    let _ = writeln!(io::stderr(), "{USAGE}");
    Ok(ExitCode::from(2))
}

fn main() -> ExitCode {
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some((first, rest)) = words.split_first() {
        if first == "run" {
            return start(rest).unwrap_or(ExitCode::FAILURE);
        }
    }
    let words: Res<Vec<&str>> = words
        .iter()
        .map(|w| {
            w.to_str()
                .ok_or_else(|| "an argument is not UTF-8".to_owned())
        })
        .collect();
    let checks = words.as_ref().is_ok_and(|words| {
        let words = words.strip_prefix(&["--no-units"]).unwrap_or(words);
        let mut words = words.chunks(2).map(|pair| pair[0]);
        words.find(|word| !["--top", "--host"].contains(word)) == Some("check")
    });
    words.and_then(|w| run(&w)).unwrap_or_else(|why| {
        if let Some(act) = looked::asked() {
            say(act);
        }
        let _ = writeln!(io::stderr(), "{}", shown(&format!("kit-store: {why}")));
        let own = files::disk_error(&why).filter(|_| checks);
        own.map_or(ExitCode::FAILURE, |error| {
            ExitCode::from(error.raw_os_error() as u8)
        })
    })
}
