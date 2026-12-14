//! Creating documents and completing them after they were edited.
// rdd: 0003, 0007, 0011

use crate::{
    Dependency, Document, Entry, Id, Kind, Layout, ParseError, Repository, SPEC_DIR, edit,
};
use std::{collections::BTreeSet, path::PathBuf};

/// Derives a slug from a title.
///
/// The title is lowercased, every run of characters other than ASCII letters
/// and digits becomes a single hyphen, and hyphens are stripped from both
/// ends.
// rdd: 0003
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_owned()
}

/// Reports whether a slug is one that `slugify` could produce.
pub fn is_valid_slug(slug: &str) -> bool {
    slugify(slug) == slug
}

/// Error returned when a document cannot be created or completed.
#[derive(Debug, thiserror::Error)]
pub enum AuthorError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Edit(#[from] edit::EditError),
    #[error("slug `{0}` may only contain lowercase letters, digits and single hyphens")]
    InvalidSlug(String),
    #[error("{id} cannot depend on {upstream}, because that would create a cycle")]
    Cycle { id: Id, upstream: Id },
}

/// Returns the slug a document should have: the pinned one, or else the
/// one derived from its title.
pub fn wanted_slug(document: &Document) -> Result<String, AuthorError> {
    match &document.metadata.slug {
        Some(slug) if is_valid_slug(slug) => Ok(slug.clone()),
        Some(slug) => Err(AuthorError::InvalidSlug(slug.clone())),
        None => Ok(slugify(&document.title().unwrap_or_default())),
    }
}

/// Returns the path of a document relative to the repository root.
///
/// A document with an empty slug is named after its ID alone.
pub fn document_path(id: Id, slug: &str, layout: Layout) -> PathBuf {
    let name = if slug.is_empty() {
        id.to_string()
    } else {
        format!("{id}-{slug}")
    };
    let spec = PathBuf::from(SPEC_DIR);
    match layout {
        Layout::File => spec.join(format!("{name}.md")),
        Layout::Directory => spec.join(name).join("README.md"),
    }
}

/// Returns the directory or file that names a document, which is what is
/// renamed when its slug changes.
pub fn named_path(entry: &Entry) -> PathBuf {
    match entry.layout {
        Layout::File => entry.path.clone(),
        Layout::Directory => entry.path.parent().unwrap_or(&entry.path).to_owned(),
    }
}

/// Returns the body a new document starts from.
pub fn template(kind: Kind, title: &str) -> String {
    let sections: &[&str] = match kind {
        Kind::Requirement => &["Requirements"],
        Kind::Decision => &["Decision", "Rationale", "Alternatives considered"],
        Kind::Specification => &[],
    };
    let mut body = format!("# {title}\n");
    for section in sections {
        body.push_str(&format!("\n## {section}\n"));
    }
    body
}

/// Builds the full text of a new document.
///
/// The edges are stamped with the current fingerprints of the upstream
/// documents, which must exist.
pub fn new_document(kind: Kind, depends: &[&Entry], body: &str) -> Result<String, AuthorError> {
    let text = format!("---\nkind: {kind}\n---\n\n{body}");
    let depends = depends.iter().map(|upstream| Dependency {
        id: upstream.id,
        hash: Some(upstream.fingerprint),
    });
    let depends: Vec<Dependency> = depends.collect();
    Ok(edit::update(&text, |metadata| metadata.depends = depends)?)
}

/// Replaces the body of a document, keeping its frontmatter as it is.
pub fn replace_body(text: &str, body: &str) -> Result<String, AuthorError> {
    let parts = crate::document::split(text)?;
    Ok(format!("{}{body}", &text[..parts.body]))
}

