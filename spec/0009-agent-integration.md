---
kind: decision
implemented: "8f394467e650"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
  - id: "0006"
    hash: "ca65f077c952"
  - id: "0007"
    hash: "e783787d4f23"
---

# Agents use the CLI through a skill

## Decision

Coding agents interact with the graph through the `rdd` CLI and its `--json`
output. A skill teaches the agent when and how to use it. There is no MCP
server.

The skill is embedded in the `rdd` binary, so that it always describes the
commands of the version that installs it. Its source is
`cli/skills/rdd/SKILL.md`. It is installed into one of two places:

- a project, at `.claude/skills/rdd/SKILL.md` below the repository root,
  where it is committed, so that everyone working on the project gets the
  version that matches it,
- a user, at `skills/rdd/SKILL.md` below the Claude configuration directory,
  which is `$CLAUDE_CONFIG_DIR` or else `~/.claude`, for every project at
  once.

Installing again replaces the installed copy, which is how it is updated
after upgrading `rdd`.

## Rationale

- The tool is local to a repository and stateless. An agent that can run
  shell commands can already do everything. An MCP server would add a
  process to run and configure without adding capability.
- One interface serves humans, agents and CI.

## What the skill instructs

- Decide whether a change needs a document, by the scope that the purpose
  of the tool sets out (rdd-0001). Refactors, and bug fixes that keep the
  documented behaviour, do not.
- Before editing code, run `rdd governs` on the files involved and read the
  documents it returns.
- To find the documents about a topic that is not tagged in code, use
  `rdd search`.
- If a change contradicts a document, treat the document as the source of
  truth. Change the document first, or ask the user which one is right.
- Before changing behaviour that a document describes, change the document
  first, then run `rdd impact` and work through the result.
- After changing a document, run `rdd status`, review each suspect
  dependent, and either update it or acknowledge it. Only acknowledge a
  document after reading it against the change, and ask the user when unsure.
- Edit document bodies directly, but change frontmatter only with commands,
  because the hashes in it are computed by the tool.
- When writing code that a document meaningfully constrains, add a code tag.
- When writing files that contain text in tag syntax without being governed
  by the documents it names, such as test fixtures, list them in
  `.rddignore`.
- When the code matches a `planned` or `changed` document, run
  `rdd implement` on it.
- Never remove a document by deleting its file. Use `rdd remove`.
- Run `rdd check` before finishing, and fix what it reports instead of
  downgrading it with `--allow-suspect` or `--allow-changed`.
