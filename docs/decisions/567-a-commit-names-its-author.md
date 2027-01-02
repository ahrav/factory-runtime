# 567: A commit names the model that wrote it

2 January 2027

## Decision

Each commit has a line `Written-by: MODEL`. A hook of the repository writes it from the session that commits.

## Reason

A release of `kit-store` goes to every host with no session in between. Its publisher asks for a reader of another maker than the author's on
each change, and the reader at the code host gives that word at the last head of a pull request. All commits here come from one shared
login, so the publisher could not tell who wrote one. The reader at the code host is of OpenAI: for a change that a model of OpenAI wrote he is
no second maker.

- **A line in the commit, and no list beside the repository.** It goes with the commit into each clone, and the author writes it.
- **A commit without the line stops the release, and no check.** A reader of the built programs then gives the word. A check that turns such a
  pull request red would stop a person who commits too.

## What would change it

A login for each maker, or a signature that names the model.
