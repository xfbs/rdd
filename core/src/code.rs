//! Scanning of source files for code tags.
// rdd: 0006

use crate::{Id, SPEC_DIR, reference};
use ignore::WalkBuilder;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Name of the files that exclude paths from the scan, in gitignore syntax.
pub const IGNORE_FILE: &str = ".rddignore";

/// Number of leading bytes inspected to decide whether a file is binary.
const BINARY_PROBE: usize = 8192;

/// A code tag found in a source file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CodeTag {
    /// Path of the file, relative to the repository root.
    pub path: PathBuf,
    /// Line of the tag, counted from 1.
    pub line: usize,
    /// The document the tag names.
    pub id: Id,
}

/// Where the agent skill is installed in a project, relative to its root.
///
/// The skill shows example tags, which do not tag it, so the scan skips it.
pub const SKILL_DIR: &str = ".claude/skills/rdd";

/// Finds every code tag in the files below a repository root.
///
/// The scan follows `.gitignore` and `.rddignore` files, also outside of a
/// git repository, and skips the `spec` directory, the `.git` directory, the
/// installed skill and binary files.
/// Files that cannot be read are skipped. Tags are ordered by path and line.
pub fn scan(root: &Path) -> Vec<CodeTag> {
    let skipped = [root.join(SPEC_DIR), root.join(SKILL_DIR)];
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .add_custom_ignore_filename(IGNORE_FILE)
        .filter_entry(move |entry| {
            !skipped.iter().any(|path| entry.path() == path) && entry.file_name() != ".git"
        })
        .build();
    let mut tags = Vec::new();
    for entry in walker.flatten() {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Ok(bytes) = fs::read(entry.path()) else {
            continue;
        };
        if bytes[..bytes.len().min(BINARY_PROBE)].contains(&0) {
            continue;
        }
        let path = entry.path().strip_prefix(root).unwrap_or(entry.path());
        tags.extend(scan_text(path, &String::from_utf8_lossy(&bytes)));
    }
    tags.sort();
    tags
}

/// Finds the code tags in the text of one file.
fn scan_text(path: &Path, text: &str) -> Vec<CodeTag> {
    let mut line = 1;
    let mut counted = 0;
    let mut tags = Vec::new();
    for reference in reference::find(text) {
        line += text[counted..reference.span.start].matches('\n').count();
        counted = reference.span.start;
        tags.push(CodeTag {
            path: path.to_owned(),
            line,
            id: reference.id,
        });
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn tag(path: &str, line: usize, id: u64) -> CodeTag {
        CodeTag {
            path: path.into(),
            line,
            id: Id::new(id),
        }
    }

    // Tags in these tests are assembled with `concat!`, so that scanning this
    // repository does not mistake them for real tags.

    #[test]
    fn counts_lines() {
        let text = concat!("a\n// rdd", ": 0001, 0002\nb\n\nx rdd", "-0003\n");
        assert_eq!(
            scan_text(Path::new("f.rs"), text),
            [tag("f.rs", 2, 1), tag("f.rs", 2, 2), tag("f.rs", 5, 3)]
        );
    }

    #[test]
    fn scans_repository() {
        let dir = TempDir::new().unwrap();
        let files: &[(&str, &[u8])] = &[
            (
                "src/main.rs",
                concat!("fn main() {}\n// rdd", ": 0001\n").as_bytes(),
            ),
            ("src/deep/lib.py", concat!("# rdd", "-0002\n").as_bytes()),
            (".github/ci.yml", concat!("# rdd", "-0003\n").as_bytes()),
            ("spec/0001-a.md", concat!("rdd", "-0009\n").as_bytes()),
            ("target/out.rs", concat!("rdd", "-0009\n").as_bytes()),
            ("image.bin", concat!("\0rdd", "-0009\n").as_bytes()),
            (".gitignore", b"/target\n"),
            ("fixtures/sample.rs", concat!("rdd", "-0009\n").as_bytes()),
            ("src/deep/fixture.txt", concat!("rdd", "-0009\n").as_bytes()),
            (".rddignore", b"/fixtures/\n*.txt\n"),
            (".git/config", concat!("rdd", "-0009\n").as_bytes()),
            (
                ".claude/skills/rdd/SKILL.md",
                concat!("rdd", "-0009\n").as_bytes(),
            ),
            (
                ".claude/skills/other/SKILL.md",
                concat!("rdd", "-0004\n").as_bytes(),
            ),
        ];
        for (path, content) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        assert_eq!(
            scan(dir.path()),
            [
                tag(".claude/skills/other/SKILL.md", 1, 4),
                tag(".github/ci.yml", 1, 3),
                tag("src/deep/lib.py", 1, 2),
                tag("src/main.rs", 2, 1),
            ]
        );
    }
}
