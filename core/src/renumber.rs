//! Moving a document to a new ID.
//!
//! Renumbering rewrites every reference to the document: edges, body
//! references and code tags. It is planned in full before anything is
//! written, so that a renumbering that cannot be done changes nothing.
// rdd: 0003, 0007

use crate::{
    Document, EditError, Entry, Fingerprint, Id, ParseError, Repository, document, edit,
    named_path, reference,
};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// Error returned when a document cannot be renumbered.
#[derive(Debug, thiserror::Error)]
pub enum RenumberError {
    #[error("no document with ID {0}")]
    Missing(Id),
    #[error("ID {0} is used by several documents, resolve the duplicate first")]
    Duplicate(Id),
    #[error("ID {0} is already taken")]
    Taken(Id),
    #[error(
        "ID {id} has no document, but is named at {location}, which would then refer to the renumbered one"
    )]
    Named { id: Id, location: String },
    #[error("`{}` cannot be parsed, so references in it cannot be rewritten", .0.display())]
    Malformed(PathBuf),
    #[error("`{}` is not valid UTF-8, so the tags in it cannot be rewritten", .0.display())]
    NotUtf8(PathBuf),
    #[error("cannot read `{}`: {source}", .path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error(transparent)]
    Parse(#[from] ParseError),
}

/// A file whose content changes, with the number of references rewritten in
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    /// Path relative to the repository root.
    pub path: PathBuf,
    pub text: String,
    pub references: usize,
}

/// Everything that renumbering a document changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renumbering {
    pub old: Id,
    pub new: Id,
    /// Documents whose text changes, at their paths before the rename.
    pub documents: Vec<Rewrite>,
    /// Source files whose tags change.
    pub code: Vec<Rewrite>,
    /// The file or directory of the document, before and after.
    pub rename: (PathBuf, PathBuf),
}

impl Renumbering {
    /// Plans moving a document to a new ID.
    pub fn plan(repository: &Repository, old: Id, new: Id) -> Result<Self, RenumberError> {
        let entry = repository.get(old).ok_or(RenumberError::Missing(old))?;
        if !repository.is_unique(old) {
            return Err(RenumberError::Duplicate(old));
        }
        let taken = repository.entries().iter().any(|entry| entry.id == new);
        if taken || repository.malformed().iter().any(|entry| entry.id == new) {
            return Err(RenumberError::Taken(new));
        }
        if let Some(malformed) = repository.malformed().first() {
            return Err(RenumberError::Malformed(malformed.path.clone()));
        }
        if let Some(tag) = repository.tags_of(new).first() {
            let location = format!("{}:{}", tag.path.display(), tag.line);
            return Err(RenumberError::Named { id: new, location });
        }
        for other in repository.entries() {
            let named = other.document.references().iter().any(|r| r.id == new);
            let linked = other.document.metadata.depends.iter().any(|d| d.id == new);
            if named || linked {
                let location = other.path.display().to_string();
                return Err(RenumberError::Named { id: new, location });
            }
        }

        // Rewrite references in every document, and note the fingerprints
        // before and after, keyed by the new IDs.
        let renamed = |id: Id| if id == old { new } else { id };
        let mut rewritten = Vec::new();
        let mut before = BTreeMap::new();
        let mut after = BTreeMap::new();
        for other in repository.entries() {
            let text = read(repository.root(), &other.path)?;
            let (text, references) = rewrite_document(&text, old, new)?;
            before.insert(renamed(other.id), other.fingerprint);
            after.insert(renamed(other.id), Document::parse(&text)?.fingerprint());
            rewritten.push((other, text, references));
        }

        // Rewriting only changes IDs, not meaning, so stamps that were
        // current before are moved to the new fingerprints.
        let mut documents = Vec::new();
        for (other, text, references) in rewritten {
            let text = restamp(&text, other, renamed(other.id), &before, &after)?;
            let original = read(repository.root(), &other.path)?;
            if text != original {
                documents.push(Rewrite {
                    path: other.path.clone(),
                    text,
                    references,
                });
            }
        }

        let mut code = Vec::new();
        let mut paths: Vec<&Path> = repository
            .tags_of(old)
            .iter()
            .map(|t| t.path.as_path())
            .collect();
        paths.dedup();
        for path in paths {
            let bytes =
                fs::read(repository.root().join(path)).map_err(|source| RenumberError::Io {
                    path: path.to_owned(),
                    source,
                })?;
            let text =
                String::from_utf8(bytes).map_err(|_| RenumberError::NotUtf8(path.to_owned()))?;
            let spans = reference::find(&text).into_iter().filter(|r| r.id == old);
            let spans: Vec<_> = spans.map(|r| r.span).collect();
            code.push(Rewrite {
                path: path.to_owned(),
                references: spans.len(),
                text: replace(&text, &spans, new),
            });
        }

        let from = named_path(entry);
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        // The ID is the leading digits, followed by the slug, if any, and the
        // extension of a file.
        let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
        let to = from.with_file_name(format!("{new}{rest}"));
        Ok(Self {
            old,
            new,
            documents,
            code,
            rename: (from, to),
        })
    }

