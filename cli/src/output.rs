//! Values that commands print, and their rendering as text.
//!
//! Each value serialises to the JSON form of a command. The functions in
//! this module render the same values for people.
// rdd: 0021

use crate::setup::{Initialized, Installed, Outcome};
use rdd_core::{CodeTag, EdgeState, Entry, Fingerprint, Id, Kind, Repository, State};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
};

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
            state: entry.state(),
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
    pub state: EdgeState,
    pub title: Option<String>,
}

/// A code tag, located by file and line.
#[derive(Debug, Serialize)]
pub struct Location {
    pub id: Id,
    pub path: String,
    pub line: usize,
}

impl From<&CodeTag> for Location {
    fn from(tag: &CodeTag) -> Self {
        Self {
            id: tag.id,
            path: tag.path.display().to_string(),
            line: tag.line,
        }
    }
}

/// A document and the code tags that name it in the given paths.
#[derive(Debug, Serialize)]
pub struct Governing {
    pub id: Id,
    /// The title, or nothing if the document does not exist.
    pub title: Option<String>,
    pub exists: bool,
    pub code: Vec<Location>,
}

/// Everything `impact` prints.
#[derive(Debug, Serialize)]
pub struct Impact {
    pub document: Summary,
    /// Documents that depend on the document directly.
    pub dependents: Vec<Summary>,
    /// Documents that depend on the document only through others.
    pub indirect: Vec<Summary>,
    /// Code tags that name the document or any of its dependents.
    pub code: Vec<Location>,
}

/// One change made to a document.
#[derive(Debug, Serialize)]
pub struct Change {
    pub id: Id,
    pub path: String,
    pub description: String,
}

/// Everything a command that changes documents prints.
#[derive(Debug, Serialize)]
pub struct Changes {
    pub changes: Vec<Change>,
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
    pub code: Vec<Location>,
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
    if !show.code.is_empty() {
        writeln!(out)?;
        writeln!(out, "Tagged in:")?;
        for location in &show.code {
            writeln!(out, "  {}:{}", location.path, location.line)?;
        }
    }
    Ok(())
}

pub fn locations(out: &mut dyn Write, locations: &[Location]) -> io::Result<()> {
    for Location { id, path, line } in locations {
        writeln!(out, "{id}  {path}:{line}")?;
    }
    Ok(())
}

pub fn governing(out: &mut dyn Write, governing: &[Governing]) -> io::Result<()> {
    for document in governing {
        let title = match (&document.title, document.exists) {
            (_, false) => "(does not exist)",
            (title, true) => self::title(title),
        };
        writeln!(out, "{}  {title}", document.id)?;
        for Location { path, line, .. } in &document.code {
            writeln!(out, "    {path}:{line}")?;
        }
    }
    Ok(())
}

pub fn impact(out: &mut dyn Write, impact: &Impact) -> io::Result<()> {
    let Summary { id, title, .. } = &impact.document;
    writeln!(out, "Changing {id}  {} can affect:", self::title(title))?;
    let sections = [
        ("Direct dependents:", &impact.dependents),
        ("Indirect dependents:", &impact.indirect),
    ];
    for (heading, listed) in sections {
        if !listed.is_empty() {
            writeln!(out)?;
            writeln!(out, "{heading}")?;
            for Summary { id, title, .. } in listed {
                writeln!(out, "  {id}  {}", self::title(title))?;
            }
        }
    }
    if !impact.code.is_empty() {
        writeln!(out)?;
        writeln!(out, "Code:")?;
        for Location { id, path, line } in &impact.code {
            writeln!(out, "  {id}  {path}:{line}")?;
        }
    }
    let nothing = impact.dependents.is_empty() && impact.code.is_empty();
    if nothing {
        writeln!(out)?;
        writeln!(out, "Nothing depends on it and no code is tagged with it.")?;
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
    let count = |count: usize, noun: &str| match count {
        1 => format!("1 {noun}"),
        count => format!("{count} {noun}s"),
    };
    let (errors, warnings) = (count(errors, "error"), count(warnings, "warning"));
    writeln!(out, "{errors}, {warnings}")
}

pub fn changes(out: &mut dyn Write, changes: &Changes) -> io::Result<()> {
    if changes.changes.is_empty() {
        return writeln!(out, "Nothing to change.");
    }
    for Change {
        id, description, ..
    } in &changes.changes
    {
        writeln!(out, "{id}: {description}")?;
    }
    Ok(())
}

/// Prints the path of a saved document.
///
/// The changes the tool made after editing go to standard error, so that
/// standard output holds only the path, as in `$EDITOR $(rdd new Title)`.
pub fn saved(out: &mut dyn Write, saved: &crate::author::Saved) -> io::Result<()> {
    for change in &saved.changes {
        eprintln!("note: {}: {change}", saved.id);
    }
    writeln!(out, "{}", saved.path)
}

/// A document in the graph.
#[derive(Debug, Serialize)]
pub struct Node {
    pub id: Id,
    /// Whether the document exists. Edges can point at one that does not.
    pub exists: bool,
    pub kind: Option<Kind>,
    pub state: Option<State>,
    pub title: Option<String>,
}

/// An edge of the graph, pointing from the upstream document to the one
/// that depends on it.
#[derive(Debug, Serialize)]
pub struct GraphEdge {
    pub from: Id,
    pub to: Id,
    pub state: EdgeState,
}

/// Everything `graph` prints.
#[derive(Debug, Serialize)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<GraphEdge>,
}

