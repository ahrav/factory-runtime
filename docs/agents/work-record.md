# The work record of a change

A change's work record is its ticket and its pull request's body. Both are
public text, and the README's section "Public text" holds for them.

## Risk

Each ticket holds a section `Risk` with four lines, written ahead of any code:

- the behavior at risk;
- a plausible failure;
- the independent check that catches it;
- the performance budget the change affects, or `none`.

The pull request's body repeats the section and changes it where the code
shows another risk.

## Verification

- The change is verified at its actual revision, the pull request's head, and
  affected checks are rerun after a fix.
- The pull request's body names the head commit its checks ran at, with each
  command and its result.
- These results alone do not make "CI is green": `docs/DECISIONS.md` says what
  does, in the entry "What "CI is green" means while no hosted check runs the
  project's checks" and in every later entry that changes it, itself or
  through another entry that does.
- Tests are sized by risk, with expectations taken from the requirement, an
  independent model or observable effects.
- For a critical check the pull request's body shows that a plausible broken
  implementation fails it.
- A measured figure enters the pull request's body as text.
- Under "A declared break of replay" a body that changes
  `tests/replay_walk/kept` names the kinds that its line declares and the
  histories they touch.
