//! Commands that set up a repository and install the agent skill.
//!
//! These run without an existing `spec/` directory, so they find their root
//! through git instead.
// rdd: 0009, 0015

use crate::Environment;
use anyhow::{Context, Result, bail};
use rdd_core::{
    Id, Kind, Layout, Repository, SKILL_DIR, SPEC_DIR, document_path, new_document, template,
};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The skill, as embedded in the binary.
pub const SKILL: &str = include_str!("../skills/rdd/SKILL.md");

/// Where the skill is installed, relative to the Claude configuration
/// directory.
const USER_SKILL_DIR: &str = "skills/rdd";

/// The name of the skill file.
const SKILL_FILE: &str = "SKILL.md";

/// What installing the skill did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Installed,
    Updated,
    Unchanged,
}

/// The skill after installing it.
#[derive(Debug, Serialize)]
pub struct Installed {
    pub path: String,
    pub outcome: Outcome,
}

/// A repository that was set up.
#[derive(Debug, Serialize)]
pub struct Initialized {
    pub root: String,
    pub created: Vec<String>,
    pub skill: Option<Installed>,
}

/// The embedded skill, as `rdd skill show` prints it as JSON.
#[derive(Debug, Serialize)]
pub struct Skill {
    pub content: &'static str,
}

/// Finds the root of the git repository that contains a directory, or the
/// directory itself outside of one.
pub fn git_root(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(dir)
        .to_owned()
}

/// Sets up a repository with a first document, and installs the skill into
/// it unless told not to.
// rdd: 0003
pub fn init(env: &Environment, skill: bool) -> Result<Initialized> {
    let root = git_root(&env.dir);
    let spec = root.join(SPEC_DIR);
    if spec.exists() {
        bail!("`{}` already exists", spec.display());
    }
    let relative = document_path(Id::new(1), "purpose", Layout::File);
    let text = new_document(
        Kind::Requirement,
        &[],
        &template(Kind::Requirement, "Purpose"),
    )?;
    fs::create_dir(&spec).with_context(|| format!("cannot create `{}`", spec.display()))?;
    let path = root.join(&relative);
    fs::write(&path, text).with_context(|| format!("cannot write `{}`", path.display()))?;
    let skill = match skill {
        true => Some(install(&root.join(SKILL_DIR), Some(&root))?),
        false => None,
    };
    Ok(Initialized {
        root: root.display().to_string(),
        created: vec![relative.display().to_string()],
        skill,
    })
}

/// Installs the skill into the project that contains the current directory,
/// or for the user.
pub fn install_skill(env: &Environment, user: bool) -> Result<Installed> {
    if user {
        let Some(config) = &env.config_dir else {
            bail!("cannot find the Claude configuration directory, set `CLAUDE_CONFIG_DIR`");
        };
        return install(&config.join(USER_SKILL_DIR), None);
    }
    let root = Repository::discover(&env.dir).unwrap_or_else(|_| git_root(&env.dir));
    install(&root.join(SKILL_DIR), Some(&root))
}

/// Writes the skill into a directory, reporting its path relative to a root
/// if one is given.
fn install(dir: &Path, root: Option<&Path>) -> Result<Installed> {
    let path = dir.join(SKILL_FILE);
    let outcome = match fs::read_to_string(&path) {
        Ok(existing) if existing == SKILL => Outcome::Unchanged,
        Ok(_) => Outcome::Updated,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Outcome::Installed,
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read `{}`", path.display()));
        }
    };
    if outcome != Outcome::Unchanged {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("cannot create `{}`", parent.display()))?;
        }
        fs::write(&path, SKILL).with_context(|| format!("cannot write `{}`", path.display()))?;
    }
    let shown = root
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(&path);
    Ok(Installed {
        path: shown.display().to_string(),
        outcome,
    })
}
