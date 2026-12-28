## 2026-12-28: The store's own update brings the new reader, and no `setup` runs on a host that stands

**Decision:** each host gets the build that reads [direct releases](493-a-direct-release.md) as it gets every build: as a release of the kit
`kit-store`, through the stages of that kit, on the host's own timer. A new join comes by a new word, `enroll`, which runs no pass and asks systemd
for nothing. The first direct release ships once each machine that can publish and each target reads the class.

**What the calls of today do on a host that stands**

| Call | The store's program | The timer | Releases |
|---|---|---|---|
| `setup`, by hand or by `on-host.sh` | stays, unless it cannot read the head | is enabled and started, also where somebody had stopped it | one pass takes all that waits, for every campaign |
| `join` | stays | stays as it is | the same pass |
| a release of `kit-store` | is replaced behind two tests of the new build, and comes back where its first pass fails | stays as it is | none beside the timer's own passes |

The first two rows were tried on made hosts. A second `setup` asked a made `systemctl` for `daemon-reload`, `enable` and `start` of the timer. A
`join` of one campaign brought another one of the same host its waiting release, and so did a `setup`. A `setup` by the build of `main` left the
program of a store that ran the build which most hosts have. So a `setup` brings no reader, and it ends a hold that stands as a stopped timer.

**The steps**

1. **Look, and change nothing.** For each host: the build and the `form` in its report, whether its timer is enabled and active, the freeze, the
   faults and the campaigns that hold. For each machine that can publish: which program its `advance`, its `gate` and its hands start. The
   answers go into the inventory whose digest the first manifest names.
2. **Build once.** Both processors, from the head that was reviewed, with the SHA-256 of each program on record. A rehearsal takes made hosts
   of this build and of the earlier one through every case of the class.
3. **Ship it as `kit-store`,** by the session that keeps the live channel, with that kit's stages. A host does nothing else. One whose timer is
   stopped takes nothing, stays below the floor, and is named. Whoever ends that hold starts the timer, and the reader comes with the next passes.
4. **Give each publishing machine the program,** the one that stands ready for a takeover too. A rename puts it in place, and a pass at work ends on
   the bytes that it began with. No timer is stopped or started. Until step 6 both programs sign the same head.
5. **Enroll each new component.** `kit-store enroll JOIN.json`, and `on-host.sh HOST enroll JOIN-DIRECTORY` from the publisher's machine, write the
   join and the tests that it names. The campaign's launchers stay as they are until an activation. A kit that the host has already needs no new join.
6. **Ship the first direct release.** The program refuses while a report of the last 72 hours lacks `form`, and names each target whose
   report lacks the reader's form. This head is the first one with the new field, so nothing of the class can arrive ahead of it.

**What keeps the path shut meanwhile:** a host installs a release of this class from a row with `direct` alone, and no head has one before step 6.
A freeze of the kit shuts it afterwards. No other kit waits for any of this, and each build that runs today goes on reading the head.

**A new host** gets its store by `setup` from the publishing machine, as today. There the timer and the first pass are meant. Behind step 4 that
program reads the class. So a new host runs the active release behind its first pass, and one that is only installed stays out of use there too.

**The way back**

- **Ahead of step 6:** ship the earlier tree of `kit-store` again, and put the earlier program back at the publisher. `leave` the enrolled joins
  first. An earlier build reads the record of such a join and passes over `fallback`, which was tried.
- **Between step 6 and the first activation:** `stop` takes the field out of the head, and the same holds again.
- **Behind the first activation** the publisher goes forward alone, since an earlier program signs nothing there. A host can go back. It keeps the
  release that it selected, takes no later one of the class, and is named.

**Reason:** the store's own update is the one road that replaces the program, tests it twice on the host, and comes back by itself. The release is
pinned by its signed digest, and it activates nothing until a head has the new field. A second installer would need the same tests. The reader is no
communication component, so its stages delay no message: they end ahead of the first direct release.

**What would change it:** a reader that has to reach a host whose timer is stopped and must stay so. That needs a call which lays a named program,
runs the two tests, and starts nothing.
