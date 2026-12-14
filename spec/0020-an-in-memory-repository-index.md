---
kind: decision
implemented: "b2e7beb7511e"
depends:
  - id: "0003"
    hash: "bf1168b1011f"
  - id: "0004"
    hash: "4513b17a0680"
  - id: "0011"
    hash: "ad65171c6ca7"
  - id: "0012"
    hash: "7715867b53a2"
  - id: "0008"
    hash: "b9a13a4dc976"
  - id: "0007"
    hash: "e783787d4f23"
---

# An in-memory repository index

## Decision

Every run loads all documents from `spec/` (rdd-0003) into memory and builds
its indexes there: documents by ID, and the dependents of each document
(rdd-0004). Nothing is cached between runs. The scan for code tags is done
lazily, on first use, because many commands do not need it.

Commands (rdd-0007) that change documents first plan every change against
this index, check each one against the invariants (rdd-0012), including the
body references (rdd-0011) of the result, and only then write files. A plan
that fails writes nothing.

## Rationale

- Repositories hold tens to hundreds of small documents. Loading all of
  them takes milliseconds, so a cache would only add a way to be stale
  (rdd-0008).
- Planning in memory before writing is what lets commands refuse a change
  without leaving the repository half changed.

## Alternatives considered

- **A persistent index file**: faster for very large repositories, but it
  would have to be kept in sync with files that people edit by hand.
- **Writing as changes are computed**: simpler, but a failure halfway would
  leave some documents changed and others not.
