//! Release policy for the credentialed publisher. Development builds never get a live key.
//!
//! `ROOT/runs/KIT/DIGEST.json` is the trusted runner's record of its play of that exact tree, and
//! `DIGEST.sig` beside it is the runner's ed25519 signature over the record's bytes. The runner's
//! public half and the sum of each policy are built into this program. A record is accepted only
//! with every row of the kit's policy green. Without a built-in public half every tree is refused.
//! The signer holds the publication lock from the last look through its public write.

use crate::channel::unhex;
use crate::deployment::bundle;
use crate::durable::sha256;
use crate::files::{self, At, Res};
use aws_lc_rs::signature::{UnparsedPublicKey, ED25519};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Number, Value};
use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const ROOT: &str = "/var/lib/kit-store/owner-rows";
pub const WAIT: &str = "owner's rows pending:";
const LIMIT: u64 = 4 * 1024 * 1024;
const PLACES: [&str; 3] = ["lead", "delivery", "seat"];
const CASES: [&str; 10] = [
    "-filter",
    "-cyber",
    "-two",
    "-fault",
    "-clean",
    "-then-fault",
    "-then-stop",
    "-sum",
    "-harm",
    "-no-name",
];

/// What this program believes of the trusted runner and of the policies.
struct Trust<'a> {
    /// The public half of the runner's ed25519 key, in hex.
    public: Option<&'a str>,
    /// The sums of the runner's script sets whose records count.
    scripts: &'a [&'a str],
    /// The lowest sequence that counts. A higher value retires every older record.
    least: u64,
    /// The SHA-256 of each kit's policy file.
    policies: &'a [(&'a str, &'a str)],
    /// Reviewed (policy SHA-256, script-set SHA-256, form, layout SHA-256).
    /// Never derive this table from a submitted record.
    plays: &'a [(&'a str, &'a str, &'a str, &'a str)],
}

const TRUST: Trust<'static> = Trust {
    public: None,
    scripts: &[],
    least: 1,
    policies: POLICIES,
    plays: &[],
};

const POLICIES: &[(&str, &str)] = &[
    (
        "block-storage",
        "e54a29ad7aa45b19e23a6666cc4ed8bfb87626ac585db804bdb1942e8a4ad2b1",
    ),
    (
        "eidnara",
        "c3edc04bec82eb70c84f83e315d4bb4c570017ae2b59fb25e04d61c564b93fb2",
    ),
    (
        "kestrike-direction",
        "488a1de77678fe6482896ef0773d0fe74e95e185839151dd2cac7f0fdfce246f",
    ),
    (
        "kestrike-general",
        "512ebc3ab1b1940c2313035601faa06ef6fd781c235becbc8d88c573ef4e50b6",
    ),
    (
        "kestrike-paxos",
        "d24168371db79d469f47835be6d2cfdcb6a9ebe358135d6418af55ad12bfaeda",
    ),
    (
        "kestrike-recovery",
        "3f40191cf03716477b65b595b5b1fc911014fbbb47fbfd229499ba6e667af7bf",
    ),
    (
        "object-storage",
        "ffd9b764beafc36f72b20dba567abe8ebebb94796295a91b462bec2d6ef8d804",
    ),
    (
        "prefix-cache",
        "a42e9da15a505e966e3690518135e6ba0145dddc30f7982802c32741cf90c61e",
    ),
    (
        "research-pxdelta1",
        "c9c5dfb2704e9990b24c5f55e43c95b34459f33f83e56a16028857ac781fa933",
    ),
    (
        "research-pxmemory1",
        "5c7f765b4adcd55a1725ac41323b8ba2fe73ddb828da11609b8d39c48fd8c4a5",
    ),
    (
        "research-rs-repair-second-round",
        "aeefe8d317a3130d1aa829b2d2584580d6e9ba18a6c78572318dda2ee575052f",
    ),
    (
        "tod",
        "541956a83beaa34778dc7e4a9e45d9ae08827ebe1d8bb597e75fb3e4e12ae1d2",
    ),
    (
        "upstream",
        "b302d3eafa09704d79c9792d67da66dc7e3c6152f0d36030d6f21516c9823103",
    ),
];

pub fn active() -> bool {
    option_env!("KIT_STORE_ENFORCE_OWNER_ROWS") == Some("1")
}

