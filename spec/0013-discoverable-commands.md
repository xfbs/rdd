---
kind: requirement
implemented: "66ce33e4795c"
depends:
  - id: "0001"
    hash: "f385ec6bf5b7"
---

# Discoverable commands

`rdd` has many commands. Someone new to it, person or agent, should find the
command for a task from the help output alone.

## Requirements

1. **Commands are grouped by task.** The help output lists commands under a
   heading for each group, such as setting up, authoring, querying, review
   and checking.
2. **Groups follow the workflow.** They appear in the order in which the
   tasks come up: setting up a repository, writing documents, querying them,
   reviewing changes, and checking consistency.
3. **Every command is listed.** Each command appears in exactly one group.
