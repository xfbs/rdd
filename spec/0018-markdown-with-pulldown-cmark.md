---
kind: decision
implemented: "3bc49f137b5c"
depends:
  - id: "0002"
    hash: "72558f668ea3"
  - id: "0011"
    hash: "ad65171c6ca7"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Markdown with pulldown-cmark

## Decision

Document bodies are parsed with pulldown-cmark, for two purposes:

- finding the title, the first level-1 heading (rdd-0002),
- finding body references (rdd-0011) in prose only. Code blocks and inline
  code are masked out of the text before the reference pattern is applied,
  and line numbers are kept.

## Rationale

- Telling prose from code needs a real CommonMark parser. Fences can be
  indented, nested in lists, or use tildes, and a line-based heuristic gets
  these wrong.
- pulldown-cmark is fast, widely used, and reports the source offsets of
  every event, which is what masking needs (rdd-0008).

## Alternatives considered

- **comrak**: builds a full syntax tree, which is more than is needed.
- **Regular expressions over lines**: simple, but wrong for the cases above.
