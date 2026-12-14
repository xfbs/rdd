# Requirements-driven development

`rdd` is a workflow and command-line tool for writing requirements, decisions
and specifications down first, keeping them in the repository next to the
code, and tracking how they depend on each other.

## Background

Requirements-driven development is a workflow in which every change to what a
system does, or to how it is built, starts as a change to a document: a
requirement, a decision or a specification. Only then is the code updated to
match. This covers new or changed behaviour, interfaces such as APIs and
protocols, the architecture, and choices such as the language, a framework or a
dependency. This means that every substantive change to the system carries with
it an explanation of what the intent is, and keeps and accurate specification.

Ideally, these requirements are versioned and tracked with the code itself, so
that every code change has the context, and their evolution over time can be
tracked using the version control system.

The idea is that the code is a byproduct of the requirements, not the other way
around. In an era of agentic engineering, code has become cheap to produce, and
the design work lies in refining the requirements and specifications, and in
making good decisions.

Changes in requirements and specifications often have downstream consequences.
For this reason, rdd tracks them as a graph. This allows it to tell you, after
having changed something, which downstream documents need to be reviewed and
adjusted. This prevents the documents from going stale.

## How it works

rdd keeps the documents in a `spec/` directory as plain markdown files and
links them into a dependency graph. When a document changes, it tells you which
documents built on it need another look, and which code is governed by it. It
is meant to be used by people and by coding agents alike.

Every document is a markdown file with a short YAML frontmatter that specifies
what the document is and what dependencies it has. Take a look at
[0009](spec/0009-agent-integration.md) to see an example.

- **Documents** are requirements, decisions or specifications. They share one
  format and differ only in their kind.
- **Dependencies** are listed in `depends`. Each edge records the fingerprint
  of the document it points at, as it was when the dependent was last reviewed
  against it.
- **Suspect edges** appear when a document changes. Its fingerprint no longer
  matches, so every direct dependent is flagged until someone reviews it and
  either updates it or acknowledges it.
- **Body references** such as `rdd-0006` in the text must be listed as
  dependencies, so a document cannot rely on text that changes unnoticed. The
  tool adds the edges for you after editing.
- **Code tags** such as `// rdd: 0006` link code to the documents that govern
  it. The code points at the documents, never the other way around, so there is
  nothing to keep in sync.
- **Implementation state** is derived. A document is `planned` until it is
  marked implemented, and becomes `changed` as soon as its text changes
  afterwards.

Nothing is stored that can be derived. Git keeps the history, documents are
edited in place, and a document that no longer applies is deleted.

## Installation

```sh
cargo install --path cli
```

This installs the `rdd` binary.

## Getting started

```sh
mkdir spec

# these both open $EDITOR
rdd new "Purpose" --kind requirement
rdd new "Use Rust" --kind decision --depends 1
rdd graph
```

Tag the code that a document constrains:

```rust
// rdd: 0002
fn main() {}
```

Then change a document and see what it affects:

```sh
rdd edit 1
rdd status        # 0002 is suspect, because 0001 changed
rdd impact 1      # every dependent and every tagged line of code
rdd ack 2         # after reviewing 0002, if it still holds
rdd check         # verifies every invariant
```

## Commands

| Command | Purpose |
|---|---|
| `rdd new [<title>]` | Create a document with the next free ID |
| `rdd edit <id>` | Edit a document, then add the edges its body requires |
| `rdd list`, `rdd show <id>` | List documents, or show one with its edges and code |
| `rdd deps <id>`, `rdd impact <id>` | What a document depends on, and what depends on it |
| `rdd refs <id>`, `rdd governs <path>` | Code tagged with a document, and documents tagged in code |
| `rdd search <word>...` | Find documents that contain every word |
| `rdd graph` | Draw the graph as a tree, in Mermaid or in DOT |
| `rdd status` | Suspect edges and changed documents |
| `rdd ack <id>` | Acknowledge suspect edges after a review |
| `rdd implement <id>...` | Mark documents as implemented by the code as it is |
| `rdd link`, `rdd unlink`, `rdd set` | Change edges and kinds |
| `rdd remove <id>`, `rdd renumber <old>` | Delete or move a document, refusing to leave dangling references |
| `rdd reslug` | Rename files to match their titles |
| `rdd check` | Report every violation of an invariant |

Every command accepts `--json`. `rdd check` exits with 1 when it finds a
problem, so it can run in CI or in a pre-commit hook:

```sh
rdd check --allow-suspect
```

Files that contain tag syntax without being governed by the documents, such as
test fixtures, can be excluded from the scan with an `.rddignore` file in
gitignore syntax.

## Specification

`rdd` is developed with itself. Its own specification lives in
[`spec/`](spec/), starting with [`0001`](spec/0001-purpose.md). Run
`rdd graph` in this repository to see how the documents fit together.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
