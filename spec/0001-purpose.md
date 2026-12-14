---
kind: requirement
implemented: "069cd4b171bd"
---

# Purpose

`rdd` supports a workflow in which requirements, decisions and
specifications are written down first and the code follows from them.

## Requirements

1. Documents are plain markdown files in the repository, versioned with the
   code they describe, and readable and editable without the tool.
2. A document can depend on other documents, so that the documents form a
   graph. Decisions and specifications typically build on requirements.
3. When a document changes, every document that depends on it can be found,
   and the tool remembers which of them have not been reviewed against the
   change.
4. The code that a document governs can be found, and so can the documents
   that govern a piece of code.
5. The graph can be queried from the command line, by people and by coding
   agents, with machine-readable output.
6. A single command, suitable for CI or a pre-commit hook, reports every
   inconsistency in the graph.

## Scope

A change needs a document when it changes what the system does or how it is
built: behaviour that users or other systems observe, interfaces such as
APIs, file formats and protocols, the architecture, and choices such as the
language, a framework or a dependency.

A change that keeps the documented behaviour and design needs no document
change. This covers refactors, and bug fixes that make the code do what its
documents already say.

## Non-goals

`rdd` does not replace an issue tracker. Documents describe what the system
is and why, not who works on what. It does not keep history either, because
git does.
