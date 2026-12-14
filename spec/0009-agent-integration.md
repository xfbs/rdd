---
kind: decision
implemented: "40f1956c2b91"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
  - id: "0006"
    hash: "226342b3effc"
  - id: "0007"
    hash: "e783787d4f23"
---

# Agents use the CLI through a skill

## Decision

Coding agents work with the graph through the `rdd` CLI and its `--json`
output. A skill teaches the agent when and how to use it. There is no MCP
server.

The skill is embedded in the `rdd` binary, so that it always describes the
commands of the version that installs it. Its source is
`cli/skills/rdd/SKILL.md`. It is installed either into a project, at
`.claude/skills/rdd/SKILL.md` below the repository root, where it is
committed so that everyone working on the project gets the matching version,
or for a user, at `skills/rdd/SKILL.md` below the Claude configuration
directory, which is `$CLAUDE_CONFIG_DIR` or else `~/.claude`. Installing
again replaces the installed copy, which is how it is updated after
upgrading `rdd`.

## Rationale

The tool is local to a repository and stateless. An agent that can run
shell commands can already do everything, so an MCP server would add a
process to run and configure without adding capability. One interface
serves people, agents and CI.

## What the skill instructs

The skill teaches the workflow of this tool, with three rules that always
hold. No change to what the system does or how it is built is made without
first changing the document that governs it, within the scope that the
purpose of the tool sets out (rdd-0001). `rdd check` passes. Every document
is implemented when the work is finished, unless the user asked to leave one
planned.

A change in scope follows one workflow. The agent finds and reads the
relevant documents, clarifies the request with the user and offers options,
plans the document changes and their impact, and presents them to the user.
It waits for approval before changing anything else. It then brings the
documents in order, implements the change, and marks the documents
implemented. A change found to be needed later, in a dependent or during
implementation, goes back to the user for approval.

The skill also teaches how to review dependents, acknowledging one only
after reading it against the change, how to write documents in a short and
focused style, and how to tag code with the most specific documents. It
instructs agents to change frontmatter and remove documents only with
commands, and never to hide problems with `.rddignore` or the options that
downgrade them to warnings.
