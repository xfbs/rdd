//! Rewriting of document frontmatter.
//!
//! Frontmatter is changed as text, one top-level field at a time, instead of
//! being serialised again from the parsed metadata. Everything that does not
//! change keeps its exact form: comments, key order, quoting, and fields the
//! tool does not know. A field that changes is written in the form the tool
//! always uses, with IDs and hashes quoted. The result is parsed again and
//! compared with the intended metadata, so an edit that would be read back
//! differently is refused instead of written.
// rdd: 0002, 0004

use crate::{Document, Metadata, ParseError, document};
use std::{fs, io, ops::Range, path::Path};

/// Fields the tool can write, in the order it inserts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
enum Field {
    Kind,
    Slug,
    Implemented,
    Depends,
}

impl Field {
    /// Renders the field as lines without line endings, or nothing if the
    /// field is absent.
    fn render(self, metadata: &Metadata) -> Option<Vec<String>> {
        match self {
            Self::Kind => Some(vec![format!("kind: {}", metadata.kind)]),
            Self::Slug => metadata.slug.as_ref().map(|slug| {
                let escaped = slug.replace('\\', "\\\\").replace('"', "\\\"");
                vec![format!("slug: \"{escaped}\"")]
            }),
            Self::Implemented => metadata
                .implemented
                .map(|stamp| vec![format!("implemented: \"{stamp}\"")]),
            Self::Depends => (!metadata.depends.is_empty()).then(|| {
                let mut lines = vec!["depends:".to_owned()];
                for dependency in &metadata.depends {
                    lines.push(format!("  - id: \"{}\"", dependency.id));
                    if let Some(hash) = dependency.hash {
                        lines.push(format!("    hash: \"{hash}\""));
                    }
                }
                lines
            }),
        }
    }
}

/// Error returned when the frontmatter of a document cannot be changed.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("cannot read or write file: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error("field `{0}` is not known to the tool and cannot be changed")]
    Unsupported(String),
    #[error("the frontmatter cannot be rewritten safely, so the document was left unchanged")]
    Unsafe,
}

/// Applies a change to the metadata of a document, given as its full text,
/// and returns the new text.
///
/// The body is left byte for byte as it was.
pub fn update(text: &str, change: impl FnOnce(&mut Metadata)) -> Result<String, EditError> {
    let parts = document::split(text)?;
    let old = Document::parse(text)?;
    let mut new = old.metadata.clone();
    change(&mut new);
    if new.extra != old.metadata.extra {
        let keys = new.extra.keys().chain(old.metadata.extra.keys());
        let changed = keys
            .into_iter()
            .find(|key| new.extra.get(*key) != old.metadata.extra.get(*key));
        return Err(EditError::Unsupported(changed.cloned().unwrap_or_default()));
    }

    let opening = &text[..parts.frontmatter.start];
    let eol = if opening.ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let frontmatter = &text[parts.frontmatter.clone()];
    let mut lines: Vec<String> = frontmatter
        .split_inclusive('\n')
        .map(str::to_owned)
        .collect();
    let fields = <Field as strum::VariantArray>::VARIANTS;
    for (position, &field) in fields.iter().enumerate() {
        let rendered = field.render(&new);
        if rendered == field.render(&old.metadata) {
            continue;
        }
        let replacement: Vec<String> = rendered
            .into_iter()
            .flatten()
            .map(|line| line + eol)
            .collect();
        let range = block(&lines, field.into()).unwrap_or_else(|| {
            // Insert after the closest preceding field that is present.
            let mut preceding = fields[..position].iter().rev();
            let end = preceding.find_map(|&field| block(&lines, field.into()));
            let at = end.map_or(0, |range| range.end);
            at..at
        });
        lines.splice(range, replacement);
    }

    let result = format!(
        "{opening}{}{}",
        lines.concat(),
        &text[parts.frontmatter.end..]
    );
    match Document::parse(&result) {
        Ok(check) if check.metadata == new && check.body == old.body => Ok(result),
        _ => Err(EditError::Unsafe),
    }
}

