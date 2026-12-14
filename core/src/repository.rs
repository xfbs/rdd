//! Loading of all documents in a repository and queries over their graph.
// rdd: 0020

use crate::{CodeTag, Document, Fingerprint, Id, ParseError, State, code};
use serde::Serialize;
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
    fmt, fs, io,
    path::{Path, PathBuf},
};

/// Name of the directory that holds the documents.
// rdd: 0003
pub const SPEC_DIR: &str = "spec";

/// Name of the document file in the directory layout.
const README: &str = "README.md";

/// How a document is stored on disk.
// rdd: 0003
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A single file, `spec/<id>-<slug>.md`.
    File,
    /// A directory with attachments, `spec/<id>-<slug>/README.md`.
    Directory,
}

/// A document that was loaded from the repository.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: Id,
    /// The slug found in the file name. It may be empty.
    pub slug: String,
    /// Path of the markdown file, relative to the repository root.
    pub path: PathBuf,
    pub layout: Layout,
    pub document: Document,
    /// Fingerprint of the body, computed once when the document is loaded.
    pub fingerprint: Fingerprint,
    /// Line of the file on which the body starts, counted from 1.
    pub body_line: usize,
}

impl Entry {
    /// Derives the implementation state from the cached fingerprint.
    // rdd: 0010
    pub fn state(&self) -> State {
        match self.document.metadata.implemented {
            None => State::Planned,
            Some(stamp) if stamp == self.fingerprint => State::Implemented,
            Some(_) => State::Changed,
        }
    }
}

/// Error that prevented one document from being loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("cannot read file: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Parse(#[from] ParseError),
}

/// A document that exists on disk but could not be loaded.
#[derive(Debug)]
pub struct Malformed {
    pub id: Id,
    /// Path of the markdown file, relative to the repository root.
    pub path: PathBuf,
    pub error: LoadError,
}

/// Error returned when a repository cannot be opened.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no `{SPEC_DIR}` directory found in `{}` or any parent directory", .0.display())]
    NotFound(PathBuf),
    #[error("cannot read `{}`: {source}", .path.display())]
    Io { path: PathBuf, source: io::Error },
}

/// Whether an edge is up to date with the document it points at.
// rdd: 0004
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, strum::Display)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum EdgeState {
    /// The upstream document has the fingerprint recorded on the edge.
    Current,
    /// The upstream document has changed since the edge was stamped, or the
    /// edge has never been stamped.
    Suspect,
    /// The upstream document does not exist.
    Missing,
}

/// An edge of a document together with its derived state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The upstream document.
    pub id: Id,
    /// The fingerprint recorded on the edge.
    pub hash: Option<Fingerprint>,
    pub state: EdgeState,
}

/// An inconsistency in the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A document cannot be read or parsed.
    Malformed { path: PathBuf, error: String },
    /// Several documents share one ID.
    DuplicateId { id: Id, paths: Vec<PathBuf> },
    /// A document depends on a document that does not exist.
    MissingUpstream { id: Id, upstream: Id },
    /// A document mentions a document in its body without depending on it.
    UnlistedReference { id: Id, upstream: Id },
    /// A code tag names a document that does not exist.
    UnknownTag { path: PathBuf, line: usize, id: Id },
    /// Documents depend on each other in a cycle.
    Cycle { ids: Vec<Id> },
    /// An upstream document changed since the edge was last reviewed.
    SuspectEdge { id: Id, upstream: Id },
    /// A document pins a slug that cannot be used in a file name.
    InvalidSlug { id: Id, slug: String },
    /// A document changed since it was marked implemented.
    Changed { id: Id },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { path, error } => write!(f, "{}: {error}", path.display()),
            Self::DuplicateId { id, paths } => {
                write!(f, "{id}: ID is used by several documents:")?;
                for (index, path) in paths.iter().enumerate() {
                    let separator = if index == 0 { " " } else { ", " };
                    write!(f, "{separator}{}", path.display())?;
                }
                Ok(())
            }
            Self::MissingUpstream { id, upstream } => {
                write!(f, "{id}: depends on {upstream}, which does not exist")
            }
            Self::UnlistedReference { id, upstream } => {
                write!(f, "{id}: mentions {upstream} but does not depend on it")
            }
            Self::UnknownTag { path, line, id } => {
                let path = path.display();
                write!(f, "{path}:{line}: tag names {id}, which does not exist")
            }
            Self::Cycle { ids } => {
                write!(f, "dependency cycle between")?;
                for (index, id) in ids.iter().enumerate() {
                    let separator = if index == 0 { " " } else { ", " };
                    write!(f, "{separator}{id}")?;
                }
                Ok(())
            }
            Self::SuspectEdge { id, upstream } => {
                write!(f, "{id}: {upstream} changed since it was last reviewed")
            }
            Self::InvalidSlug { id, slug } => write!(
                f,
                "{id}: slug `{slug}` may only contain lowercase letters, digits and single hyphens"
            ),
            Self::Changed { id } => {
                write!(f, "{id}: document changed since it was marked implemented")
            }
        }
    }
}