/// Completes a document after it was edited, and returns its new text with a
/// description of each change.
///
/// Edges without a hash are stamped, and an edge is added for every body
/// reference that is not in `depends` yet. Edges and references to documents
/// that do not exist are left alone, so that a check reports them. The
/// repository is the state before the edit, and may not contain the document
/// at all.
// rdd: 0011
pub fn complete(
    repository: &Repository,
    id: Id,
    text: &str,
) -> Result<(String, Vec<String>), AuthorError> {
    let document = Document::parse(text)?;
    let mut metadata = document.metadata.clone();
    let mut descriptions = Vec::new();
    for dependency in &mut metadata.depends {
        if dependency.hash.is_none()
            && let Some(upstream) = repository.get(dependency.id)
        {
            dependency.hash = Some(upstream.fingerprint);
            descriptions.push(format!("stamped the edge to {}", upstream.id));
        }
    }
    let listed: BTreeSet<Id> = metadata.depends.iter().map(|d| d.id).collect();
    let mentioned: BTreeSet<Id> = document.references().iter().map(|r| r.id).collect();
    for upstream in mentioned.difference(&listed) {
        if let Some(upstream) = repository.get(*upstream)
            && upstream.id != id
        {
            metadata.depends.push(Dependency {
                id: upstream.id,
                hash: Some(upstream.fingerprint),
            });
            descriptions.push(format!("now depends on {}, which it mentions", upstream.id));
        }
    }
    for dependency in &metadata.depends {
        let upstream = dependency.id;
        let reaches = repository.upstream(upstream, true);
        if upstream == id || reaches.iter().any(|entry| entry.id == id) {
            return Err(AuthorError::Cycle { id, upstream });
        }
    }
    let text = edit::update(text, |m| *m = metadata)?;
    Ok((text, descriptions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fingerprint;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn slugifies_titles() {
        assert_eq!(slugify("Storage layout and IDs"), "storage-layout-and-ids");
        assert_eq!(
            slugify("  Use the `axum` framework!  "),
            "use-the-axum-framework"
        );
        assert_eq!(slugify("Größe & Ölpreis"), "gr-e-lpreis");
        assert_eq!(slugify("---"), "");
        assert_eq!(slugify(""), "");
    }

    #[test]
    fn validates_slugs() {
        for slug in ["storage", "a-b-1", ""] {
            assert!(is_valid_slug(slug), "{slug:?}");
        }
        for slug in ["Storage", "a--b", "-a", "a/b", "../x", "a b"] {
            assert!(!is_valid_slug(slug), "{slug:?}");
        }
    }

    #[test]
    fn prefers_pinned_slug() {
        let parse = |text: &str| Document::parse(text).unwrap();
        let derived = parse("---\nkind: decision\n---\n# Use Rust\n");
        assert_eq!(wanted_slug(&derived).unwrap(), "use-rust");
        let pinned = parse("---\nkind: decision\nslug: rust\n---\n# Use Rust\n");
        assert_eq!(wanted_slug(&pinned).unwrap(), "rust");
        let invalid = parse("---\nkind: decision\nslug: ../x\n---\n# Use Rust\n");
        assert!(matches!(
            wanted_slug(&invalid),
            Err(AuthorError::InvalidSlug(_))
        ));
    }

    #[test]
    fn builds_paths() {
        let id = Id::new(12);
        assert_eq!(
            document_path(id, "a-b", Layout::File),
            PathBuf::from("spec/0012-a-b.md")
        );
        assert_eq!(
            document_path(id, "a-b", Layout::Directory),
            PathBuf::from("spec/0012-a-b/README.md")
        );
        assert_eq!(
            document_path(id, "", Layout::File),
            PathBuf::from("spec/0012.md")
        );
    }

    #[test]
    fn templates_have_title_and_sections() {
        assert_eq!(template(Kind::Specification, "T"), "# T\n");
        assert_eq!(template(Kind::Requirement, "T"), "# T\n\n## Requirements\n");
        assert!(template(Kind::Decision, "T").contains("\n## Rationale\n"));
    }

    #[test]
    fn replaces_body() {
        let text = "---\nkind: decision # note\n---\n# Old\n";
        assert_eq!(
            replace_body(text, "# New\n").unwrap(),
            "---\nkind: decision # note\n---\n# New\n"
        );
    }

    /// A repository with documents 1 and 2, where 2 depends on 1.
    fn repository() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let spec = dir.path().join(SPEC_DIR);
        fs::create_dir(&spec).unwrap();
        let root = Fingerprint::of("# Root");
        fs::write(
            spec.join("0001-root.md"),
            "---\nkind: requirement\n---\n# Root\n",
        )
        .unwrap();
        let leaf = format!(
            "---\nkind: decision\ndepends:\n  - id: \"0001\"\n    hash: \"{root}\"\n---\n# Leaf\n"
        );
        fs::write(spec.join("0002-leaf.md"), leaf).unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        (dir, repository)
    }

    #[test]
    fn creates_documents_with_stamped_edges() {
        let (_dir, repository) = repository();
        let root = repository.get(Id::new(1)).unwrap();
        let text = new_document(Kind::Decision, &[root], "# New\n").unwrap();
        assert_eq!(
            text,
            format!(
                "---\nkind: decision\ndepends:\n  - id: \"0001\"\n    hash: \"{}\"\n---\n\n# New\n",
                root.fingerprint
            )
        );
    }

    #[test]
    fn completes_edges() {
        let (_dir, repository) = repository();
        let text = concat!(
            "---\nkind: decision\ndepends:\n  - id: 1\n  - id: 7\n---\n",
            "# New\n\nSee rdd",
            "-0002, rdd",
            "-0009 and rdd",
            "-0003.\n",
        );
        let (completed, descriptions) = complete(&repository, Id::new(3), text).unwrap();
        assert_eq!(
            descriptions,
            [
                "stamped the edge to 0001",
                "now depends on 0002, which it mentions"
            ]
        );
        let metadata = Document::parse(&completed).unwrap().metadata;
        let ids: Vec<u64> = metadata.depends.iter().map(|d| d.id.value()).collect();
        assert_eq!(ids, [1, 7, 2]);
        assert!(metadata.depends[0].hash.is_some());
        assert!(metadata.depends[1].hash.is_none());
        assert!(completed.ends_with(concat!("rdd", "-0003.\n")));
    }

    #[test]
    fn completion_refuses_cycles() {
        let (_dir, repository) = repository();
        let text = concat!(
            "---\nkind: requirement\n---\n# Root\n\nNow uses rdd",
            "-0002.\n"
        );
        let error = complete(&repository, Id::new(1), text).unwrap_err();
        assert!(matches!(error, AuthorError::Cycle { upstream, .. } if upstream == Id::new(2)));
    }

    #[test]
    fn completion_reports_parse_errors() {
        let (_dir, repository) = repository();
        let error = complete(&repository, Id::new(3), "# no frontmatter").unwrap_err();
        assert!(matches!(error, AuthorError::Parse(_)));
    }
}
