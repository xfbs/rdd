---
kind: specification
implemented: "ad65171c6ca7"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0004"
    hash: "62980bad4f4d"
  - id: "0006"
    hash: "226342b3effc"
  - id: "0012"
    hash: "7ca957323cda"
---

# Body references

A document can mention another document in its body. Such a mention is a
body reference, and it implies a dependency.

## Syntax

A body reference uses the same syntax as a code tag (rdd-0006). For example:

```markdown
The fingerprint (rdd-0004) of the document is stored in the field.
```

## Where references are recognised

References are recognised in the prose of the body only. They are ignored
in:

- fenced and indented code blocks,
- inline code spans,
- the frontmatter.

This allows a document to show example tags without referencing anything. A
reference from a document to itself is ignored.

## Rule

Every document that is referenced in the body must be listed in `depends`
(rdd-0004). A document cannot rely on text that may change underneath it
without being flagged.

A body reference that is not listed violates the invariant that reliance is
declared (rdd-0012). If the referenced document does not exist, it also
violates the invariant that references resolve, and no edge can repair it.

The converse does not hold. A document may depend on another without
mentioning it in the body.

## Populating edges

The tool can add the missing edges for the body references of a document.
It stamps them with the current fingerprint of the upstream document. It
never removes an edge because a reference has disappeared from the body.
References to documents that do not exist get no edge. They remain an
error until the reference is corrected.

## Renumbering

A body reference is a reference like any other. When a document is moved to
a new ID, body references naming it are rewritten.