/// All documents of a repository and the graph they form.
///
/// Loading never fails because of a single bad document. Documents that
/// cannot be parsed are set aside and reported as problems, so that the rest
/// of the graph can still be queried.
#[derive(Debug)]
pub struct Repository {
    root: PathBuf,
    entries: Vec<Entry>,
    malformed: Vec<Malformed>,
    /// Position in `entries` of the first document with each ID.
    index: BTreeMap<Id, usize>,
    /// Documents that depend on each document, the reverse of the edges.
    dependents: BTreeMap<Id, BTreeSet<Id>>,
    /// Code tags, found when they are first needed.
    code_tags: OnceCell<Vec<CodeTag>>,
}

impl Repository {
    /// Finds the repository root by walking up from a directory.
    ///
    /// The root is the nearest directory that contains a `spec` directory.
    // rdd: 0003
    pub fn discover(start: &Path) -> Result<PathBuf, Error> {
        start
            .ancestors()
            .find(|dir| dir.join(SPEC_DIR).is_dir())
            .map(Path::to_owned)
            .ok_or_else(|| Error::NotFound(start.to_owned()))
    }

    /// Finds the repository that contains a directory and loads it.
    pub fn open(start: &Path) -> Result<Self, Error> {
        Self::load(&Self::discover(start)?)
    }

    /// Loads all documents below a repository root.
    pub fn load(root: &Path) -> Result<Self, Error> {
        let dir = root.join(SPEC_DIR);
        let io_error = |source| Error::Io {
            path: dir.clone(),
            source,
        };
        let mut names = Vec::new();
        for item in fs::read_dir(&dir).map_err(io_error)? {
            let item = item.map_err(io_error)?;
            if let Ok(name) = item.file_name().into_string() {
                names.push(name);
            }
        }
        names.sort();

        let mut entries = Vec::new();
        let mut malformed = Vec::new();
        for name in names {
            let (stem, layout) = if dir.join(&name).is_dir() {
                (name.as_str(), Layout::Directory)
            } else if let Some(stem) = name.strip_suffix(".md") {
                (stem, Layout::File)
            } else {
                continue;
            };
            let Some((id, slug)) = parse_name(stem) else {
                continue;
            };
            let mut path = Path::new(SPEC_DIR).join(&name);
            if layout == Layout::Directory {
                path.push(README);
            }
            match read_document(&root.join(&path)) {
                Ok((document, body_line)) => entries.push(Entry {
                    id,
                    slug: slug.to_owned(),
                    path,
                    layout,
                    fingerprint: document.fingerprint(),
                    body_line,
                    document,
                }),
                Err(error) => malformed.push(Malformed { id, path, error }),
            }
        }

        let mut index = BTreeMap::new();
        let mut dependents: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
        for (position, entry) in entries.iter().enumerate() {
            index.entry(entry.id).or_insert(position);
            for dependency in &entry.document.metadata.depends {
                dependents
                    .entry(dependency.id)
                    .or_default()
                    .insert(entry.id);
            }
        }
        Ok(Self {
            root: root.to_owned(),
            entries,
            malformed,
            index,
            dependents,
            code_tags: OnceCell::new(),
        })
    }

