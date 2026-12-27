## 2026-12-27: A closed mode keeps a tree out of the channel

**Decision:** `hand-in` and `ship` refuse a tree with a file that other logins may not read, or with a directory below `TREE` that they
may not read or enter. The refusal names the first five entries, their number and the cure. `--open-closed-files` takes the tree as it is.

- **Each host opens what it lays.** A lay gives a new file 644 or 755 and a new directory 755, and the copy in the inbox has those modes for
  its files. A publisher closes a file that must stay with him, and that mark was lost in the copy.
- **`ship` has the same rule.** A file that goes out by `ship` lies open at the same hosts, with `--urgent` at all of them at once, and
  no later call takes it back from a host. The refusal costs the caller one `chmod` or one word.
- **An approved tree that the gate hands in has the same rule and no option.** Nobody looks at that tree again. The pass fails until the
  mode is open, and the approval holds meanwhile, since the digest counts names, bytes and programs alone.
- **The mode of `TREE` itself and of what lies above it does not count.** The call names that directory, which is the word that it leaves.
  `mktemp -d` makes it at 700, and most homes are closed.
- **A tree made at umask 077 is refused.** Its modes look the same as marks. The cure is `chmod -R o+rX TREE`, which makes no file a
  program, so the digest stays.
- **The modes are read behind the digest.** An entry that came during the `hand-in` is in the digest and is looked at, or it is in the
  copy alone and the copy is refused. `ship` looks for the private key first, so nobody is told to open a tree that holds it.
- **Mode bits decide.** An access list that opens a closed file to some login does not count.

**What would change it:** a store whose lays keep the mode of each file.
