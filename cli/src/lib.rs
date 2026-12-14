//! Command-line interface of `rdd`.
//!
//! Every command loads the repository that contains the current directory,
//! queries the document graph, and prints the result either as text for
//! people or, with `--json`, as a single JSON value for programs.
// rdd: 0014, 0015, 0021

mod author;
mod help;
mod output;
mod setup;
mod write;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use output::{
    Changes, Check, Finding, Found, FoundLine, Governing, Graph, GraphEdge, Impact, Linked,
    Location, Node, Severity, Show, Status, Summary, Suspect,
};
use rdd_core::{EdgeState, Entry, Id, Kind, Layout, Problem, Repository, State};
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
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
    /// Set up a repository with a `spec/` directory.
    Init {
        /// Do not install the skill into the project.
        #[arg(long)]
        no_skill: bool,
    },
    /// Install or print the skill that teaches agents to use `rdd`.
    #[command(subcommand)]
    Skill(SkillCommand),
    /// Create a document with the next free ID.
    New {
        /// The title, which becomes the level-1 heading. It can be left out
        /// when the title is written in the editor or read from standard input.
        title: Option<String>,
        #[arg(long, default_value = "specification")]
        kind: Kind,
        /// A document the new one depends on.
        #[arg(long = "depends", value_name = "ID")]
        depends: Vec<Id>,
        /// Store the document as a directory, so that it can hold attachments.
        #[arg(long)]
        dir: bool,
        /// Do not open the editor.
        #[arg(long)]
        no_edit: bool,
        /// Read the body from standard input.
        #[arg(long)]
        stdin: bool,
    },
    /// Edit a document in the editor.
    Edit {
        id: Id,
        /// Read the new body from standard input instead.
        #[arg(long)]
        stdin: bool,
    },
    /// Delete a document that nothing references any more.
    Remove {
        id: Id,
        /// Also remove every document that depends on it.
        #[arg(long)]
        recursive: bool,
    },
    /// Move a document to a new ID and rewrite every reference to it.
    Renumber {
        old: Id,
        /// The new ID. Without it, the next free ID is used.
        new: Option<Id>,
    },
    /// Rename files so that their slugs match the titles again.
    Reslug { ids: Vec<Id> },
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
    /// List everything a change to a document could affect.
    Impact { id: Id },
    /// List the code locations tagged with a document.
    Refs { id: Id },
    /// List the documents tagged in files or directories.
    Governs {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Add edges from a document to the documents it depends on.
    Link {
        id: Id,
        #[arg(required = true)]
        upstream: Vec<Id>,
    },
    /// Remove edges from a document.
    Unlink {
        id: Id,
        #[arg(required = true)]
        upstream: Vec<Id>,
    },
    /// Change the kind of a document.
    Set {
        id: Id,
        #[arg(long)]
        kind: Kind,
    },
    /// Acknowledge suspect edges after reviewing a document.
    Ack {
        /// The document that was reviewed.
        #[arg(required_unless_present = "dependents_of")]
        id: Option<Id>,
        /// The upstream documents it was reviewed against. Without any, every
        /// suspect edge of the document is acknowledged.
        upstream: Vec<Id>,
        /// Acknowledge every edge that points at this document instead, after
        /// a change that does not alter its meaning.
        #[arg(long, value_name = "ID", conflicts_with_all = ["id", "upstream"])]
        dependents_of: Option<Id>,
    },
    /// Mark documents as implemented by the code as it is now.
    Implement {
        #[arg(required = true)]
        ids: Vec<Id>,
    },
    /// Print the dependency graph.
    Graph {
        #[arg(long, value_enum, default_value_t = GraphFormat::Tree)]
        format: GraphFormat,
    },
    /// Find documents that contain every word of a query.
    Search {
        #[arg(required = true)]
        query: Vec<String>,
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

#[derive(Clone, Debug, Subcommand)]
enum SkillCommand {
    /// Install the skill into the project, replacing an existing copy.
    Install {
        /// Install it for the user instead, into the Claude configuration
        /// directory.
        #[arg(long)]
        user: bool,
    },
    /// Print the skill.
    Show,
}

/// Text format of the graph.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum GraphFormat {
    Mermaid,
    Dot,
    Tree,
}

/// What a command uses from its surroundings, so that tests can replace it.
pub struct Environment {
    /// The directory the command runs in.
    pub dir: PathBuf,
    pub stdin: Box<dyn Read>,
    /// Whether standard output is a terminal, in which case an editor can be
    /// opened.
    pub interactive: bool,
    /// Shell command that opens a file in an editor.
    pub editor: String,
    /// The Claude configuration directory, if it can be found.
    pub config_dir: Option<PathBuf>,
}

impl Environment {
    /// Describes the surroundings of the running process.
    pub fn current() -> Result<Self> {
        Ok(Self {
            dir: std::env::current_dir().context("cannot determine the current directory")?,
            stdin: Box::new(io::stdin()),
            interactive: io::stdout().is_terminal(),
            editor: std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_owned()),
            config_dir: config_dir(),
        })
    }

    /// Describes a non-interactive run in a directory, with empty input.
    pub fn at(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
            stdin: Box::new(io::empty()),
            interactive: false,
            editor: "false".to_owned(),
            config_dir: None,
        }
    }
}

