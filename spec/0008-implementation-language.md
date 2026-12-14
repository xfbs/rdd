---
kind: decision
implemented: "407bd4e6d5f5"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
---

# Implemented in Rust

## Decision

`rdd` is written in Rust and distributed as a single binary.

## Rationale

A single static binary is easy to install on developer machines, in CI and
in agent sandboxes, with no runtime to provision. Scanning a repository for
code tags on every run needs to be fast. The ecosystem covers what is
needed: argument parsing, YAML, gitignore-aware directory walking, and
terminal UI libraries for a later graph viewer.

## Alternatives considered

Go is equally suitable for distribution and speed. It was not chosen, by
preference.