/// The archive is packed from a private copy of precisely the digest that was checked.
pub fn pinned(tree: &Path, digest: &str, scratch: &Path) -> Res<PathBuf> {
    match active() {
        true => copied(tree, digest, scratch),
        false => Ok(tree.to_owned()),
    }
}

/// A copy of TREE below SCRATCH that holds DIGEST, with the mode of each entry. A host lays a release with the modes of its archive.
pub fn copied(tree: &Path, digest: &str, scratch: &Path) -> Res<PathBuf> {
    let scratch = fs::canonicalize(scratch).at(scratch.display())?;
    let to = scratch.join("owner-rows-trees").join(digest);
    if !to.exists() {
        files::directory(files::directory_of(&to))?;
        crate::pass::copy(tree, &to)?;
        modes(tree, &to).at(tree.display())?;
    }
    match bundle::digest(&to).at(to.display())? == digest {
        true => Ok(to),
        false => Err(format!("{}: it changed during the copy", tree.display())),
    }
}

/// Gives each entry of the copy TO the mode that it has in FROM.
fn modes(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(to)? {
        let entry = entry?;
        let own = from.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            modes(&own, &entry.path())?;
        }
        fs::set_permissions(entry.path(), fs::metadata(&own)?.permissions())?;
    }
    Ok(())
}

#[cfg(not(test))]
fn root() -> PathBuf {
    ROOT.into()
}

/// A made place for the records of a test run, with the lock and no record.
#[cfg(test)]
fn root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("door-records-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let lock = root.join("lock");
    let _ = OpenOptions::new()
        .create(true)
        .append(true)
        .open(lock)
        .unwrap();
    root
}

/// Hold from the final proof read through the last public write. The trusted receipt
/// writer takes the exclusive lock only to install a new snapshot, never while testing.
pub struct Hold {
    _lock: Option<File>,
}

impl Hold {
    /// The hold for a pass over CHANNEL. Where that needs no proof, it asks for none.
    pub fn of(channel: &crate::channel::Channel) -> Res<Self> {
        match crate::door::guards(channel)? {
            true => Self::open(),
            false => Ok(Self { _lock: None }),
        }
    }

    pub fn open() -> Res<Self> {
        Self::acquire().map_err(|why| format!("{WAIT} {why}"))
    }

    fn acquire() -> Res<Self> {
        if !active() {
            return Ok(Self { _lock: None });
        }
        let path = root().join("lock");
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
            )
            .open(&path)
            .at(path.display())?;
        if !file.metadata().at(path.display())?.is_file() {
            return Err("owner's rows: lock is not a regular file".into());
        }
        file.try_lock_shared()
            .at("owner's rows: publication lock")?;
        Ok(Self { _lock: Some(file) })
    }

    pub fn require(&self, kit: &str, digest: &str) -> Res<()> {
        if self._lock.is_some() {
            check(&root(), &TRUST, kit, digest).map_err(|why| format!("{WAIT} {why}"))?;
        }
        Ok(())
    }
}

/// Exit status of the `owner-rows-check` command: 0 green, 1 red, 2 unplayed or unread.
pub fn command(kit: &str, digest: &str) -> std::process::ExitCode {
    match check(Path::new(ROOT), &TRUST, kit, digest) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            println!("{why}");
            let code = if why.starts_with("red: ") { 1 } else { 2 };
            std::process::ExitCode::from(code)
        }
    }
}

fn name(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 128
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes[1..].iter().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

fn digest_text(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A JSON reader that refuses a second copy of one field. The standard map reader
/// keeps the last one, which would let two readers take different policy bytes.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Whole;
        impl<'de> Visitor<'de> for Whole {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("one JSON value")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
                Ok(Number::from_f64(v).map_or(Value::Null, Value::Number))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_none<E: de::Error>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
                Unique::deserialize(d).map(|value| value.0)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut all = Vec::new();
                while let Some(value) = seq.next_element::<Unique>()? {
                    all.push(value.0);
                }
                Ok(Value::Array(all))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut all = Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if all.contains_key(&key) {
                        return Err(de::Error::custom("a field stands twice in one record"));
                    }
                    all.insert(key, map.next_value::<Unique>()?.0);
                }
                Ok(Value::Object(all))
            }
        }
        deserializer.deserialize_any(Whole).map(Unique)
    }
}

