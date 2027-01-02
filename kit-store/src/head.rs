//! The head of a channel is one signed text that says what is in force: for each kit the release that
//! stands, and the one on trial with the hosts that may take it. A host that has seen a head takes
//! nothing without a valid one. The publisher moves a release on once every host of its stage has used
//! it in ordinary work, and takes it back where one of them has not.

use crate::back::{self, Meant, Way};
use crate::channel::{turn, Channel, Parcel, Release, When, MAX_ENVELOPE};
use crate::direct;
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::host::{Config, Top, SELF};
use crate::lapse;
use crate::late;
use crate::looked::{self, Passed};
use crate::pass::{older, PATIENCE, STEP};
use crate::text::{parse_rfc3339, rfc3339, shown as plain};
use crate::trial::{Trial, Verdict, STILL};
use crate::waits::{self, Kind, Wait};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const HEAD: &str = "head.json";
/// A writer of the channel can hold a host on an old head for this long.
const LASTS: Duration = Duration::from_secs(72 * 3600);
/// How old a head is when the publisher signs it anew.
const RENEW: Duration = Duration::from_secs(3600);
/// The word of a stage for every host that has the kit.
pub const ALL: &str = "*";
/// The least ordinary uses at each host of a stage. The store's own are its passes.
const USES: u64 = 5;
const PASSES: u64 = 10;
/// `REST` sets the default rest of a trial in minutes.
const REST: u64 = 60;
/// The holder of a stolen key can sign a head of the greatest number, and none could follow it. So a change of a stolen key
/// counts no serial from here on.
pub const GREATEST: u64 = 1 << 62;

/// The time ahead of a head's end at which the fleet warns.
const SOON: Duration = Duration::from_secs(12 * 3600);

/// `FORM` is the greatest head form for which this build reads all kit rows.
pub const FORM: u64 = 1;

/// When `needs` exceeds `FORM`, `parsed` retains only kit rows keyed by `SELF` and sets `unknown` to `Some("needs")`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Head {
    pub serial: u64,
    pub at: String,
    pub expires: String,
    pub source: String,
    pub kits: BTreeMap<String, Row>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Frozen>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub needs: u64,
    #[serde(skip)]
    unknown: Option<String>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn parsed(mut value: Value) -> Res<Head> {
    let needs = value.get("needs").and_then(Value::as_u64).unwrap_or(0);
    let kits = value.get_mut("kits").and_then(Value::as_object_mut);
    if let Some(kits) = kits.filter(|_| needs > FORM) {
        kits.retain(|kit, _| kit == SELF);
    }
    let mut head: Head = serde_json::from_value(value.clone()).at("the channel's head")?;
    let mut direct = head.kits.values().filter_map(|row| row.direct.as_ref());
    let later = direct.find_map(|direct| direct.more.keys().next().cloned());
    head.unknown = match needs > FORM {
        true => Some("needs".into()),
        false => lost(&value, &serde_json::to_value(&head).at("head")?).or(later),
    };
    Ok(head)
}

/// `lost` follows matching object keys recursively and returns the name of the first non-null field missing from `read`.
fn lost(given: &Value, read: &Value) -> Option<String> {
    let mut fields = given.as_object()?.iter();
    fields.find_map(|(name, value)| match read.get(name) {
        Some(read) => lost(value, read),
        None => (!value.is_null()).then(|| name.clone()),
    })
}

fn known(head: Option<Head>) -> Res<Option<Head>> {
    match head.as_ref().and_then(|head| head.unknown.as_ref()) {
        Some(field) => Err(format!(
            "a later build of this program signed the channel's head, and this one does not know its field `{field}`. \
             Use the later one"
        )),
        None => Ok(head),
    }
}

impl Head {
    /// `lets_go` returns stops removed between `self` and `later`, matching by kit, `of`, and `at`. Each returned stop has a release manifest in
    /// `manifests` for `self.source` and its kit.
    fn lets_go(&self, later: &Head, manifests: &Path) -> Vec<Dropped> {
        let mut all = Vec::new();
        for (kit, row) in &self.kits {
            let kept = |stop: &Back| {
                let mut there = later.kits.get(kit).into_iter().flat_map(Row::halts);
                there.any(|own| (own.of, &own.at) == (stop.of, &stop.at))
            };
            let gone: Vec<_> = row.halts().filter(|stop| !kept(stop)).collect();
            if gone.is_empty() {
                continue;
            }
            let own = direct::copies_in(manifests, &self.source, kit);
            let gone = gone.into_iter().filter(|stop| own.contains_key(&stop.of));
            all.extend(gone.map(|stop| Dropped {
                kit: kit.clone(),
                stop: stop.clone(),
            }));
        }
        all
    }

    /// What is in force for all kits of the channel SOURCE. Two roles pass an act on the whole channel on this state, and a later one makes
    /// their results void. A trial that moves on or begins is none of it.
    pub fn state(head: Option<&Head>, source: &str) -> String {
        let source = plain(source);
        let Some(head) = head else {
            return format!("in {source}: this publisher has no head");
        };
        let kits = head.kits.iter().map(|(kit, row)| {
            let stands = row.stands.as_ref();
            let stands = stands.map_or("none".to_owned(), |named| named.generation.to_string());
            let stopped: Vec<_> = row.halts().map(|stop| stop.of.to_string()).collect();
            match stopped.is_empty() {
                true => format!("{} {stands}", plain(kit)),
                false => format!("{} {stands} (stopped: {})", plain(kit), stopped.join(", ")),
            }
        });
        let kits: Vec<_> = kits.collect();
        let kits = if kits.is_empty() {
            "of no kit".to_owned()
        } else {
            kits.join(", ")
        };
        let frozen = head.frozen.as_ref();
        let frozen = frozen.map_or(String::new(), |frozen| {
            format!("; {}", plain(&frozen.sentence()))
        });
        format!("in {source}: these releases stand: {kits}{frozen}")
    }

    /// Freezes KITS beside what is frozen, for WHY, and says so. OTHER is the strange key whose head gives way to this one. That holds every
    /// kit, since all of them come from this head then.
    fn hold(&mut self, kits: BTreeSet<String>, other: Option<&str>, why: &str) -> String {
        // A second freeze takes nothing out of the first.
        let first = self.frozen.take();
        let over = first.as_ref().filter(|first| first.is_over());
        // A head that was full can have cut this reason behind its first words.
        let over = over.and_then(|first| first.why.split(". ").next());
        let over = match other {
            Some(other) => format!("{OVER}{}. ", crate::rotate::short(other)),
            None => over.map_or(String::new(), |over| format!("{over}. ")),
        };
        let harms: String = (first.iter())
            .flat_map(|first| first.harms().map(|harm| first.word_on(harm)))
            .flatten()
            .map(|word| format!(". {word}"))
            .collect();
        let earlier = first.as_ref().and_then(|first| {
            let mine = first.kits.iter();
            let mine = mine.filter(|kit| !is_mark(kit) && !kits.contains(*kit));
            let mine = mine.filter(|kit| !first.by_harm(kit));
            let mine: Vec<_> = mine.map(String::as_str).collect();
            let why = first.without(&first.harms().collect::<Vec<_>>());
            let text = format!(". {} since {}: {why}", mine.join(" "), first.at);
            (!mine.is_empty() && !first.is_over()).then_some(text)
        });
        let earlier = earlier.unwrap_or_default();
        let mut all = first.map_or(BTreeSet::new(), |frozen| frozen.kits);
        for kit in &kits {
            let harm = all
                .iter()
                .find(|mark| harm_of(mark).is_some_and(|harm| harm.0 == kit));
            let harm = harm.and_then(|mark| harm_of(mark)).map(|harm| harm.1);
            if let Some(n) = harm {
                all.remove(&mark_of((kit, n)));
                all.insert(by_hand((kit, n)));
            }
        }
        all.extend(kits);
        if other.is_some() {
            let own: Vec<_> = (all.iter().filter_map(|mark| harm_of(mark)))
                .map(|(kit, _)| kit.to_owned())
                .collect();
            all.retain(|kit| is_mark(kit) || own.contains(kit));
            all.insert(ALL.to_owned());
        }
        let frozen = Frozen {
            kits: all,
            at: rfc3339(SystemTime::now()),
            why: clip(&format!("{over}{why}{harms}{earlier}"), REASON),
        };
        let word = format!("{}. {}", frozen.sentence(), frozen.keepers());
        self.frozen = Some(frozen);
        word
    }

    /// Freezes KIT, whose release N does harm for WHY and has no way back. A freeze that stands keeps its reason, its time and the hour in it.
    fn hold_harm(&mut self, kit: &str, n: u64, why: &str) -> String {
        let mut frozen = self.frozen.take().unwrap_or(Frozen {
            kits: BTreeSet::new(),
            at: rfc3339(SystemTime::now()),
            why: String::new(),
        });
        let harm = (kit, n);
        let own = format!("{}{}", start_of(harm), why.replace(". ", "; "));
        let last = frozen.word_on(harm).map(str::to_owned);
        let words = frozen
            .why
            .split(". ")
            .filter(|word| Some(*word) != last.as_deref());
        let words = words.filter(|word| !word.is_empty()).chain([&*own]);
        frozen.why = clip(
            words.collect::<Vec<_>>().join(". ").trim_end_matches('.'),
            REASON,
        );
        // The mark is no part of the reason, which a full head cuts. A freeze of the kit that stands by now is the one of a hand, unless an earlier
        // call of this `stop` made it.
        let ours = frozen.kits.contains(&mark_of(harm));
        let mark = match frozen.kits.contains(kit) && !ours {
            true => by_hand(harm),
            false => mark_of(harm),
        };
        frozen.kits.extend([kit.to_owned(), mark]);
        let word = frozen.sentence();
        self.frozen = Some(frozen);
        word
    }

    /// Freezes KIT again where the last cure of it has ended and the release that stands still does harm with no way back.
    fn hold_again(&mut self, kit: &str) -> Option<String> {
        let row = self.kits.get(kit)?;
        let mark = mark_of((kit, row.stands_at()));
        let ended = row.trials().next().is_none() && row.sealed().is_none();
        let frozen = self.frozen.as_mut()?;
        if !ended || !frozen.kits.contains(&mark) || frozen.covers(kit) {
            return None;
        }
        if frozen.kits.iter().all(|kit| is_mark(kit)) {
            frozen.at = rfc3339(SystemTime::now());
        }
        frozen.kits.insert(kit.to_owned());
        Some(format!("{kit} is {}", frozen.over(kit)))
    }

    /// Why the tree DIGEST is no cure of KIT: the release that stands has it, and does harm.
    pub fn harmful(&self, kit: &str, digest: &str) -> Option<String> {
        let stands = self.kits.get(kit)?.stands.as_ref()?;
        let harm = (kit, stands.generation);
        let frozen = self.frozen.as_ref()?;
        frozen.harms().find(|own| *own == harm)?;
        let word = frozen.word_on(harm).map(str::to_owned);
        let word = word.unwrap_or_else(|| start_of(harm).trim_end_matches(": ").to_owned());
        (stands.digest == digest).then(|| {
            format!(
                "{word}. This is the tree of release {}, so it is no cure of that. Where that release is right, `lift` with the name {kit} and --right WHY takes the stop back",
                stands.generation
            )
        })
    }

    /// Ends the freeze of KIT for a harm alone, since a cure goes on. The mark stays until that one stands.
    fn free(&mut self, kit: &str, passed: bool) -> Option<String> {
        let frozen = self.frozen.as_mut().filter(|frozen| frozen.by_harm(kit))?;
        frozen.kits.remove(kit);
        let shown = match passed {
            true => "",
            // The next host takes nothing under a freeze, and without one the offer that lapsed would leave the harm for good.
            false => ", which goes to its next host before any has shown that it is good",
        };
        Some(format!(
            "{kit} is free for its cure{shown}. {}",
            frozen.sentence()
        ))
    }

    /// Forgets each harm whose release stands no more, and ends the freeze that stood for that alone.
    fn settle(&mut self) {
        let Some(frozen) = &mut self.frozen else {
            return;
        };
        let stands = |kit: &str| self.kits.get(kit).map(Row::stands_at);
        let harms = frozen.harms().filter(|(kit, n)| stands(kit) != Some(*n));
        let gone: Vec<_> = harms.map(|(kit, n)| (kit.to_owned(), n)).collect();
        for (kit, n) in &gone {
            let harm = (&**kit, *n);
            frozen.kits.remove(&by_hand(harm));
            if frozen.kits.remove(&mark_of(harm)) {
                frozen.kits.remove(kit);
            }
            // The freeze by a hand lasts until its own end, with its reason.
            if !frozen.covers(kit) {
                frozen.why = frozen.without(&[harm]);
            }
        }
        if frozen.kits.is_empty() {
            self.frozen = None;
        }
    }

    pub fn freeze_of(&self, kit: &str) -> Option<&Frozen> {
        self.frozen.as_ref().filter(|frozen| frozen.covers(kit))
    }

    /// Why this build does not read the whole head, where a later one signed it.
    pub fn unread(&self) -> Option<String> {
        known(Some(self.clone())).err()
    }

    /// Why no release of `kit` goes out under a freeze, with the call that ends it for `kit` ahead of ACT. A freeze of every kit ends as a whole,
    /// so the others get one of their own.
    pub fn refusal(&self, kit: &str, act: &str) -> Option<String> {
        let frozen = self.freeze_of(kit)?;
        let sentence = frozen.sentence();
        if !frozen.kits.contains(ALL) {
            return Some(format!(
                "{sentence}. `lift` with the name {kit} first, and then {act} this one"
            ));
        }
        let others = self.kits.keys().chain(&frozen.kits);
        let others: BTreeSet<_> = others
            .filter(|name| *name != kit && *name != ALL && !is_mark(name))
            .collect();
        let again: String = others.iter().map(|name| format!(" {name}")).collect();
        let again = match again.is_empty() {
            true => again,
            false => format!(", `freeze`{again} again"),
        };
        Some(format!(
            "{sentence}. `lift` that first{again}, and then {act} this one"
        ))
    }
}

/// The kits of which no host takes anything that it does not run already.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Frozen {
    pub kits: BTreeSet<String>,
    pub at: String,
    pub why: String,
}

/// The reason of a freeze begins so where a `stop` or a `freeze` went over the head by another key. A `lift` then leaves the head of this
/// publisher in force in the place of that one, which takes the check by two roles.
const OVER: &str = "over the head by the key ";
/// What such a `lift` does, in the words that two roles look at.
const LIFT: &str = "lift a freeze that went over the head by another key, so that the head of this publisher takes its place\n";

/// The entry of a freeze that says that a `stop` found no way back from the release N of KIT. No kit has a name with a space, so a host passes
/// it over. It stays behind a `lift` of KIT for as long as that release stands.
fn mark_of((kit, n): (&str, u64)) -> String {
    format!("{kit} {n}")
}

/// The same where a hand has frozen KIT as well. No `advance` ends that.
fn by_hand(harm: (&str, u64)) -> String {
    mark_of(harm) + HAND
}

const HAND: &str = " +";

fn harm_of(mark: &str) -> Option<(&str, u64)> {
    let (kit, n) = mark.trim_end_matches(HAND).split_once(' ')?;
    Some((kit, n.parse().ok()?))
}

fn is_mark(kit: &str) -> bool {
    kit.contains(' ')
}

/// How the reason of a freeze begins on that release.
fn start_of((kit, n): (&str, u64)) -> String {
    format!("{kit} release {n} does harm: ")
}

impl Frozen {
    /// Each release that a `stop` found without a way back, by its kit and number.
    pub fn harms(&self) -> impl Iterator<Item = (&str, u64)> {
        self.kits.iter().filter_map(|mark| harm_of(mark))
    }

    /// This freeze without HARMS, whose releases are right after all. None: nothing is left of it.
    fn forgets(mut self, harms: &[(&str, u64)]) -> Option<Frozen> {
        self.why = self.without(harms);
        let of = |mark: &str| harm_of(mark).is_some_and(|harm| harms.contains(&harm));
        self.kits.retain(|kit| !of(kit));
        (!self.kits.is_empty()).then_some(self)
    }

    /// The stop of release N of KIT, where that does harm and nothing led back from it. The word on the next release that stands keeps it, so no
    /// later `stop` leads there.
    pub fn stop_of(&self, kit: &str, n: u64) -> Option<Back> {
        let harm = self.harms().find(|harm| *harm == (kit, n))?;
        let start = start_of(harm);
        let why = self.word_on(harm).map(|word| &word[start.len()..]);
        Some(Back {
            generation: n,
            of: n,
            at: rfc3339(SystemTime::now()),
            why: format!(
                "{STOOD}{}. Nothing led back from it, so it went on until its cure stood",
                why.unwrap_or("the reason is in the log of the publisher")
            ),
            beside: None,
        })
    }

    /// The part of its reason on HARM. None: a full head has cut it.
    fn word_on(&self, harm: (&str, u64)) -> Option<&str> {
        let start = start_of(harm);
        self.why.split(". ").find(|word| word.starts_with(&start))
    }

    /// Its reason without the parts on HARMS.
    fn without(&self, harms: &[(&str, u64)]) -> String {
        let gone: Vec<_> = harms
            .iter()
            .filter_map(|harm| self.word_on(*harm))
            .collect();
        let words = self.why.split(". ").filter(|word| !gone.contains(word));
        words.collect::<Vec<_>>().join(". ")
    }

    /// What a `lift` of KITS leaves of it. Each harm in it is one of a release that stands, since `settle` forgets the others ahead of each
    /// signature. One that names no kit ends all but the freeze of
    /// a kit without a way back: an hour ends no harm, so a hand has to name that one.
    fn less(&self, kits: &[&str]) -> Res<Option<Frozen>> {
        if self.kits.contains(ALL) && !kits.is_empty() {
            let why = self.sentence();
            return Err(format!(
                "every kit is {why}. `lift` that first, without a name"
            ));
        }
        let harms: Vec<_> = self.harms().collect();
        let harmful = |kit: &str| harms.iter().any(|harm| harm.0 == kit);
        let stays = |kit: &&String| {
            is_mark(kit)
                || match kits {
                    [] => harmful(kit),
                    kits => !kits.contains(&kit.as_str()),
                }
        };
        // The freeze by a hand ends with this call, in all or for the kits that it names. The one for the harm does not.
        let ends = |mark: &str| {
            harm_of(mark).is_some_and(|harm| kits.is_empty() || kits.contains(&harm.0))
        };
        let left = self.kits.iter().filter(stays).map(|kit| match ends(kit) {
            true => kit.trim_end_matches(HAND).to_owned(),
            false => kit.clone(),
        });
        let left: BTreeSet<_> = left.collect();
        let own = harms.iter().filter_map(|harm| self.word_on(*harm));
        let alone = left.iter().all(|kit| is_mark(kit) || harmful(kit));
        let why = match alone {
            true => own.collect::<Vec<_>>().join(". "),
            false => self.why.clone(),
        };
        Ok((!left.is_empty()).then(|| Frozen {
            kits: left,
            at: self.at.clone(),
            why,
        }))
    }

    fn is_over(&self) -> bool {
        self.why.starts_with(OVER)
    }

    pub fn covers(&self, kit: &str) -> bool {
        self.kits.contains(ALL) || self.kits.contains(kit)
    }

    /// Whether a harm alone freezes KIT. A cure that has passed its trial ends that by itself.
    fn by_harm(&self, kit: &str) -> bool {
        let mut harms = self.harms().filter(|harm| harm.0 == kit);
        !self.kits.contains(ALL)
            && self.kits.contains(kit)
            && harms.any(|harm| self.kits.contains(&mark_of(harm)))
    }

    /// The roles that end this freeze, and the calls that do.
    fn keepers(&self) -> String {
        let mut kits = self.kits.iter().filter(|kit| !is_mark(kit)).peekable();
        let what = match kits.peek() {
            Some(_) => "freeze",
            None => "harm",
        };
        let own = kits.any(|kit| !self.by_harm(kit));
        let own = match (self.is_over(), own) {
            (true, _) => Some("finds who wrote the head by the other key, ends that access to the channel, and calls `lift` behind the check by two roles"),
            (_, own) => own.then_some("calls `lift` where its reason holds no more"),
        };
        let harms = self.harms().map(|(kit, n)| {
            let back = match kit {
                SELF => "",
                _ => ", by `go-back` at each campaign that it hits",
            };
            format!("ends the harm of {kit} release {n} by a cure{back}, or by `lift` with --right WHY where that release is right")
        });
        let acts = own.map(str::to_owned).into_iter().chain(harms);
        format!(
            "No hour ends this {what}. The keeper of the channel looks at it each day, or the second keeper where that one is absent, and {}",
            acts.collect::<Vec<_>>().join(", and ")
        )
    }

    /// Why KIT waits under it. An hour ends no harm, so whoever reads this has to know the call that does.
    pub fn over(&self, kit: &str) -> String {
        let harm = self.harms().any(|harm| harm.0 == kit) && !self.kits.contains(ALL);
        let ends = match harm {
            true => format!(". `lift` with the name {kit} lets a cure go on"),
            false => String::new(),
        };
        format!("{}{ends}", self.sentence())
    }

