# Issue Tracker

## Backend

GitHub Issues in `ahrav/factory-runtime`. Every command below carries
`-R ahrav/factory-runtime`.

## The User

In this file "the user" is the repository's owner, the one party that the host
shows as the repository's owner, who is never an agent run, or a party to whom
the owner has delegated what a step asks of the user: its approval, its answer
or its confirmation. Another person who holds the repository is not the user
by holding it, whatever `docs/DECISIONS.md` calls the people who hold it;
whether one may be is open, as that file states. A delegated party never
approves a change of the tracker that it wrote.
Starting a run, or being started, makes no agent run the user. A delegation
is the owner's to make, by name or by a rule for choosing the party, and
holds no wider than the owner made it; no agent makes itself or another run
the user. Every approval, answer or confirmation that a step of this file asks
for is the user's, whatever the step calls it. Before such a step, also where
no create or edit follows it, an agent reads the entry "Every step of the
tracker contract that asks the user holds" of `docs/DECISIONS.md` and every
later entry that changes it, itself or through another entry that does.

## Read Operations

Read an issue or spec, including comments:

`gh issue view -R ahrav/factory-runtime <number-or-url> --comments`

Use `--json title,body,comments,labels,state,url` when structured output is
needed. List existing labels with `gh label list -R ahrav/factory-runtime --limit 200`;
setup never creates one.

Find the issue that carries a work-item marker (see Work-Item Marker below),
including closed ones:

`gh issue list -R ahrav/factory-runtime --state all --search "in:body $MARKER" --json number,title,url,createdAt`

`--search` uses GitHub search, which can lag a few seconds behind a create.
Treat an empty result as "not found yet", not as proof of absence.

## Work-Item Marker

Every body created through this config ends with one line:

`Work item: <spec-or-ticket-slug>-<UUIDv4>`

Generate the UUID per item when the mutation set is drafted, using `uuidgen`,
and show every marker in the mutation preview. Before approval, run the marker search for each marker
and require zero hits; two items in one set must never share a marker. The
random component makes the marker unique even when two items normalize to the
same slug, so a body search on it returns either nothing or exactly that
issue, even when an older issue shares the title. Never reuse a marker across
approval rounds.

## Create A Specification

Create the body file outside the worktree and capture its path:

`BODY_FILE=$(mktemp "${TMPDIR:-/tmp}/issue-body.XXXXXX")`

Write the approved body, ending with its marker line, to `$BODY_FILE`. Hold the
approved title in `TITLE`, then run:

`gh issue create -R ahrav/factory-runtime --title "$TITLE" --body-file "$BODY_FILE"`

Capture the issue URL printed by the command. Remove `$BODY_FILE` on every
success, failure, or ambiguous exit path.

## Create An Implementation Ticket

For each approved ticket, capture a fresh `BODY_FILE` with the same `mktemp`
call, write that body ending with its marker line, hold the approved title in
`TITLE`, then run:

`gh issue create -R ahrav/factory-runtime --title "$TITLE" --body-file "$BODY_FILE"`

Create blockers before blocked tickets so later bodies can link real issue URLs.
Remove each `$BODY_FILE` on every exit path.

## Update Existing Items

Create-only by default. The user's approval of a replacement body covers its
bytes, by naming the body whole or its sha256 computed from the bytes the
preview shows; an approval that names another sha256 is none. A replacement
body links only issues that exist when its set is previewed; an edit that
links an item the set creates goes in a later set, with its own preview and
approval behind the create. The agent that runs the edit
creates a fresh `BODY_FILE` by the `mktemp` call of the create steps, writes
exactly those bytes to it, removes it on every exit path, and checks its
sha256 against the approved body ahead of the recheck of the current body
below, which stays the last read before the edit; an edit whose file differs
from the approved bytes is refused, and the agent stops and reports it.
Revision mode is supported only when the user names an existing issue,
approves the complete replacement body, and the repository config records
this command:

`gh issue edit -R ahrav/factory-runtime <number-or-url> --body-file "$BODY_FILE"`

A replacement body keeps the original marker line. Before running the edit,
read the current body and show it in the preview beside the replacement; that
saved current body is the preimage the recovery step compares against. Read
the body again immediately before the edit command and stop for fresh approval
if it differs from the preimage: `gh issue edit` has no conditional flag, so
this recheck is the only guard against overwriting a change made after the
preview. The window between recheck and edit is the agent's own two
consecutive operations, which is accepted.

## Parent Relationship

Put this section in every child body:

`## Parent Specification`

`<specification issue URL>`

## Blocking Relationship

Put this section in every child body:

`## Blocked By`

Use one issue URL per bullet, or `None (can start immediately)`.

## Agent-Ready State

If no existing readiness label is configured, use
`**Status:** ready-for-agent` in every implementation ticket body.

If this repository configuration names an existing label, omit the body status,
record the label name here as a literal value, hold it in `READY_LABEL` at run
time, and pass `--label "$READY_LABEL"` to `gh issue create` as one argument;
never paste the name into the command text. Never create a missing label
implicitly.

## Mutation Gate

Before any create or edit command, show every title, complete body including
its marker line, label, parent link, blocker edge, and execution order. Require
one explicit user approval for that exact mutation set.

A reference to an item in the same set does not exist until that item is
created. Show it in the preview as the placeholder `<ref: <marker>>`, naming
the referenced item's marker. Approval covers replacing exactly that
placeholder with the created issue URL; any other change to a body after
approval invalidates it.

## Failure Recovery

On partial failure, stop. Report every created issue URL, every uncreated item,
and every item whose outcome is unknown (the command timed out, lost the
connection, or exited without printing a URL). `gh issue create --recover` only
replays the local input; it does not tell you whether the server created the
issue, and there is no idempotency key.

Resolve each unknown item by its marker before resuming:

1. Run the marker search from Read Operations. One hit is that item: record
   its URL and continue. Two or more hits mean the marker was reused: report
   the URLs and ask the user which one to keep.
2. Zero hits keep the item unknown. Search lag has no documented bound, so
   absence from search is never proof that the create failed. Also check
   `gh issue list -R ahrav/factory-runtime --state all --author @me --limit 20 --json number,title,url,createdAt,body`,
   which reads the issue list directly rather than the search index. Resolve
   the item only to an entry whose `body` contains the exact marker line;
   a matching title or creation time alone is not a match.
3. An item still unknown after both checks stays unknown. Report it to the
   user with the marker, the exact title, and the attempt time. Recreate it
   only when the user has looked at the repository and confirms it is absent;
   record that confirmation in the report.

Never recreate an item while its outcome is unknown. Resume only after every
unknown item is resolved, the remaining set is recomputed from the existing
issues, and the user approves that remaining set. Never repeat the full create
loop blindly.

An ambiguous `gh issue edit` (timeout, lost connection, no output) is resolved
by content, not by marker: the issue URL is already known and the marker is
unchanged either way. Re-read the issue with
`gh issue view -R ahrav/factory-runtime <number-or-url> --json body` and compare the
body byte-for-byte with the approved replacement. Identical means the edit
applied. Identical to the approved preimage means it did not apply and the
edit may be retried once. Anything else means the issue changed under you;
stop and show the current body for fresh approval.
