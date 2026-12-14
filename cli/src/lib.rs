//! Command-line interface of `rdd`.
//!
//! Every command loads the repository that contains the current directory,
//! queries the document graph, and prints the result either as text for
//! people or, with `--json`, as a single JSON value for programs.
// rdd: 0007

mod output;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use output::{Check, Finding, Linked, Severity, Show, Status, Summary, Suspect};
use rdd_core::{EdgeState, Entry, Id, Kind, Problem, Repository, State};
use std::{
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

/// Exit code for a command that ran and found problems.
const EXIT_PROBLEMS: u8 = 1;

/// Exit code for a usage or input and output error.
const EXIT_ERROR: u8 = 2;

/// Track requirements, decisions and specifications as a dependency graph.
#[derive(Clone, Debug, Parser)]
#[command(name = "rdd", version)]
pub struct Options {
    /// Print a single JSON value instead of text.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Debug, Subcommand)]
enum Command {
    /// List documents.
    List {
        /// Only list documents of this kind.
        #[arg(long)]
        kind: Option<Kind>,
        /// Only list documents in this implementation state.
        #[arg(long)]
        state: Option<State>,
        /// Only list documents with a suspect edge.
        #[arg(long)]
        suspect: bool,
    },
    /// Show one document with its edges.
    Show { id: Id },
    /// List the documents that a document depends on.
    Deps {
        id: Id,
        /// Include the documents they depend on as well.
        #[arg(long)]
        transitive: bool,
    },
    /// List what needs attention.
    Status {
        /// Also list documents that are not implemented yet.
        #[arg(long)]
        planned: bool,
    },
    /// Report every inconsistency in the repository.
    Check {
        /// Report suspect edges as warnings.
        #[arg(long)]
        allow_suspect: bool,
        /// Report changed documents as warnings.
        #[arg(long)]
        allow_changed: bool,
    },
}

impl Options {
    /// Runs the command in the current directory and prints to standard
    /// output.
    pub fn run(&self) -> ExitCode {
        let result = std::env::current_dir()
            .context("cannot determine the current directory")
            .and_then(|dir| self.execute(&dir, &mut io::stdout().lock()));
        match result {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(EXIT_PROBLEMS),
            Err(error) => {
                eprintln!("error: {error:#}");
                ExitCode::from(EXIT_ERROR)
            }
        }
    }

    /// Runs the command for the repository that contains a directory.
    ///
    /// Returns whether the command found the repository free of problems.
    /// Only `check` ever returns `false`.
    pub fn execute(&self, dir: &Path, out: &mut dyn Write) -> Result<bool> {
        let repository = Repository::open(dir)?;
        let mut clean = true;
        match &self.command {
            Command::List {
                kind,
                state,
                suspect,
            } => {
                let listed: Vec<Summary> = repository
                    .entries()
                    .iter()
                    .map(|entry| Summary::new(&repository, entry))
                    .filter(|summary| kind.is_none_or(|kind| summary.kind == kind))
                    .filter(|summary| state.is_none_or(|state| summary.state == state))
                    .filter(|summary| !suspect || summary.suspect)
                    .collect();
                self.print(out, &listed[..], output::summaries)?;
            }
            Command::Show { id } => {
                let show = show(&repository, find(&repository, *id)?);
                self.print(out, &show, output::show)?;
            }
            Command::Deps { id, transitive } => {
                find(&repository, *id)?;
                let listed: Vec<Summary> = repository
                    .upstream(*id, *transitive)
                    .into_iter()
                    .map(|entry| Summary::new(&repository, entry))
                    .collect();
                self.print(out, &listed[..], output::summaries)?;
            }
            Command::Status { planned } => {
                let status = status(&repository, *planned);
                self.print(out, &status, output::status)?;
            }
            Command::Check {
                allow_suspect,
                allow_changed,
            } => {
                let check = check(&repository, *allow_suspect, *allow_changed);
                clean = check.errors() == 0;
                self.print(out, &check, output::check)?;
            }
        }
        Ok(clean)
    }

    /// Prints a value as JSON or with the given text renderer.
    fn print<T: serde::Serialize + ?Sized>(
        &self,
        out: &mut dyn Write,
        value: &T,
        text: impl FnOnce(&mut dyn Write, &T) -> io::Result<()>,
    ) -> Result<()> {
        if self.json {
            serde_json::to_writer_pretty(&mut *out, value)?;
            writeln!(out)?;
        } else {
            text(out, value)?;
        }
        Ok(())
    }
}

/// Looks up a document, failing if the ID is not in use.
fn find(repository: &Repository, id: Id) -> Result<&Entry> {
    match repository.get(id) {
        Some(entry) => Ok(entry),
        None => bail!("no document with ID {id}"),
    }
}

/// Collects what `show` prints about a document.
fn show(repository: &Repository, entry: &Entry) -> Show {
    let title = |id| repository.get(id).and_then(|entry| entry.document.title());
    let depends = repository.edges(entry).into_iter().map(|edge| Linked {
        id: edge.id,
        state: edge.state,
        title: title(edge.id),
    });
    let dependents = repository.downstream(entry.id, false).into_iter();
    let dependents = dependents.flat_map(|dependent| {
        let edges = repository.edges(dependent).into_iter();
        edges.filter(|edge| edge.id == entry.id).map(|edge| Linked {
            id: dependent.id,
            state: edge.state,
            title: dependent.document.title(),
        })
    });
    Show {
        summary: Summary::new(repository, entry),
        fingerprint: entry.document.fingerprint(),
        implemented: entry.document.metadata.implemented,
        depends: depends.collect(),
        dependents: dependents.collect(),
    }
}

/// Collects what `status` prints.
fn status(repository: &Repository, planned: bool) -> Status {
    let mut suspect = Vec::new();
    for entry in repository.entries() {
        let edges = repository.edges(entry).into_iter();
        let upstream: Vec<Summary> = edges
            .filter(|edge| edge.state == EdgeState::Suspect)
            .filter_map(|edge| repository.get(edge.id))
            .map(|upstream| Summary::new(repository, upstream))
            .collect();
        if !upstream.is_empty() {
            suspect.push(Suspect {
                document: Summary::new(repository, entry),
                upstream,
            });
        }
    }
    let in_state = |state| -> Vec<Summary> {
        let entries = repository.entries().iter();
        entries
            .filter(|entry| entry.document.state() == state)
            .map(|entry| Summary::new(repository, entry))
            .collect()
    };
    Status {
        suspect,
        changed: in_state(State::Changed),
        planned: planned.then(|| in_state(State::Planned)),
    }
}

/// Collects what `check` prints.
fn check(repository: &Repository, allow_suspect: bool, allow_changed: bool) -> Check {
    let finding = |problem: Problem| {
        let (kind, allowed) = match problem {
            Problem::Malformed { .. } => ("malformed", false),
            Problem::DuplicateId { .. } => ("duplicate-id", false),
            Problem::MissingUpstream { .. } => ("missing-upstream", false),
            Problem::Cycle { .. } => ("cycle", false),
            Problem::SuspectEdge { .. } => ("suspect-edge", allow_suspect),
            Problem::Changed { .. } => ("changed", allow_changed),
        };
        Finding {
            severity: if allowed {
                Severity::Warning
            } else {
                Severity::Error
            },
            kind,
            message: problem.to_string(),
        }
    };
    Check {
        problems: repository.problems().into_iter().map(finding).collect(),
    }
}

#[cfg(test)]
mod tests;
