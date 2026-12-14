---
kind: decision
implemented: "6f85d0d0b913"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Command-line parsing with clap

## Decision

The command line (rdd-0007) is parsed with clap, using its derive API. The
options and commands are declared as Rust types, and their doc comments
become the help text.

## Rationale

- clap is the de facto standard for command-line parsing in Rust
  (rdd-0008), and is maintained.
- The derive API keeps each command, its arguments and its help text in one
  place, so they cannot drift apart.
- It generates usage errors and help, and exposes the parsed command
  structure, which the grouped help output uses.

## Alternatives considered

- **argh** and **pico-args**: smaller and faster to compile, but with less
  complete help and error messages.
- **Parsing by hand**: no dependency, but every command would need its own
  validation and help text.
