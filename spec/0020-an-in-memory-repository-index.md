---
kind: decision
implemented: "78b2974486e4"
depends:
  - id: "0003"
    hash: "28f6fa519021"
  - id: "0004"
    hash: "62980bad4f4d"
  - id: "0011"
    hash: "ad65171c6ca7"
  - id: "0012"
    hash: "7ca957323cda"
  - id: "0008"
    hash: "407bd4e6d5f5"
  - id: "0007"
    hash: "e783787d4f23"
---

# An in-memory repository index

## Decision

Every run loads all documents from `spec/` (rdd-0003) into memory and builds
its indexes there: documents by ID, and the dependents of each document
(rdd-0004). Nothing is cached between runs. The scan for code tags runs on
first use, because many commands do not need it.

Commands (rdd-0007) that change documents first plan every change against
this index, check each one against the invariants (rdd-0012), including the
body references (rdd-0011) of the result, and only then write files. A plan
that fails writes nothing.

## Rationale

Repositories hold tens to hundreds of small documents. Loading all of them
takes milliseconds, so a cache would only add a way to be stale (rdd-0008).
Planning in memory before writing lets commands refuse a change without
leaving the repository half changed.

## Alternatives considered

A persistent index file is faster for very large repositories, but would
have to be kept in sync with files that people edit by hand. Writing as
changes are computed is simpler, but a failure halfway would leave some
documents changed and others not.