    /// Writes the planned changes below a repository root.
    pub fn apply(&self, root: &Path) -> io::Result<()> {
        for rewrite in self.documents.iter().chain(&self.code) {
            fs::write(root.join(&rewrite.path), &rewrite.text)?;
        }
        let (from, to) = &self.rename;
        fs::rename(root.join(from), root.join(to))
    }
}

/// Reads a file below the repository root.
fn read(root: &Path, path: &Path) -> Result<String, RenumberError> {
    fs::read_to_string(root.join(path)).map_err(|source| RenumberError::Io {
        path: path.to_owned(),
        source,
    })
}

/// Rewrites the edges and body references of a document that name `old`,
/// and returns the new text with the number of references rewritten.
fn rewrite_document(text: &str, old: Id, new: Id) -> Result<(String, usize), RenumberError> {
    let document = Document::parse(text)?;
    let edges = document
        .metadata
        .depends
        .iter()
        .filter(|d| d.id == old)
        .count();
    let text = edit::update(text, |metadata| {
        for dependency in &mut metadata.depends {
            if dependency.id == old {
                dependency.id = new;
            }
        }
    })?;
    let body = document::split(&text)?.body;
    let spans: Vec<_> = reference::find_in_prose(&text[body..])
        .into_iter()
        .filter(|r| r.id == old)
        .map(|r| r.span.start + body..r.span.end + body)
        .collect();
    Ok((replace(&text, &spans, new), edges + spans.len()))
}

/// Moves stamps that matched the old fingerprints to the new ones.
fn restamp(
    text: &str,
    entry: &Entry,
    id: Id,
    before: &BTreeMap<Id, Fingerprint>,
    after: &BTreeMap<Id, Fingerprint>,
) -> Result<String, RenumberError> {
    let moved = |stamp: Option<Fingerprint>, upstream: Id| match (
        before.get(&upstream),
        after.get(&upstream),
    ) {
        (Some(&old), Some(&new)) if stamp == Some(old) => Some(new),
        _ => stamp,
    };
    Ok(edit::update(text, |metadata| {
        for dependency in &mut metadata.depends {
            dependency.hash = moved(dependency.hash, dependency.id);
        }
        if metadata.implemented == Some(entry.fingerprint) {
            metadata.implemented = moved(metadata.implemented, id);
        }
    })?)
}

