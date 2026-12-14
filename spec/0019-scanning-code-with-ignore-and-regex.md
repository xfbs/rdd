---
kind: decision
implemented: "1b9cd907b75e"
depends:
  - id: "0006"
    hash: "226342b3effc"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Scanning code with ignore and regex

## Decision

Code tags (rdd-0006) are found by walking the repository with the ignore
crate and matching each text file against the tag pattern with the regex
crate. The walker reads `.gitignore` files without requiring a git
repository, reads `.rddignore` files as additional ignore files, and visits
hidden files. The directories that the scan skips are filtered out of the
walk.

## Rationale

ignore is the walker that ripgrep uses. It implements gitignore semantics
fully, including nested files and negation, and supports custom ignore file
names (rdd-0008). The regex crate runs in linear time, so no file can make a
scan slow.

## Alternatives considered

`git grep` is fast, but needs git and misses untracked files. walkdir with a
hand-written gitignore matcher would have to get subtle semantics right, and
getting them wrong would report or miss tags.