/// Returns the label of a node: its ID and title.
fn label(node: &Node) -> String {
    match (&node.title, node.exists) {
        (_, false) => format!("{} (missing)", node.id),
        (title, true) => format!("{} {}", node.id, self::title(title)),
    }
}

pub fn mermaid(out: &mut dyn Write, graph: &Graph) -> io::Result<()> {
    writeln!(out, "flowchart TD")?;
    for node in &graph.nodes {
        let label = label(node).replace('"', "#quot;");
        let (open, close) = match node.kind {
            Some(Kind::Requirement) => ("([", "])"),
            Some(Kind::Decision) => ("{{", "}}"),
            Some(Kind::Specification) | None => ("[", "]"),
        };
        writeln!(out, "    n{}{open}\"{label}\"{close}", node.id)?;
    }
    for GraphEdge { from, to, state } in &graph.edges {
        match state {
            EdgeState::Current => writeln!(out, "    n{from} --> n{to}")?,
            _ => writeln!(out, "    n{from} -. {state} .-> n{to}")?,
        }
    }
    let missing: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| !n.exists)
        .map(|n| format!("n{}", n.id))
        .collect();
    if !missing.is_empty() {
        writeln!(out, "    classDef missing stroke-dasharray: 4 4")?;
        writeln!(out, "    class {} missing", missing.join(","))?;
    }
    Ok(())
}

pub fn dot(out: &mut dyn Write, graph: &Graph) -> io::Result<()> {
    let quote = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    writeln!(out, "digraph rdd {{")?;
    writeln!(out, "    node [shape=box];")?;
    for node in &graph.nodes {
        let mut attributes = vec![format!("label={}", quote(&label(node)))];
        match node.kind {
            Some(Kind::Requirement) => attributes.push("shape=ellipse".into()),
            Some(Kind::Decision) => attributes.push("shape=hexagon".into()),
            Some(Kind::Specification) => {}
            None => attributes.push("style=dashed".into()),
        }
        let id = quote(&node.id.to_string());
        writeln!(out, "    {id} [{}];", attributes.join(", "))?;
    }
    for GraphEdge { from, to, state } in &graph.edges {
        let (from, to) = (quote(&from.to_string()), quote(&to.to_string()));
        match state {
            EdgeState::Current => writeln!(out, "    {from} -> {to};")?,
            _ => writeln!(
                out,
                "    {from} -> {to} [style=dashed, label={}];",
                quote(&state.to_string())
            )?,
        }
    }
    writeln!(out, "}}")
}

/// A line of a document that matches a search.
#[derive(Debug, Serialize)]
pub struct FoundLine {
    pub line: usize,
    pub text: String,
}

/// A document that matches a search.
#[derive(Debug, Serialize)]
pub struct Found {
    #[serde(flatten)]
    pub summary: Summary,
    pub lines: Vec<FoundLine>,
}

pub fn found(out: &mut dyn Write, found: &[Found]) -> io::Result<()> {
    for document in found {
        let Summary { id, title, .. } = &document.summary;
        writeln!(out, "{id}  {}", self::title(title))?;
        for FoundLine { line, text } in &document.lines {
            writeln!(out, "  {line}: {text}")?;
        }
    }
    Ok(())
}