/// Replaces the digits at the given spans, which must not overlap, with an ID.
fn replace(text: &str, spans: &[std::ops::Range<usize>], id: Id) -> String {
    let mut result = text.to_owned();
    let mut spans = spans.to_vec();
    spans.sort_by_key(|span| std::cmp::Reverse(span.start));
    for span in spans {
        result.replace_range(span, &id.to_string());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SPEC_DIR;
    use tempfile::TempDir;

    // Tags in these tests are assembled with `concat!`, so that scanning this
    // repository does not mistake them for real tags.

    /// Writes files below a new repository root and loads it.
    fn repository(files: &[(&str, String)]) -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(SPEC_DIR)).unwrap();
        for (path, content) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let repository = Repository::load(dir.path()).unwrap();
        (dir, repository)
    }

    fn hash(body: &str) -> Fingerprint {
        Fingerprint::of(body)
    }

    /// A root document 1 and a leaf 2 that depends on it and mentions it,
    /// both implemented, with code tagged with 1.
    fn sample() -> (TempDir, Repository) {
        let root = "# Root\n\nSee rdd-0001 itself.".replace("rdd-", concat!("rd", "d-"));
        let leaf =
            "# Leaf\n\nBuilt on rdd-0001, not `rdd-0001`.".replace("rdd-", concat!("rd", "d-"));
        repository(&[
            (
                "spec/0001-root.md",
                format!(
                    "---\nkind: requirement\nimplemented: \"{}\"\n---\n{root}\n",
                    hash(&root)
                ),
            ),
            (
                "spec/0002-leaf/README.md",
                format!(
                    "---\nkind: decision\nimplemented: \"{}\"\ndepends:\n  - id: 1\n    hash: \"{}\"\n---\n{leaf}\n",
                    hash(&leaf),
                    hash(&root)
                ),
            ),
            (
                "src/main.rs",
                concat!("// rdd", ": 0002, 0001\nfn main() {}\n// rdd", "-0001\n").into(),
            ),
        ])
    }

    #[test]
    fn rewrites_every_reference() {
        let (dir, repository) = sample();
        let plan = Renumbering::plan(&repository, Id::new(1), Id::new(7)).unwrap();
        assert_eq!(
            plan.rename,
            ("spec/0001-root.md".into(), "spec/0007-root.md".into())
        );
        assert_eq!(plan.documents.len(), 2);
        assert_eq!(
            plan.documents
                .iter()
                .map(|d| d.references)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(plan.code[0].references, 2);
        assert_eq!(
            plan.code[0].text,
            concat!("// rdd", ": 0002, 0007\nfn main() {}\n// rdd", "-0007\n")
        );
        plan.apply(dir.path()).unwrap();

        let repository = Repository::load(dir.path()).unwrap();
        assert!(
            repository.problems().is_empty(),
            "{:?}",
            repository.problems()
        );
        let leaf = repository.get(Id::new(2)).unwrap();
        assert_eq!(leaf.document.metadata.depends[0].id, Id::new(7));
        assert!(
            leaf.document
                .body
                .contains(concat!("Built on rdd", "-0007, not `rdd", "-0001`."))
        );
        let root = repository.get(Id::new(7)).unwrap();
        assert!(root.document.body.contains(concat!("rdd", "-0007 itself")));
        assert_eq!(repository.tags_of(Id::new(7)).len(), 2);
    }

    #[test]
    fn keeps_stale_stamps_stale() {
        let (dir, _) = sample();
        let path = dir.path().join("spec/0002-leaf/README.md");
        let text = fs::read_to_string(&path).unwrap();
        let stale = text.replace(
            &format!("hash: \"{}\"", hash_of_root(&text)),
            "hash: \"000000000000\"",
        );
        fs::write(&path, stale).unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        Renumbering::plan(&repository, Id::new(1), Id::new(7))
            .unwrap()
            .apply(dir.path())
            .unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        let problems = repository.problems();
        assert_eq!(
            problems,
            [crate::Problem::SuspectEdge {
                id: Id::new(2),
                upstream: Id::new(7)
            }]
        );
    }

    /// Returns the hash recorded on the first edge of a document text.
    fn hash_of_root(text: &str) -> String {
        let document = Document::parse(text).unwrap();
        document.metadata.depends[0].hash.unwrap().to_string()
    }

    #[test]
    fn renames_directories_and_names_without_slug() {
        let (_dir, sample) = sample();
        let plan = Renumbering::plan(&sample, Id::new(2), Id::new(12)).unwrap();
        assert_eq!(
            plan.rename,
            ("spec/0002-leaf".into(), "spec/0012-leaf".into())
        );
        let (_dir, bare) = repository(&[("spec/0003.md", "---\nkind: decision\n---\n".into())]);
        let plan = Renumbering::plan(&bare, Id::new(3), Id::new(4)).unwrap();
        assert_eq!(plan.rename, ("spec/0003.md".into(), "spec/0004.md".into()));
    }

    #[test]
    fn refuses_unsafe_renumbering() {
        let (dir, repository) = sample();
        let plan = |old, new| {
            Renumbering::plan(&repository, Id::new(old), Id::new(new))
                .unwrap_err()
                .to_string()
        };
        assert_eq!(plan(9, 10), "no document with ID 0009");
        assert_eq!(plan(1, 2), "ID 0002 is already taken");
        fs::write(dir.path().join("src/lib.rs"), concat!("// rdd", ": 0042\n")).unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        let error = Renumbering::plan(&repository, Id::new(1), Id::new(42)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "ID 0042 has no document, but is named at src/lib.rs:1, which would then refer to the renumbered one"
        );
        fs::write(dir.path().join("spec/0003-bad.md"), "broken").unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        let error = Renumbering::plan(&repository, Id::new(1), Id::new(8)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "`spec/0003-bad.md` cannot be parsed, so references in it cannot be rewritten"
        );
        fs::write(
            dir.path().join("spec/0001-copy.md"),
            "---\nkind: decision\n---\n",
        )
        .unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        let error = Renumbering::plan(&repository, Id::new(1), Id::new(8)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "ID 0001 is used by several documents, resolve the duplicate first"
        );
    }
}
