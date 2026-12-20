# Spend

The limit is the one the section "Ownership and autonomy" of `AGENTS.md` sets:
"Do not commit to spend above [$1M total]."

The record of what is provisioned and of its running cost, which that section
asks for, is kept by the project's maintainers outside this repository,
because every text of the repository is public (see the README's section
"Public text").

In this file "the project's maintainers" are the people who hold the
repository, never an agent run.

An agent reads the current total from the maintainers' record before it
commits to a cost, and commits to none while it cannot read that total. An
agent that provisions a resource or commits to a cost tells the project's
maintainers at the time it commits, in a report that is not public, the kind
of resource, any one-time charge and its running cost, and the maintainers
enter it in the record. The agent writes no account, no resource name and no
amount into a file of this repository or into a public text such as a ticket,
a pull request or a comment.

This file holds no amount beside the section's figure, no account and no
resource name.
