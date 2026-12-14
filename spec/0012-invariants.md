---
kind: requirement
implemented: "7ca957323cda"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
---

# Invariants

The documents, their dependencies and the code that refers to them must
always satisfy the invariants below. They say what must hold, not how. Each
specification that introduces a mechanism, such as a kind of reference,
states how that mechanism can violate an invariant.

## Structural invariants

These must hold at all times. A repository that violates one is broken.

### Documents are readable

Every document can be read by the tool, including every field that the
tool requires.

### IDs are unique

Every ID names exactly one document.

### References resolve

Every reference to a document names a document that exists, whether the
reference is made by another document or by code.

### Reliance is declared

Every document that a document relies on is one of its declared
dependencies, so that it is flagged when that document changes.

### Dependencies are acyclic

No document depends on itself, directly or through other documents.

### Names are safe

Every name that the tool derives from a document can be used as a file name
without leaving the directory of documents.

## Review invariants

These are violated while work is in progress. Right after a document
changes, its dependents have not been reviewed yet. They must hold before a
change is merged.

### Reviews are current

Every document has been reviewed against the current version of each
document it depends on.

### Implementations are current

Code that is claimed to implement a document matches the current version of
that document.

## Preservation

When the tool changes documents by itself, without content written by the
author, it never introduces a violation of a structural invariant. It
refuses the change instead, and explains what is in the way.

When the author writes content, the tool repairs what it can, by declaring
the dependencies that the content relies on, and reports the rest.

The tool never restores a review invariant by itself, because only a person
can judge whether a dependent still holds. The exception is a change that
cannot alter meaning, such as moving a document to a new ID.

## Not invariants

A document whose implementation has not started does not violate an
invariant, and neither does a file name that no longer matches the title of
its document.
