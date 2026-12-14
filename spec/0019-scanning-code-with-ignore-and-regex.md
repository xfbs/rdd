---
kind: decision
implemented: "24411ff20d85"
depends:
  - id: "0006"
    hash: "93f9c4f6e62b"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Scanning code with ignore and regex

## Decision

Code tags (rdd-0006) are found by walking the repository with the ignore
crate and matching each text file against the tag pattern with the regex
crate.

The walker is configured to read `.gitignore` files without requiring a git
repository, to read `.rddignore` files as additional ignore files, to visit
hidden files, and to skip `spec/`, `.git/` and the installed skill. Files
with a NUL byte in their first 8 KiB are treated as binary and skipped.

## Rationale

- ignore is the walker used by ripgrep. It implements gitignore semantics
  fully, including nested files and negation, and supports custom ignore
  file names (rdd-0008).
- The regex crate runs in linear time, so no file can make a scan slow.

## Alternatives considered

- **`git grep`**: fast, but needs git and misses untracked files.
- **walkdir with a hand-written gitignore matcher**: gitignore semantics are
  subtle, and getting them wrong would report or miss tags.
