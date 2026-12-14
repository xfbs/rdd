---
kind: specification
implemented: "bf1168b1011f"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0002"
    hash: "72558f668ea3"
  - id: "0012"
    hash: "7715867b53a2"
---

# Storage layout and IDs

## Location

All documents live in a `spec/` directory at the repository root. The
repository root is found by walking up from the current directory to the
nearest directory containing `spec/`.

The tool must offer a way to set up a repository. Setup creates `spec/` at
the root of the enclosing git repository, or in the current directory outside
of one. It also creates a first document, a requirement describing the
purpose of the project, because git does not keep empty directories.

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

The slug is a hint in the file name that makes documents recognisable in a
directory listing. It is cosmetic. References use the ID only.

The slug is derived from the title: lowercase it, replace every run of
characters other than ASCII letters and digits with a single hyphen, and
strip hyphens from both ends.

A document can pin its slug with a `slug` field in the frontmatter. The
pinned value is then used instead of the derived one.

```yaml
slug: storage
```

A pinned slug must have the form of a derived one: lowercase ASCII letters,
digits and single hyphens, with no hyphen at either end. Any other value is
an error, because the slug becomes part of a path.

A document without a title and without a pinned slug has an empty slug. Its
name is then the ID alone: `spec/<id>.md` or `spec/<id>/README.md`.

The slug is set when the document is created. It is not kept in sync
afterwards, so the title can change without the file moving. A file name
whose slug no longer matches is not an error. The tool must offer a way to
rename files so that their slugs match again. Renaming also writes the ID
zero-padded.

## Collisions

Two branches can each create a document with the same ID. The tool must
detect duplicate IDs, and must offer a way to move a document to a new ID
that rewrites every reference to it.

Renumbering is only possible while the ID is unique. Once two documents
share an ID, references to it cannot be told apart, and the collision has to
be resolved by hand. The way to avoid this is to renumber on the branch
before merging.

## Invariants

- Two documents with the same ID violate the invariant that IDs are unique
  (rdd-0012).
- A pinned slug that is not valid violates the invariant that names are
  safe (rdd-0012). A derived slug is always valid.