    pub fn sentence(&self) -> String {
        let kits = self.kits.iter().filter(|kit| !is_mark(kit));
        let kits: Vec<_> = kits.map(String::as_str).collect();
        let (held, free): (Vec<_>, Vec<_>) = self.harms().partition(|harm| self.covers(harm.0));
        let say = |start: &str, harms: &[(&str, u64)], end: &str| {
            let harms = harms.iter().map(|(kit, n)| format!("{kit} release {n}"));
            let harms = harms.collect::<Vec<_>>().join(", ");
            match harms.is_empty() {
                true => harms,
                false => format!(". {start}{harms}{end}"),
            }
        };
        let start = match kits.is_empty() {
            true => "not frozen. ".to_owned(),
            false => format!("frozen since {} for {}: ", self.at, kits.join(" ")),
        };
        format!(
            "{start}{}{}{}",
            self.why,
            say("No way back from ", &held, ""),
            say(
                "No host whose store is 0.3.42 or later begins with ",
                &free,
                " until a cure stands. An earlier one does, and no way leads back from there"
            )
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Named {
    pub generation: u64,
    pub digest: String,
}

impl Named {
    pub fn of(release: &Release) -> Named {
        Named {
            generation: release.generation,
            digest: release.digest.clone(),
        }
    }
}

/// The way back of one campaign by its own word or by the hand of its publisher. The channel's head says nothing of it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Recall {
    pub at: String,
    pub why: String,
    /// The release that ran.
    pub from: u64,
    /// The last release that the channel had given then. The campaign takes a later one alone.
    pub of: u64,
    pub to: Named,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Row {
    /// The last release that passed its last stage. A new kit has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<Named>,
    /// The newest release on trial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<Staged>,
    /// The other releases on trial, the oldest first. Each goes on or ends by what its hosts say of it alone. A host of an
    /// earlier build reads `staged` alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Staged>,
    /// The way back from the last release that was stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
    /// The stops ahead of that one since a release last stood.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<Back>,
    /// What a communication component has beside it. An earlier build passes over it and stays at `stands`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<Direct>,
}

/// A direct release with the SHA-256 of its manifest.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sealed {
    pub release: Named,
    pub manifest: String,
}

/// A kit whose row has this is a communication component, also where it installs nothing now. It ends with a first release that nobody activated.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Direct {
    /// The release that each host installs and none runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installs: Option<Sealed>,
    /// The release that stands, where it came to that by an `activate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<Sealed>,
    /// The stopped release whose manifest says in `recovery` what the one that stands sends and reads, where that has no manifest of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Sealed>,
    /// When it did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub since: String,
    /// What the active releases that were stopped since can have left at a host.
    #[serde(default, skip_serializing_if = "Left::is_empty")]
    pub left: Left,
    /// When that ends by itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub until: String,
    /// The hosts that go without it, each with the reason.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fenced: BTreeMap<String, String>,
    /// The fields of a later build. No host and no publisher of this one passes over them.
    #[serde(flatten)]
    pub more: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Staged {
    pub release: Named,
    /// The hosts of every stage so far.
    pub hosts: BTreeSet<String>,
    pub then: Vec<BTreeSet<String>>,
    pub since: String,
    pub uses: u64,
    /// The minutes for which the files of a join that counts no use stand without a fault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Back {
    /// The release that stands, under a number above the stopped one.
    pub generation: u64,
    pub of: u64,
    pub at: String,
    pub why: String,
    /// The release that was on trial at one of the same hosts then. The stopped one was not tried apart from it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<u64>,
}

/// The first words of the reason of a stop that ended a release which stood. The head has no other mark of it, so an earlier build reads it
/// and signs over it.
pub const STOOD: &str = "after it stood: ";

impl Back {
    /// Whether the stop ended a release that stood, and no trial.
    pub fn stood(&self) -> bool {
        self.why.starts_with(STOOD)
    }

    pub fn sentence(&self) -> String {
        let Back { of, at, why, .. } = self;
        let beside = self.beside.map_or(String::new(), |n| {
            format!(
                ". It was not tried without release {n}, which was on trial too and can be the cause"
            )
        });
        format!("Release {of} was stopped at {at}: {why}{beside}")
    }
}

/// The releases that no host lays any more: each one above `above`, up to `to`, that is in `but` neither.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Stopped {
    above: u64,
    /// The last one that was stopped, with the time and the reason. An earlier build takes it for the end of the range.
    pub of: u64,
    at: String,
    why: String,
    #[serde(default)]
    to: Option<u64>,
    /// The releases that are still on trial.
    #[serde(default)]
    but: BTreeSet<u64>,
}

impl Stopped {
    pub fn covers(&self, release: u64) -> bool {
        let to = self.to.unwrap_or(self.of);
        self.above < release && release <= to && !self.but.contains(&release)
    }
}

impl Staged {
    pub fn lists(&self, host: &str) -> bool {
        self.hosts.contains(ALL) || self.hosts.contains(host)
    }
}

/// The versions of the messages that a release sent, and the forms of the state that it wrote.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Left {
    #[serde(default)]
    pub sent: BTreeSet<u64>,
    #[serde(default)]
    pub wrote: BTreeSet<u64>,
    /// The last release of those whose manifest did not read at its `stop`, so nothing says what it sent and wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
}

impl Left {
    pub fn is_empty(&self) -> bool {
        self.sent.is_empty() && self.wrote.is_empty() && self.lost.is_none()
    }
}

impl Direct {
    /// It with nothing that waits for an activation. Where none was active yet, nothing is left of it, so the kit goes by its stages again and an
    /// earlier build of the publisher signs the head.
    pub fn settled(self) -> Option<Direct> {
        (self.was_active() || !self.more.is_empty()).then(|| Direct {
            installs: None,
            until: String::new(),
            fenced: BTreeMap::new(),
            ..self
        })
    }

    /// Whether a direct release of the kit is active or was. No launcher starts a campaign's own program from then on.
    pub fn was_active(&self) -> bool {
        self.active.is_some() || self.by.is_some() || !self.left.is_empty()
    }
}

impl Row {
    pub fn stands_at(&self) -> u64 {
        self.stands.as_ref().map_or(0, |named| named.generation)
    }

    /// The releases on trial, the oldest first.
    pub fn trials(&self) -> impl DoubleEndedIterator<Item = &Staged> {
        self.earlier.iter().chain(&self.staged)
    }

    /// RELEASE where it is on trial.
    pub fn trial(&self, release: u64) -> Option<&Staged> {
        self.trials()
            .find(|staged| staged.release.generation == release)
    }

    /// The release on trial where it is the only one that was given since one last stood. Behind the stop of another a word
    /// without a number could mean either.
    fn only(&self) -> Res<Option<&Staged>> {
        let mut trials = self.trials().rev();
        let newest = trials.next();
        let last = newest.is_none_or(|staged| self.last().0 == Some(staged.release.generation));
        if last && trials.next().is_none() {
            return Ok(newest);
        }
        let all = self.trials().map(|s| s.release.generation.to_string());
        let all: Vec<_> = all.collect();
        Err(format!(
            "on trial: release {}. Name the one to stop by its number, ahead of the reason",
            all.join(", release ")
        ))
    }

    /// Whether a stop names RELEASE itself. One that ended its trial ahead of a stopped release has no such word. A row that
    /// has as many stops as it keeps has lost the names of others, so it says yes for each release that is on no trial.
    pub fn halted(&self, release: u64) -> bool {
        let full = self.stops.len() >= STOPS && self.trial(release).is_none();
        full || self.halts().any(|stop| stop.of == release)
    }

    /// Whether it can have lost the names of earlier stops.
    pub fn is_full(&self) -> bool {
        self.stops.len() >= STOPS
    }

    /// The stops since a release last stood, the last one at the end.
    pub fn halts(&self) -> impl DoubleEndedIterator<Item = &Back> + Clone {
        self.stops.iter().chain(&self.back)
    }

    /// Whether RELEASE is the one that stands, signed again as the way back.
    fn is_back(&self, release: u64) -> bool {
        (self.back.as_ref()).is_some_and(|b| b.generation == release && b.of != release)
    }

    /// The direct release that each host installs and none runs.
    pub fn sealed(&self) -> Option<&Sealed> {
        self.direct.as_ref()?.installs.as_ref()
    }

    /// Each release whose manifest somebody reads by this row.
    pub fn manifests(&self) -> impl Iterator<Item = &Sealed> {
        let direct = self.direct.iter();
        direct.flat_map(|own| own.installs.iter().chain(&own.active).chain(&own.by))
    }

    /// Whether the launchers of this kit start releases of the store alone.
    pub fn is_closed(&self) -> bool {
        self.direct.as_ref().is_some_and(Direct::was_active)
    }

    /// The release that stands with its manifest, where it is a direct one.
    pub fn active(&self) -> Option<&Sealed> {
        let active = self.direct.as_ref()?.active.as_ref()?;
        (active.release.generation == self.stands_at()).then_some(active)
    }

    /// Whether RELEASE is the number under which a stop signed what stood again.
    pub fn leads_by(&self, release: u64) -> bool {
        self.halts()
            .any(|stop| stop.generation == release && stop.of != release)
    }

    /// Whether RELEASE has passed its last stage, or is the way back from one that did not.
    pub fn stood(&self, release: u64) -> bool {
        release <= self.stands_at() || self.is_back(release)
    }

    /// The last release that any host was given, and whether it was stopped.
    pub fn last(&self) -> (Option<u64>, bool) {
        let given = self.stands.iter().map(|named| named.generation);
        let given = given.chain(self.trials().map(|staged| staged.release.generation));
        let given = given.chain(self.sealed().map(|sealed| sealed.release.generation));
        let last = given.chain(self.halts().map(|back| back.of)).max();
        (last, last.is_some_and(|last| self.stops_at(last)))
    }

    /// Whether RELEASE was stopped, or ended its trial ahead of one that was.
    pub fn stops_at(&self, release: u64) -> bool {
        self.stopped()
            .is_some_and(|stopped| stopped.covers(release))
    }

    /// How the kit reads in the channel SOURCE. Two roles pass an act on this state, and a later one makes their results void.
    pub fn state(&self, source: &str) -> String {
        let list = |numbers: Vec<u64>, is: &str| {
            let numbers: Vec<_> = numbers.iter().map(u64::to_string).collect();
            match numbers.is_empty() {
                true => format!("no release {is}"),
                false => format!("release {} {is}", numbers.join(", release ")),
            }
        };
        let installs = self.sealed().map(|sealed| {
            let n = sealed.release.generation;
            format!(", release {n} is installed and not active")
        });
        format!(
            "in {}: {}, {}, {}",
            plain(source),
            list(
                self.stands.iter().map(|named| named.generation).collect(),
                "stands"
            ),
            list(
                self.trials()
                    .map(|staged| staged.release.generation)
                    .collect(),
                "is on trial"
            ),
            list(self.halts().map(|stop| stop.of).collect(), "is stopped")
        ) + &installs.unwrap_or_default()
    }

    /// Each release that a host or a later call reads by its number, with its tree where the head names that.
    pub fn names(&self) -> Vec<(u64, Option<String>)> {
        let stands = self.stands.as_ref().map(|named| named.digest.clone());
        let mut all: Vec<_> = (self.stands.iter())
            .chain(self.trials().map(|staged| &staged.release))
            .chain(self.sealed().map(|sealed| &sealed.release))
            .map(|named| (named.generation, Some(named.digest.clone())))
            .collect();
        all.extend(self.halts().map(|back| (back.of, None)));
        if let Some(back) = self.back.as_ref().filter(|back| back.generation != back.of) {
            all.push((back.generation, stands));
        }
        all
    }

    /// Whether each host has the tree DIGEST by this row, or gets it at its next pass.
    pub fn gives(&self, digest: &str) -> bool {
        let stands = self
            .stands
            .as_ref()
            .is_some_and(|stands| stands.digest == digest);
        let mut trials = self.trials().filter(|staged| staged.hosts.contains(ALL));
        stands || trials.any(|staged| staged.release.digest == digest)
    }

    /// What HOST takes, which has release HAS of this kit. It takes no release up to LEAST.
    pub fn wants(&self, host: &str, has: u64, least: u64) -> Option<Named> {
        // The way back holds what stands, so what is on trial comes behind it.
        let has = if self.is_back(has) {
            self.stands_at()
        } else {
            has
        };
        let staged = self.trials().rev().filter(|staged| staged.lists(host));
        let mut named = staged.map(|staged| &staged.release).chain(&self.stands);
        let named = named.find(|named| named.generation > has.max(least))?;
        Some(named.clone())
    }

    /// What a host takes that leaves the stopped release HAS: the last one on trial that stood there ahead of it, by
    /// TRIED, or the one that stands.
    pub fn leads(&self, has: u64, tried: impl Fn(u64) -> bool) -> Option<Named> {
        let mut trials = self.trials().rev().map(|staged| &staged.release);
        let last = trials.find(|named| named.generation < has && tried(named.generation));
        last.or(self.stands.as_ref()).cloned()
    }

    pub fn stopped(&self) -> Option<Stopped> {
        self.back.as_ref().map(|back| Stopped {
            above: self.stands_at(),
            of: back.of,
            at: back.at.clone(),
            why: back.why.clone(),
            // Each number up to the way back was given ahead of it.
            to: match back.generation == back.of {
                true => self.halts().map(|back| back.of).max(),
                false => Some(back.generation - 1),
            },
            but: self
                .trials()
                .map(|staged| staged.release.generation)
                .collect(),
        })
    }

    /// The time of the stop that ended the trial of RELEASE.
    pub fn stopped_at(&self, release: u64) -> Option<&str> {
        let own = self.halts().find(|back| back.of == release);
        let later = self.halts().find(|back| back.of > release);
        let stop = own.or(later).or(self.back.as_ref());
        stop.map(|back| back.at.as_str())
    }

    /// Why no host lays RELEASE any more.
    pub fn sentence(&self, release: u64) -> Option<String> {
        if let Some(stop) = self.halts().find(|back| back.of == release) {
            return Some(stop.sentence());
        }
        let last = self.back.as_ref()?;
        if self.is_back(release) {
            return Some(last.sentence());
        }
        let later = self.halts().find(|back| back.of > release).unwrap_or(last);
        self.stops_at(release).then(|| {
            format!(
                "Release {release} ended its trial ahead of release {}. {}",
                later.of,
                later.sentence()
            )
        })
    }

    /// This row as one campaign sees it that went back to TO by a word of its own: each release up to `of` counts as stopped there, the
    /// one that ran by its own name.
    pub fn recalled(&self, last: &Recall) -> Row {
        let Recall { from, of, .. } = *last;
        let stop = |of| Back {
            generation: of,
            of,
            at: last.at.clone(),
            why: last.why.clone(),
            beside: None,
        };
        let later = self
            .trials()
            .filter(|staged| staged.release.generation > of);
        let mut later: Vec<_> = later.cloned().collect();
        let named = (last.to.generation < from && from < of).then(|| stop(from));
        // What the publisher stops behind that word counts here too, the release that the campaign went back to among them.
        let stops = self.halts().filter(|stop| ![of, from].contains(&stop.of));
        let stops = stops.cloned();
        let gone = self.stops_at(last.to.generation);
        Row {
            stands: if gone {
                self.stands.clone()
            } else {
                Some(last.to.clone())
            },
            staged: later.pop(),
            earlier: later,
            back: Some(stop(of)),
            stops: named.into_iter().chain(stops).collect(),
            direct: self.direct.clone(),
        }
    }

    /// Puts STAGED on trial beside the releases that are. One of the same tree gives way to it.
    pub fn enter(&mut self, staged: Staged) {
        self.earlier.extend(self.staged.take());
        let digest = &staged.release.digest;
        self.earlier.retain(|last| last.release.digest != *digest);
        self.staged = Some(staged);
    }

    /// Ends the trial of RELEASE.
    fn end(&mut self, release: u64) -> Option<Staged> {
        let mut all: Vec<_> = std::mem::take(&mut self.earlier);
        all.extend(self.staged.take());
        let at = all.iter().position(|s| s.release.generation == release);
        let ended = at.map(|at| all.remove(at));
        self.staged = all.pop();
        self.earlier = all;
        ended
    }
}

/// What is in force for this host at one pass.
#[derive(Clone)]
pub struct Force {
    /// None: the channel has no head, and this host has seen none.
    pub head: Res<Option<Head>>,
    /// The freeze of the last valid head. It holds where no head reads now, so nobody lifts it by removing one.
    pub frozen: Option<Frozen>,
    /// The form that the last valid head needs.
    needs: u64,
}

impl Force {
    pub fn of(top: &Top, config: &Config) -> Force {
        let (mut verified, mut needs) = (None, None);
        let head = of(top, config, &mut verified, &mut needs);
        Force {
            head,
            frozen: verified.or_else(|| kept_freeze(top)),
            needs: needs.unwrap_or_else(|| needed(top)),
        }
    }

    /// What is in force for a join that sees ROW in the place of the channel's one.
    pub fn with(&self, kit: &str, row: Row) -> Force {
        let mut own = self.clone();
        if let Ok(Some(head)) = &mut own.head {
            head.kits.insert(kit.to_owned(), row);
        }
        own
    }

    /// Whether the last valid head is for a later build, which alone reads its row of KIT.
    pub fn hides(&self, kit: &str) -> bool {
        self.needs > FORM && kit != SELF
    }

    /// The release of KIT that does harm and has no way back. This host does not begin with it, also where a `lift` has freed the kit for a cure.
    pub fn harm(&self, kit: &str) -> Option<u64> {
        let mut harms = self.frozen.iter().flat_map(Frozen::harms);
        harms.find(|harm| harm.0 == kit).map(|harm| harm.1)
    }

    /// Whether the launchers of KIT start releases of the store alone.
    pub fn is_closed(&self, kit: &str) -> bool {
        let head = self.head.as_ref().ok().and_then(Option::as_ref);
        head.and_then(|head| head.kits.get(kit))
            .is_some_and(Row::is_closed)
    }

    /// Whether this host takes and lays nothing new of KIT.
    pub fn holds(&self, kit: &str) -> bool {
        self.hides(kit) || (self.frozen.as_ref()).is_some_and(|frozen| frozen.covers(kit))
    }
}

fn of(
    top: &Top,
    config: &Config,
    verified: &mut Option<Frozen>,
    needs: &mut Option<u64>,
) -> Res<Option<Head>> {
    let least = seen(top, config)?;
    let Some((head, _)) = read(&config.channel, &top.scratch())? else {
        return match least {
            0 => Ok(None),
            _ => Err(format!(
                "the channel has no head, and this host has seen its head {least}"
            )),
        };
    };
    if head.serial < least {
        return Err(format!(
            "the channel shows its head {}, and this host has seen its head {least}",
            head.serial
        ));
    }
    if parse_rfc3339(&head.expires).is_none_or(|end| end <= SystemTime::now()) {
        return Err(format!(
            "the channel's head {} ended at {}",
            head.serial, head.expires
        ));
    }
    // `verified` and `needs` hold for this pass even if a save below fails.
    verified.clone_from(&head.frozen);
    *needs = Some(head.needs);
    let last = (head.needs > FORM).then_some(head.needs);
    if last.is_some() && files::optional(&needs_at(top)) != Ok(last) {
        files::save(&needs_at(top), &head.needs)?;
    }
    let held = head.frozen.clone().map(|frozen| Held {
        serial: head.serial,
        frozen,
    });
    if held.is_some() && files::optional(&frozen_at(top)).as_ref() != Ok(&held) {
        files::save(&frozen_at(top), &held)?;
    }
    if files::optional(&seen_at(top)) != Ok(Some(head.serial)) {
        files::save(&seen_at(top), &head.serial)?;
    }
    if held.is_none() {
        files::remove(&frozen_at(top))?;
    }
    if last.is_none() {
        files::remove(&needs_at(top))?;
    }
    Ok(Some(head))
}

/// `serial` sets a lower bound on the head's serial even if the process stops before saving `seen_at`.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
struct Held {
    serial: u64,
    frozen: Frozen,
}

fn needs_at(top: &Top) -> PathBuf {
    top.at("joins").join("needs")
}

// A file that does not read counts as the word of a later build.
fn needed(top: &Top) -> u64 {
    files::optional(&needs_at(top)).map_or(u64::MAX, Option::unwrap_or_default)
}

fn frozen_at(top: &Top) -> PathBuf {
    top.at("joins").join("frozen")
}

/// The freeze of the last valid head, with its marks: a release that does harm is one also while no head reads.
fn kept_freeze(top: &Top) -> Option<Frozen> {
    let held = files::optional::<Held>(&frozen_at(top));
    let held = held.map(|held| held.map(|held| held.frozen));
    held.unwrap_or_else(|why| {
        Some(Frozen {
            kits: BTreeSet::from([ALL.to_owned()]),
            at: "an unknown time".into(),
            why,
        })
    })
}

/// The freeze that holds a kit here, for whoever reads a status. A mark alone holds none.
pub fn frozen(top: &Top) -> Option<Frozen> {
    kept_freeze(top).filter(|frozen| frozen.kits.iter().any(|kit| !is_mark(kit)))
}

/// It stands beside the records of the joins, where an earlier build of the store reads only `.json` and
/// a removal takes it along.
fn seen_at(top: &Top) -> PathBuf {
    top.at("joins").join("head")
}

/// The greatest serial that this host has seen, or the least one that its setup gave.
pub fn seen(top: &Top, config: &Config) -> Res<u64> {
    let seen: Option<u64> = files::optional(&seen_at(top))?;
    let held = files::optional::<Held>(&frozen_at(top)).ok().flatten();
    let held = held.map_or(0, |held| held.serial);
    Ok(seen.unwrap_or(0).max(held).max(config.least))
}

pub fn read(channel: &Channel, scratch: &Path) -> Res<Option<(Head, String)>> {
    match shown(channel, scratch)? {
        Some((head, version)) => Ok(Some((head?, version))),
        None => Ok(None),
    }
}

