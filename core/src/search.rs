//! Full-text search over documents.
// rdd: 0007

use crate::{Entry, Repository};

/// A document that matches a search, with the lines that contain a term.
#[derive(Clone, Debug)]
pub struct Hit<'a> {
    pub entry: &'a Entry,
    /// Matching lines of the body, with their line numbers in the file.
    pub lines: Vec<(usize, &'a str)>,
}

/// Finds the documents whose body contains every word of a query.
///
/// Matching ignores case. Documents are returned in file name order.
pub fn search<'a>(repository: &'a Repository, query: &str) -> Vec<Hit<'a>> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for entry in repository.entries() {
        let body = entry.document.body.to_lowercase();
        if !terms.iter().all(|term| body.contains(term.as_str())) {
            continue;
        }
        let lines = entry.document.body.lines().enumerate();
        let lines = lines.filter(|(_, line)| {
            let line = line.to_lowercase();
            terms.iter().any(|term| line.contains(term.as_str()))
        });
        let lines = lines.map(|(index, line)| (entry.body_line + index, line.trim()));
        hits.push(Hit {
            entry,
            lines: lines.collect(),
        });
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SPEC_DIR;
    use std::fs;
    use tempfile::TempDir;

    fn repository() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let spec = dir.path().join(SPEC_DIR);
        fs::create_dir(&spec).unwrap();
        let text = "---\nkind: decision\n---\n# Use Rust\n\nA single static binary.\nFast  scanning of the repository.\n";
        fs::write(spec.join("0001-rust.md"), text).unwrap();
        fs::write(
            spec.join("0002-go.md"),
            "---\nkind: decision\n---\n# Not Go\n\nNo binary here.\n",
        )
        .unwrap();
        let repository = Repository::load(dir.path()).unwrap();
        (dir, repository)
    }

    fn found<'a>(hits: &[Hit<'a>]) -> Vec<(u64, Vec<(usize, &'a str)>)> {
        hits.iter()
            .map(|hit| (hit.entry.id.value(), hit.lines.clone()))
            .collect()
    }

    #[test]
    fn requires_every_term_and_ignores_case() {
        let (_dir, repository) = repository();
        assert_eq!(
            found(&search(&repository, "BINARY rust")),
            [(1, vec![(4, "# Use Rust"), (6, "A single static binary.")])]
        );
        assert_eq!(search(&repository, "binary").len(), 2);
        assert!(search(&repository, "binary python").is_empty());
    }

    #[test]
    fn matches_parts_of_words_and_ignores_empty_queries() {
        let (_dir, repository) = repository();
        assert_eq!(
            found(&search(&repository, "repo")),
            [(1, vec![(7, "Fast  scanning of the repository.")])]
        );
        assert!(search(&repository, "").is_empty());
        assert!(search(&repository, "   ").is_empty());
    }
}
