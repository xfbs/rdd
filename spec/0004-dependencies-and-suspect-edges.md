---
kind: specification
implemented: "4513b17a0680"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0002"
    hash: "72558f668ea3"
  - id: "0012"
    hash: "7715867b53a2"
---

# Dependencies and suspect edges

## Edges

A document lists the documents it depends on in its `depends` field. Each
entry is an edge from the document (downstream) to another document
(upstream):

```yaml
depends:
  - id: "0006"
    hash: "3f9a2c1b7d04"
```

- `id` is the upstream document.
- `hash` is the fingerprint of the upstream document at the time the
  downstream document was last reviewed against it. It is missing on an edge
  that was written by hand and never reviewed.

The graph must be acyclic.

## Fingerprint

The fingerprint of a document is computed from its content on disk. Git is
not involved, so it is defined for uncommitted files and for documents
created in the same commit as their dependents.

1. Take the body: everything after the closing frontmatter delimiter line.
2. Convert CRLF line endings to LF.
3. Trim leading and trailing whitespace.
4. Compute SHA-256 of the UTF-8 bytes.
5. Take the first 12 hexadecimal characters, lowercase.

Frontmatter is excluded, so changes to frontmatter, such as re-stamping edges, do not
alter a document's fingerprint. Attachments are excluded.

## Suspect edges

An edge is **suspect** when the upstream document's current fingerprint
differs from the edge's `hash` value, or when the edge has no `hash`. A
document with at least one suspect
edge is a suspect document: something it depends on has changed since it
was last reviewed.

Suspicion is derived on every run and never stored.

## Acknowledging

After reviewing a suspect document against its changed upstream, the author
acknowledges the edge. Acknowledging sets `hash` to the upstream document's
current fingerprint. It does not change the downstream body.

## Propagation

A change marks only direct dependents as suspect. Propagation continues one
step at a time, driven by review:

- If reviewing a suspect document leads to a change in its body, its own
  fingerprint changes and its dependents become suspect.
- If the document still holds as written, it is acknowledged unchanged and
  the wave stops there.

The full set of documents that could be affected by a change is the
transitive downstream closure. The tool must be able to report it.

## Minor changes

A change that does not alter meaning, such as a typo fix, still changes the
fingerprint. For this case all edges pointing at a document can be
acknowledged in one step, without reviewing each dependent.

## Invariants

- An edge to a document that does not exist violates the invariant that
  references resolve (rdd-0012).
- A cycle of edges violates the invariant that dependencies are acyclic
  (rdd-0012).
- A suspect edge violates the invariant that reviews are current
  (rdd-0012).
