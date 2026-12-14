---
kind: specification
implemented: "13b340cb2d33"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0002"
    hash: "72558f668ea3"
  - id: "0004"
    hash: "4513b17a0680"
  - id: "0012"
    hash: "7715867b53a2"
---

# Implementation state

Each document has an implementation state that says whether the code matches
what the document currently says. The state is derived, never stored.

## The `implemented` field

A document may carry an `implemented` field in its frontmatter. Its value is
the document's own fingerprint (rdd-0004) at the time the code was last brought
in line with it:

```yaml
implemented: "4cacc9e7fef9"
```

## States

| State         | Condition                                                  |
|---------------|------------------------------------------------------------|
| `planned`     | The document has no `implemented` field.                   |
| `implemented` | `implemented` equals the document's current fingerprint.   |
| `changed`     | `implemented` differs from the document's current fingerprint. |

## Transitions

- A new document is `planned`.
- When the code matches the document, the author marks it implemented. This
  sets `implemented` to the current fingerprint.
- Editing the body of an `implemented` document changes its fingerprint, so
  it becomes `changed` without anyone having to remember to flag it.
- When the code matches again, marking it implemented re-stamps the field.

The tool cannot verify that code matches a document. Marking a document
implemented is a claim made by the author.

## Relation to suspect edges

The two mechanisms are independent and answer different questions:

- A suspect edge (rdd-0004) says a document may need rewriting because something
  upstream changed.
- The `changed` state says code may need rewriting because the document
  itself changed.

A change to an upstream document reaches downstream code in two steps: the
dependent becomes suspect, and if reviewing it leads to an edit, it becomes
`changed`.

## Documents without code

Some documents describe intent or process and have no direct counterpart in
code. They are treated the same way: the author marks them implemented when
the project conforms to them.

## Invariants

A document in the `changed` state violates the invariant that
implementations are current (rdd-0012). A `planned` document is not a
violation.
