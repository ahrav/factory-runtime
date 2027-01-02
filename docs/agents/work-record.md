# The work record of a change

A change's work record is its ticket and its pull request's body. Both are public text, and the README's part
"Public text" holds for them.

## Risk

Each ticket holds a part `Risk` with four lines, written ahead of any code, and the pull request repeats them:

- the behavior at risk;
- a plausible failure;
- the independent check that catches it;
- the performance budget that the change affects, or `none`.

## Verification

- The change is verified at the pull request's head, and the affected checks run again behind a fix.
- [How a change lands](../decisions/436-how-a-change-lands.md) says what makes a head green.
- Tests are sized by risk. Their expectations come from the requirement, from an independent model or from
  effects that a user can see.
- For a critical check the body shows that a plausible broken build fails it.
- A change of a record that hosts keep is tried on a store of the build before, and back.
- A measured figure enters the body as text.

## Author

Each commit has a line `Written-by: MODEL` at its end, with the model that wrote it, as its provider names it. `hooks/prepare-commit-msg`
writes the model of the session onto each new commit whose message stands in the call, by `-m` or `-F`. A session that commits the work of
another model writes that one's name itself, one line for each model.

The hook adds nothing to a message from an editor, an amend, a rebase, a cherry-pick, a squash or a merge, so there the author writes
the line himself, by `git commit --trailer`. `git commit --amend -m` takes the earlier message away with its line. `git cherry-pick -n` leaves no
trace, so a session that commits behind it adds the line of the one who wrote the change. A merge that git makes by itself needs none.

The publisher of `kit-store` reads these lines. A change goes out by itself only where a reader of another maker than its authors' has read
the last head of its pull request whole. Where a commit names nobody, the release waits for a reader of the built programs.
