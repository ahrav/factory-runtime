# What the kit store trusts

The kit store (`kit-store/README.md`) brings each release of a kit to many hosts. In short:

| What can go wrong | What limits it | What stays open |
|---|---|---|
| A bad release passes its checks | It runs at one host first. It goes on to a few, and then to all, behind ordinary jobs that used it without a fault. A fault that the store sees stops it, and the host goes back to the release before it | The jobs of the first host, a fault that the store does not see or that shows only behind the last stage, a kit's first release, which has none before it, and the first release of a kit in a channel without a signed head, which reaches every host at once |
| A bad release of a communication component passes its checks | Two sessions that did not make it have passed it. Each host installs it under its own checks, and nothing runs it ahead of `activate`. The release ahead of it understands what it sends and writes, and `stop` brings that one back | Behind `activate` it reaches every host at once, with no first host. The versions in its manifest are the word of its author |
| A writer of the channel changes a release | Each host verifies a signature with the key in its own store | He can hold hosts on the release that they have |
| A writer of the channel shows an old release | The signed head ends 72 hours behind its signing, and no host goes below the greatest serial that it saw | A host that has seen no later head, for those 72 hours |
| The publisher's key is due for a change | The old key and the new one sign the change, and each host then refuses the old one | A host that has not followed yet |
| The publisher's machine is lost with the key | `rotate --lost` goes on from the head in the channel, with each stop and freeze, and `setup` brings the new key to each host | An older head in the channel, where no host has reported a later one. What only that machine held (docs/decisions) |
| The publisher's key is stolen, or lost ahead of a change | `setup` brings a new key to each host by another road | A thief runs code at each host until then |
| Releases have to stop now | One command freezes the channel, and one lifts the freeze | A host that a writer of the channel holds on an earlier head |
| A helper hands in a wrong tree | The gate checks its digest, its checks, its stages and the files that it would take in, asks the publisher's own check, and ships it to one host first | Under one login a helper can read the key and sign without the gate |
| A repair cannot wait for the stages | `ship --urgent` reaches every host at once and is logged first | A bad urgent release reaches every host as well |

The rest of this part says each of these in full.

The channel lies outside the host. Each host of a fleet can write to it, so nothing in it is trusted for its
place. A host takes a release only where the description verifies with the key in the store's own
`config.json` and names this channel and this kit, and where the archive has the length and the digest that
the description signs. Under a head the description also has the number and the digest that the head names. A
host changes that key in two ways alone: a second `setup` gives it another, or the channel holds a change that
the present key signed.

- **The holder of the key runs code as the login of each host.** That covers a release's checks and programs
  and the store's own next program. They run with `HOME` and in no sandbox, so they reach what the login
  reaches, the channel's credentials among it. The mark of a first release (`.kit/as-stands`) comes from the
  same hand: at its first lay a host writes nothing and takes the campaign's files as they stand.
- **A writer of the channel** can hold every host on its present release for as long as he removes or damages
  what it reads, and each host then says so. He can put an older signed text in its place. Where the channel
  has a head, that serves him for the 72 hours of that head at most, and only at a host that has seen no later
  one: each host keeps the greatest serial that it has seen. It takes nothing by a head below that, by one
  that has ended, or without one. A new host has seen none, so its `setup` gives it the least serial by a road
  outside the channel. A host whose clock is set back takes an ended head. A channel without a head has no
  such bound: a host refuses only what is older than its own release, and a new host, or a join behind a
  leave, takes any signed description.
- **A planned change of the key goes through the channel.** The old key and the new one sign it together, for
  one channel. A host checks both against the key that it has, saves the new one, and refuses the old one from
  then on. This protects against an old key that is lost later: a copy of it moves no host that has followed.
  - It does not protect a host that has not followed yet. That host still believes the old key. A writer of
    the channel can keep it there by removing the change, and it then takes what the old key signs.
  - The publisher learns from the reports who has followed, and nobody signs those.
- **A planned change is no answer to a stolen key.** The thief can sign a change to a key of his own. So the
  publisher brings the new key to each host by `setup`, over a road that the thief does not have. Until then
  the thief runs code there. From then on no word of the old key moves that host. What he ran before stays: a
  new key cleans no host.
- **`rotate --lost` believes the channel.** With the key the publisher's own copy of the head is gone. What the old key signed in
  the channel then says what is in force. A writer of the channel can show an older head there, without the last stop or freeze. The
  hosts report the greatest serial that they saw, and `rotate` changes nothing below that. The reports are unsigned, so a writer who
  changes them too is not found. This call is for a key that is lost and not stolen: a thief could have signed that head himself.
