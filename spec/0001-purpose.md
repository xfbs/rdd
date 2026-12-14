---
kind: requirement
---

# Purpose

`rdd` supports an engineering workflow in which requirements, decisions and
specifications are written down first and the code follows from them.

## Requirements

1. **Documents live in the repository.** They are plain markdown files,
   versioned with the code they describe, readable and editable without the
   tool.
2. **Documents form a dependency graph.** A document can declare that it
   depends on other documents. Decisions and specifications typically arise
   downstream of requirements.
3. **Changes propagate.** When a document changes, it must be easy to find
   every document that depends on it, and the tool must remember which of
   those have not yet been reviewed against the change.
4. **Code is traceable to documents.** It must be possible to find the code
   that a document governs, and the documents that govern a piece of code.
5. **The graph is queryable from the command line**, by humans and by coding
   agents such as Claude, with machine-readable output.
6. **Consistency is checkable.** A single command suitable for CI or a
   pre-commit hook reports every inconsistency in the graph.

## Non-goals

- Replacing an issue tracker. Documents describe what the system is and why,
  not who is working on what.
- Keeping history. Git does that.
