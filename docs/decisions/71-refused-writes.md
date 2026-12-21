## 2026-12-21: An update rides out refused writes: one place of the bounds, ends at once, and an end of `request`

**Decision:** one function builds every activity's options from the deadline that bounds it,
the record's due moment: a laying runs to the duty's deadline while that deadline would hand the
duty to the successor, any other laying, the resolution of an address, an install, the
application and the verification to the request's, and the reply, whose equal retry counts
as written, has no bound. No activity has a count of attempts: the engine tries again 1 second
behind the first try, doubling, up to 30 seconds, and the resolution's attempts 1 second apart,
with no growth, so they are tried to within one interval of the request's deadline (issue 120);
an activity's schedule-to-close timeout ends the
tries; where it ends them at the bound, the driver hands the record no end, and the deadline's
timer ends the stage or the holder's turn. An attempt asks for 60 seconds, and one of an
install, of the application and of the verification for 70, and one of the resolution for 5, since the engine counts from the dispatch and the
runner, which still stops a command at 60, from the start. Three kinds of end: tried again (a
system error on the runtime's own files ahead of a command's start or inside a publication, a
file that stands with its sync unconfirmed, a start refused for want of a resource, an install
that failed short of a refusal, a verifier
that wrote no evidence); ended at once, the same at every attempt (a reader's refusal, an entry
that stands at a publication's name, a link where the runtime expects its directory, a holders
file that names no holder of the address, a command that cannot start, a refusal at the target,
an applier that started for an application
and did not pass); and counted (a verifier that judged no, up to 3 runs). The applier starts at
most once across the attempts of an application, which its version names: an attempt that finds
the output log of an attempt whose instruction states that version, or states none, under
the application's directory starts nothing. `request` waits no longer than the request's
deadline and 12 seconds, and ends at status 3 where the outcome is not known; the update goes on
behind it. The working values: 1 second, doubling, 30 seconds, and 1 second with no growth for
the resolution; 60 and 70 seconds an attempt; 12
seconds of `request`'s wait; 3 judged runs.

This changes the entry "The target admits by version, in one step with the change" on one
point: an install has no count of attempts. It is tried until the request's deadline, since an
install that runs twice stores one version, and ends at once at a refusal or at a command that
cannot start. Where that entry reads "an install with its attempts spent", an install that
never passes leaves the duty moving to the request's deadline, and its entry in the record
reads `open` there, as an application's does that the deadline comes over. And where the duty
moves over an open application, as that entry has it, the next holder's application is another
application, under the next version, and starts its applier once.

**Reason:** a write that the file system refuses for a while, as a directory that takes no name,
ended the first increment's update for good: the application at its one attempt, the laying,
the verification and the reply at their three, spent inside three seconds, and `request` waited
with no end. The engine's own retries and timers carry the tries with no loop, sleep or store of
the runtime's, and the record's deadlines bound them, so a stage ends by its deadline and no
earlier; an end that every attempt meets ends at once rather than at its deadline.

**What would change it:** a target whose applier may run twice, which lets the application be
tried behind a start; a measured cost of the engine's spacing against a deadline of a few
seconds; or a caller that needs `request` to join an open update.
