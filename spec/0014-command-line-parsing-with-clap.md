---
kind: decision
implemented: "1fa916788223"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Command-line parsing with clap

## Decision

The command line (rdd-0007) is parsed with clap, using its derive API. The
options and commands are declared as Rust types, and their doc comments
become the help text.

## Rationale

clap is the standard library for command-line parsing in Rust (rdd-0008),
and it is maintained. The derive API keeps each command, its arguments and
its help text in one place, so they cannot drift apart. clap generates usage
errors and help, and exposes the structure of the parsed commands, which the
grouped help output uses.

## Alternatives considered

argh and pico-args are smaller and faster to compile, but give less complete
help and error messages. Parsing by hand needs no dependency, but every
command would need its own validation and help text.
