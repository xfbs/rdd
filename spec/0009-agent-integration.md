---
kind: decision
depends:
  - id: "0001"
    hash: "0c553a36d518"
  - id: "0006"
    hash: "b44866d07240"
  - id: "0007"
    hash: "0d95d88a0200"
---

# Agents use the CLI through a skill

## Decision

Coding agents interact with the graph through the `rdd` CLI and its `--json`
output. A skill shipped with the project teaches the agent when and how to
use it. There is no MCP server.

## Rationale

- The tool is local to a repository and stateless. An agent that can run
  shell commands can already do everything; an MCP server would add a
  process to run and configure without adding capability.
- One interface serves humans, agents and CI.

## What the skill instructs

- Before editing code, run `rdd governs` on the files involved and read the
  documents it returns.
- To find the documents about a topic that is not tagged in code, use
  `rdd search`.
- Before changing behaviour that a document describes, change the document
  first, then run `rdd impact` and work through the result.
- After changing a document, run `rdd status`, review each suspect
  dependent, and either update it or acknowledge it.
- When writing code that a document meaningfully constrains, add a code tag.
- When writing files that contain text in tag syntax without being governed
  by the documents it names, such as test fixtures, list them in
  `.rddignore`.
- When the code matches a `planned` or `changed` document, run
  `rdd implement` on it.
- Never remove a document by deleting its file; use `rdd remove`.
- Run `rdd check` before finishing.
