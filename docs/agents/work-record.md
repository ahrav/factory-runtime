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
- Hosted CI runs the README's checks on each pull request. The body names what
  ran beside it, with each command, its result and the head commit.
- `docs/DECISIONS.md` and `docs/decisions/` say what makes "CI is green". The
  latest entry is "The hosted run stands for the other party's run".
- A merge queue lands a ready pull request whose `checks` passed and whose threads are
  answered, by `.github/merge.sh NUMBER`, which refuses a head that is not green at that
  moment. Keep a pull request that should wait as a draft, and land a change of `.github/`
  by that command yourself.
- No merge waits for the owner. A change of `AGENTS.md`, of a decision or of a guide lands by
  the same road, and its entry says what was decided and why.
- Tests are sized by risk, with expectations taken from the requirement, an
  independent model or observable effects.
- For a critical check the pull request's body shows that a plausible broken
  implementation fails it.
- A measured figure enters the pull request's body as text.
- Under "A declared break of replay" a body that changes
  `tests/replay_walk/kept` names the kinds that its line declares and the
  histories they touch.
