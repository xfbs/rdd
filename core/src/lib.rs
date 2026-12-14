//! Document graph for requirements-driven development.
//!
//! This crate reads the documents stored in the `spec/` directory of a
//! repository, links them into a dependency graph, and derives the state that
//! is never stored: which edges are suspect, whether a document is
//! implemented, and which inconsistencies the graph contains. It does not
//! print anything. Presentation is left to the command-line crate.
// rdd: 0015

mod author;
mod code;
mod document;
mod edit;
mod fingerprint;
mod id;
mod reference;
mod renumber;
mod repository;
mod search;

pub use author::{
    AuthorError, complete, document_path, is_valid_slug, named_path, new_document, replace_body,
    slugify, template, wanted_slug,
};
pub use code::{CodeTag, IGNORE_FILE, SKILL_DIR, scan as scan_code};
pub use document::{Dependency, Document, Kind, Metadata, ParseError, ParseNameError, State};
pub use edit::{EditError, update, update_file};
pub use fingerprint::{Fingerprint, ParseFingerprintError};
pub use id::{Id, ParseIdError};
pub use reference::{Reference, find as find_references, find_in_prose};
pub use renumber::{RenumberError, Renumbering, Rewrite};
pub use repository::{
    Edge, EdgeState, Entry, Error, Layout, LoadError, Malformed, Problem, Repository, SPEC_DIR,
};
pub use search::{Hit, search};
