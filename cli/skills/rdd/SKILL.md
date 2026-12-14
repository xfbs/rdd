---
name: rdd
description: >
  Requirements-driven development with the rdd tool. Use at the start of any
  task in a repository with a `spec/` directory that adds a feature or changes
  behaviour, an interface, the architecture or a dependency, before reading or
  changing code. Also use when editing documents in `spec/` or when
  `rdd check` reports problems.
---

# Requirements-driven development with rdd

In this repository, every change to what the system does, or to how it is
built, starts as a change to a document in `spec/`: a requirement, a
decision or a specification. Only then is the code changed to match. The
documents are the source of truth, and the code follows from them. Every
substantive change then carries an explanation of its intent, and the documents
stay an accurate description of the system.

Changes to documents have consequences downstream. `rdd` tracks how the
documents depend on each other and which code they govern. Use it to find the
documents that apply to your work, to keep them in step with the code, and to
make sure every dependent of a changed document is reviewed.

Every command accepts `--json` and then prints one JSON value. Prefer it when
you need to process the output.

## Concepts

- A **document** is `spec/<id>-<slug>.md` or `spec/<id>-<slug>/README.md`,
  with YAML frontmatter and a markdown body. Its ID is the number in the file
  name. Its `kind` is one of:
  - `requirement`: what is needed and why, without saying how,
  - `decision`: a choice between alternatives, with its rationale,
  - `specification`: exactly how something behaves or is structured.
- An **edge** in `depends` says that a document builds on another. It records
  the fingerprint of the other document as it was when this one was last
  reviewed against it.
- An edge is **suspect** when the document it points at has changed since.
  The dependent may need updating.
- A **body reference** such as `rdd-0012` in a document's text must be
  listed in its `depends`.
- A **code tag** such as `// rdd: 0012` or `// rdd: 0012, 0015` says that
  the file it appears in is governed by those documents.
- A document is **planned**, **implemented** (the code matches it) or
  **changed** (its text changed after it was marked implemented).

## Rules

These always hold, whatever the task:

1. **Documents drive development.** Never change what the system does or how
   it is built without first changing the document that governs it.
2. **`rdd check` passes.** Never finish with problems in the documents, and
   never hide them with `--allow-suspect`, `--allow-changed` or `.rddignore`.
3. **Everything is implemented.** When you finish, every document is in the
   `implemented` state, with code that matches it. The only exception is a
   document the user explicitly asked to leave planned.

## Deciding whether a change needs the workflow

Not every change needs a document. Implement directly, without changing
documents, when the change keeps the documented behaviour and design:

- a bug fix that makes the code do what its documents already say,
- a refactor,
- an implementation detail, such as bumping a dependency to a new version and
  adapting the code to it,
- a change to documentation, such as a README file.

Use the workflow below for everything that changes what the system does or how
it is built:

- a new feature, or a change to existing behaviour,
- an interface, such as an API, a file format or a protocol,
- the architecture,
- a choice such as the language, a framework or a dependency. Choosing a
  dependency, or replacing one with another, changes a decision. Bumping its
  version does not.
- a bug whose cause is that a document is wrong or unclear.

If you cannot tell, read the governing documents first. If the change
contradicts them, it needs the workflow.

## Workflow

The user's work centres on the documents: they decide what the documents
say, and the code follows. Do not write code until they have approved the
document changes.

1. **Find the relevant documents.** For code, find the documents that govern
   it. For a topic, search the documents, or pick them from their titles.

   ```sh
   rdd governs src/http/router.rs src/http/
   rdd search rate limit
   rdd graph
   ```

2. **Read them.** Understand what the system does today and why, with
   `rdd show` and the document files. Follow `rdd deps` upward when a
   document builds on others.

3. **Understand the request.** If anything about what the user wants is
   unclear, ask. If there are several reasonable ways to meet it, present
   them as options, with their trade-offs, and let the user choose.

4. **Plan the document changes.** Decide which documents change and which are
   new. A new need is a requirement, a choice such as a library or an
   approach is a decision, and the precise behaviour of a feature or an
   interface is a specification. Find what the change affects:

   ```sh
   rdd impact 0012
   ```

   Read each dependent and decide whether it still holds, needs changing, or
   only needs acknowledging.

5. **Present the changes for approval.** Write them to the files, as
   described under "Writing documents", then show them:

   ```sh
   git diff -- spec/
   ```

   Show new documents in full. Summarise which dependents will change, which
   will only be acknowledged, and which code will change. Then ask the user
   to confirm, and wait. Until they do, change nothing else: no `rdd ack`,
   no `rdd link`, no code. If they reject the changes, revert them with
   `git checkout -- spec/` and remove new files. Skip the wait only if the
   user already approved this specific change, or it cannot alter meaning,
   such as a typo fix.

6. **Bring the documents in order.** Add the dependencies the new text relies
   on, then review every suspect dependent, as described under "Reviewing
   after a document changed", until `rdd status` shows only documents in
   the `changed` or `planned` state. If a dependent needs a change you did
   not present, go back to step 5 and present it.

