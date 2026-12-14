//! Document graph for requirements-driven development.
//!
//! This crate reads the documents stored in the `spec/` directory of a
//! repository, links them into a dependency graph, and derives the state that
//! is never stored: which edges are suspect, whether a document is
//! implemented, and which inconsistencies the graph contains. It does not
//! print anything. Presentation is left to the command-line crate.

mod document;
mod fingerprint;
mod id;
mod repository;

pub use document::{
    Dependency, Document, Kind, Metadata, ParseError, ParseKindError, ParseStateError, State,
};
pub use fingerprint::{Fingerprint, ParseFingerprintError};
pub use id::{Id, ParseIdError};
pub use repository::{
    Edge, EdgeState, Entry, Error, Layout, LoadError, Malformed, Problem, Repository, SPEC_DIR,
};