fn bytes(path: &Path) -> Res<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .at(path.display())?;
    let meta = file.metadata().at(path.display())?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > LIMIT {
        return Err(format!(
            "{}: no regular receipt or policy of one link within the limit",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .at(path.display())?;
    if bytes.len() as u64 > LIMIT {
        return Err(format!("{}: too large", path.display()));
    }
    Ok(bytes)
}

fn value(bytes: &[u8], path: &Path) -> Res<Value> {
    Ok(serde_json::from_slice::<Unique>(bytes)
        .map_err(|why| format!("{}: {why}", path.display()))?
        .0)
}

fn object(value: &Value) -> Option<&Map<String, Value>> {
    value.as_object()
}

fn fields(value: &Value, keys: &[&str]) -> bool {
    object(value).is_some_and(|object| {
        object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key))
    })
}

fn string<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key)?.as_str()
}

fn planned(plan: &Value, kit: &str, digest: &str) -> Res<Option<BTreeSet<(String, String)>>> {
    let plan = object(plan).ok_or("the policy is no record")?;
    if string(plan, "schema") != Some("1") && plan.get("schema").and_then(Value::as_u64) != Some(1)
        || string(plan, "kit") != Some(kit)
    {
        return Err("the policy does not name this kit and schema".into());
    }
    if plan.get("scope").and_then(Value::as_str) == Some("host-only-no-agent") {
        let reason = string(plan, "reason").unwrap_or_default();
        if !fields(
            &Value::Object(plan.clone()),
            &["schema", "kit", "scope", "digest", "reason"],
        ) || string(plan, "digest") != Some(digest)
            || reason.trim().is_empty()
        {
            return Err("no host-only policy for these exact bytes".into());
        }
        return Ok(None);
    }
    // A kit of the host kind holds no program that sends a request for an agent, and its
    // host starts sessions by the client with the tree laid on it: `upstream` is the first,
    // whose trial scripts start made campaigns. Its rows name the place `host` and are
    // played once per trial host with the release laid (`01a2a57d`, 2 January, 04:49).
    if plan.get("scope").and_then(Value::as_str) == Some("host") {
        let reason = string(plan, "reason").unwrap_or_default();
        if !fields(
            &Value::Object(plan.clone()),
            &[
                "schema",
                "kit",
                "scope",
                "hosts",
                "not_applicable",
                "reason",
            ],
        ) || reason.trim().is_empty()
        {
            return Err("no host-kind plan".into());
        }
        let hosts = object(plan.get("hosts").unwrap()).ok_or("no hosts")?;
        let absent = object(plan.get("not_applicable").unwrap()).ok_or("no absent rows")?;
        // Schema 2 has one signed execution host. Never count it as evidence
        // of a play on a second host, nor accept a plan with no trial host.
        if hosts.len() != 1 {
            return Err("a host plan needs separate evidence for each trial host".into());
        }
        let mut required = BTreeSet::new();
        let mut played = BTreeSet::new();
        for (host, rows) in hosts {
            if !name(host) {
                return Err("invalid host in the plan".into());
            }
            let rows = rows.as_array().ok_or("invalid rows for a host")?;
            if rows.is_empty() {
                return Err("no rows for a host".into());
            }
            let mut seen = BTreeSet::new();
            for row in rows {
                let case = row.as_str().ok_or("a row is no word")?;
                if !CASES.contains(&case) || !seen.insert(case.to_owned()) {
                    return Err("invalid or duplicate row in the plan".into());
                }
                required.insert(("host".to_owned(), case.to_owned()));
                played.insert(case.to_owned());
            }
            if !seen.contains("-filter") || !seen.contains("-clean") {
                return Err(format!("{host} has no simulated stop and normal-next rows"));
            }
        }
        let expect_absent: BTreeSet<&str> = CASES
            .iter()
            .copied()
            .filter(|case| !played.contains(*case))
            .collect();
        let got_absent: BTreeSet<&str> = absent.keys().map(String::as_str).collect();
        if got_absent != expect_absent
            || absent
                .values()
                .any(|why| why.as_str().is_none_or(|why| why.trim().is_empty()))
        {
            return Err("the plan omits rows with no protected ground".into());
        }
        return Ok(Some(required));
    }
    if !fields(
        &Value::Object(plan.clone()),
        &["schema", "kit", "scope", "hosts", "not_applicable"],
    ) || plan.get("scope").and_then(Value::as_str) != Some("campaign")
    {
        return Err("no campaign host plan".into());
    }
    let hosts = object(plan.get("hosts").unwrap()).ok_or("no hosts")?;
    let absent = object(plan.get("not_applicable").unwrap()).ok_or("no absent rows")?;
    if hosts.is_empty() {
        return Err("no host in the plan".into());
    }
    let mut required = BTreeSet::new();
    let mut played = BTreeSet::new();
    for (host, roles) in hosts {
        if !name(host) {
            return Err("invalid host in the plan".into());
        }
        let roles = object(roles).ok_or("invalid roles for a host")?;
        if roles.is_empty() {
            return Err("no role for a host".into());
        }
        let mut of_host = BTreeSet::new();
        for (place, cases) in roles {
            if !PLACES.contains(&place.as_str()) {
                return Err("invalid role in the plan".into());
            }
            let cases = cases.as_array().ok_or("invalid rows for a host")?;
            if cases.is_empty() {
                return Err("no rows for a host and role".into());
            }
            let mut seen = BTreeSet::new();
            for case in cases {
                let case = case.as_str().ok_or("a row is no word")?;
                if !CASES.contains(&case) || !seen.insert(case.to_owned()) {
                    return Err("invalid or duplicate row in the plan".into());
                }
                required.insert((place.clone(), case.to_owned()));
                of_host.insert(case.to_owned());
                played.insert(case.to_owned());
            }
        }
        if !["-filter", "-clean"]
            .iter()
            .all(|case| of_host.contains(*case))
        {
            return Err(format!("{host} has no simulated stop and normal-next rows"));
        }
    }
    let expect_absent: BTreeSet<&str> = CASES
        .iter()
        .copied()
        .filter(|case| !played.contains(*case))
        .collect();
    let got_absent: BTreeSet<&str> = absent.keys().map(String::as_str).collect();
    if got_absent != expect_absent
        || absent
            .values()
            .any(|why| why.as_str().is_none_or(|why| why.trim().is_empty()))
    {
        return Err("the plan omits rows with no protected ground".into());
    }
    Ok(Some(required))
}

