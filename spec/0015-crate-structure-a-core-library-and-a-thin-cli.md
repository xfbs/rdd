---
kind: decision
implemented: "44d5392d6845"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Crate structure: a core library and a thin CLI

## Decision

The code is a Cargo workspace (rdd-0008) of two crates:

- `rdd-core`, a library that loads a repository, parses documents, answers
  queries over the graph and plans changes. It does not print anything and
  does not read the environment.
- `rdd-cli`, which builds the `rdd` binary. It parses the command line
  (rdd-0007), runs the core, and renders the results as text or JSON.

The CLI reads its surroundings, such as the working directory, standard
input, whether output is a terminal, and the editor, through one value that
tests can replace. Every command can then be run in a test against a
temporary repository.

Errors are typed with thiserror in the core, so that callers can tell them
apart, and carried with anyhow in the CLI, where they are only reported.

## Rationale

- The core can be reused by later front ends, such as a terminal graph
  viewer, without depending on the command line.
- Keeping input and output out of the core makes it testable without
  processes or terminals.
- Two crates are enough. Splitting the core further would add boundaries
  without a second user for them.

## Alternatives considered

- **A single binary crate**: simpler, but every test would go through the
  command line, and a second front end would have to copy the logic.
- **Running the binary in tests**: tests the real process, but is slower
  and cannot replace the editor or standard input as easily.
