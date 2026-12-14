---
kind: requirement
implemented: "1392db741b78"
depends:
  - id: "0001"
    hash: "069cd4b171bd"
---

# Discoverable commands

`rdd` has many commands. Someone new to it, person or agent, should find the
command for a task from the help output alone.

## Requirements

1. The help output lists the commands under a heading for each task, such as
   setting up, authoring, querying, review and checking.
2. The groups appear in the order in which their tasks come up: setting up a
   repository, writing documents, querying them, reviewing changes, and
   checking consistency.
3. Each command appears in exactly one group.
