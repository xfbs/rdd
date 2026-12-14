---
kind: decision
implemented: "444e3ae11346"
depends:
  - id: "0002"
    hash: "72558f668ea3"
  - id: "0004"
    hash: "4513b17a0680"
  - id: "0010"
    hash: "13b340cb2d33"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Frontmatter with serde, rewritten field by field

## Decision

Frontmatter (rdd-0002) is read with serde and serde_yaml_ng into typed
metadata. Fields the tool does not know are kept in a map, so that they
survive.

The tool never writes frontmatter by serialising the metadata again.
Instead, it rewrites the text of each top-level field that changed, such as
`depends` (rdd-0004) or `implemented` (rdd-0010), and leaves every other
line as it is. The result is parsed again and compared with the intended
metadata. If they differ, the edit is refused. Files are written to a
temporary file next to the document and renamed over it.

IDs and fingerprints have their own types, with serde implementations that
write them quoted and accept unquoted values on read when they are
unambiguous.

## Rationale

- Serialising again would drop comments, reorder keys and change quoting
  that the author chose, in a file that people edit by hand.
- Parsing the result again turns any mistake in the text rewriting into a
  refused edit instead of a corrupted document.
- Renaming a complete file means that an interrupted write never leaves a
  half-written document.

## Alternatives considered

- **A YAML library that preserves formatting**: none in Rust is mature
  enough, and the tool only ever changes a few top-level fields.
- **serde_yaml**: unmaintained. serde_yaml_ng is its maintained fork.
