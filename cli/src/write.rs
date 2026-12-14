//! Commands that change the frontmatter of documents.
//!
//! Each command first works out every change and checks that all of them are
//! valid. Only then are files written, so a command that fails changes
//! nothing.
// rdd: 0020

use crate::{find, output::Change};
use anyhow::{Context, Result, bail};
use rdd_core::{Dependency, EdgeState, Entry, Id, Kind, Layout, Metadata, Renumbering, Repository};
use std::{collections::BTreeSet, fs};

/// The new metadata of a document and a description of each change.
struct Planned<'a> {
    entry: &'a Entry,
    metadata: Metadata,
    descriptions: Vec<String>,
}

impl<'a> Planned<'a> {
    fn new(entry: &'a Entry) -> Self {
        Self {
            entry,
            metadata: entry.document.metadata.clone(),
            descriptions: Vec::new(),
        }
    }

    /// Sets the hash of every edge to an upstream document to its current
    /// fingerprint.
    fn stamp(&mut self, upstream: &Entry) {
        let mut changed = false;
        for dependency in &mut self.metadata.depends {
            if dependency.id == upstream.id && dependency.hash != Some(upstream.fingerprint) {
                dependency.hash = Some(upstream.fingerprint);
                changed = true;
            }
        }
        if changed {
            self.descriptions
                .push(format!("acknowledged {}", upstream.id));
        }
    }
}

/// Looks up a document that is about to be changed.
///
/// A document whose ID is shared with another is refused, because it is not
/// clear which of them is meant.
pub(crate) fn writable(repository: &Repository, id: Id) -> Result<&Entry> {
    let entry = find(repository, id)?;
    if !repository.is_unique(id) {
        bail!("ID {id} is used by several documents, resolve the duplicate first");
    }
    Ok(entry)
}

/// Writes the planned changes and reports them.
fn apply(repository: &Repository, planned: Vec<Planned>) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for Planned {
        entry,
        metadata,
        descriptions,
    } in planned
    {
        if descriptions.is_empty() {
            continue;
        }
        let path = repository.root().join(&entry.path);
        rdd_core::update_file(&path, |m| *m = metadata)
            .with_context(|| format!("cannot update `{}`", entry.path.display()))?;
        changes.extend(descriptions.into_iter().map(|description| Change {
            id: entry.id,
            path: entry.path.display().to_string(),
            description,
        }));
    }
    Ok(changes)
}

/// Adds edges from a document to upstream documents.
pub fn link(repository: &Repository, id: Id, upstream: &[Id]) -> Result<Vec<Change>> {
    let mut planned = Planned::new(writable(repository, id)?);
    for &target in upstream {
        let target = find(repository, target)?;
        let reaches = repository.upstream(target.id, true);
        if target.id == id || reaches.iter().any(|entry| entry.id == id) {
            bail!(
                "{id} cannot depend on {}, because that would create a cycle",
                target.id
            );
        }
        if planned.metadata.depends.iter().any(|d| d.id == target.id) {
            continue;
        }
        planned.metadata.depends.push(Dependency {
            id: target.id,
            hash: Some(target.fingerprint),
        });
        planned
            .descriptions
            .push(format!("now depends on {}", target.id));
    }
    apply(repository, vec![planned])
}

/// Removes edges from a document to upstream documents.
///
/// Refuses to remove an edge that a body reference requires.
// rdd: 0012
pub fn unlink(repository: &Repository, id: Id, upstream: &[Id]) -> Result<Vec<Change>> {
    let mut planned = Planned::new(writable(repository, id)?);
    let original = &planned.entry.document.metadata.depends;
    let references = planned.entry.document.references();
    for &target in upstream {
        if !original.iter().any(|dependency| dependency.id == target) {
            bail!("{id} does not depend on {target}");
        }
        if references.iter().any(|reference| reference.id == target) {
            bail!("{id} mentions {target} in its body, remove the mention first");
        }
        let depends = &mut planned.metadata.depends;
        let before = depends.len();
        depends.retain(|dependency| dependency.id != target);
        if depends.len() != before {
            planned
                .descriptions
                .push(format!("no longer depends on {target}"));
        }
    }
    apply(repository, vec![planned])
}

/// Acknowledges edges of a document: the given ones, or every suspect one.
pub fn ack(repository: &Repository, id: Id, upstream: &[Id]) -> Result<Vec<Change>> {
    let entry = writable(repository, id)?;
    let edges = repository.edges(entry);
    let targets: Vec<Id> = if upstream.is_empty() {
        let suspect = edges.iter().filter(|edge| edge.state == EdgeState::Suspect);
        suspect.map(|edge| edge.id).collect()
    } else {
        for &target in upstream {
            match edges.iter().find(|edge| edge.id == target) {
                None => bail!("{id} does not depend on {target}"),
                Some(edge) if edge.state == EdgeState::Missing => {
                    bail!("{id} depends on {target}, which does not exist")
                }
                Some(_) => {}
            }
        }
        upstream.to_vec()
    };
    let mut planned = Planned::new(entry);
    for target in targets {
        planned.stamp(find(repository, target)?);
    }
    apply(repository, vec![planned])
}