/// Applies a change to the metadata of a document file.
///
/// The file is replaced in one step, so it is never left half written.
pub fn update_file(path: &Path, change: impl FnOnce(&mut Metadata)) -> Result<(), EditError> {
    let text = fs::read_to_string(path)?;
    let updated = update(&text, change)?;
    if updated != text {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let temporary = path.with_file_name(format!(".{name}.rdd-tmp"));
        fs::write(&temporary, updated)?;
        fs::rename(&temporary, path)?;
    }
    Ok(())
}

/// Returns the name of the top-level key that a line starts, if any.
fn key(line: &str) -> Option<&str> {
    if line.starts_with([' ', '\t', '-', '#', '"', '\'']) {
        return None;
    }
    let (name, rest) = line.split_once(':')?;
    let separated = rest.is_empty() || rest.starts_with([' ', '\t', '\r', '\n']);
    separated.then(|| name.trim_end())
}

/// Finds the lines of a top-level field: its key line and every line that
/// continues it, without trailing blank lines.
fn block(lines: &[String], name: &str) -> Option<Range<usize>> {
    let start = lines.iter().position(|line| key(line) == Some(name))?;
    let continues = |line: &String| line.trim().is_empty() || line.starts_with([' ', '\t', '-']);
    let mut end = start + 1;
    while end < lines.len() && continues(&lines[end]) {
        end += 1;
    }
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dependency, Fingerprint, Id, Kind};
    use proptest::prelude::*;

    const HASH: &str = "3f9a2c1b7d04";

    fn fingerprint(text: &str) -> Fingerprint {
        text.parse().unwrap()
    }

    const DOCUMENT: &str = "\
---
# Leading comment.
kind: decision
owner: someone # trailing comment
depends:
  # Why this edge exists.
  - id: 6
    hash: \"000000000000\"
tags: [a, b]
---
# Title

