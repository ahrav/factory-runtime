# The work record of a change

A change's work record is its ticket and its pull request's body. Both follow
the rule of the README's section "Public text".

## Risk

Each ticket holds a section `Risk` with four lines, written ahead of any code:

- **Behavior at risk:** the behavior the change can break.
- **A plausible failure:** one concrete way it breaks.
- **The independent check:** the check that catches that failure, run by
  someone or something other than the code under change.
- **Performance budget:** the performance budget the change affects, or
  `none`.

The pull request's body repeats the section, and changes it where the code
shows another risk.

## Verification

- The change is verified at its actual revision, the pull request's head. A
  check run at another revision does not verify it.
- After a fix, the checks the fix affects run again.
- Tests are sized by risk. Their expectations are taken from the requirement,
  an independent model or observable effects, never from the code under test.
- For a critical check, the pull request's body shows that a plausible broken
  implementation fails it.
- A measured figure enters the pull request's body as text.
