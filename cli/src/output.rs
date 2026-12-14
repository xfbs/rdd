//! Values that commands print, and their rendering as text.
//!
//! Each value serialises to the JSON form of a command. The functions in
//! this module render the same values for people.

use rdd_core::{EdgeState, Entry, Fingerprint, Id, Kind, Repository, State};
use serde::{Serialize, Serializer};
use std::io::{self, Write};

/// One line about a document, as printed in listings.
#[derive(Debug, Serialize)]
pub struct Summary {
    pub id: Id,
    pub kind: Kind,
    pub state: State,
    pub title: Option<String>,
    pub suspect: bool,
    pub path: String,
}

impl Summary {
    pub fn new(repository: &Repository, entry: &Entry) -> Self {
        Self {
            id: entry.id,
            kind: entry.document.metadata.kind,
            state: entry.document.state(),
            title: entry.document.title(),
            suspect: repository.is_suspect(entry),
            path: entry.path.display().to_string(),
        }
    }
}

/// A document at the other end of an edge, with the state of that edge.
#[derive(Debug, Serialize)]
pub struct Linked {
    pub id: Id,
    #[serde(serialize_with = "edge_state")]
    pub state: EdgeState,
    pub title: Option<String>,
}

/// Everything `show` prints about a document.
#[derive(Debug, Serialize)]
pub struct Show {
    #[serde(flatten)]
    pub summary: Summary,
    pub fingerprint: Fingerprint,
    pub implemented: Option<Fingerprint>,
    pub depends: Vec<Linked>,
    pub dependents: Vec<Linked>,
}

/// A document with the upstream documents that made it suspect.
#[derive(Debug, Serialize)]
pub struct Suspect {
    #[serde(flatten)]
    pub document: Summary,
    pub upstream: Vec<Summary>,
}

/// Everything `status` prints.
#[derive(Debug, Serialize)]
pub struct Status {
    pub suspect: Vec<Suspect>,
    pub changed: Vec<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planned: Option<Vec<Summary>>,
}

/// Whether a finding makes `check` fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// One problem reported by `check`.
#[derive(Debug, Serialize)]
pub struct Finding {
    pub severity: Severity,
    pub kind: &'static str,
    pub message: String,
}

/// Everything `check` prints.
#[derive(Debug, Serialize)]
pub struct Check {
    pub problems: Vec<Finding>,
}

impl Check {
    /// Counts the findings that make the check fail.
    pub fn errors(&self) -> usize {
        self.count(Severity::Error)
    }

    fn count(&self, severity: Severity) -> usize {
        let problems = self.problems.iter();
        problems.filter(|p| p.severity == severity).count()
    }
}

fn edge_state<S: Serializer>(state: &EdgeState, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(state.as_str())
}

/// Returns the title, or a placeholder for a document without one.
fn title(title: &Option<String>) -> &str {
    title.as_deref().unwrap_or("(untitled)")
}

/// Writes one listing line for a document.
fn summary(out: &mut dyn Write, indent: &str, summary: &Summary) -> io::Result<()> {
    let Summary {
        id, kind, state, ..
    } = summary;
    let marker = if summary.suspect { "  [suspect]" } else { "" };
    let title = title(&summary.title);
    writeln!(
        out,
        "{indent}{id}  {kind:<13}  {state:<11}  {title}{marker}"
    )
}

pub fn summaries(out: &mut dyn Write, summaries: &[Summary]) -> io::Result<()> {
    summaries.iter().try_for_each(|s| summary(out, "", s))
}

pub fn show(out: &mut dyn Write, show: &Show) -> io::Result<()> {
    let Summary {
        id, kind, state, ..
    } = &show.summary;
    writeln!(out, "{id}  {}", title(&show.summary.title))?;
    writeln!(out)?;
    writeln!(out, "kind:         {kind}")?;
    writeln!(out, "state:        {state}")?;
    writeln!(out, "fingerprint:  {}", show.fingerprint)?;
    if let Some(implemented) = show.implemented {
        writeln!(out, "implemented:  {implemented}")?;
    }
    writeln!(out, "path:         {}", show.summary.path)?;
    let sections = [
        ("Depends on", &show.depends),
        ("Depended on by", &show.dependents),
    ];
    for (heading, linked) in sections {
        if linked.is_empty() {
            continue;
        }
        writeln!(out)?;
        writeln!(out, "{heading}:")?;
        for Linked { id, state, title } in linked {
            let title = self::title(title);
            writeln!(out, "  {id}  {state:<7}  {title}")?;
        }
    }
    Ok(())
}

pub fn status(out: &mut dyn Write, status: &Status) -> io::Result<()> {
    let planned = status.planned.as_deref().unwrap_or_default();
    if status.suspect.is_empty() && status.changed.is_empty() && planned.is_empty() {
        return writeln!(out, "Nothing needs attention.");
    }
    let mut first = true;
    let mut heading = |out: &mut dyn Write, text: &str| {
        if !std::mem::take(&mut first) {
            writeln!(out)?;
        }
        writeln!(out, "{text}")
    };
    if !status.suspect.is_empty() {
        heading(
            out,
            "Suspect documents, with the upstream documents that changed:",
        )?;
        for suspect in &status.suspect {
            let Summary { id, title, .. } = &suspect.document;
            writeln!(out, "  {id}  {}", self::title(title))?;
            for Summary { id, title, .. } in &suspect.upstream {
                writeln!(out, "    {id}  {}", self::title(title))?;
            }
        }
    }
    let sections = [
        ("Changed since they were implemented:", &status.changed[..]),
        ("Planned:", planned),
    ];
    for (text, listed) in sections {
        if !listed.is_empty() {
            heading(out, text)?;
            for Summary { id, title, .. } in listed {
                writeln!(out, "  {id}  {}", self::title(title))?;
            }
        }
    }
    Ok(())
}

pub fn check(out: &mut dyn Write, check: &Check) -> io::Result<()> {
    if check.problems.is_empty() {
        return writeln!(out, "No problems found.");
    }
    for finding in &check.problems {
        let severity = match finding.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        writeln!(out, "{severity}: {}", finding.message)?;
    }
    let (errors, warnings) = (check.errors(), check.count(Severity::Warning));
    writeln!(out)?;
    writeln!(out, "{errors} errors, {warnings} warnings")
}
