## 2026-12-29: The store's own update brings the reader of a direct release, and `enroll` adds a kit to a host that stands

**Decision:** each host gets the build that reads [direct releases](493-a-direct-release.md) as it gets every build: as a release of the kit
`kit-store`, through the stages of that kit, on the host's own timer. A new join comes by `enroll`, which runs no pass and asks systemd for
nothing. The first direct release ships once each machine that can publish has the program, and each target reads the class or is fenced by name.

**What each call does on a host that stands**

| Call | The store's program | The timer | Releases |
|---|---|---|---|
| `setup`, by hand or by `on-host.sh` | stays, unless it cannot read the head | is enabled and started, also where somebody had stopped it | one pass takes all that waits, for every campaign |
| `join` | stays | stays as it is | the same pass |
| `enroll` | stays | stays as it is | none. The next pass of the timer looks for them |
| a release of `kit-store` | is replaced behind two tests of the new build, and comes back where its first pass fails | stays as it is | none beside the timer's own passes |

The first two rows were tried on made hosts. A second `setup` asked a made `systemctl` for `daemon-reload`, `enable` and `start` of the timer. A
`join` of one campaign brought another one of the same host its waiting release, and so did a `setup`. A `setup` by a later build left the
program of a store with 0.3.26 in its place. So a `setup` brings no reader, and it ends a hold that stands as a stopped timer.

This says how the reader comes. A host whose publisher lost the key, or had it stolen, needs a `setup` all the same, since
[nothing else leads it to the new key](468-a-lost-publishing-machine.md).

**The steps**

1. **Look, and change nothing.** For each host: the build and the `communication` in its report, whether its timer is enabled and active, an
   `ExecCondition` of `kit-store.service`, the freeze, the faults and the campaigns that hold. A stopped timer and such a condition are both a
   hold. For each machine that can publish: which program its `advance`, its `gate` and its hands start.
2. **Build once.** Both processors, from the head that was reviewed, with the SHA-256 of each program on record.
3. **Ship it as `kit-store`,** by the session that keeps the live channel, with that kit's stages. A host that holds takes nothing and is named. Its
   reader comes with the passes behind the hold.
4. **Give each publishing machine the program,** the one that stands ready for a takeover too. A rename puts it in place, and a pass at work ends on
   the bytes that it began with. No timer is stopped or started. Until step 6 both programs sign the same head.
5. **Enroll each new component.** `kit-store enroll JOIN.json`, or `on-host.sh HOST enroll JOIN-DIRECTORY` from the publisher's machine. A launcher of
   the join starts the campaign's own program until a release has passed. A kit that the host has already needs no new join. Where a direct release of
   the kit is active by then, the launcher starts releases of the store alone, and the campaign needs no program of its own.
6. **Ship the first direct release.** The program refuses while a report of the last 72 hours comes from a build that refuses a head with an unknown
   field. It names each target that has no reader, and `--fence` lets the release go without that one. This head is the first one with the new field.

**What keeps the path shut meanwhile:** a host installs a release of this class from a row with `direct` alone, and no head has one before step 6.
No other kit waits for any of this, and each build that runs today goes on reading the head.

**A new host** gets its store by `setup` from the publishing machine. There the timer and the first pass are meant. Its reader is the program of step 4.

**`enroll` takes no join with a unit.** A drop-in of a unit needs `daemon-reload`, which reads each unit of the login anew. `enroll` also renews a join
that stands, such as one whose `go` ends, and the release that waited comes with the next pass.

**The way back**

- **Ahead of step 6:** ship the earlier tree of `kit-store` again, and put the earlier program back at the publisher. An enrolled join can stay, since
  an earlier build reads it. A `leave` gives the campaign its own program back.
- **Between step 6 and the first activation:** `stop` takes the release out of the head with the new field, so an earlier publisher signs that head
  again. Until that `stop` it signs nothing for any kit of the channel.
- **Behind the first activation** the publisher goes forward alone. A host can go back to an earlier build. It takes each release that stands, and
  installs none ahead of that.

**Reason:** the store's own update is the one road that replaces the program, tests it twice on the host, and comes back by itself. It activates
nothing until a head has the new field. The reader is no communication component, so its stages delay no message: they end ahead of the first
direct release.

**What would change it:** a reader that has to reach a host whose timer is stopped and must stay so. That needs a call which lays a named program,
runs the two tests, and starts nothing.