/// The record names the host where the play ran. The policy names the campaign's hosts, whose own
/// short play at the lay is another record, so the two names are never compared here.
fn results(
    record: &Value,
    trust: &Trust,
    kit: &str,
    digest: &str,
    policy: &str,
    required: &BTreeSet<(String, String)>,
) -> Res<()> {
    if !fields(
        record,
        &[
            "schema", "kit", "digest", "form", "host", "sequence", "scripts", "judges", "normal",
            "rows", "limit", "guard", "more",
        ],
    ) {
        return Err("the record does not hold exactly the runner's thirteen fields".into());
    }
    let record = object(record).ok_or("the record is no object")?;
    if record.get("schema").and_then(Value::as_u64) != Some(2)
        || string(record, "kit") != Some(kit)
        || string(record, "digest") != Some(digest)
        || !string(record, "form").is_some_and(name)
        || !string(record, "host").is_some_and(name)
    {
        return Err("the record does not name this kit and this tree".into());
    }
    let sequence = record.get("sequence").and_then(Value::as_u64);
    if sequence.is_none_or(|sequence| sequence < trust.least) {
        return Err("the record's sequence is older than the lowest that counts".into());
    }
    if !string(record, "scripts").is_some_and(|sum| trust.scripts.contains(&sum)) {
        return Err("the record comes from scripts that do not count".into());
    }
    let judges: Option<BTreeSet<&str>> = record
        .get("judges")
        .and_then(Value::as_array)
        .and_then(|all| all.iter().map(Value::as_str).collect());
    if judges.is_none_or(|judges| judges.len() < 3) {
        return Err("the record names fewer than three judges".into());
    }
    // The model that a piece without a stop has to open at, by the made sheet, and the box that the play ran in.
    for field in ["normal", "guard", "limit"] {
        if string(record, field).is_none_or(|word| word.trim().is_empty()) {
            return Err(format!("the record names no {field}"));
        }
    }
    let rows = record
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("no rows")?;
    let mut seen = BTreeSet::new();
    let mut layout = BTreeSet::new();
    let mut bed_rows = BTreeSet::new();
    let mut red = Vec::new();
    for row in rows {
        if !fields(
            row,
            &[
                "place",
                "case",
                "result",
                "row",
                "sends",
                "log",
                "client_lines",
            ],
        ) {
            return Err("a malformed result row".into());
        }
        let row = object(row).ok_or("a row is no object")?;
        let (Some(place), Some(case), Some(result), Some(id), Some(_), Some(log)) = (
            string(row, "place"),
            string(row, "case"),
            string(row, "result"),
            string(row, "row"),
            row.get("sends").and_then(Value::as_u64),
            string(row, "log"),
        ) else {
            return Err("a malformed result row".into());
        };
        if string(row, "client_lines").is_none() {
            return Err("a malformed result row".into());
        }
        let key = (place.to_owned(), case.to_owned());
        if !digest_text(log) || !["green", "red"].contains(&result) || !seen.insert(key) {
            return Err("a malformed or duplicate result row".into());
        }
        // The unit adds its run prefix to the stable bed-row name.
        let (_, bed) = id.split_once('-').ok_or("no bed-row name")?;
        if bed.is_empty() || !bed_rows.insert(bed) {
            return Err("empty or repeated bed-row name".into());
        }
        layout.insert((place, case, bed));
        if result == "red" {
            red.push(format!("{place}/{case}"));
        }
    }
    // The bed's rows that the policy does not ask for. The runner signs them green alone.
    let more = record
        .get("more")
        .and_then(Value::as_array)
        .ok_or("no list of further rows")?;
    for row in more {
        let bed = object(row)
            .filter(|_| fields(row, &["row", "sends", "log"]))
            .filter(|row| row.get("sends").is_some_and(Value::is_u64))
            .filter(|row| string(row, "log").is_some_and(digest_text))
            .and_then(|row| string(row, "row")?.split_once('-'))
            .map(|(_, bed)| bed)
            .ok_or("a malformed further row")?;
        if bed.is_empty() || !bed_rows.insert(bed) {
            return Err("empty or repeated bed-row name".into());
        }
        layout.insert(("more", "", bed));
    }
    if !red.is_empty() {
        return Err(format!("red: {}", red.join(", ")));
    }
    let missing: Vec<String> = required
        .difference(&seen)
        .map(|(place, case)| format!("{place}/{case}"))
        .collect();
    if !missing.is_empty() {
        return Err(format!("unplayed: {}", missing.join(", ")));
    }
    // Layout is compact JSON of lexically sorted (place, case, bed suffix)
    // triples. This permits approved supersets, not arbitrary extra rows.
    let bytes = serde_json::to_vec(&layout).at("row layout")?;
    let layout = sha256(&bytes[..]).at("row layout")?.1;
    let binding = (
        policy,
        string(record, "scripts").unwrap(),
        string(record, "form").unwrap(),
        layout.as_str(),
    );
    if !trust.plays.contains(&binding) {
        return Err(
            "this policy did not approve this script set, form and played row layout".into(),
        );
    }
    Ok(())
}

