---
kind: specification
implemented: "226342b3effc"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0003"
    hash: "28f6fa519021"
  - id: "0012"
    hash: "7ca957323cda"
---

# Code tags

Code is linked to documents by tags in source comments. The code points at
the documents. Documents never list code paths, so there is no second copy
of the mapping to keep in sync.

## Syntax

A tag is one of:

- the text `rdd:` or `RDD:` followed by one or more IDs separated by commas,
- the text `rdd-` or `RDD-` followed by one ID,
- the text `rdd` or `RDD` followed by one ID.

Examples:

```rust
// rdd: 0028
// rdd: 0028, 0031
// This implements rdd-0512.
// This implements rdd1234.
// This relates to RDD1231.
```

The tag is recognised anywhere on a line, so it works with any comment
syntax. As a regular expression, where every run of ASCII digits in a match is
one ID:

```
\b(?:rdd|RDD)(?::\s*[0-9]{4,}(?:\s*,\s*[0-9]{4,})*|-?[0-9]{4,})\b
```

## Scope

A tag applies to the whole file it appears in. Its line number only says
where the tag is, not what it covers.

Tags belong at the top of the file, in the module header, as one line that
names every document governing the file:

```rust
// rdd: 0003, 0008
```

When a document constrains only one function or type in the file, its tag
can stand next to that code instead, so that a reader finds it there.

## Scanning

The tool finds tags by scanning the repository. The scan:

- respects `.gitignore` files, also outside of a git repository,
- respects `.rddignore` files,
- skips the `spec/` and `.git/` directories,
- skips `.claude/skills/rdd/`, where the agent skill is installed, because
  its examples are not tags,
- skips binary files, which are files with a NUL byte in their first 8 KiB,
- skips files that cannot be read.

Hidden files and directories, such as `.github/`, are scanned.

An `.rddignore` file uses gitignore syntax. It excludes files that contain
text in tag syntax without being governed by the documents it names, such as
test fixtures and recorded test output.

Nothing is cached. The index is rebuilt on each run.

## References

A tag is a reference to a document. When a document is moved to a new ID,
tags naming it are rewritten along with all other references. A tag naming a
document that does not exist violates the invariant that references resolve
(rdd-0012).

## No fingerprints in code

Tags carry no fingerprint. Whether code has been updated after a document
changed is not tracked. The document change and the code change are expected
to land together, with the list of code locations tagged with the changed
document as the checklist.

## Guidance

Every source file follows from some document, and so does every
configuration file that shapes how the system is built, such as a build
manifest. Each of them should carry a tag. One without a tag is a sign that
a document is missing or that the tag was forgotten. Other files, such as
licenses, prose documentation, ignore lists and generated files, need none.

A tag names the documents that are relevant to the file, and the most
specific of them: a decision on how the code is built rather than the
specification it implements, and a specification rather than the
requirement behind it. Code reached through the dependents of a document
is still affected by it: the impact of a change follows the graph, and
includes the code tagged with every transitive dependent.
