---
name: rdd
description: >
  Work in a repository whose requirements, decisions and specifications live in
  a `spec/` directory managed by the `rdd` CLI. Use before changing code or
  behaviour in such a repository, when writing or editing a document in
  `spec/`, when code contains tags such as `// rdd: 0012` or `rdd-0012`, when
  `rdd check` or `rdd status` reports problems, or when asked which documents
  govern some code or what a change affects.
---

# Requirements-driven development with rdd

In this repository, documents in `spec/` say what the system must do and why,
and the code follows from them. `rdd` tracks how the documents depend on each
other and which code they govern. Use it to find the documents that apply to
your work, to keep them in step with the code, and to make sure every dependent
of a changed document is reviewed.

Every command accepts `--json` and then prints one JSON value. Prefer it when
you need to process the output.

## Concepts

- A **document** is `spec/<id>-<slug>.md` or `spec/<id>-<slug>/README.md`,
  with YAML frontmatter and a markdown body. Its `kind` is `requirement`,
  `decision` or `specification`. Its ID is the number in the file name.
- An **edge** in `depends` says that a document builds on another. It
  records the fingerprint of the other document as it was when this one was
  last reviewed against it.
- An edge is **suspect** when the document it points at has changed since.
  The dependent may need updating.
- A **body reference** such as `rdd-0012` in a document's text must be
  listed in its `depends`.
- A **code tag** such as `// rdd: 0012` or `// rdd: 0012, 0015` says that
  the code next to it is governed by those documents.
- A document is **planned**, **implemented** (the code matches it) or
  **changed** (its text changed after it was marked implemented).

## Before you change code

1. Find the documents that govern the files you will touch, and read them:

   ```sh
   rdd governs src/http/router.rs src/http/
   rdd show 0012
   ```

2. For a topic that is not tagged in code, search the documents:

   ```sh
   rdd search rate limit
   ```

3. If your change contradicts a document, do not just change the code. The
   document is the source of truth. Either change the document first, as
   described below, or stop and ask the user which one is right.

## Changing behaviour that a document describes

1. Change the document first. Edit the body of `spec/<id>-<slug>.md` directly
   with your file editing tools.
2. See what the change can affect:

   ```sh
   rdd impact 0012
   ```

   This lists every dependent document and every tagged code location. Work
   through all of it.
3. Change the code to match, and tag code that the document meaningfully
   constrains.
4. Review the dependents, as described below.
5. When the code matches the document again, mark it implemented:

   ```sh
   rdd implement 0012
   ```

## Reviewing after a document changed

```sh
rdd status
```

For each suspect document, read it against the changed document it depends on.
Then either:

- **update it**, if it no longer holds. Its own dependents then become
  suspect in turn, and need the same review.
- **acknowledge it**, if it still holds as written:

  ```sh
  rdd ack 0015 0012     # 0015 was reviewed against 0012
  ```

Only acknowledge a document you have actually read against the change.
Acknowledging is a claim that a review happened, not a way to make `rdd check`
pass. If you cannot tell whether a dependent still holds, ask the user.

For a change that cannot alter meaning, such as a typo fix, acknowledge every
dependent at once:

```sh
rdd ack --dependents-of 0012
```

## Writing documents

Create documents with `rdd new`, which assigns the next free ID. Without a
terminal, pass the body on standard input. The title becomes the level-1
heading.

```sh
rdd new "Use the axum framework" --kind decision --depends 0006 --stdin <<'EOF'
## Decision

We use axum.

## Rationale

It is the async framework that rdd-0006 calls for.
EOF
```

The command prints the path of the new document. Body references are added to
`depends` automatically.

- **Keep documents focused.** A document says one thing. Split large ones, and
  link them with `--depends`.
- **Reference what you rely on.** When a document builds on another, mention it
  in the text, as `rdd-0006`, so that it is flagged when the other changes.
- **Edit bodies directly, but never frontmatter.** Hashes in the frontmatter
  are fingerprints that only the tool computes. Change frontmatter with
  commands:

  | Change | Command |
  |---|---|
  | Add a dependency | `rdd link 0015 0012` |
  | Remove a dependency | `rdd unlink 0015 0012` |
  | Record a review | `rdd ack 0015` |
  | Mark implemented | `rdd implement 0015` |
  | Change the kind | `rdd set 0015 --kind requirement` |

- **Never delete or rename document files by hand.** Use `rdd remove 0015` and
  `rdd renumber 0015`. They refuse when something still references the
  document, and rewrite every reference when its ID changes.  After a title
  change, `rdd reslug 0015` renames the file.

## Tagging code

Add a tag where a document meaningfully constrains the code and a future editor
would need to know: a module header, a type, a function. Do not tag every file.

```rust
/// Computes the fingerprint of a document body.
// rdd: 0004
pub fn fingerprint(body: &str) -> Fingerprint {
```

Any text in tag syntax counts as a tag, in any file. When a file contains tag
syntax without being governed by those documents, such as a test fixture or
recorded test output, list it in `.rddignore`, which uses gitignore syntax.

## Before you finish

```sh
rdd check
```

It must report no problems. It verifies that every reference resolves, every
body reference is a dependency, the graph is acyclic, and every dependent has
been reviewed. Fix what it reports instead of passing `--allow-suspect` or
`--allow-changed`, unless the user asked to leave reviews open.

## Commands

| Command | Purpose |
|---|---|
| `rdd list [--kind K] [--state S] [--suspect]` | List documents |
| `rdd show <id>` | A document with its edges and tagged code |
| `rdd deps <id> [--transitive]` | What a document depends on |
| `rdd impact <id>` | Everything a change to a document can affect |
| `rdd governs <path>...` | Documents tagged in files or directories |
| `rdd refs <id>` | Code tagged with a document |
| `rdd search <word>...` | Documents containing every word |
| `rdd graph` | The whole graph as a tree |
| `rdd status` | Suspect edges and changed documents |
| `rdd check` | Every violation of an invariant |
| `rdd init` | Set up `spec/` in a repository that has none, only when asked |
| `rdd skill install` | Update this skill to match the installed `rdd` |
