---
kind: decision
implemented: "b9a13a4dc976"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
---

# Implemented in Rust

## Decision

`rdd` is written in Rust and distributed as a single binary.

## Rationale

- A single static binary is easy to install in developer machines, CI and
  agent sandboxes, with no runtime to provision.
- Scanning a repository for code tags on every run needs to be fast.
- The ecosystem covers what is needed: argument parsing, YAML, gitignore-aware
  directory walking, and terminal UI libraries for a later graph viewer.

## Alternatives considered

- **Go**: equally suitable on distribution and speed; not chosen by
  preference.