- **A head by another key stops the publisher.** An envelope names the key of its signer. Nothing signs that name, so it counts only where the
  signature is by that key. A publisher that finds such a head writes nothing, since it can be the head of the one that replaced it. A
  writer of the channel can make a key and lay a head by it, and each call of the publisher then ends with a fault. `sign` with
  `--over-head-of` that key lays the publisher's own head again, behind [the check by two roles](decisions/493-the-two-role-check.md). A `stop` and a
  `freeze` go over it at once where the call names that key, and every kit is frozen until a `lift` behind the same check. Such a writer could hold each host on its present release before this rule as well.
- **The head is signed by the key that signs the releases,** and by it alone the publisher says which host
  takes what. `advance` runs by a timer, so the key lies open to the login that runs it. The publisher signs
  from its own copy of the last head, and never on top of what the channel shows where that is older.
- **The gate prevents accidents. It does not stop an agent that reads the key.** A helper hands a tree in without the key,
  and `gate` checks it ahead of the signature. Where the helpers and the gate run under one login, each helper can read the key
  file and sign what he likes, or write in the inbox and in the file of expected campaigns. A login of its own for the gate and
  the key would close the first of these. The gate names its candidate in each release, so a release without that name was
  shipped by hand. That is a record, and a holder of the key can write it too.
- **A freeze is a part of the signed head.** Each host keeps the last one that it saw on its own disk, with
  the serial of its head, so a writer of the channel lifts none. He can still keep a new freeze from a host by
  holding that host on the head ahead of it, for the 72 hours of that head. A host that runs an earlier build
  which reads no head knows no freeze: it takes what `latest.json` names, and the publisher changes that only
  where no freeze covers the kit.
- **The log of urgent releases is a record for honest people.** `ship --urgent` sends a release to every host
  at once. It first writes who did it, when, what and why: in a file beside the key, and as a signed object in
  the channel. If it cannot write both, no host gets the release. What the log shows and what it does not:
  - It shows each use of this program's urgent road. The name is that of the login that ran it, not of a
    person.
  - An entry can stand without a release, where the call was killed in between.
  - **It is no defense against the holder of the key.** He can sign a release without this program, and then
    there is no entry. He can also change the file and sign a false entry.
  - A writer of the channel can delete an entry there, and `fleet` then does not show it. He can make none and
    change none. The file beside the key still has the line, so compare the two where it matters.
  - A few ways to every host write no entry. The README lists them. The first release of a kit in a channel
    without a head is one of them.
  - The reason is open to every reader of the channel. Write no secret in it.
- **The check by two roles is a record for honest agents too.** An object below `checks/` in the channel says which sessions looked at an act,
  what each one ran and what that printed. The program takes the session from the environment of the harness. It refuses one session for both
  roles, the session that asked, and one output for both. Whoever has the login can name another session, change a result by hand, or sign with
  the key and no check. The harness keeps a file of each session of its own, so compare the two where it matters. An `advance`, a `gate` and a
  deletion by the bucket's own tools ask for no check.
- **Under a signed head a release reaches one host first,** except for a [communication component](decisions/493-a-direct-release.md). The publisher names that host and the later stages. The
  release moves on where ordinary jobs at each host of its stage used it without a fault that the store saw, and
  it stops at the first one. The store reads how the job of a unit ended. Where a campaign's own program starts the
  kit, it counts the start alone, and a crash passes for a use. The join's `used` program is what tells it of such
  a fault.
- **It moves on by the hosts' own reports, which nobody signs.** Every host can write the report of each other
  one. So one bad host can vouch for a bad release at every stage, or stop a good one. It can sign none and
  put none in the channel. The publisher reads at most 2,000 reports of 256 KiB each. More of them, or a list of
  them that breaks off, hold every stage and leave the hourly signing as it is. The program counts the hosts of a kit by these reports as well:
  a host that hides the others' reports can make it look as if one host or none has the kit. The gate picks the channels of a
  new kit by them too, so a writer of one channel can bring the kit there by a false report. The stages bound
  the reach of a mistake. They are no defense against the holder of the key, or against a host that lies.
- **`hosts/` and `revisions/` in the channel are unsigned.** The first is what each host reports, with the
  last words of a failed check. The second is each revision that a campaign made, whole, whether a hand or
  `revise_after_minutes` made it. Every reader of the channel reads both, so a campaign that revises lets its
  kit's files leave the host. A file that the campaign closed to others behind its lay is in neither: the
  store checks the mode of the name and of the opened file ahead of a read. Where the join gives a list of open
  files, the store opens no other file that the campaign had. A file that was closed ahead of
  the first lay, and that the kit holds, is read and can be in a revision. A publisher reads a revision as a
  proposal from an unknown hand.