/// The outer result reports retrieval errors. When the inner result is `Err`, `over` still uses the accompanying version
/// for `When::Still`.
fn shown(channel: &Channel, scratch: &Path) -> Res<Option<(Res<Head>, String)>> {
    let seen = channel.seen::<Value>(HEAD, "the channel's head", scratch)?;
    let of_this = |head: Head| match head.source == channel.source {
        true => Ok(head),
        false => Err(format!("the channel's head was signed for {}", head.source)),
    };
    Ok(seen.map(|(head, version)| (head.and_then(parsed).and_then(of_this), version)))
}

fn over(shown: &Option<(Res<Head>, String)>) -> When {
    let version = shown.as_ref().map(|(_, version)| version.clone());
    version.map_or(When::Absent, When::Still)
}

/// The file beside KEY that holds WORD for CHANNEL.
pub fn beside(channel: &Channel, key: &Path, word: &str) -> Res<PathBuf> {
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    let (_, sum) = sha256(channel.source.as_bytes()).at(&channel.source)?;
    Ok(key.with_file_name(format!("{name}.{word}.{sum}")))
}

/// The keys in whose place `rotate` put KEY. A record that does not read names none.
pub fn before(channel: &Channel, key: &Path) -> BTreeSet<String> {
    let keys = beside(channel, key, "before").and_then(|file| files::optional(&file));
    keys.ok().flatten().unwrap_or_default()
}

/// Notes that KEY takes the place of OLD, whose file is OLD_KEY where it is not lost, and of each key ahead of that. A head by one of them
/// can come back, and the publisher's own copy then lies over it.
pub fn takes_over(channel: &Channel, key: &Path, old: &str, old_key: Option<&Path>) -> Res<()> {
    let mut keys = before(channel, key);
    keys.insert(old.to_owned());
    keys.extend(old_key.into_iter().flat_map(|key| before(channel, key)));
    files::save(&beside(channel, key, "before")?, &keys)
}

/// The key that signed the head which the last read left in SCRATCH, where KEY did not replace that one.
fn strange(channel: &Channel, key: &Path, scratch: &Path) -> Option<String> {
    let other = channel.other_signer(HEAD, scratch)?;
    (!before(channel, key).contains(&other)).then_some(other)
}

/// Why the holder of KEY signs nothing now: the head that the last read left in SCRATCH is by a key that this one did not replace, and that
/// is not PAST, which a call by hand named.
fn theirs(channel: &Channel, key: &Path, past: Option<&str>, scratch: &Path) -> Option<String> {
    let other = channel.other_signer(HEAD, scratch)?;
    let replaced = before(channel, key).contains(&other);
    let [other, own] = [&other, &channel.key].map(|key| crate::rotate::short(key));
    if replaced || past.map(crate::rotate::short).as_ref() == Some(&other) {
        return None;
    }
    Some(format!(
        "the key {other} signed the channel's head, and this call has the key {own}, so it signs nothing. Where `rotate` put the channel \
         under {other}, stop the timers of this publisher and work with that key. Where such a `rotate` was cut off, run it again first, and \
         then repeat each `stop` and `freeze` that went ahead of its end. \
         Where nobody changed the key, `sign` with --over-head-of {other} --why WHY lays the head of this publisher again, behind the check \
         by two roles. A `stop` or a `freeze` waits for no check, leaves every kit frozen until a `lift`, and goes over the head with \
         --over-head-of {other}"
    ))
}

// If a channel writer restores an older head, the publisher uses its saved head as the signing baseline.
// Several channels can share the second name, so a head under it counts where its source is this channel.
fn copies_at(channel: &Channel, key: &Path) -> Res<[PathBuf; 2]> {
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    let shared: String = channel.source.chars().map(plain).collect();
    let shared = key.with_file_name(format!("{name}.head{shared}"));
    Ok([beside(channel, key, "head")?, shared])
}

/// The first letters of the name of a `Dropped` file.
const DROPPED: &str = "stop.";

/// A `stop` of KIT that a later head no longer has.
#[derive(Deserialize, Serialize)]
struct Dropped {
    kit: String,
    stop: Back,
}

/// Each `stop` of KIT that `copied` wrote into MANIFESTS.
pub fn dropped(manifests: &Path, kit: &str) -> Vec<Back> {
    let files = std::fs::read_dir(manifests).into_iter().flatten().flatten();
    let files = files.filter(|file| file.file_name().to_string_lossy().starts_with(DROPPED));
    let all = files.filter_map(|file| files::read::<Dropped>(&file.path()).ok());
    let mut all: Vec<_> = all
        .filter(|own| own.kit == kit)
        .map(|own| own.stop)
        .collect();
    all.sort_by(|a, b| (&a.at, a.of).cmp(&(&b.at, b.of)));
    all
}

/// Each head that the publisher signed with KEY, by its own copies, and the place of the manifests beside it. One that does not read is absent.
pub fn copies(key: &Path) -> Vec<(Head, PathBuf)> {
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    // A bare name has the empty path as its parent.
    let place = key.parent().unwrap_or(Path::new(""));
    let place = Path::new(".").join(place);
    let files = std::fs::read_dir(place).into_iter().flatten().flatten();
    let one = |file: std::fs::DirEntry| {
        let own = file.file_name();
        let sum = own.to_str()?.strip_prefix(&format!("{name}.head."))?;
        let head = parsed(files::optional::<Value>(&file.path()).ok()??).ok()?;
        Some((head, key.with_file_name(format!("{name}.manifests.{sum}"))))
    };
    files.filter_map(one).collect()
}

/// The last head that the publisher signed for CHANNEL.
fn saved(channel: &Channel, key: &Path) -> Res<Option<Head>> {
    let [own, shared] = copies_at(channel, key)?;
    let read = |file| files::optional::<Value>(file)?.map(parsed).transpose();
    let head: Option<Head> = read(&own)?;
    if let Some(head) = head.as_ref().filter(|head| head.source != channel.source) {
        return Err(format!("{}: it is of {}", own.display(), head.source));
    }
    let shared = match read(&shared) {
        Err(why) if head.is_none() => return Err(why),
        shared => shared.ok().flatten(),
    };
    let shared = shared.filter(|head| head.source == channel.source);
    Ok(head
        .into_iter()
        .chain(shared)
        .max_by_key(|head| head.serial))
}

/// The last head that the publisher signed, and how a write of the next one replaces what the channel shows.
pub fn current(channel: &Channel, key: &Path, scratch: &Path) -> Res<(Option<Head>, When)> {
    current_past(channel, key, None, scratch)
}

/// The same for a call by hand, to which a head by the key PAST gives way as well. No timer gets that word: it names the one key that
/// somebody has seen there, so it opens nothing for the head of a later publisher.
fn current_past(
    channel: &Channel,
    key: &Path,
    past: Option<&str>,
    scratch: &Path,
) -> Res<(Option<Head>, When)> {
    let shown = shown(channel, scratch)?;
    crate::rotate::stands(channel, scratch)?;
    // Garbage gives way to the publisher's own copy, and the head of another publisher does not.
    if matches!(shown, Some((Err(_), _))) {
        theirs(channel, key, past, scratch).map_or(Ok(()), Err)?;
    }
    let own = saved(channel, key)?;
    let when = over(&shown);
    let shown = match shown {
        Some((Err(why), _)) if own.is_none() => return Err(why),
        shown => shown.and_then(|(head, _)| head.ok()),
    };
    let head = own.into_iter().chain(shown).max_by_key(|head| head.serial);
    Ok((known(head)?, when))
}

/// The head that goes over from the key OLD to NEW, with the greatest serial that anyone has seen. LEAST is
/// what the hosts have reported of that. Where the old key is STOLEN, a head by it in the channel counts for its serial
/// alone, and the publisher's own copy says what is in force. A lost key has no file, and the channel's head is the only word.
pub fn handed(
    old: (&Channel, Option<&Path>),
    new: (&Channel, &Path),
    stolen: bool,
    least: u64,
    scratch: &Path,
) -> Res<(Option<Head>, When)> {
    let ((old, key), (new, new_key)) = (old, new);
    let by_old = key.map(|key| saved(old, key)).transpose()?.flatten();
    let by_new = saved(new, new_key)?;
    let mut seen = shown(new, scratch)?;
    let changed = !matches!(seen, Some((Err(_), _)));
    if !changed {
        seen = shown(old, scratch)?;
    }
    let over = over(&seen);
    let shown = match seen {
        Some((Err(why), _)) if by_new.is_none() && by_old.is_none() => return Err(why),
        seen => seen.and_then(|(head, _)| head.ok()),
    };
    let all = [by_new.clone(), by_old.clone(), shown.clone()];
    let serials = all.iter().flatten().map(|head| head.serial);
    let serials = serials.filter(|serial| *serial < GREATEST);
    let serial = serials.fold(least, u64::max);
    let newest = |heads: &[Option<Head>]| {
        let heads = heads.iter().flatten();
        heads.max_by_key(|head| head.serial).cloned()
    };
    let head = match stolen {
        // The hosts have seen a head that the channel lost with the key, so the next one counts on from theirs.
        false => newest(&all).or((key.is_none() && least > 0).then(Head::default)),
        true => {
            if !changed && shown.is_some() && by_new.is_none() && by_old.is_none() {
                return Err(format!(
                    "it shows a head, and no copy of the last one lies beside {}. Bring the copy there, or remove \
                     head.json from the channel where the publisher signed none",
                    key.unwrap_or(new_key).display()
                ));
            }
            newest(&[by_new, shown.filter(|_| changed)]).or(by_old)
        }
    };
    let head = known(head)?.map(|head| Head { serial, ..head });
    Ok((head, over))
}

/// Why a recovery without the key OLD cannot choose a head by itself: the channel shows one by that key, and the copy beside the new
/// key KEY says something else. That is so where a later head came back, or where a call with the new key ended at the channel.
pub fn apart(old: &Channel, new: &Channel, key: &Path, scratch: &Path) -> Res<Option<String>> {
    let signed =
        |channel| Ok::<_, String>(shown(channel, scratch)?.and_then(|(head, _)| head.ok()));
    let (None, Some(shown), Some(own)) = (signed(new)?, signed(old)?, saved(new, key)?) else {
        return Ok(None);
    };
    let says = |head: &Head| serde_json::to_value((&head.kits, &head.frozen)).at("head");
    if says(&own)? == says(&shown)? {
        return Ok(None);
    }
    let frozen = says(&own)?[1] != says(&shown)?[1];
    let frozen = own.frozen.iter().filter(|_| frozen);
    let mut more: Vec<_> = frozen.map(Frozen::sentence).collect();
    for (kit, row) in &own.kits {
        let has = |of| {
            shown
                .kits
                .get(kit)
                .is_some_and(|row| row.halts().any(|back| back.of == of))
        };
        let stops = row.halts().filter(|back| !has(back.of));
        more.extend(stops.map(|back| format!("{kit} release {} is stopped", back.of)));
    }
    let more = match more.is_empty() {
        true => "has no stop and no freeze that the channel's head lacks".to_owned(),
        false => format!("alone says: {}", more.join("; ")),
    };
    Ok(Some(format!(
        "the channel shows the head {} by the old key, and the copy in {} is another one. That copy {more}. To go on from the \
         channel's head, move the copy away and run the same call again. Then repeat each stop and freeze that is named here, \
         ahead of the first `setup`. Where a stopped release stands in the channel's head, ship the tree ahead of it instead. A release that the new key has shipped since is not in force then",
        shown.serial,
        copies_at(new, key)?[0].display()
    )))
}

/// A call can save the publisher's copy of `head` and end before the channel shows it.
pub fn shows(channel: &Channel, head: &Head, scratch: &Path) -> bool {
    let shown = read(channel, scratch).ok().flatten();
    shown.is_some_and(|(shown, _)| shown.serial == head.serial)
}

/// What a new head needs a word for. True: the proof of the trusted runner. False: a tree that was signed ahead of the door is enough.
type Needed<'a> = BTreeMap<(&'a str, &'a str), bool>;

fn owner_rows_needed<'a>(old: Option<&Head>, next: &'a Head) -> Needed<'a> {
    let mut wanted = Needed::new();
    let mut want = |kit, digest, fresh| *wanted.entry((kit, digest)).or_insert(false) |= fresh;
    let same = |a: &Named, b: &Named| a.generation == b.generation && a.digest == b.digest;
    for (kit, row) in &next.kits {
        let kit = kit.as_str();
        let prev = old.and_then(|head| head.kits.get(kit));
        let stood = prev.and_then(|row| row.stands.as_ref());
        // A stop of the release that stood leads to an earlier one. A full head cuts the reason of a stop, so its number tells.
        let rollback = row.stands.as_ref().zip(stood).is_some_and(|(to, from)| {
            to.generation < from.generation && row.halts().any(|stop| stop.of == from.generation)
        });
        // An end of a freeze opens each release on trial to new hosts. What stands was in force ahead of the freeze.
        let bars = |head: &Head, n| {
            head.frozen.as_ref().is_some_and(|frozen| {
                frozen.covers(kit) || frozen.harms().any(|harm| harm == (kit, n))
            })
        };
        let opens = |named: &Named| {
            let n = named.generation;
            old.is_some_and(|old| bars(old, n)) && !bars(next, n)
        };
        let trials = (row.trials().map(|staged| &staged.release))
            .chain(row.sealed().map(|sealed| &sealed.release));
        for named in trials.filter(|named| opens(named)) {
            want(kit, named.digest.as_str(), true);
        }
        for named in row.stands.iter().filter(|named| opens(named)) {
            // The end of a recorded harm says that the release is right after all.
            let harm = |head: &Head| {
                let mut harms = head.frozen.iter().flat_map(Frozen::harms);
                harms.any(|harm| harm == (kit, named.generation))
            };
            let harmed = old.is_some_and(harm) && !harm(next);
            want(kit, named.digest.as_str(), harmed);
        }
        if let Some(new) = row
            .stands
            .as_ref()
            .filter(|new| !stood.is_some_and(|old| same(new, old)))
        {
            want(kit, new.digest.as_str(), !rollback);
        }
        let fence = prev
            .filter(|prev| direct_fence_opened(prev, row))
            .and_then(|_| row.sealed().or_else(|| row.active()));
        // A direct release that waits for its `activate` is another tree than the one that a stop leads back to.
        for (new, old, back) in [
            (row.sealed(), prev.and_then(Row::sealed), false),
            (row.active(), prev.and_then(Row::active), rollback),
        ] {
            if let Some(new) = new.filter(|new| {
                fence.is_some_and(|fence| same(&fence.release, &new.release))
                    || !old.is_some_and(|old| {
                        same(&new.release, &old.release) && new.manifest == old.manifest
                    })
            }) {
                want(kit, new.release.digest.as_str(), !back);
            }
        }
        for staged in row.trials() {
            let old = prev
                .into_iter()
                .flat_map(Row::trials)
                .find(|old| same(&old.release, &staged.release));
            if !old.is_some_and(|old| old.hosts.contains(ALL) || staged.hosts.is_subset(&old.hosts))
            {
                want(kit, staged.release.digest.as_str(), true);
            }
        }
    }
    wanted
}

/// Newly exposed trees, including an earlier signed but unshown copy that a later
/// command would replay. Refreshing a published head does not retest standing kits.
fn owner_rows_for_head(
    channel: &Channel,
    next: &Head,
    scratch: &Path,
) -> Res<Option<crate::owner_rows::Hold>> {
    use crate::owner_rows::Hold;
    if !crate::door::guards(channel)? {
        return Ok(None);
    }
    let old = shown(channel, scratch)?.and_then(|(head, _)| head.ok());
    let mut wanted = Vec::new();
    for ((kit, digest), fresh) in owner_rows_needed(old.as_ref(), next) {
        if fresh || !crate::door::stood(channel, kit, digest)? {
            wanted.push((kit, digest));
        }
    }
    if wanted.is_empty() {
        return Ok(None);
    }
    let hold = Hold::open()?;
    for (kit, digest) in wanted {
        hold.require(kit, digest)?;
    }
    Ok(Some(hold))
}

/// The word of the door on the head with the text NEXT, which is about to replace the one that CHANNEL shows.
pub fn proved(
    channel: &Channel,
    next: &Value,
    scratch: &Path,
) -> Res<Option<crate::owner_rows::Hold>> {
    let next = parsed(next.clone())?;
    if let Some(name) = &next.unknown {
        return Err(format!(
            "the head holds {name}, which this build cannot weigh"
        ));
    }
    if next.source != channel.source {
        return Err(format!("the head was signed for {}", next.source));
    }
    owner_rows_for_head(channel, &next, scratch)
}

fn direct_fence_opened(old: &Row, new: &Row) -> bool {
    // Only compare fences for the same target. Expiry just removes an install.
    fn target(row: &Row) -> Option<&Sealed> {
        row.sealed().or_else(|| row.active())
    }
    target(old).zip(target(new)).is_some_and(|(old, new)| {
        old.release.generation == new.release.generation && old.release.digest == new.release.digest
    }) && old
        .direct
        .as_ref()
        .zip(new.direct.as_ref())
        .is_some_and(|(old, new)| old.fenced.keys().any(|host| !new.fenced.contains_key(host)))
}

#[cfg(test)]
mod owner_rows_cases {
    use super::*;

    fn head(row: Row) -> Head {
        Head {
            kits: BTreeMap::from([("made".into(), row)]),
            ..Head::default()
        }
    }

    fn named(generation: u64) -> Named {
        Named {
            generation,
            digest: format!("{generation:064x}"),
        }
    }

    fn check(old: Option<&Head>, next: &Head, wanted: &[u64]) {
        both(old, next, wanted, &[]);
    }

    /// PROOF: the releases that need the runner's record. FORMER: those for which an older signature is enough.
    fn both(old: Option<&Head>, next: &Head, proof: &[u64], former: &[u64]) {
        let of = |all: &[u64], fresh| -> Vec<_> {
            all.iter().map(|n| (named(*n).digest, fresh)).collect()
        };
        let expected: BTreeMap<_, _> = of(proof, true)
            .into_iter()
            .chain(of(former, false))
            .collect();
        let seen: BTreeMap<_, _> = owner_rows_needed(old, next)
            .into_iter()
            .map(|((kit, digest), fresh)| {
                assert_eq!(kit, "made");
                (digest.to_owned(), fresh)
            })
            .collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn the_end_of_a_freeze_asks_for_the_proof_of_each_trial_that_it_opens() {
        let staged = Staged {
            release: named(8),
            hosts: BTreeSet::from(["one".into()]),
            then: Vec::new(),
            since: String::new(),
            uses: 0,
            rest: None,
        };
        let next = head(Row {
            stands: Some(named(7)),
            staged: Some(staged),
            ..Row::default()
        });
        let mut old = next.clone();
        old.frozen = Some(Frozen {
            kits: BTreeSet::from(["made".into()]),
            at: String::new(),
            why: "maintenance".into(),
        });
        both(Some(&old), &next, &[8], &[7]);
        both(Some(&next), &old, &[], &[]);
    }

    #[test]
    fn checks_unshown_or_expanded_trial_and_promotion_not_renewal() {
        let staged = Staged {
            release: named(5),
            hosts: BTreeSet::from(["one".into()]),
            then: Vec::new(),
            since: String::new(),
            uses: 0,
            rest: None,
        };
        let old = head(Row {
            staged: Some(staged.clone()),
            ..Row::default()
        });
        check(None, &old, &[5]);
        check(Some(&old), &old, &[]);
        let mut next = old.clone();
        next.kits
            .get_mut("made")
            .unwrap()
            .staged
            .as_mut()
            .unwrap()
            .hosts
            .insert(ALL.into());
        check(Some(&old), &next, &[5]);
        let promoted = head(Row {
            stands: Some(staged.release),
            ..Row::default()
        });
        check(Some(&next), &promoted, &[5]);
    }

    #[test]
    fn checks_direct_install_activation_and_fence_relaxation() {
        let release = named(7);
        let sealed = Sealed {
            release: release.clone(),
            manifest: "made".into(),
        };
        let installed = head(Row {
            direct: Some(Direct {
                installs: Some(sealed.clone()),
                ..Direct::default()
            }),
            ..Row::default()
        });
        let active = head(Row {
            stands: Some(release),
            direct: Some(Direct {
                active: Some(sealed),
                fenced: BTreeMap::from([("one".into(), "made".into())]),
                ..Direct::default()
            }),
            ..Row::default()
        });
        check(None, &installed, &[7]);
        check(Some(&installed), &active, &[7]);
        check(Some(&active), &active, &[]);
        let mut expanded = active.clone();
        expanded
            .kits
            .get_mut("made")
            .unwrap()
            .direct
            .as_mut()
            .unwrap()
            .fenced
            .clear();
        check(Some(&active), &expanded, &[7]);
    }

    #[test]
    fn a_way_back_asks_whether_the_older_release_was_signed_ahead_of_the_door() {
        let old = head(Row {
            stands: Some(named(7)),
            ..Row::default()
        });
        let mut restored = head(Row {
            stands: Some(named(4)),
            ..Row::default()
        });
        check(Some(&old), &restored, &[4]);
        restored.kits.get_mut("made").unwrap().back = Some(Back {
            generation: 8,
            of: 7,
            at: String::new(),
            why: format!("{STOOD}made stop"),
            beside: None,
        });
        both(Some(&old), &restored, &[], &[4]);
    }
}
#[cfg(test)]
mod door_cases {
    use super::*;
    use crate::door::made;

