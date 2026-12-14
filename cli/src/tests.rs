use super::*;
use rdd_core::Fingerprint;
use std::fs;
use tempfile::TempDir;

/// Formats a document with an optional stamp and edges as ID and hash.
fn text(kind: &str, title: &str, implemented: Option<&str>, depends: &[(&str, &str)]) -> String {
    let mut text = format!("---\nkind: {kind}\n");
    if let Some(stamp) = implemented {
        text.push_str(&format!("implemented: \"{stamp}\"\n"));
    }
    if !depends.is_empty() {
        text.push_str("depends:\n");
    }
    for (id, hash) in depends {
        text.push_str(&format!("  - id: \"{id}\"\n    hash: \"{hash}\"\n"));
    }
    text.push_str(&format!("---\n\n# {title}\n"));
    text
}

/// Returns the fingerprint of a document written by `text`.
fn hash(title: &str) -> String {
    Fingerprint::of(&format!("# {title}")).to_string()
}

fn repository(files: &[(&str, String)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("spec")).unwrap();
    for (name, content) in files {
        fs::write(dir.path().join("spec").join(name), content).unwrap();
    }
    dir
}

/// A repository with one of everything that the commands report.
///
/// Document 3 has a suspect edge to 1, and document 4 changed after it was
/// implemented.
fn sample() -> TempDir {
    let stale = "000000000000";
    repository(&[
        (
            "0001-purpose.md",
            text("requirement", "Purpose", Some(&hash("Purpose")), &[]),
        ),
        (
            "0002-language.md",
            text("decision", "Use Rust", None, &[("0001", &hash("Purpose"))]),
        ),
        (
            "0003-framework.md",
            text(
                "decision",
                "Use axum",
                None,
                &[("0001", stale), ("0002", &hash("Use Rust"))],
            ),
        ),
        (
            "0004-routes.md",
            text(
                "specification",
                "Routes",
                Some(stale),
                &[("0003", &hash("Use axum"))],
            ),
        ),
    ])
}

/// Runs a command line in a directory and returns its result and output.
fn run(dir: &TempDir, arguments: &[&str]) -> (bool, String) {
    let options = Options::try_parse_from([&["rdd"], arguments].concat()).unwrap();
    let mut out = Vec::new();
    let clean = options.execute(dir.path(), &mut out).unwrap();
    (clean, String::from_utf8(out).unwrap())
}

/// Runs a command that is expected to succeed and returns its output.
fn output(dir: &TempDir, arguments: &[&str]) -> String {
    let (clean, output) = run(dir, arguments);
    assert!(clean);
    output
}

#[test]
fn list() {
    insta::assert_snapshot!(output(&sample(), &["list"]));
}

#[test]
fn list_json() {
    insta::assert_snapshot!(output(
        &sample(),
        &["list", "--json", "--kind", "requirement"]
    ));
}

#[test]
fn list_filters() {
    let dir = sample();
    let ids = |arguments: &[&str]| -> Vec<String> {
        let lines = output(&dir, arguments);
        lines.lines().map(|line| line[..4].to_owned()).collect()
    };
    assert_eq!(ids(&["list", "--kind", "decision"]), ["0002", "0003"]);
    assert_eq!(ids(&["list", "--state", "planned"]), ["0002", "0003"]);
    assert_eq!(ids(&["list", "--state", "implemented"]), ["0001"]);
    assert_eq!(ids(&["list", "--state", "changed"]), ["0004"]);
    assert_eq!(ids(&["list", "--suspect"]), ["0003"]);
    assert_eq!(
        ids(&["list", "--suspect", "--kind", "requirement"]),
        [""; 0]
    );
}

#[test]
fn show() {
    insta::assert_snapshot!(output(&sample(), &["show", "3"]));
}

#[test]
fn show_json() {
    insta::assert_snapshot!(output(&sample(), &["show", "0001", "--json"]));
}

#[test]
fn deps() {
    let dir = sample();
    insta::assert_snapshot!(output(&dir, &["deps", "4"]), @"0003  decision       planned      Use axum  [suspect]");
    insta::assert_snapshot!(output(&dir, &["deps", "4", "--transitive"]));
    assert_eq!(output(&dir, &["deps", "1"]), "");
}

#[test]
fn status() {
    insta::assert_snapshot!(output(&sample(), &["status"]));
}

#[test]
fn status_planned() {
    insta::assert_snapshot!(output(&sample(), &["status", "--planned"]));
}

#[test]
fn status_json() {
    insta::assert_snapshot!(output(&sample(), &["status", "--json"]));
}

#[test]
fn status_of_clean_repository() {
    let dir = repository(&[("0001-purpose.md", text("requirement", "Purpose", None, &[]))]);
    assert_eq!(output(&dir, &["status"]), "Nothing needs attention.\n");
    assert_eq!(output(&dir, &["check"]), "No problems found.\n");
}

#[test]
fn check() {
    let (clean, output) = run(&sample(), &["check"]);
    assert!(!clean);
    insta::assert_snapshot!(output);
}

#[test]
fn check_allow_flags_downgrade_to_warnings() {
    let dir = sample();
    let (clean, _) = run(&dir, &["check", "--allow-suspect"]);
    assert!(!clean);
    let (clean, output) = run(&dir, &["check", "--allow-suspect", "--allow-changed"]);
    assert!(clean);
    insta::assert_snapshot!(output);
}

#[test]
fn check_json() {
    let dir = repository(&[
        ("0001-broken.md", "no frontmatter".into()),
        (
            "0002-leaf.md",
            text("decision", "Leaf", None, &[("0009", "000000000000")]),
        ),
    ]);
    let (clean, output) = run(&dir, &["check", "--json"]);
    assert!(!clean);
    insta::assert_snapshot!(output);
}

#[test]
fn unknown_id_is_an_error() {
    let dir = sample();
    for arguments in [["show", "99"], ["deps", "99"]] {
        let options = Options::try_parse_from([&["rdd"], &arguments[..]].concat()).unwrap();
        let error = options.execute(dir.path(), &mut Vec::new()).unwrap_err();
        assert_eq!(error.to_string(), "no document with ID 0099");
    }
}

#[test]
fn missing_repository_is_an_error() {
    let dir = TempDir::new().unwrap();
    let options = Options::try_parse_from(["rdd", "list"]).unwrap();
    let error = options.execute(dir.path(), &mut Vec::new()).unwrap_err();
    assert!(error.to_string().contains("no `spec` directory found"));
}

#[test]
fn rejects_invalid_arguments() {
    for arguments in [
        &["rdd", "show", "abc"][..],
        &["rdd", "list", "--kind", "memo"],
        &["rdd", "list", "--state", "draft"],
        &["rdd"],
    ] {
        assert!(Options::try_parse_from(arguments).is_err(), "{arguments:?}");
    }
}
