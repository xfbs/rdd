---
kind: specification
implemented: "72558f668ea3"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0012"
    hash: "7715867b53a2"
---

# Document model

There is one document type. Requirements, decisions and specifications share
the same format and the same graph mechanics; they differ only in a `kind`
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

## Fields

| Field     | Required | Values                                         |
|-----------|----------|------------------------------------------------|
| `kind`    | yes      | `requirement`, `decision`, `specification`     |

- **kind** is metadata. It can be used to select a template for new
  documents and to filter them. It is not part of the document's identity,
  so a document can be reclassified without breaking references.
- Other specifications may define further fields.
- Fields that the tool does not know are preserved and otherwise ignored.

## No stored status

A document has no status field.

- **Acceptance** is given by where the document lives. A document on the
  main branch is accepted. A proposal is a document on a branch or in an
  open pull request.
- **Retirement** is deletion. A document that no longer applies is removed
  from the repository.
- Any other state of a document is derived when the tool runs, not stored.

## Title

The title is the first level-1 heading in the body.

## ID

Every document has an ID by which other documents and code refer to it. The
ID is not stored in the frontmatter.

## Body

The body is everything after the closing frontmatter delimiter. It is
free-form markdown.

## Quoting

IDs and hashes are strings. The tool always writes them quoted, because bare
values such as `0008` or `12345e12` are read as numbers by YAML parsers. On
read, the tool also accepts unquoted values when they can be recovered
unambiguously.

## Invariants

A document violates the invariant that documents are readable (rdd-0012)
if it does not start with frontmatter, if its frontmatter is not closed or
is not valid YAML, or if a required field is missing or has an invalid
value.