    fn named(generation: u64, digest: &str) -> Named {
        Named {
            generation,
            digest: digest.into(),
        }
    }

    /// A channel whose kit stands at release 7, with release 4 of DIGEST ahead of it. ROW is changed by MORE.
    fn standing(label: &str, digest: &str, more: impl FnOnce(&mut Row)) -> made::Bench {
        let bench = made::Bench::new(label);
        let source = bench.channel.source.clone();
        let (kit, other) = (made::KIT, made::OTHER);
        bench.release(4, digest);
        bench.release(7, other);
        let archive = format!("{kit}/archives/{}.tar.zst", "c".repeat(64));
        bench.lay(&archive, &"made archive");
        let ahead = named(4, digest);
        let word = serde_json::json!({"source": source, "kit": kit, "release": 7, "ahead": ahead});
        bench.lay(&format!("{kit}/stood/7.json"), &word);
        bench.lay(&format!("{kit}/latest.json"), &bench.parcel(7, other));
        let mut row = Row {
            stands: Some(named(7, other)),
            ..Row::default()
        };
        more(&mut row);
        let now = rfc3339(SystemTime::now());
        let head = Head {
            serial: 5,
            at: now.clone(),
            expires: now,
            source,
            kits: BTreeMap::from([(kit.to_owned(), row)]),
            ..Head::default()
        };
        bench.lay(HEAD, &head);
        bench
    }

    fn stopped(bench: &made::Bench) -> (Res<String>, Head, u64) {
        let channels = [bench.channel.clone()];
        let done = stop(
            &channels,
            (&bench.key, None),
            (made::KIT, Some(7)),
            "made harm",
            &bench.scratch,
        );
        let done = done.and_then(|done| match done.faults.is_empty() {
            true => Ok(done.said.join("; ")),
            false => Err(done.faults.join("; ")),
        });
        let (head, _) = read(&bench.channel, &bench.scratch).unwrap().unwrap();
        let latest = bench
            .channel
            .parcel(made::KIT, "latest", &bench.scratch)
            .unwrap();
        (done, head, latest.unwrap().0.release.generation)
    }

    fn installed(row: &mut Row) {
        let sealed = Sealed {
            release: named(9, &"d".repeat(64)),
            manifest: "e".repeat(64),
        };
        row.direct = Some(Direct {
            installs: Some(sealed),
            until: rfc3339(SystemTime::now() + LASTS),
            fenced: BTreeMap::from([("one".to_owned(), "made".to_owned())]),
            ..Direct::default()
        });
    }

    /// The pointer and the head go back together, also while a direct release waits for its `activate`. That one reaches no further host.
    #[test]
    fn a_stop_leads_back_whole_to_a_tree_that_stood() {
        if !crate::owner_rows::active() {
            return;
        }
        for (label, more) in [("plain", (|_| ()) as fn(&mut Row)), ("direct", installed)] {
            let bench = standing(&format!("stop-{label}"), made::FORMER, more);
            let (done, head, latest) = stopped(&bench);
            let row = &head.kits[made::KIT];
            assert!(done.is_ok(), "{label}: {done:?}");
            assert_eq!((row.stands_at(), latest), (4, 4), "{label}");
            if let Some(direct) = &row.direct {
                assert!(direct.fenced.contains_key("one"), "{label}");
            }
        }
    }

    /// Without a word for the older tree nothing moves but the freeze.
    #[test]
    fn a_stop_without_a_way_back_freezes_and_moves_no_pointer() {
        if !crate::owner_rows::active() {
            return;
        }
        let bench = standing("stop-unproved", &"f".repeat(64), |_| ());
        let (done, head, latest) = stopped(&bench);
        assert!(done.is_err());
        assert_eq!((head.kits[made::KIT].stands_at(), latest), (7, 7));
        assert!(head.frozen.is_some_and(|frozen| frozen.covers(made::KIT)));
    }

    /// A head that the door refuses for another reason leaves the pointer where it is.
    #[test]
    fn no_pointer_moves_ahead_of_a_head_that_cannot_be_signed() {
        let bench = standing("behind", made::FORMER, |_| ());
        let was = bench.all();
        let (mut head, over) = current(&bench.channel, &bench.key, &bench.scratch)
            .map(|(head, over)| (head.unwrap(), over))
            .unwrap();
        head.kits.get_mut(made::KIT).unwrap().stands = Some(named(4, made::FORMER));
        let other = Row {
            stands: Some(named(1, made::OTHER)),
            ..Row::default()
        };
        head.kits.insert("other-kit".to_owned(), other);
        let moves = [(made::KIT.to_owned(), named(4, made::FORMER))];
        let done = sign_behind(
            &bench.channel,
            &bench.key,
            &mut head,
            over,
            &moves,
            &bench.scratch,
        );
        assert!(done.is_err());
        assert_eq!(bench.all(), was);
    }

    /// A direct kit goes back to its older manifest while a later release waits for its `activate`.
    #[test]
    fn a_direct_way_back_needs_no_proof_beside_a_release_that_waits() {
        let sealed = |n, digest: &str| Sealed {
            release: named(n, digest),
            manifest: format!("made-{n}"),
        };
        let head = |n, digest: &str, back: Option<Back>| {
            let row = Row {
                stands: Some(named(n, digest)),
                direct: Some(Direct {
                    installs: Some(sealed(9, &"d".repeat(64))),
                    active: Some(sealed(n, digest)),
                    ..Direct::default()
                }),
                back,
                ..Row::default()
            };
            Head {
                kits: BTreeMap::from([(made::KIT.to_owned(), row)]),
                ..Head::default()
            }
        };
        let stop = Back {
            generation: 8,
            of: 7,
            at: String::new(),
            why: String::new(),
            beside: None,
        };
        let (old, next) = (
            head(7, made::OTHER, None),
            head(4, made::FORMER, Some(stop)),
        );
        let needed: Vec<_> = owner_rows_needed(Some(&old), &next).into_iter().collect();
        assert_eq!(needed, [((made::KIT, made::FORMER), false)]);
    }

    /// A full head cuts the reason of a stop to nothing. The way back keeps its word.
    #[test]
    fn a_way_back_is_known_without_its_reason() {
        let row = |n, digest: &str| Row {
            stands: Some(named(n, digest)),
            ..Row::default()
        };
        let head = |row| Head {
            kits: BTreeMap::from([(made::KIT.to_owned(), row)]),
            ..Head::default()
        };
        let old = head(row(7, made::OTHER));
        let mut next = row(4, made::FORMER);
        next.back = Some(Back {
            generation: 8,
            of: 7,
            at: String::new(),
            why: String::new(),
            beside: None,
        });
        let next = head(next);
        let needed: Vec<_> = owner_rows_needed(Some(&old), &next).into_iter().collect();
        assert_eq!(needed, [((made::KIT, made::FORMER), false)]);
    }

    #[test]
    fn a_trial_is_stopped_also_where_what_stands_cannot_be_signed_again() {
        let bench = made::Bench::new("halt");
        bench.release(1, made::OTHER);
        let mut row = Row {
            stands: Some(named(1, made::OTHER)),
            ..Row::default()
        };
        let done = halt(
            &bench.channel,
            &bench.key,
            made::KIT,
            &mut row,
            (3, &BTreeSet::new()),
            ("made", None),
            &bench.scratch,
        );
        if crate::owner_rows::active() {
            done.unwrap();
            assert!(row.halted(3));
        }
        assert!(bench
            .bytes(&format!("{}/releases/4.json", made::KIT))
            .is_none());
    }

