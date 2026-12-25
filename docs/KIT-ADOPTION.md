# Continuous kit adoption

A publisher releases a complete tree. Each subscribed campaign has one desired
generation. A Temporal workflow starts an attempt on notification, finishes an
attempt already underway and then takes the latest compatible generation.
The workflow uses the deployment queue. The workers of updates keep their own queue.

## What a campaign provides once

Use one store per Temporal namespace. Every deployment worker polling that queue
must see the same store, including the same locks and absolute paths, and run
the same trusted verifier. A host with its own cache and subscriptions uses its
own namespace. This version relies on the publisher to transfer the artifact to
each store and retry a failed delivery. There is no cross-host file service here.

Give the service account a real private directory on a filesystem with atomic
rename, file locks and directory sync. The account and adapters are trusted.
Keep the registry, cache and subscription records under that account alone.
The publisher accepts approved releases only. A digest detects a changed tree.
It gives no permission to run it. Put the trusted verifier and ordinary job
reader outside the store. They must be executable files owned by the account.
Keep jobs, campaign settings, checkpoints, mutable state and logs outside the
release. The tool never modifies those inputs.

A campaign chooses a contract and mandatory checks before subscribing. Names
contain only ASCII letters, digits, underscores and hyphens, up to 96 bytes.
Use one physical absolute path for the root and each adapter, without symlinks.
Use the existing local stack or a configured namespace. Export
`TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` as for the worker of updates.
For a new subscription named `sample/editor` run the following once.

```sh
umask 077
mkdir -p "$ROOT/subscriptions/sample/editor"
printf '%s\n' '{"contract":"v1","checks":["read"]}' >"$ROOT/subscriptions/sample/editor/policy.json"
factory-runtime kit notify sample editor
```

The first notice starts the workflow even before a release exists. It retries
inspection on its timer. Run the deployment worker under the same process
management as other workers.

```sh
factory-runtime kit worker "$ROOT" "$VERIFY"
```


## One call per release

Finish the build before computing its digest. Keep the source unchanged until
publication finishes. Include programs, prompts and runtime dependencies.
The adapter checks that the programs work together. A tree may contain files
and directories only. The digest covers names, contents, empty directories
and whether each regular file is executable.

```sh
digest=$(factory-runtime kit digest "$TREE")
jq -n --arg digest "$digest" --arg now "$(date -u +%FT%T.000Z)" \
  '{kit:"editor",contract:"v1",generation:1,digest:$digest,
    ready_at:$now,checks:["read"]}' >"$FILE"
factory-runtime kit deliver "$ROOT" "$TREE" "$FILE"
```

Use the actual ready time in UTC with three fractional digits. Keep this file
for retries. Deliver seals one copy under `registry/KIT/DIGEST`, records the
desired version for each subscriber, and sends notices. A nonzero exit can
mean partial delivery. The tree is hashed at each call
and refused where it differs from the description's digest, also where the store
already holds that digest. The same call again repairs a missed target or notice.
It cannot repair a refusal: an incompatible release needs a new generation,
and a kit with no subscriber needs one. A duplicate publication is harmless. A new generation must exceed the previous one and retain all
previous checks. A conflicting reuse of a generation is refused throughout
the store. A delivery records its release under a per-kit lock before writing
the subscribers' targets. A new subscriber takes that release on its next
inspection by the worker. The same inspection repairs a missed delivery.
A retry of that release also repairs any targets the first delivery missed.
Pin and inspect consult the store release even if a delivery stopped before
writing a subscriber's target. When a later release replaces it, the store
carries the earlier ready time for subscribers still missing that target.
If a publisher cannot read the subscriber's previous target, the store keeps
the earliest possible deadline until it can identify that target. A caller
already on the preceding release or a newer one keeps its own clock.

A complete newer release that fails the subscriber's contract or required
checks still returns an error. Inspect shows its generation in `incompatible`.
That subscription's new jobs stay on the last release that passed. The next
compatible cumulative generation that passes its exercise clears the mark.
Stale, conflicting or incomplete descriptions leave the target unchanged. Send a refusal to the owner of the incompatible
change. Check the contract before changing state. Breaking migrations,
supervisor replacement, and campaign-specific permissions remain separate
operations. A release that requires earlier migrations cannot skip them.

For a single staged release, `kit publish ROOT CAMPAIGN KIT FILE` writes
one target. It reserves the generation in the store but leaves peers on the
last distributed release. Use the same description and tree to distribute
the staged release. The registry must already hold the matching tree under
`registry/KIT/DIGEST`: publish checks its digest and records nothing without
it. If a campaign requires additional checks, its prior
generation must still be well formed. Only the replacement must pass the
new policy before new jobs start.

`kit notify CAMPAIGN KIT` starts or wakes a subscriber's workflow. Every
started workflow checks again after 30 seconds even without a notice. A check
that fails moves the next one apart, up to 8 minutes, and a notice starts it at
once. A check with nothing to do reads the records and hashes no tree. Workflow
history continues in a new run after 512 events or an earlier server suggestion.

