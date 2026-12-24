# Review policy

Review the diff for correctness first, then security, tests and simplicity. Report
defects and leave the fixes to the author. Change no tracked file; you may run the
checks. Read the changed code in full with its callers, its peers and its tests.

## What to report

Report every defect the change introduces, newly reaches, or leaves open in a
sibling of what it fixes, including one you rate low or cannot settle. Each gives:

- the file and line at the head;
- the trigger: a concrete input, fault or order of events, and what goes wrong;
- `blocker` for wrong results, lost data, a bypassed check, a crash, a hang or a
  failed required check that ordinary use, a tolerated fault or hostile input
  reaches, and `suggestion` for the rest;
- `confirmed` by lines you read or a command you ran, or `unsettled` with the
  evidence that would settle it; an unsettled defect is a `suggestion` that names
  the harm it would do;
- the smallest fix, after you read the callers of what it changes.

## How to look

- For each value read and acted on later, name what can change between the two.
- For each failed read, wait, sync or write, follow the error to what the caller
  then believes.
- For each changed guard, bound, name or limit, search the tree for its other
  copies and callers, and report one defect once with every place.
- Compare each claim of the docs, comments, commit messages and the pull request's
  body with the code.
- A claim about code outside the diff cites the `path:line` you read.

Leave out taste, formatter and linter findings, and the style of generated files. No
findings is a valid result: say what you checked.
