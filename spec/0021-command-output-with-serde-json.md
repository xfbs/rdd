---
kind: decision
implemented: "f57e6bde7ef7"
depends:
  - id: "0007"
    hash: "e783787d4f23"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Command output with serde_json

## Decision

Each command produces a value of its own type. With `--json` (rdd-0007), the
value is serialised with serde_json. Without it, a function written for that
type renders the value as text for people.

## Rationale

- The JSON and the text are produced from the same value, so they cannot
  disagree about what a command found.
- Deriving serialisation keeps the JSON form close to the types, and the
  text renderers can be shaped for reading without affecting it (rdd-0008).

## Alternatives considered

- **Building JSON by hand**: error-prone and easy to let drift from the
  text output.
- **A template engine for text**: more machinery than a few formatted lines
  need.