    /// Returns the repository root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns all loaded documents, ordered by file name.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns the documents that could not be loaded.
    pub fn malformed(&self) -> &[Malformed] {
        &self.malformed
    }

    /// Looks up a document by ID.
    ///
    /// If several documents share the ID, the first by file name is returned.
    pub fn get(&self, id: Id) -> Option<&Entry> {
        self.index.get(&id).map(|&position| &self.entries[position])
    }

    /// Returns the ID for a new document: one more than the highest in use.
    // rdd: 0003
    pub fn next_id(&self) -> Id {
        let entries = self.entries.iter().map(|entry| entry.id);
        let malformed = self.malformed.iter().map(|entry| entry.id);
        let highest = entries.chain(malformed).map(Id::value).max().unwrap_or(0);
        Id::new(highest + 1)
    }

    /// Reports whether exactly one document, loaded or malformed, has an ID.
    pub fn is_unique(&self, id: Id) -> bool {
        let entries = self.entries.iter().map(|entry| entry.id);
        let malformed = self.malformed.iter().map(|entry| entry.id);
        entries
            .chain(malformed)
            .filter(|&other| other == id)
            .count()
            == 1
    }

    /// Returns every code tag in the repository, ordered by path and line.
    ///
    /// The repository is scanned on the first call.
    // rdd: 0006
    pub fn code_tags(&self) -> &[CodeTag] {
        self.code_tags.get_or_init(|| code::scan(&self.root))
    }

    /// Returns the code tags that name a document.
    pub fn tags_of(&self, id: Id) -> Vec<&CodeTag> {
        self.code_tags().iter().filter(|tag| tag.id == id).collect()
    }

    /// Returns the documents mentioned in the body of a document that it
    /// does not depend on, ordered by ID.
    // rdd: 0011
    pub fn unlisted_references(&self, entry: &Entry) -> Vec<Id> {
        let depends = &entry.document.metadata.depends;
        let listed: BTreeSet<Id> = depends.iter().map(|dependency| dependency.id).collect();
        let references = entry.document.references().into_iter();
        let mentioned: BTreeSet<Id> = references.map(|reference| reference.id).collect();
        let unlisted = mentioned.into_iter();
        unlisted
            .filter(|id| *id != entry.id && !listed.contains(id))
            .collect()
    }

    /// Returns the edges of a document with their derived state.
    // rdd: 0004
    pub fn edges(&self, entry: &Entry) -> Vec<Edge> {
        let edge = |dependency: &crate::Dependency| {
            let state = match self.get(dependency.id) {
                None => EdgeState::Missing,
                Some(upstream) if dependency.hash == Some(upstream.fingerprint) => {
                    EdgeState::Current
                }
                Some(_) => EdgeState::Suspect,
            };
            Edge {
                id: dependency.id,
                hash: dependency.hash,
                state,
            }
        };
        entry.document.metadata.depends.iter().map(edge).collect()
    }

    /// Reports whether a document has at least one suspect edge.
    pub fn is_suspect(&self, entry: &Entry) -> bool {
        self.edges(entry)
            .iter()
            .any(|edge| edge.state == EdgeState::Suspect)
    }

    /// Returns the documents that a document depends on, ordered by ID.
    ///
    /// With `transitive`, the documents they depend on are included as well.
    /// Edges to documents that do not exist are skipped.
    pub fn upstream(&self, id: Id, transitive: bool) -> Vec<&Entry> {
        self.closure(id, transitive, |entry| {
            let depends = &entry.document.metadata.depends;
            depends.iter().map(|dependency| dependency.id).collect()
        })
    }

    /// Returns the documents that depend on a document, ordered by ID.
    ///
    /// With `transitive`, this is everything a change to the document could
    /// affect.
    pub fn downstream(&self, id: Id, transitive: bool) -> Vec<&Entry> {
        self.closure(id, transitive, |entry| {
            let dependents = self.dependents.get(&entry.id).into_iter().flatten();
            dependents.copied().collect()
        })
    }

