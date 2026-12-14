---
kind: specification
depends:
  - id: "0001"
    hash: "0c553a36d518"
  - id: "0002"
    hash: "40f6c727a15a"
---

# Storage layout and IDs

## Location

All documents live in a `spec/` directory at the repository root. The
repository root is found by walking up from the current directory to the
nearest directory containing `spec/`.

## Layouts

A document is stored in one of two forms:

```
spec/<id>-<slug>.md
spec/<id>-<slug>/README.md
```

The directory form exists so that a document can carry attachments such as
SVG files or images next to its text. Both forms can be mixed freely in one
repository. Files in a document directory other than `README.md` are
attachments and are not parsed.

## IDs

- An ID is a sequential decimal number, zero-padded to at least four digits:
  `0001`, `0002`, …
- The ID is the part of the file or directory name before the first `-`.
- A new document is assigned the highest existing ID plus one.
- A document must not be removed while anything still references it. The ID
  of a removed document may therefore be assigned again.

## Slugs

The slug is a lowercase, hyphen-separated hint derived from the title when
the document is created. It is cosmetic: references use the ID only, and the
slug may be changed by renaming the file.

## Collisions

Two branches can each create a document with the same ID. The tool must
detect duplicate IDs, and must offer a way to move a document to a new ID
that rewrites every reference to it.