    /// A head that opens a tree, and one that says of it only what the channel shows already.
    #[test]
    fn a_head_is_read_against_the_one_that_it_replaces() {
        let bench = made::Bench::new("head");
        let stands = |n, digest: &str| {
            let row = Row {
                stands: Some(named(n, digest)),
                ..Row::default()
            };
            let kits = BTreeMap::from([(made::KIT.to_owned(), row)]);
            Head {
                source: bench.channel.source.clone(),
                kits,
                ..Head::default()
            }
        };
        bench.lay(HEAD, &stands(7, made::OTHER));
        let put = |head: &Head| bench.channel.put(&bench.sealed(head), HEAD, When::Always);
        assert_eq!(
            put(&stands(7, made::OTHER)).is_ok(),
            crate::owner_rows::active()
        );
        let was = bench.all();
        assert!(put(&stands(8, made::OTHER)).is_err());
        assert_eq!(bench.all(), was);
    }
}

/// Signs HEAD under the next serial and lays it in the channel. The publisher's copy goes first, so the next
/// call goes on from here where this one ends before the channel has it.
pub fn sign(channel: &Channel, key: &Path, head: &mut Head, over: When, scratch: &Path) -> Res<()> {
    head.settle();
    let _rows = owner_rows_for_head(channel, head, scratch)?;
    let file = sealed(channel, key, head, scratch)?;
    let own = saved(channel, key).ok().flatten();
    save(channel, key, own.as_ref(), head)?;
    put(channel, &file, over)
}

/// Signs HEAD as `sign` does, and moves `latest.json` of each of MOVES ahead of that for a build that reads no head. No pointer moves before
/// the very bytes of the head have passed the door.
fn sign_behind(
    channel: &Channel,
    key: &Path,
    head: &mut Head,
    over: When,
    moves: &[(String, Named)],
    scratch: &Path,
) -> Res<()> {
    let _word = match moves.is_empty() {
        true => None,
        false => weighed(channel, key, head, scratch)?,
    };
    for (kit, named) in moves {
        // Another kit of this pass can have left its own text in that file.
        channel.numbered(kit, named, scratch)?;
        let file = scratch.join(format!("{kit}.releases.{}.json", named.generation));
        let latest = format!("{kit}/latest.json");
        let over = channel.version(&latest, scratch)?;
        if !channel.put(&file, &latest, over)? {
            return Err(
                "another call changed the newest release meanwhile. Run this one again".into(),
            );
        }
    }
    sign(channel, key, head, over, scratch)
}

/// The word of the door on HEAD as `sign` would write it. It writes nothing.
fn weighed(
    channel: &Channel,
    key: &Path,
    head: &Head,
    scratch: &Path,
) -> Res<Option<crate::owner_rows::Hold>> {
    let file = sealed(channel, key, &mut head.clone(), scratch)?;
    crate::door::enters(channel, &file, HEAD)
}

/// The same with the channel first. A call that fails leaves no copy here that a later call of another act would bring into force. The answer is
/// why the copy is not written. The head is in force then.
pub fn sign_there(
    channel: &Channel,
    key: &Path,
    head: &mut Head,
    over: When,
    scratch: &Path,
) -> Res<Option<String>> {
    head.settle();
    let _rows = owner_rows_for_head(channel, head, scratch)?;
    let file = sealed(channel, key, head, scratch)?;
    let Err(why) = put(channel, &file, over) else {
        return Ok(copied(channel, key, head));
    };
    // The channel can have taken it and lost its answer.
    match read(channel, scratch) {
        Ok(Some((now, _))) if serde_json::to_value(&now).ok() == serde_json::to_value(&*head).ok() => {
            let short = format!("the channel took the head, and its answer was lost: {why}");
            Ok(copied(channel, key, head).or(Some(short)))
        }
        Ok(_) => Err(why),
        Err(more) => Err(format!(
            "{why}. The head does not read behind that: {more}. So nobody knows whether this is in force, and the same call again tells"
        )),
    }
}

/// Writes `head` into the publisher's own copy, which was `own`, and ahead of that each `stop` that `lets_go` finds between the two.
fn save(channel: &Channel, key: &Path, own: Option<&Head>, head: &Head) -> Res<()> {
    let place = beside(channel, key, "manifests")?;
    for past in own.iter().flat_map(|own| own.lets_go(head, &place)) {
        let text = serde_json::to_string(&past).at("stop")?;
        let (_, sum) = sha256(text.as_bytes()).at("stop")?;
        files::directory(&place)?;
        files::write(
            &place.join(format!("{DROPPED}{sum}")),
            text.as_bytes(),
            0o600,
        )?;
    }
    files::save(&copies_at(channel, key)?[0], head)
}

/// Writes HEAD, which the channel shows, into the publisher's own copy where that is an earlier one. The answer is why it did not.
pub fn copied(channel: &Channel, key: &Path, head: &Head) -> Option<String> {
    let write = || {
        let own = saved(channel, key).ok().flatten();
        if own.as_ref().is_some_and(|own| own.serial >= head.serial) {
            return Ok(());
        }
        save(channel, key, own.as_ref(), head)
    };
    let why: Res<()> = write();
    why.err()
        .map(|why| format!("the copy beside the key is not written: {why}"))
}

fn put(channel: &Channel, file: &Path, over: When) -> Res<()> {
    match channel.put(file, HEAD, over)? {
        true => Ok(()),
        false => {
            Err("another call changed the channel's head meanwhile. Run this one again".into())
        }
    }
}

/// HEAD under the next serial and the signature of KEY, in a file.
fn sealed(channel: &Channel, key: &Path, head: &mut Head, scratch: &Path) -> Res<PathBuf> {
    let now = SystemTime::now();
    head.serial += 1;
    head.at = rfc3339(now);
    head.expires = rfc3339(now + LASTS);
    head.source.clone_from(&channel.source);
    head.settle();
    fit(head)?;
    let file = scratch.join("head.new");
    channel.seal(key, head, &file).at("head")?;
    Ok(file)
}

/// `room` budgets `REASON` encoded bytes for each trial stop's reason and for the freeze's reason.
const REASON: usize = 500;
const SHORT: usize = 80;
const SPARE: u64 = 2048;

/// Returns the longest prefix of `why` that takes at most `most` encoded bytes. The signed head is JSON inside a JSON
/// string, so each character is counted after both escapes.
fn clip(why: &str, most: usize) -> String {
    let mut left = most;
    let fits = |letter: &char| {
        let text = |text: &str| serde_json::json!(text).to_string();
        // Two escaped inner quotation marks and two outer ones take six bytes.
        let bytes = text(&text(&letter.to_string())).len() - 6;
        let fits = bytes <= left;
        left = left.saturating_sub(bytes);
        fits
    };
    why.chars().take_while(fits).collect()
}

/// Shortens reasons in `head` while its sealed length exceeds `MAX_ENVELOPE`. Each limit applies to `stops` first, and then
/// to `back` and `frozen` too.
fn fit(head: &mut Head) -> Res<()> {
    for (most, all, short_times) in [
        (SHORT, false, false),
        (SHORT, true, false),
        (0, false, false),
        (0, true, false),
        (0, true, true),
    ] {
        if Channel::sealed_length(head)? <= MAX_ENVELOPE {
            break;
        }
        for row in head.kits.values_mut() {
            let last = row.back.iter_mut().filter(|_| all);
            for stop in row.stops.iter_mut().chain(last) {
                stop.why = clip(&stop.why, most);
                let second = stop
                    .at
                    .get(..19)
                    .filter(|_| short_times && stop.at.len() > 20);
                if let Some(second) = second.map(|second| format!("{second}Z")) {
                    stop.at = second;
                }
            }
        }
        if let Some(frozen) = head.frozen.as_mut().filter(|_| all) {
            let least = if frozen.is_over() { OVER.len() } else { 0 };
            frozen.why = clip(&frozen.why, most.max(least));
        }
    }
    Ok(())
}

/// `filled` returns the sealed head length, the projected sealed length plus `SPARE`, and the trial release count.
fn filled(head: &Head) -> Res<(u64, u64, usize)> {
    let (longest, at) = ("a".repeat(REASON), rfc3339(SystemTime::now()));
    let mut full = head.clone();
    let mut trials = 0;
    for row in full.kits.values_mut() {
        // `full` keeps the trials beside their stops, so the bound holds for any order of stops.
        let stops = row.trials().map(|_| Back {
            generation: u64::MAX,
            of: u64::MAX,
            at: at.clone(),
            why: longest.clone(),
            beside: Some(u64::MAX),
        });
        let stops: Vec<_> = stops.collect();
        trials += stops.len();
        row.stops.extend(stops);
    }
    // Each release that stands can turn out harmful with no way back, and nothing cuts that mark.
    let marks = (full.kits.keys()).map(|kit| by_hand((kit, u64::from(u32::MAX))));
    let kits = full.kits.keys().cloned().chain(marks);
    let kits = kits.chain([ALL.to_owned()]);
    full.frozen = Some(Frozen {
        kits: kits.collect(),
        at,
        why: longest,
    });
    let now = Channel::sealed_length(head)?;
    Ok((now, Channel::sealed_length(&full)? + SPARE, trials))
}

pub fn room(head: &Head) -> Res<()> {
    let (now, then, trials) = filled(head)?;
    if then <= MAX_ENVELOPE {
        return Ok(());
    }
    Err(format!(
        "nothing is signed. The channel's head would have {now} bytes, and a host reads {MAX_ENVELOPE}. A stop of each of \
         the {trials} releases on trial and one freeze can take {} more. Try again once some of those trials have ended",
        then - now
    ))
}

const WAITED: usize = 5;

/// `waiting` counts each trial release once per host, even when several waits name the same host.
fn crowded(head: &Head, waiting: &BTreeMap<String, usize>) -> Option<String> {
    let (_, then, trials) = filled(head).ok()?;
    if then < MAX_ENVELOPE / 4 * 3 {
        return None;
    }
    let mut hosts: Vec<_> = waiting.iter().map(|(host, n)| (*n, plain(host))).collect();
    hosts.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let more = match hosts.len().saturating_sub(WAITED) {
        0 => String::new(),
        more => format!(" and {more} more hosts"),
    };
    let hosts = hosts.iter().take(WAITED);
    let hosts: Vec<_> = hosts
        .map(|(n, host)| format!("{host} ({n} of them)"))
        .collect();
    let hosts = match hosts.is_empty() {
        true => "no host".to_owned(),
        false => hosts.join(", ") + &more,
    };
    Some(format!(
        "head room: {then} of the {MAX_ENVELOPE} bytes that a host reads are taken, with a stop of each of the {trials} releases on trial and one freeze. Past \
         that no release goes out. The trials wait for {hosts}. The keeper of the channel makes room: `forget` for a host that reports no more, `stop` for a \
         release that nobody waits for"
    ))
}

/// Signs each channel's head, the first one among them. Each of KITS that it does not name yet stands at
/// its newest release from now on. PAST is a strange key whose head gives way, and the reason. That takes the check by two roles.
pub fn begin(
    channels: &[Channel],
    (key, past): (&Path, Option<(&str, &str)>),
    kits: &[&str],
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<Vec<String>> {
    let _turn = turn(key)?;
    let (mut heads, mut lines) = (Vec::new(), Vec::new());
    for channel in channels {
        let (head, over) = current_past(channel, key, past.map(|(key, _)| key), scratch)?;
        let strange = strange(channel, key, scratch);
        if let Some(other) = &strange {
            let (_, sum) = sha256(File::open(scratch.join(HEAD)).at(HEAD)?).at(HEAD)?;
            let state = Head::state(head.as_ref(), &channel.source);
            lines.push(format!("over the head {sum} by the key {other}, {state}"));
        }
        heads.push((channel, head, over, strange.is_some()));
    }
    if let Some((_, why)) = past.filter(|_| !lines.is_empty()) {
        let what = "sign the head of this publisher over the head by another key";
        let kits = plain(&kits.join(" "));
        looked::takes(
            passed,
            &format!("{what}\nnew kits: {kits}\nfor: {}\n", plain(why)),
            &lines,
        )?;
    }
    let mut said = Vec::new();
    for (channel, head, over, strange) in heads {
        if let Some(passed) = passed.filter(|_| strange) {
            passed.lay(channel, key, scratch)?;
        }
        let mut head = head.unwrap_or_default();
        for kit in kits
            .iter()
            .filter(|kit| !head.kits.contains_key(**kit))
            .collect::<Vec<_>>()
        {
            let newest = channel.newest(kit, scratch)?;
            let newest =
                newest.ok_or_else(|| format!("{}: no release of {kit}", channel.source))?;
            let stands = Named::of(&newest.release);
            channel.numbered(kit, &stands, scratch)?;
            let row = Row {
                direct: direct::found(channel, kit, &stands, scratch)?,
                stands: Some(stands),
                ..Row::default()
            };
            head.kits.insert((*kit).to_owned(), row);
            room(&head).at(kit)?;
        }
        sign(channel, key, &mut head, over, scratch)?;
        said.push(format!(
            "{}: head {} holds until {}",
            channel.source, head.serial, head.expires
        ));
    }
    Ok(said)
}

/// The row of KIT in CHANNEL, whose HEAD was read. A kit that the head does not name stands at its newest release.
pub fn row(channel: &Channel, head: Option<&Head>, kit: &str, scratch: &Path) -> Res<Row> {
    if let Some(row) = head.and_then(|head| head.kits.get(kit)) {
        return Ok(row.clone());
    }
    let newest = channel.newest(kit, scratch)?;
    let stands = newest.map(|parcel| Named::of(&parcel.release));
    Ok(Row {
        stands,
        ..Row::default()
    })
}

/// The hosts that take a release one stage behind the other.
#[derive(Default)]
pub struct Plan {
    pub stages: Vec<BTreeSet<String>>,
    pub uses: u64,
    pub rest: Option<u64>,
    pub urgent: Option<String>,
    /// What two roles passed of an urgent release.
    pub check: Option<Check>,
}

/// The act that two roles passed, and the tree in it.
pub struct Check {
    pub passed: Passed,
    pub act: String,
    pub tree: String,
}

/// One channel as a call finds it.
pub struct Seen {
    pub head: Option<Head>,
    pub reports: Vec<Res<Value>>,
    /// Each host whose report does not read, with the reason.
    pub lost: BTreeMap<String, String>,
    /// Each host under whose name something else lies than a whole report of it, with the reason. That is no word of the host and no silence.
    strange: BTreeMap<String, String>,
    /// The last whole report of each host whose present one does not read, or has a join whose record does not. `unknown` stands for it
    /// where nothing says which kits the host has.
    pub last: BTreeMap<String, Value>,
    /// The whole reports of this look, each under the name of its object. `keep` lays them.
    whole: BTreeMap<String, Value>,
    /// `judge` uses these parcels to match releases across channels. The error says why a record does not read.
    parcels: BTreeMap<(String, u64), Res<Parcel>>,
    pub removed: BTreeMap<String, Value>,
}

/// The word on a host that was not read whole since its reports are kept: it can have every kit.
fn unknown(host: &str) -> Value {
    serde_json::json!({"host": host, "unknown": true})
}

pub fn is_unknown(last: &Value) -> bool {
    last["unknown"] == true
}

impl Seen {
    /// Whether the host of REPORT has KIT. A join whose record does not read can be of any kit, so the last whole report says which
    /// ones the host has. None: nothing says it.
    pub fn has(&self, report: &Value, kit: &str) -> Option<bool> {
        if has_kit(report, kit) {
            return Some(true);
        }
        let last = match report["faults"]["joins"].is_array() {
            true => self.last.get(host_of(report))?,
            false => report,
        };
        (!is_unknown(last)).then(|| has_kit(last, kit))
    }

    /// `forgotten(true)` selects permanent removal marks; `forgotten(false)` selects marks the host's next report clears.
    pub fn forgotten(&self, gone: bool) -> impl Iterator<Item = &Value> {
        let marks = self.removed.values();
        let marks = marks.filter(|mark| mark["forgotten"].is_string());
        marks.filter(move |mark| (mark["gone"] == true) == gone)
    }

    /// Why what lies there as the report of HOST says nothing of it.
    fn torn(&self, host: &str) -> Option<&String> {
        self.lost.get(host).or_else(|| self.strange.get(host))
    }

    /// The last whole report of each host whose present one does not read. A store that was removed has none.
    pub fn before(&self) -> impl Iterator<Item = &Value> {
        let last = self.lost.keys().filter_map(|host| self.last.get(host));
        last.filter(|last| !last["removed"].is_string())
    }

    /// Names each host whose report does not read, for the caller of a command.
    pub fn unread(&self) -> Vec<String> {
        let line = |(host, why): (&String, &String)| {
            let last = self.before().find(|last| host_of(last) == host);
            let held = match last {
                Some(last) if is_unknown(last) => {
                    "No earlier report of it is kept here, so a release of any kit waits for it at `*`".into()
                }
                Some(last) => format!(
                    "Its last whole report is of {}, and a release of its own kits waits for it where it is of the stage",
                    last["at"].as_str().unwrap_or("no known time")
                ),
                None => "No whole report of it was read, so no stage waits for it unless it is named there".into(),
            };
            format!("{host}: its report does not read: {why}. {held}")
        };
        self.lost.iter().map(line).collect()
    }
}

/// What the publisher needs of a report once a later one does not read: the kits, the files that each campaign opened, and what the
/// build of the host knows.
fn known_by(report: &Value) -> (BTreeSet<&str>, Vec<[&Value; 3]>, [bool; 2], &Value) {
    let rows = report["directories"].as_array().into_iter().flatten();
    let rows = rows.map(|row| ["campaign", "kit", "opens"].map(|name| &row[name]));
    let knows = ["head", "frozen"].map(|name| report.get(name).is_some());
    (kits_of(report), rows.collect(), knows, &report["version"])
}

/// How long a kept report stays where that has not changed.
const KEPT: Duration = Duration::from_secs(3600);

/// How much later a copy can be than the report of a look that goes on beside another one. A copy that is later still comes from a clock
/// that ran back at the host.
const BESIDE: Duration = Duration::from_secs(600);

/// Whether the copy LAST stays where REPORT is read now. `gate` and `advance` can look at the same time, and the later report stays. A
/// time that is still to come says nothing.
fn stays(last: &Value, report: &Value) -> bool {
    if is_unknown(report) {
        // A store that reports again is no longer the one of the removal.
        return !last["removed"].is_string();
    }
    let at = |report: &Value| parse_rfc3339(report["at"].as_str()?);
    let Some((was, now)) = at(last).zip(at(report)) else {
        return false;
    };
    let past = was.elapsed().is_ok();
    let younger = now.duration_since(was).is_ok_and(|since| since < KEPT);
    let later = was > now && was.duration_since(now).is_ok_and(|by| by < BESIDE);
    past && (later || younger && known_by(last) == known_by(report))
}

/// Keeps the whole reports of SEEN beside the file of CHANNEL. Where a later one does not read, the kits of that host are known by it,
/// and no other kit waits. A copy that cannot be laid is a fault and stops no other one.
pub fn keep(channel: &Channel, seen: &Seen) -> Vec<String> {
    let _turn = match channel.keeping() {
        Ok(Some(turn)) => turn,
        Ok(None) => return Vec::new(),
        Err(why) => return vec![why],
    };
    let open = seen.last.iter().filter(|(_, last)| is_unknown(last));
    let lay = |(host, report): (&String, &Value)| {
        let last = channel.last(host);
        match last.is_some_and(|last| stays(&last, report)) {
            true => None,
            false => channel.keep(host, report).err(),
        }
    };
    let mut faults: Vec<_> = seen.whole.iter().chain(open).filter_map(lay).collect();
    // From here on a host without a copy is a new one.
    if faults.is_empty() {
        faults.extend(channel.keeps_all().err());
    }
    faults
}

pub fn look(channel: &Channel, scratch: &Path) -> Res<Seen> {
    let (mut lost, mut last, mut whole) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let (mut reports, mut strange) = (Vec::new(), BTreeMap::new());
    let new = !channel.has_all();
    for (host, report) in channel.reports(scratch)? {
        let own = report.as_ref().ok();
        let own = own.filter(|own| !is_word(own, &host));
        strange.extend(own.map(|_| {
            (
                host.clone(),
                format!("hosts/{host}.json is no whole report of {host}"),
            )
        }));
        match &report {
            // A report under the name of another host is the word of neither.
            Ok(report) if !report["faults"]["joins"].is_array() => {
                if host_of(report) == host {
                    whole.insert(host, report.clone());
                }
            }
            _ => {
                // The mark of a removal is no word on a store that reports again.
                let kept = channel.last(&host);
                let kept = kept.filter(|last| report.is_err() || !last["removed"].is_string());
                let none =
                    || (new || report.is_ok() || channel.copied(&host)).then(|| unknown(&host));
                last.extend(kept.or_else(none).map(|last| (host.clone(), last)));
                lost.extend(report.as_ref().err().map(|why| (host, why.clone())));
            }
        }
        reports.push(report);
    }
    // A host whose store was removed takes nothing and holds no stage.
    let mut removed = BTreeMap::new();
    reports.retain(|report| {
        let gone = report.as_ref().ok();
        let gone = gone.filter(|report| report["removed"].is_string());
        removed.extend(gone.map(|report| (host_of(report).to_owned(), report.clone())));
        gone.is_none()
    });
    let head = read(channel, scratch)?.map(|(head, _)| head);
    Ok(Seen {
        head,
        reports,
        lost,
        strange,
        last,
        whole,
        parcels: BTreeMap::new(),
        removed,
    })
}

/// The same for a call that holds KEY, which learns what to do about the head of another publisher.
pub fn look_with(channel: &Channel, key: &Path, scratch: &Path) -> Res<Seen> {
    look(channel, scratch).map_err(|why| theirs(channel, key, None, scratch).unwrap_or(why))
}

/// `look_at_all` reads the parcels of each kit that a channel shows on trial. `judge` compares the shipments of two channels by them.
fn look_at_all(channels: &[Channel], scratch: &Path) -> Vec<Res<Seen>> {
    let look = |channel| look(channel, scratch);
    let mut all: Vec<_> = channels.iter().map(look).collect();
    let heads = all.iter().flatten().filter_map(|seen| seen.head.as_ref());
    let staged = heads.flat_map(|head| &head.kits);
    let staged = staged.filter(|(_, row)| channels.len() > 1 && row.staged.is_some());
    let staged: BTreeSet<_> = staged.map(|(kit, _)| kit.clone()).collect();
    for (channel, seen) in channels.iter().zip(&mut all) {
        let Ok(seen) = seen else { continue };
        let kits = seen.head.iter().flat_map(|head| &head.kits);
        for (kit, row) in kits.filter(|(kit, _)| staged.contains(*kit)) {
            let stands = row.stands.iter().map(|named| named.generation);
            let staged = row.trials().map(|staged| staged.release.generation);
            for n in stands.chain(staged).chain(row.halts().map(|back| back.of)) {
                let object = format!("releases/{n}");
                let read = channel.parcel(kit, &object, scratch);
                let read = read.and_then(|read| {
                    let (parcel, _) = read.ok_or("it is gone")?;
                    Ok(parcel)
                });
                seen.parcels.insert((kit.clone(), n), read);
            }
        }
    }
    all
}

/// Whether REPORT is a whole word of HOST on its releases on trial. `holds` ends a wait by it, so each part that it goes by has to read: the name, the time, each trial with a
/// verdict that this build knows and with its times, and the fault in `joins`. A trial that waits has its start, which a report at its limit leaves out.
fn is_word(report: &Value, host: &str) -> bool {
    let timed = |at: Option<&str>| at.is_none_or(|at| parse_rfc3339(at).is_some());
    let whole = |own: &Value| {
        let Ok(trial) = serde_json::from_value::<Trial>(own.clone()) else {
            return false;
        };
        let known = serde_json::to_value(trial.verdict).is_ok_and(|word| word == own["verdict"]);
        let starts = trial.verdict != Verdict::Waits || own["begun"].is_string();
        known && starts && timed(trial.begun()) && timed(trial.moved())
    };
    // A report of an early build has no list of trials.
    let trials = report.get("trials").is_none_or(|all| {
        let all = all.as_array();
        all.is_some_and(|all| all.iter().all(whole))
    });
    let joins = report["faults"].as_object().is_some_and(|faults| {
        let fault = faults.get("joins");
        fault.is_none_or(|fault| fault[0].is_string() && fault[1].is_string())
    });
    let at = report["at"].as_str().and_then(parse_rfc3339);
    host_of(report) == host && at.is_some() && trials && joins
}

pub fn host_of(report: &Value) -> &str {
    report["host"].as_str().unwrap_or_default()
}

fn kits_of(report: &Value) -> BTreeSet<&str> {
    let rows = |name: &str| report[name].as_array().into_iter().flatten();
    // An earlier build reports the kits by their releases alone.
    let kits = rows("kits").filter_map(Value::as_str);
    kits.chain(rows("campaigns").filter_map(|row| row["subscription"]["kit"].as_str()))
        .collect()
}

pub fn joins_of(report: &Value) -> Option<BTreeMap<&str, BTreeSet<&str>>> {
    let whole = !host_of(report).is_empty() && !is_unknown(report);
    let whole = whole && !report["removed"].is_string() && !report["faults"]["joins"].is_array();
    let all = kits_of(report).into_iter();
    whole.then(|| all.map(|kit| (kit, back::campaigns(report, kit))).collect())
}

/// `had` returns `Some(false)` when the `joins` object omits `kit`, and `None` when `joins` is missing or has a different type.
pub fn had(mark: &Value, kit: &str) -> Option<bool> {
    Some(mark["joins"].as_object()?.contains_key(kit))
}

pub fn has_kit(report: &Value, kit: &str) -> bool {
    kits_of(report).contains(kit)
}

/// A report younger than `LASTS` that omits `frozen` blocks an explicit `--rest` and defers the default.
fn knows_no_rest(report: &Value) -> bool {
    report.get("frozen").is_none() && age(report).is_some_and(|age| age < LASTS)
}

/// `default_rest` returns `REST` once no host blocks a rest. One whose report does not read counts by its last whole one, and a new one
/// has the program of this publisher.
fn default_rest(seen: &Seen) -> Option<u64> {
    let mut reports = seen.reports.iter().flatten().chain(seen.before());
    (!reports.any(|report| knows_no_rest(report) || is_unknown(report))).then_some(REST)
}

/// What a call asks for.
pub struct Wanted<'a> {
    pub stages: Option<&'a str>,
    pub urgent: Option<&'a str>,
    pub uses: Option<u64>,
    pub rest: Option<u64>,
}

pub fn plan(
    channels: &[&Channel],
    all: &[&Seen],
    kit: &str,
    wanted: &Wanted,
    scratch: &Path,
) -> Res<Plan> {
    let Wanted {
        stages,
        urgent,
        uses,
        rest,
    } = *wanted;
    for (channel, seen) in channels.iter().zip(all) {
        if let Some(why) = direct::refusal(channel, seen.head.as_ref(), kit, scratch)? {
            return Err(why);
        }
    }
    let (mut reports, mut with, mut unread) = (Vec::new(), Vec::new(), "");
    let mut without = Vec::new();
    let mut default = Some(REST);
    for (channel, seen) in channels.iter().zip(all) {
        default = default.and(default_rest(seen));
        if seen.head.is_none() {
            without.push(channel.source.as_str());
        }
        for report in seen.reports.iter().flatten().chain(seen.before()) {
            match seen.has(report, kit) {
                // One name in two channels belongs to two hosts, so `with` keeps duplicates.
                Some(true) => with.push(host_of(report)),
                Some(false) => {}
                None if is_unknown(report) => unread = " and one whose report does not read",
                None => unread = " and one where the record of a join does not read",
            }
            reports.push(report);
        }
    }
    let lost = all.iter().flat_map(|seen| seen.lost.keys());
    let known: BTreeSet<_> = reports.iter().map(|r| host_of(r)).collect();
    let known: BTreeSet<_> = known.into_iter().chain(lost.map(String::as_str)).collect();
    with.sort_unstable();
    let several = with.len() > 1 || !unread.is_empty();
    let runs = format!("{kit} runs on {}{unread}", with.join(", "));
    let urgent = urgent.map(str::to_owned);
    if without.len() == channels.len() && stages.is_none() {
        for channel in channels.iter().filter(|_| several && urgent.is_none()) {
            if channel.newest(kit, scratch)?.is_some() {
                return Err(format!(
                    "{runs}, and {} has no head, so each of them would take this one at once. `sign` makes the \
                     head, or send it so and log it with --urgent \"WHY\"",
                    channel.source
                ));
            }
        }
        return Ok(Plan {
            urgent,
            ..Plan::default()
        });
    }
    if !without.is_empty() {
        return Err(format!(
            "{}: it has no head yet, and `sign` makes it",
            without.join(", ")
        ));
    }
    let named = stages.is_some();
    let mut stages: Vec<BTreeSet<String>> = (stages.unwrap_or(ALL).split('/'))
        .map(|stage| stage.split_whitespace().map(str::to_owned).collect())
        .collect();
    let strange = |host: &&String| *host != ALL && !known.contains(host.as_str());
    if let Some(host) = stages.iter().flatten().find(strange) {
        return Err(format!("--stages: no host {host} has reported here"));
    }
    if stages.iter().any(BTreeSet::is_empty) {
        return Err("--stages: a stage names no host".into());
    }
    if urgent.is_none() {
        let first = &mut stages[0];
        // The first stage names the sole host because `*` would also match hosts that join during the trial.
        if let (true, false, [host]) = (first.contains(ALL), several, &with[..]) {
            *first = BTreeSet::from([(*host).to_owned()]);
        }
        let hosts = with.iter().filter(|host| first.contains(**host)).count();
        if several && (first.len() != 1 || first.contains(ALL) || hosts > 1) {
            let what = match named {
                true => "Begin at one host",
                false => "Name its stages",
            };
            return Err(format!(
                "{runs}. {what}, such as --stages \"HOST / {ALL}\", or send it to every host at once and log it with \
                 --urgent \"WHY\""
            ));
        }
    }
    // A store that does not know a rest refuses the whole head, and with it every kit.
    let old = |report: &&&Value| knows_no_rest(report);
    if let (Some(_), Some(old)) = (rest, reports.iter().find(old)) {
        let host = host_of(old);
        return Err(format!(
            "--rest: the store of {host} does not know it. Ship {SELF} there first"
        ));
    }
    let uses = uses.unwrap_or(if kit == SELF { PASSES } else { USES });
    Ok(Plan {
        stages,
        uses,
        rest: rest.or(default),
        urgent,
        check: None,
    })
}

enum Stage {
    /// With a sentence on each host that stays behind, since the checks ran out of time there alone.
    Passed(Vec<String>),
    Waits(Vec<Wait>),
    /// Each campaign that has it let the offer lapse. The next host tries it alone, since no campaign has shown that it is good.
    Lapsed {
        next: String,
        why: Vec<String>,
    },
    Failed(String),
}

/// A release waiting on later releases at the same host becomes `Kind::Publisher` when the chain age exceeds `CHAIN` plus the longest `rest` among them.
const CHAIN: Duration = Duration::from_secs(3 * 24 * 3600);

fn rest_of(staged: &Staged) -> Duration {
    let minutes = u32::try_from(staged.rest.unwrap_or(0)).unwrap_or(u32::MAX);
    Duration::from_secs(60).saturating_mul(minutes)
}

fn overdue(staged: &Staged) -> bool {
    // The 600-second grace period gives `advance` time to run after the publisher's requested rest.
    let rest = rest_of(staged).saturating_add(Duration::from_secs(600));
    older(&staged.since, late::LONG.max(rest))
}

fn stuck(staged: &Staged, judged: &Stage) -> Option<String> {
    if !overdue(staged) {
        return None;
    }
    match judged {
        Stage::Waits(waits) if !waits.iter().all(|wait| wait.lapsed || wait.timed) => {
            Some(waits::said(waits).join("; "))
        }
        Stage::Passed(_) => Some(
            "it has passed there, and a freeze or an `advance` that does not run holds it".into(),
        ),
        _ => None,
    }
}

pub fn age(report: &Value) -> Option<Duration> {
    parse_rfc3339(report["at"].as_str()?)?.elapsed().ok()
}

/// What the hosts of STAGED say of it, in every channel that has it on trial. ALL is each host with the kit whose
/// store reads a head and that has reported within the life of one.
/// `at` indexes the channel in `all` that supplied `staged`.
fn judge(all: &[Res<Seen>], at: usize, kit: &str, staged: &Staged) -> Stage {
    let everyone = staged.hosts.contains(ALL);
    let mut absent: BTreeSet<&str> = staged.hosts.iter().map(String::as_str).collect();
    absent.remove(ALL);
    let mut waits: Vec<_> = all
        .iter()
        .filter_map(|seen| seen.as_ref().err().cloned())
        .map(|why| Wait::of(Kind::Channel, why))
        .collect();
    let (mut found, mut passed, mut slow) = (false, 0, Vec::new());
    let mut lapsed = Vec::new();
    let mut stood = false;
    let own = staged.release.generation;
    let parcel = |n: usize, release: u64| {
        let seen = all[n].as_ref().ok()?;
        seen.parcels.get(&(kit.to_owned(), release))?.as_ref().ok()
    };
    for (n, seen) in all.iter().enumerate() {
        let Ok(seen) = seen else { continue };
        let row = seen.head.as_ref().and_then(|head| head.kits.get(kit));
        let frozen = seen.head.as_ref().and_then(|head| head.freeze_of(kit));
        let frozen = frozen.is_some();
        // Each channel counts its releases by itself, so two channels compare what they shipped.
        let same = |release: u64| match (parcel(at, own), parcel(n, release)) {
            _ if n == at => release == own,
            (Some(mine), Some(other)) => mine.release.same_shipment(&other.release),
            _ => false,
        };
        // Where the record of a trial does not read, nobody knows whether two channels have one shipment there, so nothing goes on.
        for trial in row.iter().flat_map(|row| row.trials()) {
            let of = trial.release.generation;
            let read = seen.parcels.get(&(kit.to_owned(), of));
            let why = read.and_then(|read| read.as_ref().err());
            // The head names the tree of each trial, and another tree is another shipment.
            let can = trial.release.digest == staged.release.digest;
            if let Some(why) = why.filter(|_| if n == at { of == own } else { can }) {
                let source = seen.head.as_ref().map_or("", |head| &head.source);
                let why = format!("the record of release {of} in {source} does not read: {why}");
                waits.push(Wait::of(Kind::Channel, why));
            }
        }
        let mut trials = row.iter().flat_map(|row| row.trials());
        let here = trials.find(|here| same(here.release.generation));
        // A killed call can leave the trial ended in this channel and open in the others.
        if let Some(row) = row.filter(|_| here.is_none()) {
            // A stop without its milliseconds sorts behind each time of its own second.
            let mut stopped = row.halts().filter(|back| back.at >= staged.since);
            if let Some(back) = stopped.clone().find(|back| same(back.of)) {
                return Stage::Failed(back.why.clone());
            }
            // An unread release can be the one on trial, and this channel has stopped it.
            if let Some(back) = stopped.find(|back| n != at && parcel(n, back.of).is_none()) {
                let source = seen.head.as_ref().map_or("", |head| &head.source);
                let why = format!("{source}: its stopped release {} does not read", back.of);
                waits.push(Wait::of(Kind::Channel, why));
            }
            if row.stands.as_ref().is_some_and(|s| same(s.generation)) {
                (found, stood) = (true, true);
                for report in seen.reports.iter().flatten() {
                    absent.remove(host_of(report));
                }
                absent.retain(|host| !seen.lost.contains_key(*host));
                continue;
            }
        }
        // Without a whole report of its host an unreadable join record counts as a match for every kit.
        let one_of_all = |report: &Value| {
            let reads = report.get("head").is_some();
            let has = seen.has(report, kit).unwrap_or(true);
            everyone && reads && has && age(report).is_some_and(|age| age < LASTS)
        };
        for (host, why) in &seen.lost {
            // The host can be at work however old its last whole report is, so `forget` alone ends the wait.
            let has =
                |last: &Value| is_unknown(last) || last.get("head").is_some() && has_kit(last, kit);
            let one = everyone && seen.last.get(host).is_some_and(has);
            if absent.remove(host.as_str()) || one {
                found = true;
                let why = format!("its report does not read: {why}");
                waits.push(Wait::at(host, Kind::Host, &why));
            }
        }
        for report in seen.reports.iter().flatten() {
            let (host, age) = (host_of(report), age(report));
            let reads = report.get("head").is_some();
            let unread = report["faults"]["joins"][1].as_str();

            if !absent.remove(host) && !one_of_all(report) {
                continue;
            }
            found = true;
            let trials: Vec<Trial> =
                serde_json::from_value(report["trials"].clone()).unwrap_or_default();
            let release = here.map(|here| here.release.generation);
            let trials: Vec<_> = (trials.iter())
                .filter(|trial| trial.kit == kit && Some(trial.release) == release)
                .collect();
            // Several campaigns of one host can have the kit, and a failure of one of them counts whatever the others say.
            let late = |trial: &&&Trial| too_slow(report, trial);
            let fails = |trial: &&&Trial| trial.verdict == Verdict::Failed && !late(trial);
            if let Some(trial) = trials.iter().find(fails) {
                return Stage::Failed(format!("{host}: {}", trial.why));
            }
            let late = trials.iter().find(late);
            passed +=
                usize::from(trials.iter().any(|t| t.verdict == Verdict::Passed) && late.is_none());
            let open = || trials.iter().filter(|t| t.verdict == Verdict::Waits);
            let at = report["at"].as_str().unwrap_or_default();
            let number = release.unwrap_or_default();
            let last = |kind: Kind, stale: bool| match late::holds(report, kit) {
                Some(other) if kind.calm() => other,
                None if kind == Kind::Time && stale => Kind::Unknown,
                _ => kind,
            };
            let serials = report["head"].as_u64().zip(seen.head.as_ref());
            let behind = serials.is_some_and(|(read, head)| read < head.serial);
            let later = row.iter().flat_map(|row| row.trials());
            let later = later.filter(|other| Some(other.release.generation) > release);
            let later: Vec<_> = later.filter(|other| other.lists(host)).collect();
            let oldest = later.iter().map(|other| other.since.as_str()).min();
            let longest = later.iter().copied().chain([staged]).map(rest_of).max();
            let chained = CHAIN.saturating_add(longest.unwrap_or_default());
            let later = later.iter().map(|other| (n, other.release.generation));
            let later: Vec<_> = later.collect();
            let kind = |trial: &Trial| {
                let rest = rest_of(staged);
                let chain = trial.begun().into_iter().chain(oldest).min();
                let kind = match trial.kind(at) {
                    Kind::Release if later.is_empty() && behind => Kind::Time,
                    // A release wait needs a later generation listing the host to remain `Kind::Release`.
                    Kind::Release if later.is_empty() => Kind::Unknown,
                    Kind::Release if chain.is_none_or(|at| older(at, chained)) => Kind::Publisher,
                    Kind::Campaign if late::shut_go(report, kit, number) => Kind::Hand,
                    kind => kind,
                };
                let bound = match trial.in_use() || trial.moved().is_some() {
                    true => STILL.saturating_add(rest),
                    false => PATIENCE,
                };
                let from = trial.moved().or(trial.begun()).unwrap_or(&staged.since);
                match last(kind, waits::stale(from, trial.until().as_deref(), bound)) {
                    // A freeze makes the publisher responsible for `Kind::Time` and `Kind::Release` waits when `trial.in_use()` is false.
                    kind if kind.calm() && frozen && !trial.in_use() => Kind::Publisher,
                    kind => kind,
                }
            };
            let wait = if !reads {
                let why = "its store reads no head and takes no release on trial";
                Wait::at(host, Kind::Host, why)
            } else if age.is_none_or(|age| age >= crate::pass::QUIET) {
                let since = age.map(|_| at);
                Wait::at(host, Kind::Host, &format!("no report since {at}")).since(since)
            } else if let Some(why) = unread {
                let since = report["faults"]["joins"][0].as_str();
                let why = format!("the record of a join does not read: {why}");
                Wait::at(host, Kind::Host, &why).since(since)
            } else if trials.is_empty() {
                let kind = match seen.has(report, kit) {
                    Some(false) => Kind::Hand,
                    _ if older(&staged.since, crate::pass::QUIET) => Kind::Unknown,
                    _ => last(Kind::Time, false),
                };
                Wait::at(host, kind, "no word on this release yet").since(Some(&staged.since))
            } else if let Some(worst) = open().rev().max_by_key(|trial| kind(trial)) {
                let mut wait = Wait::at(host, kind(worst), &worst.why).since(worst.begun());
                let mut told = BTreeSet::new();
                let each = open().map(|trial| trial.why.as_str());
                let each: Vec<_> = each.filter(|why| told.insert(*why)).collect();
                wait.said = format!("{host}: {}", each.join("; "));
                // A failed check names its output, which can speak of a timed hold while the wait is for the disk.
                wait.timed =
                    open().all(|trial| trial.kind(at) != Kind::Host && late::timed(&trial.why));
                if wait.kind == Kind::Release {
                    wait.later = later;
                }
                wait
            } else {
                // The word of a slow host counts as each other word does: from a fresh report in which every join reads.
                slow.extend(late.map(|trial| format!("{host}: {}", trial.why)));
                let quiet = trials.iter().find(|trial| trial.verdict == Verdict::Lapsed);
                lapsed.extend(quiet.map(|trial| (host.to_owned(), trial.why.clone())));
                continue;
            };
            waits.push(wait);
        }
    }
    let left = absent.len();
    absent.retain(|host| !all.iter().flatten().any(|s| s.removed.contains_key(*host)));
    let settled = absent.len() < left && !staged.then.is_empty() && !everyone;
    let silent = |host: &&str| Wait::at(host, Kind::Host, "no report");
    waits.extend(absent.iter().map(silent));
    if !found && !settled && absent.is_empty() {
        let why = format!("no host with {kit} has reported");
        waits.push(Wait::of(Kind::Host, why));
    }
    // A release that is slow for good is so at most hosts. It stops, and one that others run well goes on without the slow ones. Where it
    // stands in another channel, the hosts of all of them have decided that, and those of the other one say no word on it any more.
    if !waits.is_empty() {
        return Stage::Waits(waits);
    }
    if let Some(why) = slow.first().filter(|_| slow.len() > passed && !stood) {
        return Stage::Failed(why.clone());
    }
    let why = lapsed.iter().map(|(host, why)| format!("{host}: {why}"));
    if passed > 0 || stood || lapsed.is_empty() {
        return Stage::Passed(slow.into_iter().chain(why).collect());
    }
    let quiet = |more: Option<Wait>| {
        let quiet = lapsed.iter();
        let quiet = quiet.map(|(host, why)| Wait::at(host, Kind::Campaign, why).lapsed());
        Stage::Waits(quiet.chain(more).collect())
    };
    // A lapse is no word on the release, so without one good host it goes to one more and never to all at once. The other channels that have it
    // on trial count too: a host that is good there is one, and where one of theirs still tries it, that one is the next host for all of them.
    let elsewhere = (0..all.len()).filter(|n| *n != at);
    let elsewhere = elsewhere.filter_map(|n| Some((n, trial_of(all, (at, own), n, kit)?)));
    let elsewhere: Vec<_> = elsewhere.collect();
    let gone = |host: &str| all.iter().flatten().any(|s| s.removed.contains_key(host));
    for (n, trial) in &elsewhere {
        let said = words_on(all, *n, kit, trial);
        if said.values().any(|said| *said == Some(Verdict::Passed)) {
            return Stage::Passed(slow.into_iter().chain(why).collect());
        }
        let number = trial.release.generation;
        let tries = |host: &&str| {
            let quiet = said.get(host) == Some(&Some(Verdict::Lapsed));
            let seen = all[*n].as_ref();
            let holds =
                seen.is_ok_and(|seen| holds(seen, host, (kit, number), &trial.since).is_some());
            !quiet && !staged.lists(host) && !gone(host) && holds
        };
        // `*` lists each host of that channel with the kit.
        let seen = all[*n].iter();
        let with = seen.flat_map(|seen| {
            let reports = seen.reports.iter().flatten().chain(seen.before());
            reports.filter(|report| seen.has(report, kit) != Some(false))
        });
        let strange = all[*n].iter().flat_map(|seen| seen.strange.keys());
        let hosts = with.map(host_of).chain(strange.map(String::as_str));
        let hosts = hosts.filter(|_| trial.hosts.contains(ALL));
        let named = trial.hosts.iter().filter(|host| *host != ALL);
        let holds: Vec<_> = hosts
            .chain(named.map(String::as_str))
            .filter(tries)
            .collect();
        let seen = all[*n].as_ref().ok();
        let torn = |host: &&&str| seen.is_some_and(|seen| seen.torn(host).is_some());
        let first = holds.iter().find(torn).or(holds.first());
        let first = seen.zip(first);
        let first =
            first.and_then(|(seen, host)| self::holds(seen, host, (kit, number), &trial.since));
        if let Some((kind, end)) = first {
            let more = format!("it goes on to no other host here until {end}");
            let wait = Wait::of(kind, more);
            return quiet(Some(match kind {
                Kind::Host => wait,
                _ => wait.lapsed(),
            }));
        }
    }
    // Each channel asks this of the same reports, so they all name the same one: the first channel with a host that can go on.
    let mut trials: Vec<_> = elsewhere;
    trials.push((at, staged));
    trials.sort_by_key(|(n, _)| *n);
    let next = trials
        .iter()
        .find_map(|(n, trial)| Some((*n, next_host(all, (*n, *n == at), kit, trial)?)));
    match next {
        Some((n, next)) if n == at => Stage::Lapsed {
            next,
            why: why.collect(),
        },
        _ => quiet(None),
    }
}

/// The trial in channel N of the shipment that channel AT has as release OWN.
fn trial_of<'a>(
    all: &'a [Res<Seen>],
    (at, own): (usize, u64),
    n: usize,
    kit: &str,
) -> Option<&'a Staged> {
    let parcel = |n: usize, release: u64| {
        let seen = all[n].as_ref().ok()?;
        seen.parcels.get(&(kit.to_owned(), release))?.as_ref().ok()
    };
    let mine = parcel(at, own)?;
    let head = all[n].as_ref().ok()?.head.as_ref()?;
    let mut trials = head.kits.get(kit)?.trials();
    trials.find(|trial| {
        let other = parcel(n, trial.release.generation);
        other.is_some_and(|other| mine.release.same_shipment(&other.release))
    })
}

