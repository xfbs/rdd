//! Commands that create documents, edit them and rename their files.
// rdd: 0015, 0020

use crate::{Environment, find, output::Change, write::writable};
use anyhow::{Context, Result, bail, ensure};
use rdd_core::{
    Document, Entry, Id, Kind, Layout, Repository, complete, document_path, named_path,
    new_document, replace_body, slugify, template, wanted_slug,
};
use serde::Serialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process,
};

/// A document that was created or edited, with the changes the tool made to
/// it afterwards.
#[derive(Debug, Serialize)]
pub struct Saved {
    pub id: Id,
    pub path: String,
    pub changes: Vec<String>,
}

/// Options of `rdd new`.
pub struct NewOptions<'a> {
    pub title: Option<&'a str>,
    pub kind: Kind,
    pub depends: &'a [Id],
    pub layout: Layout,
    pub edit: bool,
    pub stdin: bool,
}

/// Creates a document.
pub fn new(repository: &Repository, env: &mut Environment, options: NewOptions) -> Result<Saved> {
    let id = repository.next_id();
    let mut upstream = Vec::new();
    for &target in options.depends {
        upstream.push(find(repository, target)?);
    }
    let editing = !options.stdin && options.edit && env.interactive;
    let body = if options.stdin {
        let text = read_stdin(env)?;
        match options.title {
            Some(title) => format!("# {title}\n\n{text}"),
            None => text,
        }
    } else {
        // Without a title, the heading is left empty to be filled in the
        // editor, and the file is named after the title once it is saved.
        let title = match options.title {
            Some(title) => title,
            None if editing => "",
            None => bail!("a title is required when no editor is opened"),
        };
        template(options.kind, title)
    };
    let text = new_document(options.kind, &upstream, &body)?;
    let title = Document::parse(&text)?.title();
    if options.stdin && title.is_none() {
        bail!("the document has no level-1 heading to take its title from");
    }

    let relative = document_path(id, &slugify(&title.unwrap_or_default()), options.layout);
    let path = repository.root().join(&relative);
    if options.layout == Layout::Directory {
        let dir = path.parent().unwrap_or(&path);
        fs::create_dir(dir).with_context(|| format!("cannot create `{}`", dir.display()))?;
    }
    write_new(&path, &text)?;

    if editing && let Err(error) = open_editor(&env.editor, &path) {
        let named = named(&relative, options.layout);
        remove(&repository.root().join(named))?;
        return Err(error.context("the document was not created"));
    }
    let mut changes = finish(repository, id, &path)?;

    let document = Document::parse(&fs::read_to_string(&path)?)?;
    let slug = wanted_slug(&document)?;
    if slug.is_empty() {
        changes.push("has no title, so its file name has no slug".to_owned());
    }
    let wanted = document_path(id, &slug, options.layout);
    let relative = if wanted != relative {
        let (from, to) = (
            named(&relative, options.layout),
            named(&wanted, options.layout),
        );
        rename(repository.root(), &from, &to)?;
        wanted
    } else {
        relative
    };
    Ok(Saved {
        id,
        path: relative.display().to_string(),
        changes,
    })
}

/// Edits a document in the editor, or replaces its body with standard input.
pub fn edit(repository: &Repository, env: &mut Environment, id: Id, stdin: bool) -> Result<Saved> {
    let relative = path_of(repository, id)?;
    let path = repository.root().join(&relative);
    if stdin {
        let body = read_stdin(env)?;
        let text = replace_body(&fs::read_to_string(&path)?, &body)?;
        fs::write(&path, text)?;
    } else {
        ensure!(
            env.interactive,
            "standard output is not a terminal, use --stdin to pass the new body"
        );
        open_editor(&env.editor, &path)?;
    }
    let changes = finish(repository, id, &path)?;
    Ok(Saved {
        id,
        path: relative.display().to_string(),
        changes,
    })
}