7. **Implement.** Change the code to match the documents, and tag it, as
   described under "Tagging code". If the implementation shows that a
   document does not work as written, stop and go back to step 5 with a
   change to the document. Never let the code drift from it.

8. **Mark the documents implemented** and finish:

   ```sh
   rdd implement 0012 0015
   rdd status
   rdd check
   ```

   `rdd status` must show nothing that needs attention, and `rdd check` must
   report no problems. Document changes and the code that follows from them
   belong in the same commit.

## Reviewing after a document changed

```sh
rdd status
```

For each suspect document, read it against the changed document it depends on.
Then either:

- **update it**, if it no longer holds. Present the change to the user first,
  unless it was part of the changes they approved. Its own dependents then
  become suspect in turn, and need the same review.
- **acknowledge it**, if it still holds as written, naming the document you
  reviewed it against:

  ```sh
  rdd ack 0015 0012     # 0015 was reviewed against 0012
  ```

Only acknowledge a document you have actually read against the change.
Acknowledging is a claim that a review happened, not a way to make `rdd check`
pass. `rdd ack 0015` without an upstream acknowledges every suspect edge of
0015, so only use it after reviewing against all of them. If you cannot tell
whether a dependent still holds, ask the user.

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

## Alternatives considered

- **actix-web**: ...
EOF
```

The command prints the path of the new document, and adds the body
references to `depends`.

- **Reference what you rely on.** When a document builds on another, mention it
  in the text, as `rdd-0006`, so that it is flagged when the other changes.
- **Edit bodies directly, but never frontmatter.** Hashes in the frontmatter
  are fingerprints that only the tool computes. After editing a body with
  your own tools, a new body reference is not yet a dependency: `rdd check`
  reports it, and `rdd link` adds it. Change frontmatter with commands:

  | Change | Command |
  |---|---|
  | Add a dependency | `rdd link 0015 0012` |
  | Remove a dependency | `rdd unlink 0015 0012` |
  | Record a review | `rdd ack 0015 0012` |
  | Mark implemented | `rdd implement 0015` |
  | Change the kind | `rdd set 0015 --kind requirement` |

- **Never delete or rename document files by hand.** Use `rdd remove 0015` and
  `rdd renumber 0015`. They refuse when something still references the
  document, and rewrite every reference when its ID changes. After a title
  change, `rdd reslug 0015` renames the file.

## Writing style

Documents are only useful if they are on point. Keep them short and focused.

- **One topic per document.** When a document covers two things, or grows
  past what a reader takes in at once, split it, and link the parts with
  dependencies. Several short documents beat one long one.
- **Say each thing once.** Refer to the document that defines something,
  with a body reference, instead of repeating it. A repeated rule goes stale
  in one of its copies.
- **Use the terminology of the dependencies.** Read the documents a new one
  depends on first, and use their terms, with the same meaning.
- **Describe the present.** A document says what holds now. The history of
  a change and the reason for it belong in the commit message.
- **Be precise.** Requirements say what must hold, not how. Specifications
  are exact enough to implement and to test against. Write for a reader who
  knows the project but not this topic.
- **Write terse prose.** Short sentences, no filler. Avoid semicolons and
  em-dashes, and do not abbreviate, as with `+` for "and" or `/` for "or".
- **Use markup sparingly.** Prefer prose to bullet points, and use tables,
  code blocks, bold and italic only where they help the reader. Every
  markdown heading is followed by a blank line.

## Tagging code

A tag applies to the whole file it appears in. Put it at the top, in the
module header, as one line naming every document that governs the file:

```rust
//! Fingerprints of document bodies.
// rdd: 0017
```

When a document constrains only one function or type, its tag can stand next
to that code instead.

Every source file, and every configuration file that shapes how the system
is built, such as a build manifest, should carry a tag. A file without one
is a sign that a document is missing. Licenses, prose documentation, ignore
lists and generated files need none.

Tag the documents that are relevant to the file, and the most specific of
them. `rdd impact` follows the graph, so code tagged with a decision is
still found from everything that decision depends on. In particular,
specifications say what the system does without naming a language or
library. Code implements them through decisions on how it is built, which
depend both on the specification and on the choice of language. Tag those
decisions. When you bring in a new library or approach, write such a
decision first.

Any text in tag syntax counts as a tag, in any file. When a file contains tag
syntax without being governed by those documents, such as a test fixture or
recorded test output, list it in `.rddignore`, which uses gitignore syntax.
Never use `.rddignore` to hide a tag that names a missing document. Fix the tag
instead.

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
| `rdd status [--planned]` | Suspect edges and changed documents |
| `rdd check` | Every violation of an invariant |
| `rdd new`, `rdd edit` | Create or edit a document |
| `rdd init` | Set up `spec/` in a repository that has none, only when asked |
| `rdd skill install` | Update this skill to match the installed `rdd` |

Run `rdd --help` to see the full list.
