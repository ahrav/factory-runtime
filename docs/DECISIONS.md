# Decisions

Each decision that stands has a file of its own under [decisions/](decisions/), named
`<issue>-<subject>.md`. It has a heading with its date in UTC, then `Decision`, `Reason` and `What would
change it`. A change of the project adds its decision in the same pull request.

A later decision that changes an earlier one names it and changes its file, or removes it where
nothing of it stands. The history of `docs/decisions/` keeps the earlier text. Every decision ahead of 26
December 2026 that is about the Temporal part stands at the tag `temporal-part`.