fn trials_in(report: &Value, (kit, n): (&str, u64)) -> Vec<Trial> {
    let trials = serde_json::from_value(report["trials"].clone());
    let trials: Vec<Trial> = trials.unwrap_or_default();
    let mine = trials.into_iter();
    mine.filter(|of| of.kit == kit && of.release == n).collect()
}

/// What ends the hold of HOST on the lapse of RELEASE in another channel. None: it holds nothing. SINCE is the time of the `ship` in its own channel.
/// `lapse::LASTS` of silence end the hold, and so does that time with no new use of the release.
fn holds(seen: &Seen, host: &str, release: (&str, u64), since: &str) -> Option<(Kind, String)> {
    let source = seen.head.as_ref();
    let source = source.map_or("another channel", |head| &head.source);
    let who = format!("{host} of {source}");
    // A time ahead of this clock is no age.
    let left = |at: &str| {
        let end = parse_rfc3339(at)? + lapse::LASTS;
        (end > SystemTime::now()).then(|| rfc3339(end))
    };
    // What lies there and is no report of the host can stand for a word that the release failed.
    if let Some(why) = seen.torn(host) {
        let text = format!(
            "the report of {who} reads again: {why}. The keeper of the channel repairs what writes it there, or ends the wait by `forget` or by `stop`"
        );
        return Some((Kind::Host, text));
    }
    let mut reports = seen.reports.iter().flatten();
    let Some(report) = reports.find(|report| host_of(report) == host) else {
        let end = left(since)?;
        return Some((
            Kind::Campaign,
            format!("{who} has reported, or until {end}"),
        ));
    };
    let trials = trials_in(report, release);
    let says = |word: Verdict| trials.iter().any(|of| of.verdict == word);
    // Its own channel ends the release by that word in this very call, and this one by the stop there.
    if says(Verdict::Failed) {
        let text = format!("the `stop` of the release that failed at {who} ends it here too");
        return Some((Kind::Campaign, text));
    }
    let silent = left(report["at"].as_str()?)?;
    let end = match report["faults"]["joins"][1].is_string() {
        _ if says(Verdict::Slow) => "has said more than that its checks ran out of time".to_owned(),
        true => "reads the record of each join again".into(),
        false => {
            let uses = trials.iter().filter_map(|of| of.moved().or(of.begun()));
            let used = left(uses.max().unwrap_or(since))?;
            let n = release.1;
            format!(
                "has said whether release {n} there is good, or until {used} with no new use of it"
            )
        }
    };
    let text = format!("{who} {end}, or until {silent} with no new report");
    Some((Kind::Campaign, text))
}

/// What each host of channel N says of TRIAL: that it is good, that each of its campaigns let the offer lapse, or nothing yet.
fn words_on<'a>(
    all: &'a [Res<Seen>],
    n: usize,
    kit: &str,
    trial: &Staged,
) -> BTreeMap<&'a str, Option<Verdict>> {
    let reports = all[n].iter().flat_map(|seen| seen.reports.iter().flatten());
    // `judge` waits for a host whose report is silent, has no head or has a join that does not read. So its verdict counts in no channel.
    let counts = |report: &Value| {
        let fresh = age(report).is_some_and(|age| age < crate::pass::QUIET);
        fresh && report.get("head").is_some() && !report["faults"]["joins"][1].is_string()
    };
    let said = |report: &Value| {
        if !counts(report) {
            return None;
        }
        let mine = trials_in(report, (kit, trial.release.generation));
        let mine: Vec<_> = mine.iter().map(|of| of.verdict).collect();
        let only = |good: &[Verdict]| mine.iter().all(|of| good.contains(of));
        if mine.contains(&Verdict::Passed) && only(&[Verdict::Passed, Verdict::Lapsed]) {
            return Some(Verdict::Passed);
        }
        (!mine.is_empty() && only(&[Verdict::Lapsed])).then_some(Verdict::Lapsed)
    };
    reports
        .map(|report| (host_of(report), said(report)))
        .collect()
}

/// The host of channel N that can try TRIAL next: one of its next stage that has the kit and reports. A freeze lets none go on in
/// another channel, and its own channel says so by itself.
fn next_host(
    all: &[Res<Seen>],
    (n, own): (usize, bool),
    kit: &str,
    trial: &Staged,
) -> Option<String> {
    let seen = all[n].as_ref().ok()?;
    let frozen = seen.head.as_ref().and_then(|head| head.freeze_of(kit));
    if !own && frozen.is_some_and(|frozen| !frozen.by_harm(kit)) {
        return None;
    }
    let then = trial.then.first()?;
    let mut hosts = seen.reports.iter().flatten().filter(|report| {
        let host = host_of(report);
        seen.has(report, kit) == Some(true)
            && !trial.lists(host)
            && (then.contains(ALL) || then.contains(host))
            && age(report).is_some_and(|age| age < crate::pass::QUIET)
    });
    hosts.next().map(|report| host_of(report).to_owned())
}

/// Whether the checks of a release ran out of time at the host of REPORT. A store ahead of 0.3.20 calls that a failure at once. Its trial has
/// the last 400 signs of the reason, and its row of the campaign has the reason whole. The reason begins with what the store itself says;
/// what the checks said comes behind it, and says nothing here. A later store at that host keeps such a trial as the earlier one wrote it.
fn too_slow(report: &Value, trial: &Trial) -> bool {
    if trial.verdict != Verdict::Failed {
        return trial.verdict == Verdict::Slow;
    }
    let of = |row: &&Value| {
        let generation = row["failure"]["generation"].as_u64();
        row["subscription"]["kit"] == *trial.kit
            && generation.is_some_and(|generation| generation / STEP == trial.release)
    };
    let rows = report["campaigns"].as_array().into_iter().flatten();
    let whole = rows
        .filter(of)
        .filter_map(|row| row["failure"]["why"].as_str());
    let whole = whole.filter(|why| why.replace('\n', " | ").contains(&trial.why));
    let whole: Vec<_> = whole.collect();
    // The trial names no campaign. Where the rows of two of them end in its words, a true failure of one counts.
    let late =
        |why: &str| why.starts_with("kit exercise failed: the verifier ran past its limit of ");
    // A shorter reason stands in the trial whole.
    match whole.is_empty() || trial.why.chars().count() < 400 {
        true => late(&trial.why),
        false => whole.into_iter().all(late),
    }
}

pub fn names(hosts: &BTreeSet<String>) -> String {
    hosts
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Moves each release on whose stage has passed, takes back each that failed at a host, and signs a head anew once
/// it is an hour old. The publisher's timer calls it. The second value holds each channel that did not go.
pub fn advance(
    channels: &[Channel],
    key: &Path,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let turn = turn(key)?;
    let all = look_at_all(channels, scratch);
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for (channel, seen) in channels.iter().zip(&all) {
        let Ok(seen) = seen else { continue };
        said.extend(seen.unread());
        faults.extend(keep(channel, seen));
    }
    // A call that ended between two channels, or that one of them did not answer, left the release in force there.
    let (open, unread) = back::half(channels, &all, Some(key), scratch);
    faults.extend(unread);
    for half in &open {
        let (channel, kit) = (&channels[half.at], &half.kit);
        let source = &channel.source;
        if half.bars.is_some() {
            said.push(format!("{source}: {}", half.line()));
            continue;
        }
        let ended = stop_one(
            channel,
            (key, None),
            kit,
            Some(&half.meant),
            &half.why,
            scratch,
        );
        match ended {
            Ok(None) => {}
            Ok(Some((word, _))) => said.push(format!(
                "{source}: {kit} {word}. It ended first in {}",
                half.stopped
            )),
            Err(why) => faults.push(format!("{source}: {kit}: {why}")),
        }
    }
    for (at, channel) in channels.iter().enumerate() {
        let judged = |kit: &str, staged: &Staged| judge(&all, at, kit, staged);
        let seen = all[at].as_ref().ok();
        let rest = seen.and_then(default_rest);
        if let Err(why) = step(
            channel,
            key,
            judged,
            (seen, rest),
            &mut said,
            &mut faults,
            scratch,
        ) {
            faults.push(format!("{}: {why}", channel.source));
        }
    }
    // No other call waits for what this reads.
    drop(turn);
    for (channel, seen) in channels.iter().zip(&all) {
        let stays = seen
            .iter()
            .flat_map(|seen| back::stays(channel, seen, scratch));
        let stays = back::sentences(&stays.collect::<Vec<_>>());
        said.extend(
            stays
                .iter()
                .map(|line| format!("{}: {line}", channel.source)),
        );
    }
    said.extend(direct::pairs(&heads(channels, &all), scratch));
    said.extend(direct::met(channels, &all, Some(key), scratch));
    Ok((said, faults))
}

/// The head of each of CHANNELS that reads in ALL.
fn heads<'a>(channels: &'a [Channel], all: &'a [Res<Seen>]) -> Vec<(&'a Channel, &'a Head)> {
    let read = channels.iter().zip(all);
    let read =
        read.filter_map(|(channel, seen)| Some((channel, seen.as_ref().ok()?.head.as_ref()?)));
    read.collect()
}