## Selection and use

```sh
factory-runtime kit inspect "$ROOT" sample editor
pin=$(factory-runtime kit pin "$ROOT" sample editor) || exit 1
tree=$(printf '%s\n' "$pin" | jq -er .tree) || exit 1
KIT_PIN="$pin" "$tree/bin/editor" "$job" || exit 1
factory-runtime kit observe "$ROOT" "$READER" sample editor
```

Pin once at each job or instruction boundary. The JSON record gives the
`tree`, `generation` and `digest` from one verified selection. Keep that record
with the job and check the executable it actually loaded. Two generations
can share a digest, so a separate status query can give the wrong generation.
Use `kit resolve` when only the path matters. Keep the returned absolute
path for the lifetime of that operation. An existing job can finish on its
original tree. Keep the old trees while any such job exists.

**A pin is the last release that passed its exercise.** A newer release that is
late, incompatible, failed or under its exercise changes no pin, so a bad
release stops no campaign. Pin and resolve fail in three cases: no release has
passed yet, the campaign's policy no longer permits the one that passed, or its
sealed tree changed on disk. Then keep new work queued and check the subscription.

Inspect reports the desired generation, the copy installed in the host cache,
the active selection, the previous version and the last successful exercise.
An active generation awaiting its exercise is provisional and no job takes it.
On a failed check the previous exercised version is selected again. These fields
say what needs attention:

| Field | Meaning | New jobs |
|---|---|---|
| `failed` | The generation whose build or exercise failed last, or whose exercise is at work. The worker tries it again. | on `exercised` |
| `incompatible` | The newest release misses the campaign's contract or checks. | on `exercised` |
| `overdue` | The target has not passed ten minutes after the earliest release still owed. A new publication cannot restart that clock. | on `exercised` |
| `paused` | No release that passed fits the policy. | stopped |

An attempt is on record ahead of its exercise, so an exercise that ends its own worker counts. Until it
passes, `failed` names it, and `failure` says why: with `interrupted` true the exercise is at work or its
worker was lost. `failure` also holds the first and the last time, the count of attempts and the last words of the
check. `misfit` says what an incompatible release lacks. Both fields are absent where there is nothing to
say. `previous` is the release that passed before the present one, and a failed attempt does not change it.

A host can move to this build at any time. A build from before `failure` refuses a selection that holds one.
Ahead of a return to such a build, let each subscription pass, which clears the field. Where one cannot pass,
remove the key `failure` from its `selection.json` while no worker runs.

`kit status ROOT` prints one such line for each subscription of the store. It
reads the records alone, so it works with no server and no worker. It ends above
0 where a subscription does not read.

The worker verifies the sealed tree before and after each exercise. On
interruption, the next pass checks the existing selection and repeats an
unfinished exercise before taking newer work if the policy still permits it.
An exercise that has ended its worker three times gives way to a newer release
that fits the policy.
If the policy has changed and forbids that exercise, the worker restores the
last exercised selection and tries a compatible successor.
Run
`kit reconcile ROOT VERIFY CAMPAIGN KIT` for the same single pass offline.
It returns zero only when the current target has passed.

## Adapter contract

Each trusted command receives two paths, an instruction file and the path to
write its JSON evidence file. It has 45 seconds. It must tolerate a repeated
call, wait for its own children, return zero only on success, and keep all
exercise outputs separate from campaign data. The instruction has these fields.

```json
{"subscription":{"campaign":"sample","kit":"editor"},"generation":1,
 "tree":"/store/releases/DIGEST","checks":["read"],"purpose":"exercise"}
```

The verifier invokes the selected operation with an isolated input. It must
independently check the executable or instructions it consumed and the
result. Echoing the request cannot establish what ran. The evidence names
the exact subscription, generation, digest and all checks passed.

```json
{"subscription":{"campaign":"sample","kit":"editor"},"generation":1,
 "loaded":"DIGEST","passed":["read"]}
```

The reader receives the same form with purpose `observe`. It reads the
ordinary job's result, including the identity of the code actually loaded.
It must fail when the result is absent, stale or from the exercise. The reader
runs no product job. Its evidence adds the job id, capability and observed
time. Use the actual lowercase SHA-256 in place of `DIGEST` throughout.

```json
{"subscription":{"campaign":"sample","kit":"editor"},"generation":1,
 "loaded":"DIGEST","capability":"read","operation":"job-7",
 "observed_at":"2026-12-23T12:34:56.789Z"}
```

Inspect shows the last matching ordinary receipt in `used`. A successful
exercise alone leaves it empty. A job from an older generation cannot claim
use of a newer one, even if they have the same tree. Bind any finding to the
receipt, observed version, capability and failure signature. When a newer
correction is outstanding, finish its deployment and obtain a new observation
before opening duplicate work.

For the transition from isolated exercises to a live campaign, follow the
factory's [adoption requirements](ADOPTION.md). The model assumes a trusted
adapter and a durable store. A loss of that store requires restoring the
campaign's complete records. The Temporal history does not recreate its files.