    /// Collects the documents reachable from a document, excluding itself
    /// unless it is part of a cycle.
    fn closure(&self, id: Id, transitive: bool, next: impl Fn(&Entry) -> Vec<Id>) -> Vec<&Entry> {
        let mut found = BTreeSet::new();
        let mut queue: Vec<Id> = self.get(id).map(&next).unwrap_or_default();
        while let Some(current) = queue.pop() {
            let Some(entry) = self.get(current) else {
                continue;
            };
            if found.insert(current) && transitive {
                queue.extend(next(entry));
            }
        }
        found.into_iter().filter_map(|id| self.get(id)).collect()
    }

    /// Finds every violation of an invariant in the repository.
    // rdd: 0012
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for malformed in &self.malformed {
            problems.push(Problem::Malformed {
                path: malformed.path.clone(),
                error: malformed.error.to_string(),
            });
        }

        let mut paths: BTreeMap<Id, Vec<PathBuf>> = BTreeMap::new();
        let entries = self.entries.iter().map(|entry| (entry.id, &entry.path));
        let malformed = self.malformed.iter().map(|entry| (entry.id, &entry.path));
        for (id, path) in entries.chain(malformed) {
            paths.entry(id).or_default().push(path.clone());
        }
        let paths_ids: BTreeSet<Id> = paths.keys().copied().collect();
        for (id, mut paths) in paths {
            if paths.len() > 1 {
                paths.sort();
                problems.push(Problem::DuplicateId { id, paths });
            }
        }

        let mut suspect = Vec::new();
        for entry in &self.entries {
            for edge in self.edges(entry) {
                let (id, upstream) = (entry.id, edge.id);
                match edge.state {
                    EdgeState::Current => {}
                    EdgeState::Suspect => suspect.push(Problem::SuspectEdge { id, upstream }),
                    EdgeState::Missing => problems.push(Problem::MissingUpstream { id, upstream }),
                }
            }
        }
        for entry in &self.entries {
            for upstream in self.unlisted_references(entry) {
                problems.push(Problem::UnlistedReference {
                    id: entry.id,
                    upstream,
                });
            }
        }
        let known = paths_ids;
        for tag in self.code_tags() {
            if !known.contains(&tag.id) {
                problems.push(Problem::UnknownTag {
                    path: tag.path.clone(),
                    line: tag.line,
                    id: tag.id,
                });
            }
        }
        for entry in &self.entries {
            if let Some(slug) = &entry.document.metadata.slug
                && !crate::is_valid_slug(slug)
            {
                problems.push(Problem::InvalidSlug {
                    id: entry.id,
                    slug: slug.clone(),
                });
            }
        }
        for ids in self.cycles() {
            problems.push(Problem::Cycle { ids });
        }
        problems.extend(suspect);
        for entry in &self.entries {
            if entry.state() == State::Changed {
                problems.push(Problem::Changed { id: entry.id });
            }
        }
        problems
    }

    /// Finds the groups of documents that depend on each other in a cycle.
    ///
    /// A group is a strongly connected component of the graph with more than
    /// one document, or a single document that depends on itself.
    fn cycles(&self) -> Vec<Vec<Id>> {
        let mut cycles = Vec::new();
        let mut seen: BTreeSet<Id> = BTreeSet::new();
        for &id in self.index.keys() {
            if seen.contains(&id) {
                continue;
            }
            let upstream: BTreeSet<Id> = self.upstream(id, true).iter().map(|e| e.id).collect();
            if !upstream.contains(&id) {
                continue;
            }
            let downstream: BTreeSet<Id> = self.downstream(id, true).iter().map(|e| e.id).collect();
            let component: Vec<Id> = upstream.intersection(&downstream).copied().collect();
            seen.extend(&component);
            cycles.push(component);
        }
        cycles
    }
}

/// Splits a file stem into the ID and the slug.
// rdd: 0003
fn parse_name(stem: &str) -> Option<(Id, &str)> {
    let (id, slug) = stem.split_once('-').unwrap_or((stem, ""));
    Some((id.parse().ok()?, slug))
}

