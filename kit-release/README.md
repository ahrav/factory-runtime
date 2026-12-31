# kit-release

`kit-release` takes a merge that changes `kit-store` from `main` to every host. A timer calls `pass`, and no person and no agent takes part. It
chooses, compares, waits and reports. The commands of the publisher's file do the work on the machines and on the live channel.

## What a pass does

1. **It takes the newest green commit of `main`.** Green says that the last run of both jobs of `.github/workflows/checks.yml` passed there, that no
   other check and no status of the commit failed, and that none is at work. Where the program differs from the one that every host has, that commit
   is at hand from now on. Later merges wait for its end, and the newest green one of them goes next for all of them.
2. **It builds the program,** twice at the least for each processor. The builds of one processor have to have one SHA-256.
3. **It runs each trial** with these programs, one behind the other. Behind the last one the programs have to be those that were built, and the commit
   has to be green on `main` still.
4. **It asks whether the publisher is free,** and ships. The commit has to be green ahead of that question and behind it. Where a newer green commit changes
   the program by then, the release gives way to that one, twice in a row at the most.
5. **It looks at the release at each pass,** until it stands at every host. A bad look takes it back.

A pass does all of this up to the shipment in one go, so it can take hours. A second pass at that time ends at once. One that was killed is continued by
the next one at the step that it was in, and a program that was lost meanwhile is built again.

| A build or a trial | What follows |
|---|---|
| ends with status 0 | the next step |
| ends with status 75, or does not start | nothing of it is left. The next pass tries it again. Behind an hour the issue says so |
| ends otherwise, not in its time, or prints more than 64 MiB | it runs once more, with the next number in `KIT_RELEASE_TRY`. The second failure stops the commit |

Two builds with two sums stop the commit at once. **A commit that was stopped rests, and the hosts keep the release that they have.** It is tried once
more behind six hours, and a newer green commit is tried at once. A check that is at work again behind the trials is waited for.

## The shipment

| Command | Its statuses |
|---|---|
| `ready` | 0: nothing on the channel speaks against a release in this minute. Any other: the next pass asks again. Behind six hours the issue says so |
| `ship` | 0: the first stage has it. 75, or a call that does not start: nothing has changed, and the next pass asks `ready` again. Any other, or no end in its time: the release goes back. A call that was cut off is made again, three calls in all, so it has to go on from any point. A later one of these that ends with 75 is made again in each pass, since a host can have the release |
| `look` | 0: it is on its way. 10: it stands at every host. 20: the channel stopped it, since a host reported a failure. 21: a machine of the publisher has another program. 22: the publisher's own timer fails. 23: the first host did not take it in its time. Any other: the look says nothing, and nothing goes back by it. Behind an hour the issue says so |
| `back` | 0: every host is led back, and the publisher has the programs ahead of it, also where a call before this one did all of that. Any other: each pass calls it again, and the issue says so |

**20 to 23 take the release back.** Nothing is built or shipped from then on until the issue is closed, by the pull request with the cure or by hand. A
release that is not at every host behind a day goes on, and the issue says so.

**Each command gets the programs that were tried.** They are held against their sums ahead of each call, and one that the disk lost comes from another copy.

## The issue

One issue with the label `kit-release` names the version, the commit, the step, how it ended and the failed tests by name, where the commit has a test
of that name. What a step printed stays in `runs/VERSION-COMMIT/logs` at the publisher, since the issue is public. A later failure goes into the same
issue. The next release that goes well closes it. Close it by hand to have the same commit tried again.

## The words

```sh
kit-release CONFIG.json init VERSION COMMIT PROGRAMS   # once: the release that every host has, and the directory with its programs
kit-release CONFIG.json pass                           # what the timer calls
kit-release CONFIG.json status
kit-release CONFIG.json off HOURS "WHY"
kit-release CONFIG.json on
kit-release CONFIG.json back "WHY"
```

A `state` belongs to one repository and to one set of processors, those of the first release. Another one begins with a directory of its own.

**`off` ends the build or the trial at hand,** within ten seconds, and nothing is begun or shipped for HOURS, 168 at the most, or until `on`. A release
that is out already goes on through its stages, and a bad look still takes it back. A release that passed its trials ships behind `on` without a second
trial.

**`back` takes back the release that is on its way,** or else the one that every host has. It means the release of the minute in which it is called. The next
pass does it, also while the program is off. One earlier release is kept, so a second `back` behind it finds none.

## The publisher's file

```json
{"repository": "OWNER/NAME", "source": "https://github.com/OWNER/NAME", "state": "/a/directory",
 "builds": [{"processor": "aarch64", "minutes": 20, "command": ["build-at", "1"]},
            {"processor": "aarch64", "minutes": 20, "command": ["build-at", "2"]}],
 "trials": [{"name": "tests-022", "minutes": 60, "command": ["try-at", "tests", "022"]}],
 "shipment": {"ready": {"minutes": 10, "command": ["lay", "ready"]},
              "ship": {"minutes": 60, "command": ["lay", "ship"]},
              "look": {"minutes": 10, "command": ["lay", "look"]},
              "back": {"minutes": 30, "command": ["lay", "back"]}}}
```

Without `shipment` a release that passed each trial goes no further. The name of a step stands in the issue, so it names no machine. Each command gets
these words in its environment, and `gh` has to be logged in:

| Name | What it is |
|---|---|
| `KIT_RELEASE_VERSION`, `KIT_RELEASE_COMMIT` | the release at hand |
| `KIT_RELEASE_REPOSITORY` | a bare repository that has the commit |
| `KIT_RELEASE_OUT` | for a build: the file that it makes, by `kit-store/build.sh OUT COMMIT` |
| `KIT_RELEASE_TREE` | the kit, with `bin/kit-store-PROCESSOR` for each processor |
| `KIT_RELEASE_LIVE` | the directory with the programs that every host has, by the same names. For a `back` of those it has the ones ahead of them, and `KIT_RELEASE_TREE` the ones that go |
| `KIT_RELEASE_LIVE_VERSION`, `KIT_RELEASE_LIVE_COMMIT` | the release of `KIT_RELEASE_LIVE` |
| `KIT_RELEASE_TRY` | for a build and a trial: a number that is another one at each run, for the choice of a machine |

A command ends all that it began on another machine, also where its own connection is cut. What it leaves at work on this one is ended with it, so it
looks for no connection that others share. The unit that calls `pass` has to end every process that a
killed pass leaves behind, as systemd does by default:

```ini
# kit-release.service. A pass that fails says so at no other place than its unit, so somebody has to hear of it.
[Unit]
OnFailure=tell-the-keeper@%n.service
[Service]
Type=oneshot
TimeoutStartSec=infinity
ExecStart=%h/bin/kit-release %h/kit-release.json pass

# kit-release.timer
[Timer]
OnActiveSec=1min
OnUnitInactiveSec=2min
[Install]
WantedBy=timers.target
```
