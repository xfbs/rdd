//! Commands that change the frontmatter of documents.
//!
//! Each command first works out every change and checks that all of them are
//! valid. Only then are files written, so a command that fails changes
//! nothing.
// rdd: 0007

use crate::{find, output::Change};
use anyhow::{Context, Result, bail};
use rdd_core::{Dependency, EdgeState, Entry, Id, Kind, Metadata, Repository};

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
pub fn unlink(repository: &Repository, id: Id, upstream: &[Id]) -> Result<Vec<Change>> {
    let mut planned = Planned::new(writable(repository, id)?);
    let original = &planned.entry.document.metadata.depends;
    for &target in upstream {
        if !original.iter().any(|dependency| dependency.id == target) {
            bail!("{id} does not depend on {target}");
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
