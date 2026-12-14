---
kind: decision
implemented: "f167a40f08b9"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Crate structure: a core library and a thin CLI

## Decision

The code is a Cargo workspace (rdd-0008) of two crates. `rdd-core` is a
library that loads a repository, parses documents, answers queries over the
graph and plans changes. It prints nothing and does not read the
environment. `rdd-cli` builds the `rdd` binary. It parses the command line
(rdd-0007), runs the core, and renders the results as text or JSON.

The CLI reads its surroundings, such as the working directory, standard
input, whether output is a terminal, and the editor, through one value that
tests can replace. Every command can then be run in a test against a
temporary repository.

Errors are typed with thiserror in the core, so that callers can tell them
apart, and carried with anyhow in the CLI, where they are only reported.

## Rationale

Later front ends, such as a terminal graph viewer, can reuse the core
without depending on the command line. Keeping input and output out of the
core makes it testable without processes or terminals. Two crates are
enough. Splitting the core further would add boundaries without a second
user for them.

## Alternatives considered

A single binary crate is simpler, but every test would go through the
command line, and a second front end would have to copy the logic. Running
the binary in tests exercises the real process, but is slower and cannot
replace the editor or standard input as easily.
