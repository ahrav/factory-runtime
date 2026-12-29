## 2026-12-29: The same call finishes a `setup` or a `remove` that was cut off

**Decision:** a `setup` that was cut off while it made the store, and a `remove` that was cut off while it deleted the store, are finished by the same
call. `remove` also ends such a `setup`, and `setup` starts anew behind such a `remove`.

- **`.config.json` in place of `config.json` marks a store that is being made or deleted.** `setup` writes the settings of a new store there ahead of
  its directories, and renames the file to `config.json` once the store's program stands. `remove` renames it back once every campaign has left and no
  job reads from the store, and then deletes the store's directories. Earlier builds count both names as the store's own.
- **The next `setup` takes away what the store has there and starts anew. The next `remove` deletes it.** Both take the names of the store alone, so a
  file of another hand beside them stays.
- **A pass, a `join` and a `leave` fail where `config.json` is missing.** So no campaign joins a store without a program, or one that is being deleted.
- **The mark counts where it reads as settings, `pass.lock` stands beside it, and no join is on record.** Both calls make these three so. In any other
  directory they do what they did before, with one exception: `setup` also takes one with `pass.lock` and unfinished copies of the settings alone.
- **`setup` marks a new directory only behind a listing without an error.** The mark lets `remove` delete each name of the store, and a file of another
  hand can have such a name. Where the listing fails, `setup` goes on without a mark, as before.
- **What is missing without the mark is a fault as before.** `remove` refuses a store whose records of joins are lost, since the launchers can still
  stand in the campaigns' places.
- **`leave` ends a join that got no store.** A `setup` that was cut off in a join with links leaves such a record, and so does a `join` that fails at
  its second link. `leave` failed there at the file that marks linked trees, and `remove` failed with it.
- **`leave` names the store of its records ahead of copying them.** Where a `leave` was cut off between two copies, the next `remove` took them for
  records of an early build, which name no store, and left them.

**Reason:** a `setup` that was killed on a new host could leave a directory that the next `setup` refused and that `remove` could not end. A `remove`
that was killed while it deleted the store could leave one that the next `remove` could not end. A person had to delete it by hand, and to know that
no launcher leads into it.

**Not taken:**

- `config.json` ahead of the directories, without a mark. A `join` then goes through in a store without a program. Its check ends at 127, the host
  reports a failed trial, and `advance` stops the release for every host.
- A `remove` that goes on wherever the records of joins are missing. It deleted a store whose records had been moved aside, while the launchers stood.
- A mark under a new name, `config.json.unfinished`. An operator's file of that name in a store that stands was lost with the next `remove`.
- A `remove` that ends an empty directory, or one with an empty `pass.lock` alone. It took the directory from under a `setup` that had just begun.
- The same for a `join`, a `leave` and a renewed `join`, with what the host reports in between. That form was built. It added 3,354 lines, and its
  reviews had not ended. The owner cut the change to `setup` and `remove` on 29 December 2026. The branch `lead/a-cut-off-call-full-form` keeps that
  form, and #507 names what it cures.
- The count below in CI. It needs `strace`, which adds a package to what a job trusts (`docs/TRUST.md`).

**What was measured,** on aarch64 Linux with a debug build and without units. The first call is killed ahead of each of its file changes, one run for
each. The calls behind it have to end as they do where the first call was never made, or was made whole. That covers what the campaign starts, what
`status` and the host's report say, where the campaign's link leads, which files stand and which records `leave` kept. A `remove` may also say that
`config.json` is missing where nothing of a store is left. The table gives the places that ended otherwise.

| Killed | Then | `main` at `7afa6d24` | This change |
|---|---|---|---|
| `setup` on a new host | `setup`; `remove` | 18; 39 of 303 | 0; 0 of 306 |
| `setup` on a store that stands | `setup`; `remove` | 0; 0 of 158 | 0; 0 of 158 |
| `remove` of a store without a campaign | `remove`; `setup` | 18; 0 of 61 | 0; 0 of 63 |
| the same with a file of another hand beside it | `remove`; `setup` | 18; 0 of 61 | 0; 0 of 63 |
| `remove` with a campaign | `remove`; `remove` and `setup` | 32; 32 of 165 | 0; 0 of 167 |
| `remove` with a campaign that went back a release | `remove`; `remove` and `setup` | 30; 30 of 203 | 0; 0 of 205 |

`cargo test -p kit-store --test host cut::count -- --ignored --nocapture` runs this count. It needs `strace` and takes about twenty minutes of
processor time. Its last rows start from a `setup` or a `remove` that was cut off before and kill the next call as well. 0 of their 1,976 places end
otherwise. `FAULT=error=EIO` in front puts a disk error in place of the kill. 98 of the 1,924 places of the table then ended otherwise in one
run and 96 in another. On `main` it was 301 of 1,902.

**What stays,** as on `main`:

- A `setup` that was cut off ahead of its mark, and a `remove` that was cut off behind the deletion of its mark, leave nothing of a store. The
  directory is empty, or it has `pass.lock` and unfinished copies of the settings, such as `..config.json.new-4711`. `setup` takes it unless a file
  of another hand lies there. `remove` says that `config.json` is missing.
- In a new directory that cannot be listed (mode 0300) `setup` leaves no mark. Behind one that was cut off there both calls end as before.
- A umask that takes rights from the owner ends `setup` with an error. Behind 0222 the next calls fail until somebody changes the modes of what it
  left. Behind 0444 a directory that `setup` made itself has no mark, and somebody has to delete it by hand.
- The next `setup` keeps the link `words` of a `remove` that was cut off. A hold that a campaign has there stays in force, so `setup` can end
  otherwise than behind a `remove` that went through.
- A `setup` right behind a `remove` that was killed while a campaign left finds `config.json`, and it renews the store. In 4 of
  372 places it then fails with `missing previous publication`. On `main` it fails in 8 of 368. In 120 of the 205 with a campaign that went back a
  release, that campaign still runs the release that it went back to, and `status` calls it the newest. On `main` it is 135 of 203. `remove` and
  then `setup` ends well from each of these places.
- The 98 places of the disk error: in 31 a release met the error in its check, and a later pass tries it again. In 65 the last report of a `remove`
  was not sent. The call says so, and `forget` takes the host out of the channel. In 2 an unfinished file could not be deleted, and `remove` names it.
- A kill can leave a hidden file beside a campaign's program or in the directory of the units. It can also leave an empty directory, or one with a
  hidden file, below the records that `leave` keeps.

**What would change it:** a host where a `join` or a `leave` that was cut off costs somebody work. The branch then has the parts and their cases.
