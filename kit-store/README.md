# kit-store

`kit-store` brings each new release of a kit into the campaigns of a host. A campaign stays on the
last release that passed its checks, and starts its own copy of a program where the store cannot
give one. No person and no agent takes part in an ordinary update.

One store serves one host. It runs as a timer of the login's service manager and needs no server.
Each join's store has the form of [kit adoption](../docs/KIT-ADOPTION.md), so the Temporal worker of that
document can serve it as well. The host needs `aws` for an S3 channel, `tar` and `zstd`.

## Set up a host

```sh
kit-store/on-host.sh HOST setup CHANNEL.json JOIN-DIRECTORY ...   # from the publisher's machine
kit-store setup CHANNEL.json JOIN.json ...                        # on the host itself
kit-store/on-host.sh HOST remove                                  # and the way back
```

Setup lays the store, enrolls the campaigns, takes the newest releases and starts the timer. The
same call again renews what stands. A setup or a join that fails leaves the campaign's files as they
were. Remove gives each campaign its own programs back first and then deletes the store. A job that
still runs from a release keeps the directory; the same call behind that job's end deletes it.

`CHANNEL.json` names where releases come from and whose signature a host accepts:

```json
{"source": "s3://BUCKET/PREFIX", "aws": ["--profile", "NAME"], "key": "PUBLIC KEY"}
```

`JOIN.json` states what one campaign runs of one kit:

```json
{"campaign": "sample", "kit": "editor", "contract": "v1",
 "checks": {"reads": "tests/reads.sh", "starts": null},
 "units": {"sample-tick.service": "bin/editor"},
 "programs": {"/work/sample/bin/editor": "bin/editor"},
 "links": ["/work/sample/kit"]}
```

| Field | Meaning |
|---|---|
| `checks` | What a release must pass here. A path names the campaign's own test. A release brings tests as `.kit/checks/NAME`. Where both stand, both must pass. |
| `units` | A unit starts the named program of the release in place of its own. Its other words stay. |
| `programs` | A launcher takes the program's place, and the campaign's own program moves to `PATH.own`. |
| `links` | A link that leads to the whole tree in use. It moves in one step. |
| `tree` | A directory that holds the release's files as its own, between the campaign's state. |
| `after` | The campaign's test behind each lay in `tree`. Its failure takes the lay back. |
| `revise_after_minutes` | The campaign's changes in `tree` become its own revision once they have rested this long. |

A test runs in an empty directory with `TREE`, `CAMPAIGN` and `GENERATION` set, and the kit's checks
have 45 seconds together. On Linux a verifier ends if its installer dies.
A surviving child that keeps the check's lock prevents an overlapping check
for that subscription. Reading the last good release remains available.

During a pass the host fetches and unpacks each needed kit archive once.
The host then checks up to four independent copies at once, across kits.
Each campaign can reject the release independently. The host still fetches
kits, changes campaign directories and updates links one at a time.

A dispatcher that reads instructions at each start can use the same lookup
as Factory Runtime. Pass the individual store directory as `ROOT`. The
command prints the verified path of the last release that passed or exits
nonzero if no selection is usable. Read the file there once per job. A lookup
starts no job and records no use.

```sh
kit-store kit resolve "$TOP/store/sample.editor" sample editor
```

## Ship a release

```sh
kit-store key KEY                                                 # once; prints the public key
kit-store ship CHANNEL.json KEY editor v1 TREE reads,starts "commit 1a2b3c"
```

Ship packs the tree, signs its description and lays both in the channel. Every host asks the channel
once a minute, so a host that was away takes the newest release when it returns. Anyone who can write
to the channel can put bytes there, and a host refuses what the key has not signed. The same tree again
ships nothing. A later release keeps every check of the earlier ones.

To take a release back, ship the earlier tree again. It becomes the next generation.

## A kit whose programs work inside the campaign's directory

Many kits find their campaign by the place they stand in, so their files have to lie there. `tree`
names that directory. A lay writes every file of the release or none, never touches a file that the
release does not hold, and is undone whole where it is interrupted or where `after` fails.

A file that the campaign has changed stays as it is, and `status` names it. Where a release changes the
same file, no file of that release is laid. `kit-store changed` copies such files out for the publisher.

The first release of such a kit holds the campaign's files as they stand, so that nothing moves and the
store knows from what each later change starts.

## A campaign's own changes

`kit-store revise CAMPAIGN KIT` makes the campaign's changes a revision of the release it runs. With a tree
behind these words, that tree becomes the revision. With `revise_after_minutes` in the join the store does
this by itself. A revision passes the same checks as a release, and
the campaign stays on the last good one where it fails them.

When a new release arrives while the campaign checks its own revision, the
store lets the revision finish. An interrupted check can resume. A failed
revision does not block the next release.

No release takes a revision away. The store sends each revision to `revisions/` in the channel. The
publisher joins it into the next release and names its digest behind the words of `ship`. Until a release
names it, that release waits, and `status` says so.

## See what runs, and why

`kit-store status` prints one sentence for each campaign, and `kit-store fleet CHANNEL.json` prints
the last report of every host.

```text
sample editor: runs release 6. release 7 failed 3 times since 2026-12-24T04:29:09Z: ... no such table
sample editor: runs release 6. release 8 does not fit: it lacks the checks starts
fault since 2026-12-24T04:31:00Z in channel: editor: aws ended with exit status: 254: ...
```

A failed release is tried again after 1, 2, 4 minutes and so on up to an hour. Its successor is tried
at once. `uses.jsonl` in the join's store holds one line for each start: the time,
the process, the release and, where the campaign's own program started, the reason.

A failed check leaves the generation in `selection.json`. Its explanation
and retry times live in `failure.json` for that subscription. These new
selection records also work with the previous Runtime. An existing inline
explanation moves on the next selection write. If the explanation cannot
be saved, the check can run again on the next pass. Jobs keep the last
release that passed.

## Cleanup

Each pass removes the releases that nothing needs. A release stays while one of these holds:

- a record names it: the release in use, the one before it, the target or a staged one;
- a job that started from it runs, or a child of that job;
- a process of the login refers to its path, by its program, an open file, its words or its environment;
- it became unneeded less than seven days ago, or is one of the last two that did.

Each join has a store of its own. Where a record of one does not read, the cleanup removes nothing there
and says which.

## The store's own updates

The store's program is a kit of the host, under the name `kit-store`. A new build must first take a made
campaign through the whole cycle on that host and read the host's records. It then runs the next pass. If
that pass fails, a second unit returns to the previous program and that build is not taken again.

## Where it stands

`~/.local/share/systemd/kit-store`, at mode 0700. An agent that can write there can change what other jobs
start, so a campaign's sandbox shows this place read-only or not at all. `--top DIR` sets another place,
whose last name is also the name of its units.

`kit-store/rehearse.sh PROGRAM` takes the whole life of a store through a real login of systemd in about
five minutes.
