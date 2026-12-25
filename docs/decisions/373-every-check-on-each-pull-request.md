## 2026-12-25: The one hosted job of a pull request runs every check, whatever the change

**Decision:** this entry changes "A pull request takes one hosted job, which runs the
parts its change can reach" (docs/decisions/373-one-hosted-job.md). The one job, its
steps beside each other and its cache stay. `.github/reach.sh` goes, so each pull
request's `checks` runs the stack's cases, the walks and the kit store's tests as well
as the plain checks.

**Reason:** the owner asks that slow suites run beside each other and that every check
still runs on each pull request. A change that a wrong line of the table let through
would have been found on `main`, behind the merge. Three whole runs of the job for pull
requests took 11 to 18 minutes on 25 December (51777323744, 51776537287 and
51774504944).

**The price:** a change of a document alone takes those minutes in place of about 4.

**What would change it:** the owner's word that a pull request may leave a part out.