/// Draws the graph as an indented tree, roots first.
///
/// Edges that another path already implies are left out, so that a document
/// appears under the documents it depends on most closely. A document that
/// still has several parents is drawn in full once, and marked as shown
/// above where it appears again.
pub fn tree(out: &mut dyn Write, graph: &Graph) -> io::Result<()> {
    let nodes: BTreeMap<Id, &Node> = graph.nodes.iter().map(|node| (node.id, node)).collect();
    let mut parents: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    let mut suspect = BTreeSet::new();
    for edge in &graph.edges {
        parents.entry(edge.to).or_default().insert(edge.from);
        if edge.state == EdgeState::Suspect {
            suspect.insert(edge.to);
        }
    }
    let ancestors: BTreeMap<Id, BTreeSet<Id>> = nodes
        .keys()
        .map(|&id| (id, ancestors_of(id, &parents)))
        .collect();
    let mut children: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for (&child, direct) in &parents {
        for &parent in direct {
            let implied = direct
                .iter()
                .any(|&other| other != parent && ancestors[&other].contains(&parent));
            if !implied {
                children.entry(parent).or_default().push(child);
            }
        }
    }
    let mut tree = Tree {
        out,
        nodes: &nodes,
        children: &children,
        suspect: &suspect,
        shown: BTreeSet::new(),
    };
    let roots = nodes.keys().filter(|id| !parents.contains_key(id));
    // Documents in a cycle have no root above them, so they are drawn as
    // roots after everything else.
    let rest: Vec<Id> = nodes.keys().copied().collect();
    for &id in roots.chain(rest.iter()) {
        if tree.shown.insert(id) {
            tree.line("", id, false)?;
            tree.children("", id)?;
        }
    }
    Ok(())
}

/// Returns every document a document depends on, directly or not.
fn ancestors_of(id: Id, parents: &BTreeMap<Id, BTreeSet<Id>>) -> BTreeSet<Id> {
    let mut found = BTreeSet::new();
    let mut queue: Vec<Id> = parents.get(&id).into_iter().flatten().copied().collect();
    while let Some(current) = queue.pop() {
        if found.insert(current) {
            queue.extend(parents.get(&current).into_iter().flatten());
        }
    }
    found
}

/// State of drawing a tree.
struct Tree<'a> {
    out: &'a mut dyn Write,
    nodes: &'a BTreeMap<Id, &'a Node>,
    children: &'a BTreeMap<Id, Vec<Id>>,
    suspect: &'a BTreeSet<Id>,
    shown: BTreeSet<Id>,
}

impl Tree<'_> {
    /// Writes the line of one document.
    fn line(&mut self, prefix: &str, id: Id, repeated: bool) -> io::Result<()> {
        let label = label(self.nodes[&id]);
        let marker = if self.suspect.contains(&id) {
            " [suspect]"
        } else {
            ""
        };
        let repeated = if repeated { " (shown above)" } else { "" };
        writeln!(self.out, "{prefix}{label}{marker}{repeated}")
    }

    /// Writes the documents below one document.
    fn children(&mut self, prefix: &str, id: Id) -> io::Result<()> {
        let children = self.children.get(&id).cloned().unwrap_or_default();
        for (index, &child) in children.iter().enumerate() {
            let last = index + 1 == children.len();
            let branch = if last { "└─ " } else { "├─ " };
            let first = self.shown.insert(child);
            self.line(&format!("{prefix}{branch}"), child, !first)?;
            if first {
                let indent = if last { "   " } else { "│  " };
                self.children(&format!("{prefix}{indent}"), child)?;
            }
        }
        Ok(())
    }
}

/// Renders the result of `rdd init`.
pub fn initialized(out: &mut dyn Write, initialized: &Initialized) -> io::Result<()> {
    writeln!(out, "Set up {}", initialized.root)?;
    for path in &initialized.created {
        writeln!(out, "Created {path}")?;
    }
    match &initialized.skill {
        Some(skill) => installed(out, skill),
        None => Ok(()),
    }
}

/// Renders the result of `rdd skill install`.
pub fn installed(out: &mut dyn Write, installed: &Installed) -> io::Result<()> {
    let path = &installed.path;
    match installed.outcome {
        Outcome::Installed => writeln!(out, "Installed {path}"),
        Outcome::Updated => writeln!(out, "Updated {path}"),
        Outcome::Unchanged => writeln!(out, "{path} is up to date"),
    }
}
