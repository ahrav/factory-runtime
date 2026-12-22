## 2026-12-22: A take is ridden out as a making is, a failed look is an error of its path, and a report that cannot be read is no failed end

**Decision:** nine rows that the reviews of the refused writes and of the hold
on a result's path left are repaired by one rule: what time can cure is tried
again where no command started, and what was not read is told as not read. The
rows stand on issues 144, 147 and 107. Four choices in them are this change's:

- A further try of an application's take puts the hold's own line anew in the
  place of the one that stands, by a staged file synced and renamed over it. It
  does not free the path first. Behind the staged file's sync it looks again and
  renames under a lock of `holds`, and a release looks and removes under the
  same lock, so neither acts on a later request's hold. The lock is taken by a
  call that does not wait, so while a release hangs there the others of its
  directory fail and are tried again: an activity's thread holds one of the
  worker's slots until its work returns, and no timeout interrupts a lock call
  that waits. A laying or an application that ends at an entry at the result's
  path tries such a refused removal alone again, up to 20 times at 50
  milliseconds, since no reply follows where its update has ended.
  This changes the entry of
  issue 77, "One update holds a result's path, from its take to its reply",
  whose release took no lock and could remove a later holder's hold where it hung.
- An entry of `assignments` that is no directory does not refuse a `request`:
  no instruction can stand under it.
- A worker ends at its start under a umask that takes off an owner bit. One
  whose host does not report its umask starts, since it cannot tell what that
  takes off. The kernel still applies it, so such a worker under a
  umask that masks an owner bit can make entries that it cannot use.
- The command behind an application's take has what the take left of the
  attempt's 60 seconds, where the entry of issue 126 did not take that off.

A report that does not decode changes what the task that reads it commands, so
an update whose history holds one does not cross this change in either
direction behind that task; no path for the earlier reading is written.

**Reason:** each fault either spent an attempt with no command run, hid a
conflict or a held path behind an error that is tried again, or was told as an
end that nobody had seen. A sync that returns 0 behind one that failed says
nothing of what the failed one lost, so the take's line is written again.

**What would change it:** a system error that time does not cure and that the
tree reads as one that it can; or a server that hands an activity's failure
details on in another encoding.
