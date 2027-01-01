# 593: A process that does not answer is no fault of a release

1 January 2027

## Decision

The self-test of the store's own program passes where a process of another job is the only thing that keeps its temporary store from being
removed. Any other reason fails it as before.

## Reason

Release 0.3.297 stood at 25 hosts when one host reported its self-test as failed, and the channel took the release back. A job of that host
starts and ends processes of 7 GB, and the kernel can hold back for some seconds what such a process has open. The store waits three seconds
for each process and then removes nothing, since it does not know what that process reads. The cleanup in the self-test allowed for that. The
removal at its end did not.

The store remembers such a process for the whole run. So a self-test whose cleanup met one failed at its removal too.

A longer wait was not taken: a process can hold the answer back for a minute, and a self-test has a limit of its own.

## What would change it

A release whose removal is broken, and that passed its self-test since a process did not answer. The tests of the store and the rehearsals
ahead of each release try the removal on hosts of their own.