/// Reads and parses one document file.
///
/// Also returns the line on which the body starts.
fn read_document(path: &Path) -> Result<(Document, usize), LoadError> {
    let text = fs::read_to_string(path)?;
    let document = Document::parse(&text)?;
    let body = crate::document::split(&text)?.body;
    Ok((document, text[..body].matches('\n').count() + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Formats a document with the given edges, each an ID and a hash.
    fn text(title: &str, depends: &[(&str, &str)]) -> String {
        let mut text = String::from("---\nkind: decision\n");
        if !depends.is_empty() {
            text.push_str("depends:\n");
        }
        for (id, hash) in depends {
            text.push_str(&format!("  - id: \"{id}\"\n    hash: \"{hash}\"\n"));
        }
        text.push_str(&format!("---\n\n# {title}\n"));
        text
    }

    /// Returns the fingerprint of a document written by `text`.
    fn hash(title: &str) -> String {
        Fingerprint::of(&format!("# {title}")).to_string()
    }

    /// Creates a repository from pairs of path below `spec` and content.
    fn repository(files: &[(&str, String)]) -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(SPEC_DIR)).unwrap();
        for (path, content) in files {
            let path = dir.path().join(SPEC_DIR).join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let repository = Repository::load(dir.path()).unwrap();
        (dir, repository)
    }

    fn ids(entries: &[&Entry]) -> Vec<u64> {
        entries.iter().map(|entry| entry.id.value()).collect()
    }

    /// A chain 3 -> 2 -> 1 with current edges, and 4 -> 1 with a stale edge.
    fn chain() -> (TempDir, Repository) {
        repository(&[
            ("0001-root.md", text("Root", &[])),
            ("0002-middle.md", text("Middle", &[("0001", &hash("Root"))])),
            (
                "0003-leaf/README.md",
                text("Leaf", &[("0002", &hash("Middle"))]),
            ),
            ("0004-stale.md", text("Stale", &[("0001", "000000000000")])),
        ])
    }

    #[test]
    fn loads_both_layouts() {
        let (_dir, repository) = chain();
        let entries = repository.entries();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].layout, Layout::File);
        assert_eq!(entries[0].slug, "root");
        assert_eq!(entries[0].path, Path::new("spec/0001-root.md"));
        assert_eq!(entries[0].body_line, 4);
        assert_eq!(entries[1].body_line, 7);
        assert_eq!(entries[2].layout, Layout::Directory);
        assert_eq!(entries[2].path, Path::new("spec/0003-leaf/README.md"));
        assert_eq!(entries[2].document.title().as_deref(), Some("Leaf"));
    }

    #[test]
    fn ignores_files_that_are_not_documents() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            ("README.md", "notes".into()),
            ("0002-diagram.svg", "<svg/>".into()),
            ("assets/logo.svg", "<svg/>".into()),
            ("0003-leaf/diagram.svg", "<svg/>".into()),
            ("0003-leaf/README.md", text("Leaf", &[])),
        ]);
        assert_eq!(
            ids(&repository.entries().iter().collect::<Vec<_>>()),
            [1, 3]
        );
        assert!(repository.problems().is_empty());
    }

    #[test]
    fn discovers_root_from_subdirectory() {
        let (dir, _) = chain();
        let nested = dir.path().join("src/deep");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(Repository::discover(&nested).unwrap(), dir.path());
        assert_eq!(Repository::open(&nested).unwrap().entries().len(), 4);
    }

    #[test]
    fn discover_fails_without_spec_directory() {
        let dir = TempDir::new().unwrap();
        let error = Repository::discover(dir.path()).unwrap_err();
        assert!(matches!(error, Error::NotFound(_)));
    }

    #[test]
    fn derives_edge_states() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            (
                "0002-mixed.md",
                text(
                    "Mixed",
                    &[("0001", &hash("Root")), ("0009", "000000000000")],
                ),
            ),
            ("0003-stale.md", text("Stale", &[("0001", "000000000000")])),
            (
                "0004-bare.md",
                "---\nkind: decision\ndepends:\n  - id: 1\n---\n".into(),
            ),
        ]);
        let states = |id| {
            let edges = repository.edges(repository.get(Id::new(id)).unwrap());
            edges.iter().map(|edge| edge.state).collect::<Vec<_>>()
        };
        assert_eq!(states(2), [EdgeState::Current, EdgeState::Missing]);
        assert_eq!(states(3), [EdgeState::Suspect]);
        assert_eq!(states(4), [EdgeState::Suspect]);
        assert!(!repository.is_suspect(repository.get(Id::new(2)).unwrap()));
        assert!(repository.is_suspect(repository.get(Id::new(3)).unwrap()));
    }

    #[test]
    fn walks_upstream_and_downstream() {
        let (_dir, repository) = chain();
        assert_eq!(ids(&repository.upstream(Id::new(3), false)), [2]);
        assert_eq!(ids(&repository.upstream(Id::new(3), true)), [1, 2]);
        assert_eq!(ids(&repository.downstream(Id::new(1), false)), [2, 4]);
        assert_eq!(ids(&repository.downstream(Id::new(1), true)), [2, 3, 4]);
        assert!(repository.upstream(Id::new(1), true).is_empty());
        assert!(repository.upstream(Id::new(99), true).is_empty());
    }

    #[test]
    fn consistent_repository_has_no_problems() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            ("0002-middle.md", text("Middle", &[("0001", &hash("Root"))])),
        ]);
        assert_eq!(repository.problems(), []);
    }

    #[test]
    fn reports_suspect_and_missing_edges() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            (
                "0002-leaf.md",
                text(
                    "Leaf",
                    &[("0001", "000000000000"), ("0007", "000000000000")],
                ),
            ),
        ]);
        let (id, upstream) = (Id::new(2), Id::new(7));
        assert_eq!(
            repository.problems(),
            [
                Problem::MissingUpstream { id, upstream },
                Problem::SuspectEdge {
                    id,
                    upstream: Id::new(1)
                },
            ]
        );
    }

    #[test]
    fn reports_malformed_documents() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", "# No frontmatter\n".into()),
            ("0002-empty/attachment.svg", "<svg/>".into()),
        ]);
        assert!(repository.entries().is_empty());
        let problems = repository.problems();
        assert_eq!(problems.len(), 2);
        assert!(matches!(
            &problems[0],
            Problem::Malformed { path, error }
                if path == Path::new("spec/0001-root.md") && error.contains("frontmatter")
        ));
        assert!(matches!(
            &problems[1],
            Problem::Malformed { path, .. } if path == Path::new("spec/0002-empty/README.md")
        ));
    }

    #[test]
    fn reports_duplicate_ids() {
        let (_dir, repository) = repository(&[
            ("0001-one.md", text("One", &[])),
            ("0001-other/README.md", text("Other", &[])),
            ("1-broken.md", "broken".into()),
        ]);
        let problems = repository.problems();
        assert!(problems.contains(&Problem::DuplicateId {
            id: Id::new(1),
            paths: vec![
                "spec/0001-one.md".into(),
                "spec/0001-other/README.md".into(),
                "spec/1-broken.md".into(),
            ],
        }));
        assert_eq!(repository.get(Id::new(1)).unwrap().slug, "one");
    }

    #[test]
    fn reports_cycles() {
        let (_dir, repository) = repository(&[
            ("0001-a.md", text("A", &[("0002", &hash("B"))])),
            ("0002-b.md", text("B", &[("0003", &hash("C"))])),
            ("0003-c.md", text("C", &[("0001", &hash("A"))])),
            ("0004-d.md", text("D", &[("0001", &hash("A"))])),
            ("0005-e.md", text("E", &[("0005", &hash("E"))])),
        ]);
        let ids = |ids: &[u64]| ids.iter().copied().map(Id::new).collect();
        assert_eq!(
            repository.problems(),
            [
                Problem::Cycle {
                    ids: ids(&[1, 2, 3])
                },
                Problem::Cycle { ids: ids(&[5]) },
            ]
        );
    }

    #[test]
    fn reports_changed_documents() {
        let stamped =
            |stamp: &str| format!("---\nkind: decision\nimplemented: \"{stamp}\"\n---\n# T\n");
        let (_dir, repository) = repository(&[
            ("0001-done.md", stamped(&hash("T"))),
            ("0002-changed.md", stamped("000000000000")),
        ]);
        assert_eq!(repository.problems(), [Problem::Changed { id: Id::new(2) }]);
    }

    #[test]
    fn reports_unlisted_references() {
        let body = concat!(
            "# Leaf\n\nUses rdd",
            "-0001, rdd",
            "-0002, rdd",
            "-0003 and `rdd",
            "-0004`.\n"
        );
        let leaf = format!(
            "---\nkind: decision\ndepends:\n  - id: \"0001\"\n    hash: \"{}\"\n---\n{body}",
            hash("Root")
        );
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            ("0002-other.md", text("Other", &[])),
            ("0003-leaf.md", leaf),
        ]);
        let entry = repository.get(Id::new(3)).unwrap();
        assert_eq!(repository.unlisted_references(entry), [Id::new(2)]);
        assert_eq!(
            repository.problems(),
            [Problem::UnlistedReference {
                id: Id::new(3),
                upstream: Id::new(2)
            }]
        );
    }

    #[test]
    fn reports_unknown_code_tags() {
        let (dir, _) = repository(&[
            ("0001-root.md", text("Root", &[])),
            ("0002-bad.md", "broken".into()),
        ]);
        let source = concat!("// rdd", ": 0001\n// rdd", ": 0002, 0009\n");
        fs::write(dir.path().join("main.rs"), source).unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        assert_eq!(repository.code_tags().len(), 3);
        assert_eq!(repository.tags_of(Id::new(1)).len(), 1);
        let problems = repository.problems();
        assert_eq!(
            problems[1..],
            [Problem::UnknownTag {
                path: "main.rs".into(),
                line: 2,
                id: Id::new(9)
            }]
        );
    }

    #[test]
    fn reports_invalid_slugs() {
        let pinned = |slug: &str| format!("---\nkind: decision\nslug: \"{slug}\"\n---\n# T\n");
        let (_dir, repository) = repository(&[
            ("0001-ok.md", pinned("ok")),
            ("0002-bad.md", pinned("../Bad")),
        ]);
        assert_eq!(
            repository.problems(),
            [Problem::InvalidSlug {
                id: Id::new(2),
                slug: "../Bad".into()
            }]
        );
    }

    #[test]
    fn next_id_follows_highest() {
        let (_dir, repository) = repository(&[
            ("0002-a.md", text("A", &[])),
            ("0007-b.md", "broken".into()),
        ]);
        assert_eq!(repository.next_id(), Id::new(8));
    }

    #[test]
    fn next_id_of_empty_repository_is_one() {
        let (_dir, repository) = repository(&[]);
        assert_eq!(repository.next_id(), Id::new(1));
    }

    #[test]
    fn uniqueness_counts_malformed_documents() {
        let (_dir, repository) = repository(&[
            ("0001-root.md", text("Root", &[])),
            ("0002-a.md", text("A", &[])),
            ("0002-b.md", "broken".into()),
        ]);
        assert!(repository.is_unique(Id::new(1)));
        assert!(!repository.is_unique(Id::new(2)));
        assert!(!repository.is_unique(Id::new(3)));
    }

    #[test]
    fn problems_describe_themselves() {
        let problem = Problem::DuplicateId {
            id: Id::new(1),
            paths: vec!["spec/0001-a.md".into(), "spec/0001-b.md".into()],
        };
        assert_eq!(
            problem.to_string(),
            "0001: ID is used by several documents: spec/0001-a.md, spec/0001-b.md"
        );
        let problem = Problem::Cycle {
            ids: vec![Id::new(1), Id::new(2)],
        };
        assert_eq!(problem.to_string(), "dependency cycle between 0001, 0002");
    }
}
