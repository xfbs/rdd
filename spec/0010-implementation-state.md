---
kind: specification
implemented: "16fe3f44be08"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0002"
    hash: "a890bcb119a9"
  - id: "0004"
    hash: "62980bad4f4d"
  - id: "0012"
    hash: "7ca957323cda"
---

# Implementation state

Each document has an implementation state that says whether the code matches
what the document currently says. The state is derived, never stored.

## The `implemented` field

A document may carry an `implemented` field in its frontmatter. Its value is
the fingerprint (rdd-0004) of the document at the time the code was last
brought in line with it:

```yaml
implemented: "4cacc9e7fef9"
```

## States

A document without an `implemented` field is `planned`. A document whose
`implemented` field equals its current fingerprint is `implemented`. If the
two differ, the document is `changed`.

## Transitions

A new document is `planned`. When the code matches the document, the author
marks it implemented, which sets `implemented` to the current fingerprint.
Editing the body of an `implemented` document changes its fingerprint, so it
becomes `changed` without anyone having to flag it. When the code matches
again, marking it implemented stamps the field again.

The tool cannot verify that code matches a document. Marking a document
implemented is a claim made by the author.

## Relation to suspect edges

The two mechanisms are independent. A suspect edge (rdd-0004) says that a
document may need rewriting because something upstream changed. The
`changed` state says that code may need rewriting because the document
itself changed.

A change to an upstream document reaches downstream code in two steps. The
dependent becomes suspect, and if reviewing it leads to an edit, it becomes
`changed`.

## Documents without code

Some documents describe intent or process and have no direct counterpart in
code. The author marks them implemented when the project conforms to them.

## Invariants

A document in the `changed` state violates the invariant that
implementations are current (rdd-0012). A `planned` document is not a
violation.