Body.
";

    #[test]
    fn rewrites_only_the_changed_field() {
        let updated = update(DOCUMENT, |m| m.depends[0].hash = Some(fingerprint(HASH))).unwrap();
        let expected = DOCUMENT.replace(
            "  # Why this edge exists.\n  - id: 6\n    hash: \"000000000000\"\n",
            &format!("  - id: \"0006\"\n    hash: \"{HASH}\"\n"),
        );
        assert_eq!(updated, expected);
    }

    #[test]
    fn unchanged_metadata_leaves_text_alone() {
        assert_eq!(update(DOCUMENT, |_| {}).unwrap(), DOCUMENT);
    }

    #[test]
    fn inserts_fields_in_order() {
        let text = "---\nkind: decision\nowner: x\n---\n# T\n";
        let updated = update(text, |m| {
            m.depends.push(Dependency {
                id: Id::new(1),
                hash: None,
            });
            m.implemented = Some(fingerprint(HASH));
        })
        .unwrap();
        assert_eq!(
            updated,
            format!(
                "---\nkind: decision\nimplemented: \"{HASH}\"\ndepends:\n  - id: \"0001\"\nowner: x\n---\n# T\n"
            )
        );
    }

    #[test]
    fn inserts_at_top_without_preceding_field() {
        let text = "---\nowner: x\nkind: decision\n---\n";
        let updated = update(text, |m| m.slug = Some("short".into())).unwrap();
        assert_eq!(
            updated,
            "---\nowner: x\nkind: decision\nslug: \"short\"\n---\n"
        );
    }

    #[test]
    fn removes_emptied_fields() {
        let text = format!(
            "---\nkind: decision\nimplemented: \"{HASH}\"\ndepends:\n  - id: \"0001\"\n\nowner: x\n---\n"
        );
        let updated = update(&text, |m| {
            m.depends.clear();
            m.implemented = None;
        })
        .unwrap();
        assert_eq!(updated, "---\nkind: decision\n\nowner: x\n---\n");
    }

    #[test]
    fn replaces_flow_style_and_compact_sequences() {
        let flow = "---\nkind: decision\ndepends: [{id: 1}]\n---\n";
        let compact = "---\nkind: decision\ndepends:\n- id: 1\n---\n";
        for text in [flow, compact] {
            let updated = update(text, |m| m.kind = Kind::Requirement).unwrap();
            assert!(updated.starts_with("---\nkind: requirement\n"), "{updated}");
            assert!(updated.ends_with(&text["---\nkind: decision\n".len()..]));
            let updated = update(text, |m| m.depends[0].hash = Some(fingerprint(HASH))).unwrap();
            let expected = format!("depends:\n  - id: \"0001\"\n    hash: \"{HASH}\"\n---\n");
            assert!(updated.ends_with(&expected), "{updated}");
        }
    }

    #[test]
    fn keeps_windows_line_endings() {
        let text = "---\r\nkind: decision\r\n---\r\n# T\r\n";
        let updated = update(text, |m| m.implemented = Some(fingerprint(HASH))).unwrap();
        assert_eq!(
            updated,
            format!("---\r\nkind: decision\r\nimplemented: \"{HASH}\"\r\n---\r\n# T\r\n")
        );
    }

    #[test]
    fn refuses_to_change_unknown_fields() {
        let error = update(DOCUMENT, |m| {
            m.extra.remove("owner");
        })
        .unwrap_err();
        assert!(matches!(error, EditError::Unsupported(key) if key == "owner"));
    }

    #[test]
    fn refuses_edits_it_cannot_place_safely() {
        // The key is quoted, so it is not recognised, and inserting a second
        // `kind` would not be read back as intended.
        let text = "---\n\"kind\": decision\n---\n";
        let error = update(text, |m| m.kind = Kind::Requirement).unwrap_err();
        assert!(matches!(error, EditError::Unsafe), "{error:?}");
    }

    /// Generates metadata with every field the tool writes.
    fn metadata() -> impl Strategy<Value = Metadata> {
        let kind = prop::sample::select(<Kind as strum::VariantArray>::VARIANTS);
        let stamp =
            prop::option::of(any::<u64>().prop_map(|v| fingerprint(&format!("{:012x}", v >> 16))));
        let slug = prop::option::of("[a-z0-9\"\\-]{1,12}");
        let edge = (0u64..20, prop::option::of(any::<u64>())).prop_map(|(id, hash)| Dependency {
            id: Id::new(id),
            hash: hash.map(|v| fingerprint(&format!("{:012x}", v >> 16))),
        });
        let depends = prop::collection::vec(edge, 0..4);
        (kind, stamp, slug, depends).prop_map(|(kind, implemented, slug, depends)| Metadata {
            kind,
            implemented,
            slug,
            depends,
            extra: Default::default(),
        })
    }

    proptest! {
        #[test]
        fn rewrites_between_any_metadata(old in metadata(), new in metadata(), extra in "[a-z]{1,8}") {
            let base = format!("---\nkind: decision\n{extra}_field: 1\n---\n# Body\n");
            let old_text = update(&base, |m| { let extra = m.extra.clone(); *m = old.clone(); m.extra = extra; }).unwrap();
            let new_text = update(&old_text, |m| { let extra = m.extra.clone(); *m = new.clone(); m.extra = extra; }).unwrap();
            let document = Document::parse(&new_text).unwrap();
            prop_assert_eq!(document.metadata.kind, new.kind);
            prop_assert_eq!(document.metadata.depends, new.depends);
            prop_assert_eq!(document.metadata.slug, new.slug);
            prop_assert_eq!(document.body, "# Body\n");
            let line = format!("{extra}_field: 1\n");
            prop_assert!(new_text.contains(&line));
        }
    }

    #[test]
    fn updates_files() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("0001-a.md");
        fs::write(&path, "---\nkind: decision\n---\n# A\n").unwrap();
        update_file(&path, |m| m.kind = Kind::Requirement).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "---\nkind: requirement\n---\n# A\n"
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
