---
kind: decision
implemented: "ed02824201a1"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0004"
    hash: "62980bad4f4d"
---

# Documents are edited in place

## Decision

When a requirement, decision or specification changes, the existing document
is edited. No new document is created to supersede it.

## Rationale

The `spec/` directory always describes what applies now. A reader, person or
agent, never has to follow a chain of superseded documents to learn it. Git
already records what a document said before and why it changed. Editing in
place is also what makes suspect edges (rdd-0004) work: the ID stays the
same, the fingerprint changes, and dependents are flagged.

## Consequences

A document that no longer applies at all is deleted, after everything that
references it has been updated. There is no retired state. The reason for a
change belongs in the commit message, not in the document.