/// Acknowledges every edge that points at a document.
pub fn ack_dependents_of(repository: &Repository, id: Id) -> Result<Vec<Change>> {
    let upstream = find(repository, id)?;
    let mut planned = Vec::new();
    for dependent in repository.downstream(id, false) {
        let mut plan = Planned::new(writable(repository, dependent.id)?);
        plan.stamp(upstream);
        planned.push(plan);
    }
    apply(repository, planned)
}

/// Marks documents as implemented at their current fingerprint.
// rdd: 0010
pub fn implement(repository: &Repository, ids: &[Id]) -> Result<Vec<Change>> {
    let mut planned = Vec::new();
    for &id in ids {
        let entry = writable(repository, id)?;
        if planned.iter().any(|plan: &Planned| plan.entry.id == id) {
            continue;
        }
        let mut plan = Planned::new(entry);
        if plan.metadata.implemented != Some(entry.fingerprint) {
            plan.metadata.implemented = Some(entry.fingerprint);
            plan.descriptions.push("marked implemented".to_owned());
        }
        planned.push(plan);
    }
    apply(repository, planned)
}

/// Changes the kind of a document.
pub fn set_kind(repository: &Repository, id: Id, kind: Kind) -> Result<Vec<Change>> {
    let mut planned = Planned::new(writable(repository, id)?);
    let old = planned.metadata.kind;
    if old != kind {
        planned.metadata.kind = kind;
        planned
            .descriptions
            .push(format!("kind changed from {old} to {kind}"));
    }
    apply(repository, vec![planned])
}

/// Removes a document, and with `recursive` everything that depends on it.
///
/// Refuses, and lists what is in the way, if anything outside the removed
/// set still references a removed document.
// rdd: 0003, 0005
pub fn remove(repository: &Repository, id: Id, recursive: bool) -> Result<Vec<Change>> {
    let mut removed = vec![writable(repository, id)?];
    if recursive {
        for dependent in repository.downstream(id, true) {
            if dependent.id != id {
                removed.push(writable(repository, dependent.id)?);
            }
        }
    }
    if let Some(malformed) = repository.malformed().first() {
        bail!(
            "`{}` cannot be parsed, so it is unknown whether it references {id}",
            malformed.path.display()
        );
    }
    let ids: BTreeSet<Id> = removed.iter().map(|entry| entry.id).collect();

    let mut blockers = Vec::new();
    for other in repository.entries() {
        if ids.contains(&other.id) {
            continue;
        }
        let depends = other.document.metadata.depends.iter().map(|d| d.id);
        for target in depends.filter(|target| ids.contains(target)) {
            blockers.push(format!("{} depends on {target}", other.id));
        }
        let mentioned: BTreeSet<Id> = other.document.references().iter().map(|r| r.id).collect();
        for target in mentioned.intersection(&ids) {
            blockers.push(format!("{} mentions {target} in its body", other.id));
        }
    }
    let tags = repository.code_tags().iter();
    for tag in tags.filter(|tag| ids.contains(&tag.id)) {
        let (path, line) = (tag.path.display(), tag.line);
        blockers.push(format!("{path}:{line} is tagged with {}", tag.id));
    }
    if !blockers.is_empty() {
        let mut message = format!("cannot remove {id}, because:");
        for blocker in &blockers {
            message.push_str(&format!("\n  {blocker}"));
        }
        let dependents = !repository.downstream(id, false).is_empty();
        if !recursive && dependents {
            message.push_str(
                "\nWith --recursive, the documents that depend on it are removed as well.",
            );
        }
        bail!(message);
    }

    let mut changes = Vec::new();
    for entry in removed {
        let named = rdd_core::named_path(entry);
        let path = repository.root().join(&named);
        let result = match entry.layout {
            Layout::File => fs::remove_file(&path),
            Layout::Directory => fs::remove_dir_all(&path),
        };
        result.with_context(|| format!("cannot remove `{}`", named.display()))?;
        changes.push(Change {
            id: entry.id,
            path: entry.path.display().to_string(),
            description: format!("removed `{}`", named.display()),
        });
    }
    Ok(changes)
}

/// Moves a document to a new ID, or to the next free one.
// rdd: 0003
pub fn renumber(repository: &Repository, old: Id, new: Option<Id>) -> Result<Vec<Change>> {
    let new = new.unwrap_or_else(|| repository.next_id());
    let plan = Renumbering::plan(repository, old, new)?;
    plan.apply(repository.root())
        .context("renumbering failed part way, review the changes with `git status`")?;
    let mut changes = Vec::new();
    for rewrite in plan.documents.iter().chain(&plan.code) {
        if rewrite.references > 0 {
            changes.push(Change {
                id: new,
                path: rewrite.path.display().to_string(),
                description: format!(
                    "rewrote {} in `{}`",
                    match rewrite.references {
                        1 => "1 reference".to_owned(),
                        count => format!("{count} references"),
                    },
                    rewrite.path.display()
                ),
            });
        }
    }
    let (from, to) = &plan.rename;
    changes.push(Change {
        id: new,
        path: to.display().to_string(),
        description: format!("renamed `{}` to `{}`", from.display(), to.display()),
    });
    Ok(changes)
}
