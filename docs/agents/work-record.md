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