- **A campaign's revision runs on its own host ahead of its use.** Its checks start files that an agent of the
  campaign has changed, as the login and outside that agent's sandbox.
- **The files that a join names** are its caller's: each check of the campaign runs as the login in an empty
  directory, and `ready` and `after` run as the login in the campaign's directory. The store keeps a copy from
  the time of the join.
- **The operator keeps four places writable by the login alone:** the store's directory, the campaign's
  programs that a join names, the directory that `tree` names, and the login's unit files. The store sets the
  mode of its own directory and checks none of the others. `tar`, `zstd` and `aws` run as the login.

## A store on its host

A store's root, its subscriptions and the verifier belong to the login that runs the store. They and every
directory through which their paths resolve are writable by that login and by parties it trusts with its own
rights, and by nobody else. The program refuses a root, a subscription's directory or a verifier of another
owner, reached through a link, or writable by its group or by others. It checks the store's `registry/` and
`releases/` for links alone.

- A digest covers the name, the kind and the bytes of each entry of a tree. It shows that a tree changed, and
  says nothing of who built the tree.
- A verifier is believed: what it reports of the loaded release is its word. It lies outside the store, whose
  trees it judges.
- The order of a store's writers rests on file locks, so a store lies on a file system that honors them.
- A release's `ready_at` is read against the host's clock once, where its description enters the store. A clock
  that is set back later stops no job.

## Hosted CI

This repository is public, so anyone can open a pull request, and its code runs in CI ahead of any review. The
code host asks for an approval only ahead of an account's first contribution. `.github/workflows/` rests on
these rules, and `kit-store/tests/workflows.rs` fails where a workflow breaks one of the first three or the last:

- **Each job runs on a runner of the code host,** a machine made for that job and thrown away behind it. A
  runner of our own would run a stranger's code on a machine that keeps state and reaches other hosts.
- **Each action is held to a commit.** A tag can be moved to other code.
- **The jobs hold no secret, and their token can only read.** The code they run can print everything they
  hold.
- **What a job installs is trusted.** The Rust toolchain comes from rustup at the pinned version, and each crate
  is held to its checksum in `Cargo.lock`.
- **Runs of `main` alone save the cache of compiled dependencies.** A pull request's run reads it.
  `Cargo.lock`'s checksums hold the crates that were compiled, and no check holds the compiled files: code
  that `main` ran could change what later runs link. `kit-store/tests/workflows.rs` fails where a job saves a cache on
  another event.

**A green check says that the head, merged into its base as the base stood when the run began, passed the
checks in that same merge.** Four things follow:

- A pull request that changes `.github/` or a test also changes what green means. It can even add
  a job that reports under the name `checks`. A reader of such a change reads those files first.
- **`main` reaches the hosts.** [`kit-release`](../kit-release/README.md) builds the newest green commit, runs its code on test hosts and ships it, and
  nobody looks at it between the merge and the first host. So whoever can merge runs code on each host behind the trials and the stages, as the
  login of the publisher does.
- `main` can move behind the run. Two pull requests that are each green can break `main` together, and the run
  on `main` then shows it.
- A pull request runs each check on arm64 alone. The run on `main` behind the merge runs them on amd64 as well,
  and shows a fault that amd64 alone has.

**Nothing on the code host enforces a green check.** `main` has no branch protection, so any token that can
push a branch can push to `main`, merge a red head, or report a status of its own. `.github/merge.sh` keeps an
honest agent from merging a red, unfinished or moved head. It does not stop a stolen token.

**A crate runs its author's code** in every build here and in every program that a build makes. `Cargo.lock`
pins each crate to a checksum, so a crate changes only by a change of that file. Two checks cover such a
change:

- **A new version waits seven days.** `.github/crate-age.sh` refuses one that crates.io published later than
  that, so a stolen publisher account has time to be found. A version that must come sooner, as one that
  repairs a vulnerability, gets a line with its reason in `.github/young-crates`. crates.io's index gives the
  time and is trusted for it.
- **Known vulnerabilities are looked up twice a day and at each change of `Cargo.lock`.** `.github/advisories.sh`
  asks the RustSec database and fails on a vulnerable, an unsound or a withdrawn version, and on a crate from
  any source other than crates.io. A crate that nobody maintains counts only where this workspace names it
  itself. An advisory that nobody has filed is not seen.