impl Options {
    /// Runs the command in the current directory and prints to standard
    /// output.
    pub fn run(&self) -> ExitCode {
        let result = Environment::current()
            .and_then(|mut env| self.execute_in(&mut env, &mut io::stdout().lock()));
        match result {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(EXIT_PROBLEMS),
            // The reader of the output went away, as with `rdd list | head`.
            Err(error) if is_broken_pipe(&error) => ExitCode::SUCCESS,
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
        self.execute_in(&mut Environment::at(dir), out)
    }

    /// Runs the command in an environment.
    ///
    /// Returns whether the command found the repository free of problems.
    pub fn execute_in(&self, env: &mut Environment, out: &mut dyn Write) -> Result<bool> {
        match &self.command {
            Command::Init { no_skill } => {
                let initialized = setup::init(env, !no_skill)?;
                self.print(out, &initialized, output::initialized)?;
                return Ok(true);
            }
            Command::Skill(SkillCommand::Install { user }) => {
                let installed = setup::install_skill(env, *user)?;
                self.print(out, &installed, output::installed)?;
                return Ok(true);
            }
            Command::Skill(SkillCommand::Show) => {
                let skill = setup::Skill {
                    content: setup::SKILL,
                };
                self.print(out, &skill, |out, skill| {
                    out.write_all(skill.content.as_bytes())
                })?;
                return Ok(true);
            }
            _ => {}
        }
        let repository = Repository::open(&env.dir)?;
        let dir = env.dir.clone();
        let dir = dir.as_path();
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
            Command::Impact { id } => {
                let impact = impact(&repository, find(&repository, *id)?);
                self.print(out, &impact, output::impact)?;
            }
            Command::Refs { id } => {
                let tags = repository.tags_of(*id).into_iter();
                let locations: Vec<Location> = tags.map(Location::from).collect();
                self.print(out, &locations[..], output::locations)?;
            }
            Command::Governs { paths } => {
                let governing = governs(&repository, dir, paths)?;
                self.print(out, &governing[..], output::governing)?;
            }
            Command::New {
                title,
                kind,
                depends,
                dir: directory,
                no_edit,
                stdin,
            } => {
                let options = author::NewOptions {
                    title: title.as_deref(),
                    kind: *kind,
                    depends,
                    layout: if *directory {
                        Layout::Directory
                    } else {
                        Layout::File
                    },
                    edit: !no_edit,
                    stdin: *stdin,
                };
                let saved = author::new(&repository, env, options)?;
                self.print(out, &saved, output::saved)?;
            }
            Command::Edit { id, stdin } => {
                let saved = author::edit(&repository, env, *id, *stdin)?;
                self.print(out, &saved, output::saved)?;
            }
            Command::Remove { id, recursive } => {
                self.print_changes(out, write::remove(&repository, *id, *recursive)?)?;
            }
            Command::Renumber { old, new } => {
                self.print_changes(out, write::renumber(&repository, *old, *new)?)?;
            }
            Command::Reslug { ids } => {
                self.print_changes(out, author::reslug(&repository, ids)?)?;
            }
            Command::Link { id, upstream } => {
                self.print_changes(out, write::link(&repository, *id, upstream)?)?;
            }
            Command::Unlink { id, upstream } => {
                self.print_changes(out, write::unlink(&repository, *id, upstream)?)?;
            }
            Command::Set { id, kind } => {
                self.print_changes(out, write::set_kind(&repository, *id, *kind)?)?;
            }
            Command::Ack {
                id,
                upstream,
                dependents_of,
            } => {
                let changes = match (dependents_of, id) {
                    (Some(target), _) => write::ack_dependents_of(&repository, *target)?,
                    (None, Some(id)) => write::ack(&repository, *id, upstream)?,
                    (None, None) => unreachable!("clap requires an ID"),
                };
                self.print_changes(out, changes)?;
            }
            Command::Implement { ids } => {
                self.print_changes(out, write::implement(&repository, ids)?)?;
            }
            Command::Graph { format } => {
                let graph = graph(&repository);
                let render = match format {
                    GraphFormat::Mermaid => output::mermaid,
                    GraphFormat::Dot => output::dot,
                    GraphFormat::Tree => output::tree,
                };
                self.print(out, &graph, render)?;
            }
            Command::Search { query } => {
                let found: Vec<Found> = rdd_core::search(&repository, &query.join(" "))
                    .into_iter()
                    .map(|hit| Found {
                        summary: Summary::new(&repository, hit.entry),
                        lines: hit
                            .lines
                            .into_iter()
                            .map(|(line, text)| FoundLine {
                                line,
                                text: text.to_owned(),
                            })
                            .collect(),
                    })
                    .collect();
                self.print(out, &found[..], output::found)?;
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
            Command::Init { .. } | Command::Skill(_) => unreachable!("handled above"),
        }
        Ok(clean)
    }

    /// Prints the changes made by a command.
    fn print_changes(&self, out: &mut dyn Write, changes: Vec<output::Change>) -> Result<()> {
        self.print(out, &Changes { changes }, output::changes)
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

/// Reports whether an error was caused by writing to a closed pipe.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    let mut io = error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>());
    io.any(|error| error.kind() == io::ErrorKind::BrokenPipe)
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
        fingerprint: entry.fingerprint,
        implemented: entry.document.metadata.implemented,
        depends: depends.collect(),
        dependents: dependents.collect(),
        code: locations(repository, [entry.id]),
    }
}

/// Collects the code tags that name any of the given documents.
fn locations(repository: &Repository, ids: impl IntoIterator<Item = Id>) -> Vec<Location> {
    let ids: Vec<Id> = ids.into_iter().collect();
    let tags = repository.code_tags().iter();
    tags.filter(|tag| ids.contains(&tag.id))
        .map(Location::from)
        .collect()
}

/// Collects what `impact` prints about a document.
fn impact(repository: &Repository, entry: &Entry) -> Impact {
    let summary = |entry| Summary::new(repository, entry);
    let direct = repository.downstream(entry.id, false);
    let all = repository.downstream(entry.id, true);
    let affected = all.iter().map(|entry| entry.id).chain([entry.id]);
    let code = locations(repository, affected);
    let indirect = all
        .iter()
        .filter(|entry| !direct.iter().any(|d| d.id == entry.id));
    Impact {
        document: summary(entry),
        indirect: indirect.map(|entry| summary(entry)).collect(),
        dependents: direct.into_iter().map(summary).collect(),
        code,
    }
}

/// Collects what `governs` prints for paths given relative to a directory.
fn governs(repository: &Repository, dir: &Path, paths: &[PathBuf]) -> Result<Vec<Governing>> {
    let root = repository.root().canonicalize()?;
    let mut prefixes = Vec::new();
    for path in paths {
        let absolute = dir.join(path);
        let canonical = absolute
            .canonicalize()
            .with_context(|| format!("cannot find `{}`", path.display()))?;
        let Ok(relative) = canonical.strip_prefix(&root) else {
            bail!("`{}` is outside the repository", path.display());
        };
        prefixes.push(relative.to_owned());
    }
    let mut governing: BTreeMap<Id, Vec<Location>> = BTreeMap::new();
    for tag in repository.code_tags() {
        if prefixes.iter().any(|prefix| tag.path.starts_with(prefix)) {
            governing
                .entry(tag.id)
                .or_default()
                .push(Location::from(tag));
        }
    }
    let governing = governing.into_iter().map(|(id, code)| {
        let entry = repository.get(id);
        Governing {
            id,
            title: entry.and_then(|entry| entry.document.title()),
            exists: entry.is_some(),
            code,
        }
    });
    Ok(governing.collect())
}

/// Finds the Claude configuration directory: `$CLAUDE_CONFIG_DIR`, or else
/// `.claude` in the home directory.
fn config_dir() -> Option<PathBuf> {
    let configured = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty());
    let home = || std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".claude"));
    configured.map(PathBuf::from).or_else(home)
}

/// Collects the nodes and edges of the graph.
fn graph(repository: &Repository) -> Graph {
    let mut nodes: BTreeMap<Id, Node> = BTreeMap::new();
    let mut edges = Vec::new();
    for entry in repository.entries() {
        nodes.entry(entry.id).or_insert_with(|| Node {
            id: entry.id,
            exists: true,
            kind: Some(entry.document.metadata.kind),
            state: Some(entry.state()),
            title: entry.document.title(),
        });
        for edge in repository.edges(entry) {
            edges.push(GraphEdge {
                from: edge.id,
                to: entry.id,
                state: edge.state,
            });
        }
    }
    for edge in &edges {
        nodes.entry(edge.from).or_insert(Node {
            id: edge.from,
            exists: false,
            kind: None,
            state: None,
            title: None,
        });
    }
    Graph {
        nodes: nodes.into_values().collect(),
        edges,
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
            .filter(|entry| entry.state() == state)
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
            Problem::UnlistedReference { .. } => ("unlisted-reference", false),
            Problem::UnknownTag { .. } => ("unknown-tag", false),
            Problem::InvalidSlug { .. } => ("invalid-slug", false),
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