// A kit that cannot go on holds no other kit and no head.
fn step(
    channel: &Channel,
    key: &Path,
    judged: impl Fn(&str, &Staged) -> Stage,
    (seen, rest): (Option<&Seen>, Option<u64>),
    said: &mut Vec<String>,
    faults: &mut Vec<String>,
    scratch: &Path,
) -> Res<()> {
    let (head, over) = current(channel, key, scratch)?;
    let mut head = head.ok_or("it has no head yet, and `sign` makes it")?;
    let own = saved(channel, key)?;
    if own.is_none_or(|own| own.serial < head.serial) {
        faults.extend(
            direct::learn(channel, key, &head, scratch)
                .err()
                .map(|why| format!("{}: {why}", channel.source)),
        );
    }
    let frozen = head.frozen.clone();
    let mut changed = false;
    let mut rows = None;
    let (mut ended, mut freed) = (BTreeSet::new(), BTreeMap::new());
    let mut moves = Vec::new();
    let mut waiting = BTreeMap::new();
    for (kit, row) in &mut head.kits {
        // A harm of the release that stands holds no cure that has passed here. That one ends the harm, so no hand has to end this freeze.
        let holds = |frozen: &&Frozen| frozen.covers(kit) && !frozen.by_harm(kit);
        let waited = row.sealed().is_some();
        let mut after = row.clone();
        let (mut other, mut lines) =
            direct::pass((channel, Some(key)), kit, &mut after, seen, scratch);
        if let Some(sealed) =
            (after.sealed().or_else(|| after.active())).filter(|_| direct_fence_opened(row, &after))
        {
            // Do not let a missing receipt for a direct release stall another kit.
            let hold = rows.get_or_insert_with(|| crate::owner_rows::Hold::of(channel));
            if let Err(why) = hold
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|hold| hold.require(kit, &sealed.release.digest))
            {
                lines = vec![format!("{kit}: a direct fence stays: {why}")];
                other = false;
            }
        }
        if other {
            *row = after;
        }
        if waited && row.sealed().is_none() {
            ended.insert(kit.clone());
        }
        said.extend(lines);
        changed |= other;
        for staged in row.earlier.iter_mut().chain(&mut row.staged) {
            changed |= staged.rest.is_none() && rest.is_some();
            staged.rest = staged.rest.or(rest);
        }
        // The hosts judge each release by itself, so the end of one says nothing on the others.
        for staged in row.trials().cloned().collect::<Vec<_>>() {
            let release = staged.release.generation;
            let name = format!("{kit} release {release}");
            let mut new = row.clone();
            let judged = judged(kit, &staged);
            let goes = match &judged {
                Stage::Passed(_) => Some(true),
                Stage::Lapsed { .. } => Some(false),
                _ => None,
            };
            // A held promotion does not stop other trials, rollbacks, or head renewal.
            // Before go_on: its last stage writes latest.json before signing the head.
            if goes.is_some() && !frozen.as_ref().is_some_and(|frozen| holds(&frozen)) {
                let hold = rows.get_or_insert_with(|| crate::owner_rows::Hold::of(channel));
                if let Err(why) = hold
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|hold| hold.require(kit, &staged.release.digest))
                {
                    said.push(format!("{name} waits: {why}"));
                    continue;
                }
            }
            let moved = match judged {
                Stage::Waits(waits) => {
                    let mine: BTreeSet<_> = waits.iter().filter_map(Wait::host).collect();
                    for host in mine {
                        *waiting.entry(host.to_owned()).or_insert(0) += 1;
                    }
                    let hosts = names(&staged.hosts);
                    let waits = waits::said(&waits).join("; ");
                    // A host of this trial that does not have it yet takes nothing under the freeze.
                    let frozen = frozen.as_ref().filter(|frozen| frozen.by_harm(kit));
                    let frozen = frozen.map(|frozen| format!(". The kit is {}", frozen.over(kit)));
                    let frozen = frozen.unwrap_or_default();
                    said.push(format!("{name} waits at {hosts}: {waits}{frozen}"));
                    continue;
                }
                Stage::Failed(why) => stop_row(channel, key, kit, &mut new, release, &why, scratch)
                    .map(|()| {
                        ended.insert(kit.clone());
                        format!("is stopped: {why}")
                    }),
                Stage::Lapsed { next, why } => {
                    if let Some(frozen) = frozen.as_ref().filter(holds) {
                        said.push(format!("{name} waits: it is {}", frozen.over(kit)));
                        continue;
                    }
                    let trials = new.earlier.iter_mut().chain(&mut new.staged);
                    for staged in trials.filter(|staged| staged.release.generation == release) {
                        staged.hosts.insert(next.clone());
                        staged.since = rfc3339(SystemTime::now());
                    }
                    Ok(format!(
                        "goes on to {next} alone, without {}",
                        why.join("; ")
                    ))
                }
                Stage::Passed(behind) => match frozen.as_ref().filter(holds) {
                    Some(frozen) => {
                        said.push(format!("{name} waits: it is {}", frozen.over(kit)));
                        continue;
                    }
                    None => {
                        let behind = behind.iter();
                        said.extend(behind.map(|why| format!("{name} goes on without {why}")));
                        let harm = frozen.as_ref();
                        let harm = harm.and_then(|own| own.stop_of(kit, row.stands_at()));
                        go_on(channel, key, kit, &mut new, (release, harm), scratch)
                    }
                },
            };
            match moved {
                Ok(word) => {
                    said.push(format!("{name} {word}"));
                    freed.extend(goes.map(|passed| (kit.clone(), passed)));
                    if new.stands_at() != row.stands_at() {
                        moves.retain(|(of, _): &(String, Named)| of != kit);
                        moves.extend(new.stands.clone().map(|named| (kit.clone(), named)));
                    }
                    *row = new;
                    changed = true;
                }
                Err(why) => faults.push(format!("{name}: {why}")),
            }
        }
    }
    said.extend((freed.iter()).filter_map(|(kit, passed)| head.free(kit, *passed)));
    said.extend(ended.iter().filter_map(|kit| head.hold_again(kit)));
    let source = &channel.source;
    let room = crowded(&head, &waiting);
    said.extend(room.map(|line| format!("{source}: {line}")));
    head.settle();
    let next = head.frozen.as_ref().map(Frozen::keepers);
    said.extend(next.map(|line| format!("{source}: {line}")));
    let old = parse_rfc3339(&head.at).and_then(|at| at.elapsed().ok());
    if changed || !shows(channel, &head, scratch) || old.is_none_or(|old| old >= RENEW) {
        sign_behind(channel, key, &mut head, over, &moves, scratch)?;
        said.push(format!("{source}: head {} is signed", head.serial));
    }
    Ok(())
}

// Behind its last stage a release stands for every host. An earlier build of the store reads `latest.json` alone,
// so it meets no release on trial. `sign_behind` moves that one.
fn go_on(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    (release, harm): (u64, Option<Back>),
    scratch: &Path,
) -> Res<String> {
    let mut trials = row.earlier.iter_mut().chain(&mut row.staged);
    let mine = trials.find(|staged| staged.release.generation == release);
    if let Some(staged) = mine.filter(|staged| !staged.then.is_empty()) {
        let next = staged.then.remove(0);
        let word = format!("goes on to {}", names(&next));
        staged.hosts.extend(next);
        staged.since = rfc3339(SystemTime::now());
        return Ok(word);
    }
    let Some(staged) = row.end(release) else {
        return Ok("is on no trial".into());
    };
    channel.numbered(kit, &staged.release, scratch)?;
    stand(channel, key, kit, row, (staged.release, harm), scratch)?;
    Ok("stands".into())
}

/// Lets NAMED stand in ROW and notes what stood ahead of it. A later release goes its own way.
pub fn stand(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    (named, harm): (Named, Option<Back>),
    scratch: &Path,
) -> Res<()> {
    let release = named.generation;
    let mut ended = back::stops_of(channel, kit, row, scratch)?;
    ended.retain(|stop| stop.of < release);
    ended.extend(harm);
    // What is later than this one goes its own way, on trial or stopped.
    row.earlier
        .retain(|later| later.release.generation > release);
    row.staged = (row.staged.take()).filter(|later| later.release.generation > release);
    row.stops.retain(|stop| stop.of > release);
    row.back = row.back.take().filter(|back| back.of > release);
    row.back = row.back.take().or_else(|| row.stops.pop());
    if let Some(back) = &mut row.back {
        let (of, at) = (back.of, rfc3339(SystemTime::now()));
        back.generation = again(channel, key, kit, &named, of, at, scratch)?;
    }
    back::note(channel, key, kit, (release, row), &ended, scratch)?;
    row.stands = Some(named);
    Ok(())
}

// AHEAD, which stood ahead of OF, takes its place. `sign_behind` moves `latest.json`.
fn stop_stands(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    (of, ahead): (u64, Named),
    (why, at): (&str, Option<SystemTime>),
    scratch: &Path,
) -> Res<()> {
    row.stands = Some(ahead);
    let (all, why) = (BTreeSet::from([ALL.to_owned()]), format!("{STOOD}{why}"));
    halt(channel, key, kit, row, (of, &all), (&why, at), scratch)
}

/// Freezes KITS in each channel, or every kit where none is named, or lifts the freeze where WHY is None. One channel
/// that does not answer holds up no other. Its head stands beside the key, and the next `advance` lays it there. PASSED is for a lift behind a
/// freeze that went over the head by another key.
pub fn freeze(
    channels: &[Channel],
    (key, past): (&Path, Option<&str>),
    act: Freeze,
    kits: &[&str],
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let lifts = !matches!(act, Freeze::Begins(_));
    let _turn = turn(key)?;
    let mut lines = Vec::new();
    for channel in channels.iter().filter(|_| lifts) {
        // A channel that does not answer says so below.
        let head = freezes(channel, (key, past), scratch).ok();
        let head = head.and_then(|(head, _)| head);
        let head = head.filter(|head| head.frozen.as_ref().is_some_and(Frozen::is_over));
        lines.extend(head.map(|head| Head::state(Some(&head), &channel.source)));
    }
    if !lines.is_empty() {
        looked::takes(passed, LIFT, &lines)?;
    }
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    let mut idle: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut heard = 0;
    for channel in channels {
        let source = &channel.source;
        match freeze_one(channel, (key, past), act, kits, passed, scratch) {
            Ok(Word { done, idle: own }) => {
                heard += 1;
                said.extend(done.map(|word| format!("{source}: {word}")));
                for (kit, why) in own {
                    idle.entry(kit)
                        .or_default()
                        .push(format!("{source}: {why}"));
                }
            }
            Err(why) => faults.push(format!("{source}: {why}")),
        }
    }
    // Most kits are in one channel alone, and that is no fault of the others.
    for why in idle.into_values() {
        match why.len() == heard {
            true => faults.extend(why),
            false => said.extend(why),
        }
    }
    Ok((said, faults))
}

