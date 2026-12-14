---
kind: decision
implemented: "7e5c8c35a2c5"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0004"
    hash: "4513b17a0680"
---

# Documents are edited in place

## Decision

When a requirement, decision or specification changes, the existing document
is edited. No new document is created to supersede it.

## Rationale

- The `spec/` directory always describes the current truth. A reader, human
  or agent, never has to follow a chain of superseded documents to learn
  what applies now.
- Git already records what a document said before and why it changed.
- Editing in place is what makes suspect edges (rdd-0004) work: the ID stays the
  same, the fingerprint changes, and dependents are flagged.

## Consequences

- A document that no longer applies at all is deleted, after everything
  that references it has been updated. There is no retired state.
- The reason for a change belongs in the commit message, not in the
  document.
