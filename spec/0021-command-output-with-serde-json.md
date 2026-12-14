---
kind: decision
implemented: "117d8e24270c"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Command output with serde_json

## Decision

Each command produces a value of its own type. With `--json` (rdd-0007), the
value is serialised with serde_json. Without it, a function written for that
type renders the value as text for people.

## Rationale

The JSON and the text are produced from the same value, so they cannot
disagree about what a command found. Derived serialisation keeps the JSON
close to the types, and the text renderers can be shaped for reading without
affecting it (rdd-0008).

## Alternatives considered

JSON built by hand is error-prone and drifts from the text output easily. A
template engine for the text is more machinery than a few formatted lines
need.