fn check(root: &Path, trust: &Trust, kit: &str, digest: &str) -> Res<()> {
    if !name(kit) || !digest_text(digest) {
        return Err("invalid kit or tree digest".into());
    }
    let public = trust
        .public
        .ok_or("the trusted runner's public half is not built in, so no record counts")?;
    let path = root.join("policy").join(format!("{kit}.json"));
    let policy = bytes(&path)?;
    let sum = sha256(&policy[..]).at(path.display())?.1;
    if !trust.policies.contains(&(kit, sum.as_str())) {
        return Err(format!(
            "{}: not the policy that is built in for this kit",
            path.display()
        ));
    }
    let plan = value(&policy, &path)?;
    let Some(required) = planned(&plan, kit, digest)? else {
        return Err("an exemption alone is not a signed play".into());
    };
    let path = root.join("runs").join(kit).join(format!("{digest}.json"));
    let record = bytes(&path)?;
    let signature = bytes(&path.with_extension("sig"))?;
    let public = unhex(public)?;
    UnparsedPublicKey::new(&ED25519, public)
        .verify(&record, &signature)
        .map_err(|_| format!("{}: not signed by the trusted runner", path.display()))?;
    let record = value(&record, &path)?;
    if plan["scope"] == "host" {
        let host = record["host"].as_str().ok_or("missing trial host")?;
        if plan["hosts"].get(host).is_none() {
            return Err("the record was not played on the planned trial host".into());
        }
    }
    results(&record, trust, kit, digest, &sum, &required)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    /// A made store with one signed green record of the tree `a...`.
    struct Made {
        top: PathBuf,
        key: Ed25519KeyPair,
        public: String,
        scripts: String,
        policy: String,
        record: Value,
    }

    impl Made {
        fn new(label: &str) -> Self {
            let top = fs::canonicalize(std::env::temp_dir())
                .unwrap()
                .join(format!("owner-rows-{}-{label}", std::process::id()));
            fs::create_dir_all(top.join("policy")).unwrap();
            fs::create_dir_all(top.join("runs/made-kit")).unwrap();
            let key = Ed25519KeyPair::generate().unwrap();
            let all = CASES.to_vec();
            let rows: Vec<Value> = PLACES
                .iter()
                .flat_map(|place| CASES.iter().map(move |case| (place, case)))
                .map(|(place, case)| {
                    json!({"place": place, "case": case, "result": "green",
                        "row": format!("p1-{place}{case}"), "sends": 2, "log": "e".repeat(64), "client_lines": ""})
                })
                .collect();
            let mut made = Self {
                public: crate::channel::public(&key),
                key,
                scripts: "5".repeat(64),
                policy: String::new(),
                record: json!({"schema": 2, "kit": "made-kit", "digest": "a".repeat(64),
                    "form": "made-form", "host": "runner-one", "sequence": 7,
                    "scripts": "5".repeat(64), "judges": ["one", "two", "three"],
                    "normal": "first", "guard": "made", "limit": "made", "more": [], "rows": rows}),
                top,
            };
            made.plan(&json!({"schema": 1, "kit": "made-kit", "scope": "campaign",
                "not_applicable": {},
                "hosts": {"host-one": {"lead": all, "delivery": all, "seat": all}}}));
            made.sign(&made.record);
            made
        }
        fn plan(&mut self, plan: &Value) {
            let bytes = serde_json::to_vec(plan).unwrap();
            fs::write(self.top.join("policy/made-kit.json"), &bytes).unwrap();
            self.policy = sha256(&bytes[..]).unwrap().1;
        }
        fn path(&self, digit: &str, end: &str) -> PathBuf {
            let name = format!("runs/made-kit/{}.{end}", digit.repeat(64));
            self.top.join(name)
        }
        fn sign(&self, record: &Value) {
            let bytes = serde_json::to_vec(record).unwrap();
            fs::write(self.path("a", "sig"), self.key.sign(&bytes).as_ref()).unwrap();
            fs::write(self.path("a", "json"), bytes).unwrap();
        }
        fn ask(&self, digit: &str) -> Res<()> {
            self.ask_by(Some(&self.public), 7, digit)
        }
        fn ask_by(&self, public: Option<&str>, least: u64, digit: &str) -> Res<()> {
            let rows: BTreeSet<_> = PLACES
                .into_iter()
                .flat_map(|p| CASES.into_iter().map(move |c| (p, c, format!("{p}{c}"))))
                .collect();
            let expected = serde_json::to_vec(&rows).unwrap();
            let layout = sha256(&expected[..]).unwrap().1;
            let trust = Trust {
                public,
                scripts: &[&self.scripts],
                least,
                policies: &[("made-kit", &self.policy)],
                plays: &[(&self.policy, &self.scripts, "made-form", &layout)],
            };
            check(&self.top, &trust, "made-kit", &digit.repeat(64))
        }
        fn refused(&self, why: &str) {
            let said = self.ask("a").unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }

    impl Drop for Made {
        fn drop(&mut self) {
            let _ = files::remove(&self.top);
        }
    }

    #[test]
    fn a_signed_green_record_passes_and_without_a_built_in_key_it_is_refused() {
        let made = Made::new("key");
        assert_eq!(made.ask("a"), Ok(()));
        let said = made.ask_by(None, 7, "a").unwrap_err();
        assert!(said.contains("public half is not built in"), "{said}");
    }

    #[test]
    fn this_program_refuses_every_tree_until_a_key_is_built_in() {
        if TRUST.public.is_some() {
            return;
        }
        let made = Made::new("shipped");
        let trust = Trust {
            scripts: &[&made.scripts],
            policies: &[("made-kit", &made.policy)],
            ..TRUST
        };
        assert!(check(&made.top, &trust, "made-kit", &"a".repeat(64)).is_err());
    }

    #[test]
    fn a_host_only_policy_is_refused_too_without_a_key() {
        let mut made = Made::new("hostonly");
        made.plan(
            &json!({"schema": 1, "kit": "made-kit", "scope": "host-only-no-agent",
            "digest": "a".repeat(64), "reason": "a host tool"}),
        );
        assert!(made.ask_by(None, 7, "a").is_err());
        made.refused("not a signed play");
        assert!(made.ask("b").is_err());
    }

    #[test]
    fn a_record_without_a_signature_is_refused() {
        let made = Made::new("nosig");
        fs::remove_file(made.path("a", "sig")).unwrap();
        assert!(made.ask("a").is_err());
        fs::write(made.path("a", "sig"), b"").unwrap();
        made.refused("not signed");
    }

    #[test]
    fn a_wrong_key_is_refused() {
        let made = Made::new("wrongkey");
        let other = Ed25519KeyPair::generate().unwrap();
        let bytes = fs::read(made.path("a", "json")).unwrap();
        fs::write(made.path("a", "sig"), other.sign(&bytes).as_ref()).unwrap();
        made.refused("not signed");
        assert_ne!(other.public_key().as_ref(), made.key.public_key().as_ref());
    }

    #[test]
    fn a_record_signed_for_another_digest_is_refused() {
        let made = Made::new("digest");
        for end in ["json", "sig"] {
            fs::copy(made.path("a", end), made.path("b", end)).unwrap();
        }
        let said = made.ask("b").unwrap_err();
        assert!(
            said.contains("does not name this kit and this tree"),
            "{said}"
        );
    }

    #[test]
    fn a_changed_row_is_refused() {
        let made = Made::new("row");
        let mut red = made.record.clone();
        red["rows"][0]["result"] = "red".into();
        made.sign(&red);
        made.refused("red: lead/-filter");
        // The signed red record with its one word turned to green.
        fs::write(
            made.path("a", "json"),
            serde_json::to_vec(&made.record).unwrap(),
        )
        .unwrap();
        made.refused("not signed");
    }

    #[test]
    fn a_missing_or_double_row_is_refused() {
        let made = Made::new("missing");
        let mut less = made.record.clone();
        less["rows"].as_array_mut().unwrap().pop();
        made.sign(&less);
        made.refused("unplayed: seat/-no-name");
        let mut twice = made.record.clone();
        let first = twice["rows"][0].clone();
        twice["rows"].as_array_mut().unwrap().push(first);
        made.sign(&twice);
        made.refused("duplicate");
    }

    #[test]
    fn an_older_sequence_is_refused() {
        let made = Made::new("older");
        let said = made.ask_by(Some(&made.public), 8, "a").unwrap_err();
        assert!(said.contains("older"), "{said}");
    }

    #[test]
    fn other_scripts_or_fewer_judges_are_refused() {
        let made = Made::new("scripts");
        let mut other = made.record.clone();
        other["scripts"] = "6".repeat(64).into();
        made.sign(&other);
        made.refused("scripts that do not count");
        let mut few = made.record.clone();
        few["judges"] = json!(["one", "one", "two"]);
        made.sign(&few);
        made.refused("fewer than three judges");
    }

    #[test]
    fn a_policy_that_is_not_built_in_is_refused() {
        let made = Made::new("policy");
        fs::write(
            made.top.join("policy/made-kit.json"),
            serde_json::to_vec(
                &json!({"schema": 1, "kit": "made-kit", "scope": "host-only-no-agent",
                "digest": "a".repeat(64), "reason": "written by a hand"}),
            )
            .unwrap(),
        )
        .unwrap();
        made.refused("not the policy that is built in");
    }

    #[test]
    fn a_duplicate_field_is_no_record() {
        assert!(value(br#"{"schema":1,"schema":1}"#, Path::new("made")).is_err());
    }

    #[test]
    fn a_host_kind_plan_asks_for_rows_of_the_host() {
        let plan = json!({"schema": 1, "kit": "made-kit", "scope": "host",
            "reason": "the host starts the trial's sessions",
            "hosts": {"d-zero": ["-filter", "-clean", "-harm", "-no-name"]},
            "not_applicable": {"-cyber": "x", "-two": "x", "-fault": "x", "-then-fault": "x",
                "-then-stop": "x", "-sum": "x"}});
        let asked = planned(&plan, "made-kit", &"a".repeat(64))
            .unwrap()
            .unwrap();
        assert_eq!(asked.len(), 4);
        assert!(asked.contains(&("host".to_owned(), "-filter".to_owned())));
        let mut bad = plan;
        bad["hosts"]["d-zero"] = json!(["lead-filter"]);
        assert!(planned(&bad, "made-kit", &"a".repeat(64)).is_err());
    }

    #[test]
    fn datatypes_and_reviewed_layout_are_required() {
        let digest = "a".repeat(64);
        let scripts = "5".repeat(64);
        let rows = json!([["lead", "-filter", "lead-filter"]]);
        let layout = sha256(&serde_json::to_vec(&rows).unwrap()[..]).unwrap().1;
        let trust = Trust {
            scripts: &[&scripts],
            plays: &[("plan", &scripts, "trial", &layout)],
            ..TRUST
        };
        let base = json!({"schema":2, "kit":"made", "digest":digest, "form":"trial",
            "host":"one", "sequence":1, "scripts":scripts, "judges":["a","b","c"],
            "normal": "first", "guard": "made", "limit": "made", "more": [],
            "rows":[{"place":"lead", "case":"-filter", "row":"p1-lead-filter",
                "result":"green", "log":"e".repeat(64), "sends":2, "client_lines":""}]});
        let required = BTreeSet::from([("lead".into(), "-filter".into())]);
        let ask = |v: &Value| results(v, &trust, "made", &digest, "plan", &required);
        assert_eq!(ask(&base), Ok(()));
        for (field, wrong) in [
            ("schema", json!("2")),
            ("sequence", json!(1.5)),
            ("judges", json!(true)),
            ("normal", json!("")),
            ("more", json!([{"row": "p1-x"}])),
            (
                "more",
                json!([{"row": "p1-x", "sends": 1, "log": "e".repeat(64)}]),
            ),
            ("rows", json!({})),
            ("form", json!("other")),
        ] {
            let mut changed = base.clone();
            changed[field] = wrong;
            assert!(ask(&changed).is_err(), "{field}");
        }
        for field in [
            "place",
            "case",
            "result",
            "row",
            "sends",
            "log",
            "client_lines",
        ] {
            let mut changed = base.clone();
            changed["rows"][0][field] = Value::Null;
            assert!(ask(&changed).is_err(), "{field}");
        }
        let mut changed = base.clone();
        changed["rows"][0]["row"] = json!("p1-another-bed-row");
        assert!(ask(&changed).is_err());
        assert!(value(br#"{"rows":[{"row":1,"r\u006fw":2}]}"#, Path::new("made")).is_err());
    }

    #[test]
    fn archives_use_the_checked_bytes_when_source_moves() {
        if !active() {
            return;
        }
        let top = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("owner-rows-{}-archive", std::process::id()));
        let source = top.join("source");
        let scratch = top.join("scratch");
        fs::create_dir(&top).unwrap();
        fs::create_dir(&source).unwrap();
        fs::create_dir(&scratch).unwrap();
        let entry = source.join("fixture");
        fs::write(&entry, b"checked text").unwrap();
        fs::create_dir(source.join("below")).unwrap();
        fs::write(source.join("below/program"), b"program").unwrap();
        for (name, mode) in [
            ("fixture", 0o640),
            ("below/program", 0o755),
            ("below", 0o751),
        ] {
            fs::set_permissions(source.join(name), fs::Permissions::from_mode(mode)).unwrap();
        }
        let digest = bundle::digest(&source).unwrap();
        let pinned = pinned(&source, &digest, &scratch).unwrap();
        fs::write(&entry, b"newer text").unwrap();
        assert_eq!(bundle::digest(&pinned).unwrap(), digest);
        assert_ne!(bundle::digest(&source).unwrap(), digest);
        assert_eq!(fs::read(pinned.join("fixture")).unwrap(), b"checked text");
        for (name, mode) in [
            ("fixture", 0o640),
            ("below/program", 0o755),
            ("below", 0o751),
        ] {
            let meta = fs::metadata(pinned.join(name)).unwrap();
            assert_eq!(meta.mode() & 0o777, mode, "{name}");
        }
        files::remove(&top).unwrap();
    }
}
