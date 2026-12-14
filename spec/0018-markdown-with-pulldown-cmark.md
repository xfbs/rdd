---
kind: decision
implemented: "32b9b06c7a04"
depends:
  - id: "0002"
    hash: "a890bcb119a9"
  - id: "0011"
    hash: "ad65171c6ca7"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Markdown with pulldown-cmark

## Decision

Document bodies are parsed with pulldown-cmark. It finds the title, the
first level-1 heading (rdd-0002), and tells prose from code for body
references (rdd-0011). Code blocks and inline code are masked out of the
text before the reference pattern is applied, so that line numbers are
kept.

## Rationale

Telling prose from code needs a real CommonMark parser. Fences can be
indented, nested in lists, or use tildes, and a line-based heuristic gets
these wrong. pulldown-cmark is fast and widely used, and it reports the
source offset of every event, which masking needs (rdd-0008).

## Alternatives considered

comrak builds a full syntax tree, which is more than is needed. Regular
expressions over lines are simple, but wrong for the cases above.
