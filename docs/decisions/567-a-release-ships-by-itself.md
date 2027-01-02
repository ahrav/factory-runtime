## 2026-12-31: A release that passed its trials ships by itself, and a bad look takes it back

**Decision:** behind the last trial `kit-release` asks the publisher's `ready`, calls `ship` and then `look` in each pass, until the release stands at every
host. The stages are those of `kit-store`: one host first. No session gives a word in between.

- **A bad look is one of four statuses.** Any other end of `look` says nothing. So a script that breaks, or a host that is away, takes back no sound release.
- **A release that was taken back holds every later one until its issue is closed.** A later merge can still have the fault, and no program can tell. A pull
  request with the cure closes the issue by its text, so the ordinary cure needs no other act. The checks of the cure still run then. So the release that was
  taken back, or one ahead of it, is not tried again while `main` has a later commit: the next one is a later commit that is green. A build or a trial that failed holds nothing: no host
  had it.
- **A tried release gives way to a newer green one, twice in a row at the most.** A shipment takes about six hours, so the older one would hold the newer
  one up for that long. Without the bound, a day with many merges would ship nothing.
- **`ship` goes on from any point.** A pass can be killed inside it. The same call is made again, three calls in all, and then the release goes back. From the
  first call on some host can have the release, so it stays in sight until it stands or is back, whatever `off` or a missing command says.
- **`off` does not touch a release that is out.** Its stages go on in the channel in any case, so somebody has to look at it.
- **The program that a host runs is the one that was tried.** Its sum is taken as the build ends, and the kit is held against it ahead of each call.
- **The publisher's commands decide the order of hosts and publisher.** This program asks for four answers alone. The first publisher moves its own machines
  last, behind every host, so a new program that cannot publish never signs a head while a host is on trial.

**Reason:** the shipment was the last act that waited for a session. The seventeen changes behind 0.3.49 had waited for two days.

**What it gives up:** the word of two readers on each build. Each change has its review ahead of the merge, and the trials run on the very programs. A
fault that shows at real work alone meets one host first.

**What would change it:** a release that harmed a second host. The first stage then gets a longer time.
