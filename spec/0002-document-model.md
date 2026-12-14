---
kind: specification
implemented: "a890bcb119a9"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0012"
    hash: "7ca957323cda"
---

# Document model

There is one document type. Requirements, decisions and specifications
share the same format and graph mechanics, and differ only in their `kind`
field.

## Format

A document is a markdown file that starts with YAML frontmatter:

```markdown
---
kind: decision
---

# Use the axum framework

Body text.
```

The body is everything after the closing frontmatter delimiter. It is
free-form markdown. The title is the first level-1 heading in the body.

## Fields

The only required field is `kind`, which is `requirement`, `decision` or
`specification`. It selects the template for a new document and can be used
to filter documents. It is not part of the identity of a document, so a
document can be reclassified without breaking references.

Other specifications may define further fields. Fields that the tool does
not know are preserved and otherwise ignored.

## ID

Every document has an ID by which other documents and code refer to it. The
ID is not stored in the frontmatter.

## No stored status

A document has no status field. A document on the main branch is accepted,
and a proposal is a document on a branch or in an open pull request. A
document that no longer applies is deleted. Any other state of a document is
derived when the tool runs, not stored.

## Quoting

IDs and hashes are strings. The tool always writes them quoted, because YAML
parsers read bare values such as `0008` or `12345e12` as numbers. On read,
the tool also accepts unquoted values when they can be recovered
unambiguously.

## Invariants

A document violates the invariant that documents are readable (rdd-0012)
if it does not start with frontmatter, if its frontmatter is not closed or
is not valid YAML, or if a required field is missing or has an invalid
value.
