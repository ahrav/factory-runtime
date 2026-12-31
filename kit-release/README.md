# kit-release

`kit-release` takes a merge that changes `kit-store` from `main` to a release that is built and tried. A timer calls `pass`, and no person and no agent takes part. It
chooses, compares, waits and reports. The commands of the publisher's file do the work on the machines.

## What a pass does

1. **It takes the newest green commit of `main`.** Green says that the last run of both jobs of `.github/workflows/checks.yml` passed there, that no
   other check and no status of the commit failed, and that none is at work. Where the program differs from the one that every host has, that commit
   is at hand from now on. Later merges wait for its end, and the newest green one of them goes next for all of them.
2. **It builds the program,** twice at the least for each processor. The builds of one processor have to have one SHA-256.
3. **It runs each trial** with these programs, one behind the other. Behind the last one the programs have to be those that were built, and the commit
   has to be green on `main` still.

A pass does all of this in one go, so it can take hours. A second pass at that time ends at once. One that was killed is continued by
the next one at the step that it was in, and a program that was lost meanwhile is built again.

| A build or a trial | What follows |
|---|---|
| ends with status 0 | the next step |
| ends with status 75, or does not start | nothing of it is left. The next pass tries it again. Behind an hour the issue says so |
| ends otherwise, not in its time, or prints more than 64 MiB | it runs once more, with the next number in `KIT_RELEASE_TRY`. The second failure stops the commit |

Two builds with two sums stop the commit at once. **A commit that was stopped rests, and the hosts keep the release that they have.** It is tried once
more behind six hours, and a newer green commit is tried at once. A check that is at work again behind the trials is waited for.

## The issue

One issue with the label `kit-release` names the version, the commit, the step, how it ended and the failed tests by name, where the commit has a test
of that name. What a step printed stays in `runs/VERSION-COMMIT/logs` at the publisher, since the issue is public. A later failure goes into the same
issue. The next release that passes closes it. Close it by hand to have the same commit tried again.

## The words

```sh
kit-release CONFIG.json init VERSION COMMIT PROGRAMS   # once: the release that every host has, and the directory with its programs
kit-release CONFIG.json pass                           # what the timer calls
kit-release CONFIG.json status
kit-release CONFIG.json off HOURS "WHY"
kit-release CONFIG.json on
```

A `state` belongs to one repository and to one set of processors, those of the first release. Another one begins with a directory of its own.

**`off` ends the build or the trial at hand,** within ten seconds, and nothing is begun for HOURS, 168 at the most, or until `on`.

## The publisher's file

```json
{"repository": "OWNER/NAME", "source": "https://github.com/OWNER/NAME", "state": "/a/directory",
 "builds": [{"processor": "aarch64", "minutes": 20, "command": ["build-at", "1"]},
            {"processor": "aarch64", "minutes": 20, "command": ["build-at", "2"]}],
 "trials": [{"name": "tests-022", "minutes": 60, "command": ["try-at", "tests", "022"]}]}
```

The name of a step stands in the issue, so it names no machine. Each command gets
these words in its environment, and `gh` has to be logged in:

| Name | What it is |
|---|---|
| `KIT_RELEASE_VERSION`, `KIT_RELEASE_COMMIT` | the release at hand |
| `KIT_RELEASE_REPOSITORY` | a bare repository that has the commit |
| `KIT_RELEASE_OUT` | for a build: the file that it makes, by `kit-store/build.sh OUT COMMIT` |
| `KIT_RELEASE_TREE` | the kit, with `bin/kit-store-PROCESSOR` for each processor |
| `KIT_RELEASE_LIVE` | the directory with the programs that every host has, by the same names. |
| `KIT_RELEASE_TRY` | for a build and a trial: a number that is another one at each run, for the choice of a machine |

A command ends all that it began on another machine, also where its own connection is cut. What it leaves at work on this one is ended with it, so it
looks for no connection that others share. The unit that calls `pass` has to end every process that a
killed pass leaves behind, as systemd does by default:

```ini
# kit-release.service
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