/// What a call does to the freeze.
#[derive(Clone, Copy)]
pub enum Freeze<'a> {
    /// For this reason.
    Begins(&'a str),
    /// The kit goes on, and what is known of a harm stays.
    Ends,
    /// The release that a `stop` took for harmful is right, for this reason.
    Right(&'a str),
}

/// What a call did to the freeze of one channel, and why it did nothing for some kits there.
struct Word {
    done: Option<String>,
    idle: Vec<(String, String)>,
}

/// The head that a freeze or a lift changes, and how its write replaces what the channel shows. If `shown` fails and `saved` supplies a head,
/// the second value is the read error, and the caller returns it only after saving the updated head with `head.serial` incremented.
fn freezes(
    channel: &Channel,
    (key, past): (&Path, Option<&str>),
    scratch: &Path,
) -> Res<(Option<Head>, Res<When>)> {
    match shown(channel, scratch) {
        Ok(_) => {
            let (head, over) = current_past(channel, key, past, scratch)?;
            Ok((head, Ok(over)))
        }
        Err(why) => match saved(channel, key).and_then(known)? {
            None => Err(why),
            head => Ok((head, Err(why))),
        },
    }
}

fn freeze_one(
    channel: &Channel,
    (key, past): (&Path, Option<&str>),
    act: Freeze,
    kits: &[&str],
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<Word> {
    let (head, over) = freezes(channel, (key, past), scratch)?;
    let other = strange(channel, key, scratch).filter(|_| over.is_ok());
    let mut head = head.ok_or("it has no head yet, and `sign` makes it")?;
    let free = |kit: &str| {
        let frozen = head.frozen.as_ref();
        let held = |frozen: &Frozen| frozen.covers(kit) || frozen.harms().any(|harm| harm.0 == kit);
        !matches!(act, Freeze::Begins(_)) && !frozen.is_none_or(held)
    };
    let harmful = |kit: &str| {
        let mut harms = head.frozen.iter().flat_map(Frozen::harms);
        harms.any(|harm| harm.0 == kit)
    };
    let right = matches!(act, Freeze::Right(_));
    // The publisher's own copy can be ahead of the channel, and this call lays it then.
    let ahead = !shows(channel, &head, scratch);
    let (mut own, mut idle) = (Vec::new(), Vec::new());
    for kit in kits {
        let why = match head.kits.contains_key(*kit) {
            false => format!("its head names no kit {kit}"),
            true if right && !harmful(kit) => {
                format!("no release of {kit} that stands there is on record as harmful")
            }
            true if !ahead && free(kit) => format!("{kit} is not frozen by itself"),
            true => {
                own.push(*kit);
                continue;
            }
        };
        idle.push(((*kit).to_owned(), why));
    }
    if own.is_empty() && !kits.is_empty() {
        return Ok(Word { done: None, idle });
    }
    let kits = &own[..];
    let done = |word: String, idle| {
        Ok(Word {
            done: Some(word),
            idle,
        })
    };
    let state = Head::state(Some(&head), &channel.source);
    let word = match act {
        Freeze::Ends | Freeze::Right(_) => match head.frozen.take() {
            None if !ahead => return done("no freeze stands".into(), idle),
            None => "lifted".into(),
            Some(frozen) => {
                if frozen.is_over() {
                    let passed = passed.ok_or("this lift takes the check by two roles")?;
                    // The first read of this channel can have failed, and then nothing compared it yet.
                    passed.covers(LIFT, &state)?;
                    passed.lay(channel, key, scratch)?;
                }
                head.frozen = frozen.less(kits)?;
                if frozen.kits.contains(ALL) {
                    // The last cure can have ended under this freeze, and nothing else froze the kit then.
                    let kits: Vec<_> = frozen.harms().map(|harm| harm.0.to_owned()).collect();
                    kits.iter().for_each(|kit| drop(head.hold_again(kit)));
                }
                let mut left = head.frozen.take();
                let mut taken = String::new();
                if let Freeze::Right(why) = act {
                    let named = |harm: &(&str, u64)| kits.contains(&harm.0);
                    let harms: Vec<_> = frozen.harms().filter(named).collect();
                    left = left.and_then(|left| left.forgets(&harms));
                    let all = harms.iter().map(|(kit, n)| {
                        format!(". {kit} release {n} is right: {why}. Each host takes it again")
                    });
                    taken = all.collect();
                }
                let stays = left.as_ref().map_or(String::new(), |left| {
                    let held = left.harms().any(|harm| left.covers(harm.0));
                    let ends = match (held, left.harms().next()) {
                        (true, _) => {
                            ". `way-back` and the same `stop` lead each host back, and `lift` with the name of the kit frees it for a cure"
                        }
                        (false, Some(_)) => ". Where that cure is stopped, the kit is frozen again",
                        (false, None) => "",
                    };
                    let start = match left.kits.iter().all(|kit| is_mark(kit)) {
                        true => "the channel is",
                        false => "the kit stays",
                    };
                    format!("{start} {}{ends}", left.sentence())
                });
                let same = left.as_ref().is_some_and(|left| left.kits == frozen.kits);
                head.frozen = left;
                // A call that failed can have left this in the publisher's own copy alone.
                match same {
                    true if !ahead => return done(stays, idle),
                    true => stays,
                    false => [format!("lifted, {}{taken}", frozen.sentence()), stays]
                        .join(". ")
                        .trim_end_matches(". ")
                        .to_owned(),
                }
            }
        },
        Freeze::Begins(why) => {
            let named = match kits {
                [] => BTreeSet::from([ALL.to_owned()]),
                kits => kits.iter().map(|kit| (*kit).to_owned()).collect(),
            };
            head.hold(named, other.as_deref(), why)
        }
    };
    let over = match over {
        Ok(over) => over,
        Err(why) => {
            head.serial += 1;
            let own = saved(channel, key).ok().flatten();
            save(channel, key, own.as_ref(), &head)?;
            return Err(why);
        }
    };
    sign(channel, key, &mut head, over, scratch)?;
    done(word, idle)
}

/// `forget` excludes `host` from the count in each channel holding its report. Setting `gone` marks the removal as permanent.
pub fn forget(
    channels: &[Channel],
    key: &Path,
    (host, gone): (&str, bool),
    why: &str,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    if why.trim().is_empty() {
        return Err("forget: it needs the reason".into());
    }
    let _turn = turn(key)?;
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        match channel.forget(key, (host, gone), why, scratch) {
            Ok(word) => said.extend(word.map(|word| format!("{}: {word}", channel.source))),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    if said.is_empty() && faults.is_empty() {
        return Err(format!("no host {host} has reported here"));
    }
    Ok((said, faults))
}

/// Takes the archive of RELEASE of KIT out of each channel that has that release. Where a head can have named it, PASSED has the results of the
/// two roles.
pub fn withdraw(
    channels: &[Channel],
    key: &Path,
    (kit, release): (&str, u64),
    why: &str,
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    if why.trim().is_empty() {
        return Err("withdraw: it needs the reason".into());
    }
    let _turn = turn(key)?;
    let (mut said, mut faults, mut all) = (Vec::new(), Vec::new(), Vec::new());
    for channel in channels {
        match channel.withdrawal(key, kit, release, why, scratch) {
            Ok(withdrawal) => all.extend(withdrawal.map(|withdrawal| (channel, withdrawal))),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    if all.is_empty() && faults.is_empty() {
        return Err(format!("{kit} has no release {release} here"));
    }
    let lines: Vec<_> = all.iter().filter_map(|(_, w)| w.line.clone()).collect();
    if !lines.is_empty() {
        let what = format!(
            "withdraw {} release {release}\nfor: {}\n",
            plain(kit),
            plain(why)
        );
        looked::takes(passed, &what, &lines)?;
    }
    for (channel, withdrawal) in all {
        match channel.withdraw(key, kit, withdrawal, passed, scratch) {
            Ok(word) => said.push(format!("{}: {word}", channel.source)),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    Ok((said, faults))
}

/// Takes RELEASE of KIT back, which is on trial or stands, by the publisher's own word. He may leave its number out where it is the only one on
/// trial. Each channel counts by itself, and `Meant` says which release of each one the number is. The hosts then go back at their next
/// passes, and `Halted::stay` names those of which it is known that they can stay.
pub fn stop(
    channels: &[Channel],
    (key, past): (&Path, Option<&str>),
    (kit, release): (&str, Option<u64>),
    why: &str,
    scratch: &Path,
) -> Res<Halted> {
    let _turn = turn(key)?;
    // The publisher's own copy speaks for a channel that does not answer.
    let word = |channel| match current_past(channel, key, past, scratch) {
        Ok((head, _)) => Ok(head.unwrap_or_default()),
        Err(why) => saved(channel, key).ok().flatten().ok_or(why),
    };
    let heads: Vec<_> = release
        .iter()
        .flat_map(|_| channels.iter().map(word))
        .collect();
    let meant = release.map(|n| back::meant(channels, &heads, (kit, n), scratch));
    let meant = meant.transpose()?;
    let (mut said, mut faults, mut ended) = (Vec::new(), Vec::new(), Vec::new());
    for (at, channel) in channels.iter().enumerate() {
        let source = &channel.source;
        match stop_one(channel, (key, past), kit, meant.as_ref(), why, scratch) {
            Ok(None) => {}
            Ok(Some((word, of))) => {
                said.push(format!("{source}: {kit} {word}"));
                ended.extend(of.map(|(of, back)| (at, of, back)));
            }
            Err(why) => faults.push(format!("{source}: {kit}: {why}")),
        }
    }
    // What was shipped again behind the release that the number means goes on, and the caller hears its number.
    let rows = channels.iter().zip(&heads).filter_map(|(channel, head)| {
        let row = head.as_ref().ok()?.kits.get(kit)?;
        Some((channel, row))
    });
    let rows: Vec<_> = rows.collect();
    let again = rows.iter().filter_map(|(channel, row)| {
        let line = meant.as_ref()?.again(channel, kit, row, scratch)?;
        Some(format!("{}: {kit} {line}", channel.source))
    });
    let again: Vec<_> = again.collect();
    if let (Some(n), true) = (release, said.is_empty() && faults.is_empty()) {
        // An earlier call did all of it, or `advance` did.
        said.extend(rows.iter().filter_map(|(channel, row)| {
            let stop = back::past(channel, kit, row, scratch).remove(&n)?;
            let source = &channel.source;
            Some(format!(
                "{source}: {kit} release {n} is stopped already, so nothing is left to end. {}",
                stop.sentence()
            ))
        }));
    }
    if said.is_empty() && faults.is_empty() {
        let Some(n) = release else {
            let heads: Vec<_> = channels.iter().map(word).collect();
            let rows = heads.iter().flatten().filter_map(|head| head.kits.get(kit));
            let waits: BTreeSet<_> = rows
                .filter_map(|row| Some(row.sealed()?.release.generation))
                .collect();
            let waits = waits.iter().map(|n| {
                format!(
                    ". Release {n} waits for its `activate`, and a `stop` with its number ends it"
                )
            });
            return Err(format!(
                "no release of {kit} is on trial. One that stands is stopped by its number{}",
                waits.collect::<String>()
            ));
        };
        let stops = rows.iter().filter_map(|(_, row)| row.sentence(n));
        let stops: BTreeSet<_> = stops.collect();
        let stops: String = stops.iter().map(|stop| format!(". {stop}")).collect();
        return Err(format!(
            "no release {n} of {kit} is on trial, and none stands under this number, so nothing is ended{stops}"
        ));
    }
    said.extend(again);
    Ok(Halted {
        said,
        faults,
        ended,
    })
}

/// What a `stop` did. It is in force by then, and no other call waits for what comes behind it.
pub struct Halted {
    pub said: Vec<String>,
    pub faults: Vec<String>,
    /// The channel, the release that it ended there, and the one that the hosts are led to.
    ended: Vec<(usize, u64, Option<Named>)>,
}

impl Halted {
    /// The campaigns of KIT of which it is known that they can stay. This reads the report of each host.
    pub fn stay(&self, channels: &[Channel], kit: &str, scratch: &Path) -> Vec<String> {
        let mut said = Vec::new();
        for (at, of, back) in &self.ended {
            let channel = &channels[*at];
            let stay = back::will_stay(channel, (kit, *of), back.as_ref(), scratch);
            said.extend(
                stay.iter()
                    .map(|line| format!("{}: {line}", channel.source)),
            );
        }
        let read = |channel| Some((channel, read(channel, scratch).ok()??.0));
        let heads: Vec<_> = channels.iter().filter_map(read).collect();
        let heads: Vec<_> = heads
            .iter()
            .map(|(channel, head)| (*channel, head))
            .collect();
        said.extend(direct::pairs(&heads, scratch));
        said
    }
}

/// What a stop ended in one channel, in words, and its number with the release that the hosts are led to.
type Ended = (String, Option<(u64, Option<Named>)>);

fn stop_one(
    channel: &Channel,
    (key, past): (&Path, Option<&str>),
    kit: &str,
    meant: Option<&Meant>,
    why: &str,
    scratch: &Path,
) -> Res<Option<Ended>> {
    let (head, over) = current_past(channel, key, past, scratch)?;
    let mut head = head.unwrap_or_default();
    if !head.kits.contains_key(kit) {
        return Ok(None);
    }
    // The stop goes out now, and nothing else of this head does ahead of the check by two roles.
    let held =
        strange(channel, key, scratch).map(|other| head.hold(BTreeSet::new(), Some(&other), why));
    let held = held.map_or(String::new(), |held| format!(". The channel is {held}"));
    let before = head.clone();
    let row = head.kits.entry(kit.to_owned()).or_default();
    let of = match meant {
        None => row.only()?.map(|staged| staged.release.generation),
        Some(meant) => meant.of(channel, kit, row, scratch)?,
    };
    let Some(of) = of else {
        // A call that ended ahead of its write left the stop in the publisher's own copy.
        let last = row.back.as_ref().map(|back| back.of);
        if let Some(of) = last.filter(|_| !shows(channel, &head, scratch)) {
            sign(channel, key, &mut head, over, scratch)?;
            return Ok(Some((format!("release {of} is stopped{held}"), None)));
        }
        let row = &head.kits[kit];
        let left = meant.and_then(|meant| meant.left(channel, kit, row, scratch));
        return left.map_or(Ok(None), Err);
    };
    // A stop that ended the same shipment in another channel keeps its time, so what was shipped behind it stays another shipment everywhere.
    let at = meant.and_then(|meant| meant.first(channel, kit, of, scratch));
    let stood = row.stands.clone().filter(|stands| stands.generation == of);
    let way = stood.map(|stands| back::ahead_of(channel, kit, (row, &stands), scratch));
    let way = way.transpose()?;
    let installs = (row.sealed()).is_some_and(|sealed| sealed.release.generation == of);
    let mut moves = Vec::new();
    let mut word = format!("release {of} is stopped");
    if installs {
        row.direct = row.direct.take().and_then(Direct::settled);
        halt(
            channel,
            key,
            kit,
            row,
            (of, &BTreeSet::new()),
            (why, at),
            scratch,
        )?;
        word += &format!(
            " ahead of its `activate`. Each host removes its copy, and nothing that runs changes here{THERE}"
        );
        if row.direct.is_none() {
            word += ". No direct release of this kit was active yet, so it goes by its stages again until the next `ship --direct`";
        }
    }
    if let Some(Way {
        mut to,
        manifest,
        mut said,
        ..
    }) = way
    {
        // Where the release ahead may not stand again, the stop freezes the kit, as it does without a way back.
        if let Some(Err(why)) = (to.as_ref()).map(|to| crate::door::known(channel, kit, &to.digest))
        {
            said.push(why);
            to = None;
        }
        if let Some(ahead) = &to {
            match direct::ends((channel, Some(key)), kit, (row, of), ahead, scratch) {
                Ok(why) => said.extend(why),
                Err(why) => {
                    said.push(why);
                    to = None;
                }
            }
        }
        let said: String = said.iter().map(|why| format!(". {why}")).collect();
        let Some(to) = to else {
            // One with the same tree on trial is no cure, and it would end this freeze.
            let tree = row.stands.as_ref().map(|stands| stands.digest.clone());
            let twins = row.trials().map(|staged| &staged.release);
            let twins = twins.filter(|named| Some(&named.digest) == tree.as_ref());
            let twins: Vec<_> = twins.map(|named| named.generation).collect();
            for n in &twins {
                stop_row(channel, key, kit, row, *n, why, scratch)?;
            }
            let said: String = twins
                .iter()
                .map(|n| {
                    format!(". Release {n}, which was on trial with the same tree, is stopped too")
                })
                .chain([said])
                .collect();
            // No new host takes it from here on. The release itself can still be right, and `lift` with --right takes this back.
            let trials: Vec<_> = (row.trials())
                .map(|staged| staged.release.generation.to_string())
                .collect();
            let waits = row.sealed().map(|sealed| sealed.release.generation);
            let frozen = head.hold_harm(kit, of, why);
            let next = head.frozen.as_ref().map(Frozen::keepers);
            let one = match kit {
                SELF => "",
                _ => "at one campaign by `go-back` at that host, and everywhere ",
            };
            let trials = trials.join(" and release ");
            let alone = head
                .freeze_of(kit)
                .is_some_and(|frozen| frozen.by_harm(kit));
            let trials = match (waits, trials.is_empty(), alone) {
                (Some(waits), ..) => format!(
                    ". The freeze holds up release {waits}, which waits for its `activate`. Where that is the cure, `lift` with the name {kit} lets it go on"
                ),
                (_, true, _) => trials,
                (.., true) => format!(
                    ". Release {trials} is on trial and goes on by itself once it has passed there. A host of that trial that does not have it \
                     yet takes it behind a `lift` with the name {kit}"
                ),
                (.., false) => format!(
                    ". The freeze holds up release {trials}, which is on trial. Where that is the cure, `lift` with the name {kit} lets it go on"
                ),
            };
            sign(channel, key, &mut head, over, scratch)?;
            return Err(format!(
                "release {of} goes on at each host that has it, and no new host takes it, since the kit is {}{said}. Its harm ends {one}by a cure, \
                 which `ship` takes behind a `lift` with the name of the kit{trials}. Whoever called this finishes it within the day. {}",
                frozen,
                next.unwrap_or_default()
            ));
        };
        // The release behind it goes on as what it was, with its own manifest.
        if let Some(direct) = &mut row.direct {
            let ended = direct.active.take();
            direct.active = manifest.map(|manifest| Sealed {
                release: to.clone(),
                manifest,
            });
            // The first direct release is the one whose manifest has words on the release ahead of it.
            direct.by = ended.filter(|_| direct.active.is_none());
            direct.since = rfc3339(SystemTime::now());
            // The fences are those of the last `ship --direct`. Where that release still waits, they stay.
            if direct.installs.is_none() {
                direct.fenced.clear();
            }
        }
        moves.push((kit.to_owned(), to.clone()));
        stop_stands(channel, key, kit, row, (of, to), (why, at), scratch)?;
        word += &format!(
            ", which stood. Release {}, which stood ahead of it, is in force again, and each host goes back at its next pass unless something \
             holds it there. `advance` names each host that stays{THERE}",
            row.stands_at()
        );
        word += &said;
    } else if !installs {
        stop_row(channel, key, kit, row, of, why, scratch)?;
    }
    let left: Vec<_> = (row.trials())
        .map(|staged| staged.release.generation.to_string())
        .collect();
    if !left.is_empty() {
        word += &format!(
            ". Still on trial, until it stands or a `stop` with its number: release {}",
            left.join(", release ")
        );
    }
    if row.stands.is_none() {
        word += ". No release of this kit has stood yet, so a host goes back to the one that it ran ahead of this one. \
                 Where it ran none, it keeps these files until the next release";
    }
    let stands = row.stands.clone();
    head.settle();
    head.hold_again(kit);
    let frozen = head.freeze_of(kit).filter(|_| held.is_empty());
    let frozen = frozen.map(|frozen| {
        format!(
            ". The kit is {}, so a later release waits for a `lift`",
            frozen.sentence()
        )
    });
    word += &frozen.unwrap_or(held);
    if let (false, Err(no)) = (moves.is_empty(), weighed(channel, key, &head, scratch)) {
        if !crate::door::waits(&no) {
            return Err(no);
        }
        // The way back cannot be signed, and nothing has moved. So the harmful release reaches no new host.
        let mut head = before;
        let frozen = head.hold_harm(kit, of, why);
        sign(channel, key, &mut head, over, scratch)?;
        return Err(format!(
            "release {of} goes on at each host that has it, and no new host takes it, since the kit is {frozen}. {no}"
        ));
    }
    sign_behind(channel, key, &mut head, over, &moves, scratch)?;
    Ok(Some((word, Some((of, stands)))))
}

/// What a stop of a release that was no trial does in a channel that the call does not name.
const THERE: &str = ". An `advance` over another channel with this tree ends it there too";
/// The most stops that a row keeps. An earlier one goes by the range of the last.
const STOPS: usize = 8;

// A host of an earlier build counts by the numbers of the channel alone, so what stood gets a number above each one that
// was given. The hosts that took none of the stopped release stay where they are.
fn stop_row(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    of: u64,
    why: &str,
    scratch: &Path,
) -> Res<()> {
    let Some(staged) = row.end(of) else {
        return Ok(());
    };
    // The words of another channel can be the reason of a trial here.
    let why = why.trim_start_matches(STOOD);
    halt(
        channel,
        key,
        kit,
        row,
        (of, &staged.hosts),
        (why, None),
        scratch,
    )
}

// Notes the stop of OF, which HOSTS had, and signs what stands again behind it.
fn halt(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    (of, hosts): (u64, &BTreeSet<String>),
    (why, at): (&str, Option<SystemTime>),
    scratch: &Path,
) -> Res<()> {
    let now = SystemTime::now();
    let at = rfc3339(at.unwrap_or(now));
    let generation = match &row.stands {
        Some(stands) => match again(channel, key, kit, stands, of, rfc3339(now), scratch) {
            // The stop counts without a new number for what stands.
            Err(why) if crate::door::waits(&why) => of,
            done => done?,
        },
        None => of,
    };
    // An earlier release that ran at one of these hosts can be the cause.
    let beside = |other: &&Staged| {
        let all = other.hosts.contains(ALL) || hosts.contains(ALL);
        other.release.generation < of && (all || !other.hosts.is_disjoint(hosts))
    };
    let beside = row.trials().rev().find(beside);
    let beside = beside.map(|other| other.release.generation);
    let last = row.back.replace(Back {
        generation,
        of,
        at,
        why: clip(why, REASON),
        beside,
    });
    row.stops.extend(last);
    if row.stops.len() > STOPS {
        let first = (0..row.stops.len()).min_by_key(|at| row.stops[*at].of);
        first.map(|at| row.stops.remove(at));
    }
    Ok(())
}

/// Signs the release STANDS again under the next free number behind the stopped release OF.
fn again(
    channel: &Channel,
    key: &Path,
    kit: &str,
    stands: &Named,
    of: u64,
    at: String,
    scratch: &Path,
) -> Res<u64> {
    let mut parcel = channel.numbered(kit, stands, scratch)?;
    parcel.release.generation = of + 1;
    parcel.release.ready_at = at;
    parcel.from = format!("release {} again, behind release {of}", stands.generation);
    parcel.urgent = None;
    channel.number(key, &mut parcel, scratch)?;
    Ok(parcel.release.generation)
}

struct Judged<'a> {
    at: usize,
    kit: &'a str,
    staged: &'a Staged,
    word: &'static str,
    why: Vec<String>,
    waits: Vec<Wait>,
    late: bool,
}

impl Judged<'_> {
    fn kind(&self) -> Option<Kind> {
        self.waits.iter().map(|wait| wait.kind).max()
    }

    fn data(&self) -> Value {
        serde_json::json!({"kit": self.kit, "trial": self.staged, "verdict": self.word, "why": self.why,
            "kind": self.kind(), "late": self.late, "waits": self.waits})
    }
}

fn rows(all: &[Res<Seen>]) -> Vec<Judged<'_>> {
    let mut rows = Vec::new();
    for (at, seen) in all.iter().enumerate() {
        let Some(head) = seen.as_ref().ok().and_then(|seen| seen.head.as_ref()) else {
            continue;
        };
        let trials = head.kits.iter();
        let trials = trials.flat_map(|(kit, row)| row.trials().map(move |staged| (kit, staged)));
        for (kit, staged) in trials {
            let judged = judge(all, at, kit, staged);
            let stuck = stuck(staged, &judged);
            let late = stuck.is_some() && !staged.then.is_empty();
            let (word, why, mut waits) = match judged {
                Stage::Passed(behind) => ("passed", behind, Vec::new()),
                Stage::Failed(why) => ("failed", vec![why], Vec::new()),
                Stage::Lapsed { why, .. } => ("lapsed", why, Vec::new()),
                Stage::Waits(waits) => ("waits", waits::said(&waits), waits),
            };
            let frozen = head.freeze_of(kit).filter(|_| word != "failed");
            let frozen = frozen.map(|frozen| {
                let why = format!("it is {}", frozen.over(kit));
                Wait::of(Kind::Publisher, why).since(Some(&frozen.at))
            });
            // For a passed release, the freeze wait takes precedence over the stuck wait.
            let stuck = stuck.filter(|_| word == "passed");
            let stuck = stuck.map(|why| Wait::of(Kind::Publisher, why).since(Some(&staged.since)));
            waits.extend(frozen.or(stuck));
            rows.push(Judged {
                at,
                kit,
                staged,
                word,
                why,
                waits,
                late,
            });
        }
    }
    settle(&mut rows);
    rows
}

fn settle(rows: &mut [Judged]) {
    let mut known = BTreeMap::new();
    let key = |row: &Judged| (row.at, row.kit.to_owned(), row.staged.release.generation);
    loop {
        let open = |row: &Judged| !known.contains_key(&key(row));
        let ready = |row: &Judged| {
            let mut later = row.waits.iter().flat_map(|wait| &wait.later);
            later.all(|(at, n)| known.contains_key(&(*at, row.kit.to_owned(), *n)))
        };
        let next = rows.iter().rposition(|row| open(row) && ready(row));
        let Some(next) = next.or_else(|| rows.iter().rposition(open)) else {
            return;
        };
        let row = &mut rows[next];
        let kit = row.kit;
        for wait in &mut row.waits {
            let later = wait.later.iter().map(|(at, n)| (*at, kit.to_owned(), *n));
            let later = later.map(|key| known.get(&key).copied().unwrap_or(Kind::Unknown));
            wait.kind = later.max().filter(|kind| !kind.calm()).unwrap_or(wait.kind);
        }
        let failed = row.word == "failed" && overdue(row.staged);
        let kind = row.kind().unwrap_or(match failed {
            true => Kind::Unknown,
            false => Kind::Time,
        });
        known.insert(key(row), kind);
    }
}

/// What `fleet` says of each channel, as data. The second value names each input that did not read.
pub fn data(channels: &[Channel], scratch: &Path) -> (Vec<Value>, Vec<String>) {
    let all = look_at_all(channels, scratch);
    let rows = rows(&all);
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for (at, (channel, seen)) in channels.iter().zip(&all).enumerate() {
        let source = &channel.source;
        let seen = match seen {
            Ok(seen) => seen,
            Err(why) => {
                faults.push(format!("{source}: {why}"));
                said.push(serde_json::json!({"source": source, "fault": why}));
                continue;
            }
        };
        let unread: Vec<_> = seen
            .reports
            .iter()
            .filter_map(|r| r.as_ref().err())
            .collect();
        faults.extend(unread.iter().map(|why| format!("{source}: {why}")));
        faults.extend(seen.head.as_ref().and_then(Head::unread));
        let trials = rows.iter().filter(|row| row.at == at).map(Judged::data);
        let here = seen.reports.iter().flatten();
        let here = here.filter(|report| !report["removed"].is_string());
        let head = seen.head.as_ref();
        // The publisher ends what holds a release that does harm too, and no campaign.
        let frozen = |kit: &str, n: u64| {
            head.is_some_and(|head| {
                let mut harms = head.frozen.iter().flat_map(Frozen::harms);
                head.freeze_of(kit).is_some() || harms.any(|harm| harm == (kit, n))
            })
        };
        let late = here.flat_map(|report| late::rows(report, frozen));
        said.push(serde_json::json!({
            "source": source,
            "head": seen.head,
            "trials": trials.collect::<Vec<_>>(),
            "late": late.collect::<Vec<_>>(),
            "stays": back::stays(channel, seen, scratch),
            "reports": seen.reports.iter().flatten().collect::<Vec<_>>(),
            "removed": seen.removed.values().collect::<Vec<_>>(),
            "unread": unread,
        }));
    }
    (said, faults)
}

/// What is in force in each channel and what each release on trial waits for, in sentences.
pub fn sentences(channels: &[Channel], scratch: &Path) -> Vec<String> {
    let all = look_at_all(channels, scratch);
    let settled = rows(&all);
    let (open, mut said) = back::half(channels, &all, None, scratch);
    said.extend(direct::pairs(&heads(channels, &all), scratch));
    said.extend(direct::met(channels, &all, None, scratch));
    for (at, (channel, seen)) in channels.iter().zip(&all).enumerate() {
        let source = &channel.source;
        let head = match seen.as_ref().map(|seen| &seen.head) {
            Err(why) => {
                said.push(format!("{source}: {why}"));
                continue;
            }
            Ok(None) => {
                said.push(format!(
                    "{source}: no head, so each release is every host's at once"
                ));
                continue;
            }
            Ok(Some(head)) => head,
        };
        let old = parse_rfc3339(&head.at).and_then(|at| at.elapsed().ok());
        let left = parse_rfc3339(&head.expires);
        let left = left.and_then(|end| end.duration_since(SystemTime::now()).ok());
        let hours = |time: Duration| time.as_secs() / 3600;
        let mut line = format!("{source}: head {} of {}", head.serial, head.at);
        line += &match left {
            None => format!(" ENDED at {}. No host takes a release", head.expires),
            Some(left) if left < SOON => {
                format!(
                    " ENDS IN {} HOURS. No host takes a release then",
                    hours(left)
                )
            }
            Some(_) => format!(" holds until {}", head.expires),
        };
        if let Some(old) = old.filter(|old| *old >= RENEW * 3) {
            line += &format!(". LATE: `advance` has not run for {} hours", hours(old));
        }
        said.push(line);
        if let Err(why) = known(Some(head.clone())) {
            said.push(format!("  {why}"));
        }
        if let Some(frozen) = &head.frozen {
            let start = frozen.sentence();
            let sentence = match start.strip_prefix("frozen") {
                Some(more) => format!("FROZEN{more}"),
                None => start,
            };
            said.push(format!("  {sentence}"));
            said.push(format!("  {}", frozen.keepers()));
        }
        let stays = seen
            .iter()
            .flat_map(|seen| back::stays(channel, seen, scratch));
        let stays = back::sentences(&stays.collect::<Vec<_>>());
        said.extend(stays.iter().map(|line| format!("  {line}")));
        let open = open.iter().filter(|half| half.at == at);
        said.extend(open.map(|half| format!("  {}", half.line())));
        for (kit, row) in &head.kits {
            let seen = seen.as_ref().ok();
            let (_, lines) = direct::pass((channel, None), kit, &mut row.clone(), seen, scratch);
            said.extend(lines.iter().map(|line| format!("  {line}")));
            let stops = row.halts();
            said.extend(stops.map(|stop| {
                let said = stop.sentence().replacen("Release", "release", 1);
                format!("  {kit} {said}")
            }));
            for staged in row.trials() {
                let release = staged.release.generation;
                let then: Vec<_> = staged.then.iter().map(names).collect();
                let judged = judge(&all, at, kit, staged);
                let goes = matches!(judged, Stage::Passed(_) | Stage::Lapsed { .. });
                let frozen = head.freeze_of(kit);
                let frozen = frozen.filter(|frozen| goes && !frozen.by_harm(kit));
                let frozen = frozen
                    .map(|frozen| format!("it goes no further, since it is {}", frozen.over(kit)));
                let what = match &judged {
                    Stage::Passed(behind) => match behind.is_empty() {
                        true => "it has passed there and goes on".to_owned(),
                        false => format!("it goes on without {}", behind.join("; ")),
                    },
                    Stage::Failed(why) => format!("it failed at {why}"),
                    Stage::Lapsed { next, why } => {
                        format!("it goes on to {next} alone, without {}", why.join("; "))
                    }
                    Stage::Waits(waits) => {
                        format!("it waits for {}", waits::said(waits).join("; "))
                    }
                };
                let what = frozen.unwrap_or(what);
                said.push(format!(
                    "  {kit} release {release} is on trial at {} since {}, then at {}: {what}",
                    names(&staged.hosts),
                    staged.since,
                    if then.is_empty() {
                        "none".into()
                    } else {
                        then.join(" / ")
                    }
                ));
                let mut mine = settled.iter().filter(|row| row.at == at && row.kit == kit);
                let mine = mine.find(|row| row.staged.release.generation == release);
                if mine.and_then(Judged::kind) == Some(Kind::Unknown) {
                    said.push(format!(
                        "  {kit} release {release} waits for `unknown`, since no rule fits the reason. The keeper of the channel reads that and gives it to the \
                         one whom it names, or the second keeper does where that one is absent"
                    ));
                }
                if let Some(why) = stuck(staged, &judged).filter(|_| !then.is_empty()) {
                    said.push(format!(
                        "  FAULT of ours: {kit} release {release} has not gone on from {} since {}, so no host behind it \
                         has it: {why}",
                        names(&staged.hosts),
                        staged.since,
                    ));
                }
            }
        }
    }
    said
}