/// Renames the files of documents so that their slugs match again.
// rdd: 0003
pub fn reslug(repository: &Repository, ids: &[Id]) -> Result<Vec<Change>> {
    let entries: Vec<&Entry> = if ids.is_empty() {
        repository.entries().iter().collect()
    } else {
        let mut entries = Vec::new();
        for &id in ids {
            entries.push(writable(repository, id)?);
        }
        entries
    };
    let mut renames: Vec<(&Entry, PathBuf, PathBuf)> = Vec::new();
    for entry in entries {
        let slug =
            wanted_slug(&entry.document).with_context(|| format!("cannot rename {}", entry.id))?;
        let wanted = document_path(entry.id, &slug, entry.layout);
        let (from, to) = (named_path(entry), named(&wanted, entry.layout));
        if from == to {
            continue;
        }
        let taken = renames.iter().any(|(_, _, other)| *other == to);
        if taken || repository.root().join(&to).exists() {
            bail!(
                "cannot rename `{}`, because `{}` already exists",
                from.display(),
                to.display()
            );
        }
        renames.push((entry, from, to));
    }
    let mut changes = Vec::new();
    for (entry, from, to) in renames {
        rename(repository.root(), &from, &to)?;
        changes.push(Change {
            id: entry.id,
            path: document_path(entry.id, &slug_of(&to), entry.layout)
                .display()
                .to_string(),
            description: format!("renamed `{}` to `{}`", from.display(), to.display()),
        });
    }
    Ok(changes)
}

/// Runs the steps after editing on a document file and saves the result.
///
/// If they fail, the file is kept as written so that it can be fixed.
fn finish(repository: &Repository, id: Id, path: &Path) -> Result<Vec<String>> {
    let text = fs::read_to_string(path)?;
    let saved = || {
        format!(
            "the document was saved as `{}`, fix it there",
            path.display()
        )
    };
    let (completed, changes) = complete(repository, id, &text).with_context(saved)?;
    if completed != text {
        fs::write(path, completed)?;
    }
    Ok(changes)
}

/// Finds the file of a document, also if it cannot be parsed.
fn path_of(repository: &Repository, id: Id) -> Result<PathBuf> {
    if repository.get(id).is_some() {
        return Ok(writable(repository, id)?.path.clone());
    }
    let malformed = repository.malformed().iter().find(|entry| entry.id == id);
    match malformed {
        Some(entry) if repository.is_unique(id) => Ok(entry.path.clone()),
        Some(_) => bail!("ID {id} is used by several documents, resolve the duplicate first"),
        None => bail!("no document with ID {id}"),
    }
}

/// Returns the file or directory that names a document at a path.
fn named(path: &Path, layout: Layout) -> PathBuf {
    match layout {
        Layout::File => path.to_owned(),
        Layout::Directory => path.parent().unwrap_or(path).to_owned(),
    }
}

/// Returns the slug part of a file or directory name.
fn slug_of(named: &Path) -> String {
    let name = named.file_name().unwrap_or_default().to_string_lossy();
    let stem = name.strip_suffix(".md").unwrap_or(&name);
    stem.split_once('-')
        .map(|(_, slug)| slug.to_owned())
        .unwrap_or_default()
}

/// Renames a file or directory below the repository root.
fn rename(root: &Path, from: &Path, to: &Path) -> Result<()> {
    fs::rename(root.join(from), root.join(to))
        .with_context(|| format!("cannot rename `{}` to `{}`", from.display(), to.display()))
}

/// Removes a file or directory that was just created.
fn remove(path: &Path) -> Result<()> {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.with_context(|| format!("cannot remove `{}`", path.display()))
}

/// Writes a file that must not exist yet.
fn write_new(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut file = fs::File::create_new(path)
        .with_context(|| format!("cannot create `{}`", path.display()))?;
    file.write_all(text.as_bytes())?;
    Ok(())
}

/// Reads all of standard input.
fn read_stdin(env: &mut Environment) -> Result<String> {
    let mut text = String::new();
    env.stdin
        .read_to_string(&mut text)
        .context("cannot read standard input")?;
    Ok(text)
}

/// Opens a file in the editor and waits for it to exit.
///
/// The editor is run by the shell, so that it can carry arguments, as in
/// `code --wait`.
fn open_editor(editor: &str, path: &Path) -> Result<()> {
    let status = process::Command::new("sh")
        .arg("-c")
        .arg(format!("{editor} \"$1\""))
        .arg("sh")
        .arg(path)
        .status()
        .with_context(|| format!("cannot run editor `{editor}`"))?;
    ensure!(status.success(), "editor `{editor}` failed with {status}");
    Ok(())
}
