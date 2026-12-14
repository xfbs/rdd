# Agents

Description: to be filled in.

## Requirements

This project uses requirements-driven development. Before starting a change
to features, behaviour, interfaces, architecture or dependencies, use the rdd
skill and follow its workflow.

## Writing style

- Terse writing style that is appropriate for technical writing.
- Try to avoid semicolons, em-dashes, and abbreviations (like + for and, or /
  for or).
- Keep information precise, accurate and appropriate for the reader.
- Use markup (bold, italic) sparingly.
- In markdown: headers always need a blank line underneath them, even h3.

## Commit style

> One-sentence summary of changes.
>
> Optionally: one or more paragraph giving more detail. Never use markdown
> syntax. Avoid bullet points. Give the reader enough inforation to get an
> idea of what this change does and why, but you don't need to give
> implementation details (unless neccessary).

- Don't add prefixes like "doc:" to commit messages.
- When making commits, make sure to disable gpgsign, because it will otherwise
  timeout because those need my approval on my authenticator key.
- Don't reference internal identifiers (M0, M1) in the commit messages. Focus
  only on the code.
- Make small, incremental commits, where each commit passes tests, rustfmt and
  clippy.

## Coding style

- Every feature should have a matching unit test.
- Where useful, use testing strategies such as property testing (with
  proptest), snapshot testing (with insta), or fuzzing.
- Documentation comments should start with a single sentence summary, and if
  needed add more detail in a following paragraph.
- In crate or module-level documentation comments, try to avoid listing all of
  the types. Focus more on the high-level of what this crate or module does.
