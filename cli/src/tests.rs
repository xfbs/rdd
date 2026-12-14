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

/// Writes a file below the repository root, creating directories.
fn write(dir: &TempDir, path: &str, content: &str) {
    let path = dir.path().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Reads a document file below `spec`.
fn read(dir: &TempDir, name: &str) -> String {
    fs::read_to_string(dir.path().join("spec").join(name)).unwrap()
}

/// Runs a command that is expected to fail and returns its error message.
fn error(dir: &TempDir, arguments: &[&str]) -> String {
    let options = Options::try_parse_from([&["rdd"], arguments].concat()).unwrap();
    let error = options.execute(dir.path(), &mut Vec::new()).unwrap_err();
    format!("{error:#}")
}

/// The sample repository with code tagged with its documents.
///
/// Tags are assembled with `concat!`, so that scanning this repository does
/// not mistake them for real tags.
fn tagged() -> TempDir {
    let dir = sample();
    write(
        &dir,
        "src/main.rs",
        concat!("// rdd", ": 0002\nfn main() {}\n"),
    );
    write(
        &dir,
        "src/http/routes.rs",
        concat!("\n// rdd", ": 0003, 0004\n"),
    );
    write(&dir, "src/http/server.rs", concat!("// rdd", "-0003\n"));
    dir
}

#[test]
fn refs() {
    let dir = tagged();
    insta::assert_snapshot!(output(&dir, &["refs", "3"]), @r"
    0003  src/http/routes.rs:2
    0003  src/http/server.rs:1
    ");
    assert_eq!(output(&dir, &["refs", "1"]), "");
}

#[test]
fn governs() {
    let dir = tagged();
    insta::assert_snapshot!(output(&dir, &["governs", "src/http"]));
    insta::assert_snapshot!(output(&dir, &["governs", "src/main.rs", "--json"]));
    let all = output(&dir, &["governs", "."]);
    assert_eq!(all.lines().filter(|line| !line.starts_with(' ')).count(), 3);
}

#[test]
fn governs_from_subdirectory() {
    let dir = tagged();
    let options = Options::try_parse_from(["rdd", "governs", "routes.rs"]).unwrap();
    let mut out = Vec::new();
    options
        .execute(&dir.path().join("src/http"), &mut out)
        .unwrap();
    assert!(
        String::from_utf8(out)
            .unwrap()
            .starts_with("0003  Use axum\n")
    );
}

#[test]
fn governs_rejects_unknown_paths() {
    let dir = tagged();
    assert!(error(&dir, &["governs", "nope"]).starts_with("cannot find `nope`"));
    assert_eq!(
        error(&dir, &["governs", ".."]),
        "`..` is outside the repository"
    );
}

#[test]
fn impact() {
    insta::assert_snapshot!(output(&tagged(), &["impact", "1"]));
    insta::assert_snapshot!(output(&tagged(), &["impact", "4"]));
}

#[test]
fn show_lists_code() {
    insta::assert_snapshot!(output(&tagged(), &["show", "3"]));
}

#[test]
fn check_reports_references_and_tags() {
    let dir = repository(&[
        ("0001-root.md", text("requirement", "Root", None, &[])),
        (
            "0002-leaf.md",
            format!(
                "---\nkind: decision\n---\n# Leaf\n\n{}\n",
                concat!("Builds on rdd", "-0001, not `rdd", "-0003`.")
            ),
        ),
    ]);
    write(&dir, "src/lib.rs", concat!("// rdd", ": 0001, 0009\n"));
    let (clean, output) = run(&dir, &["check"]);
    assert!(!clean);
    insta::assert_snapshot!(output, @r"
    error: 0002: mentions 0001 but does not depend on it
    error: src/lib.rs:1: tag names 0009, which does not exist

    2 errors, 0 warnings
    ");
}

#[test]
fn link() {
    let dir = sample();
    insta::assert_snapshot!(output(&dir, &["link", "4", "1", "2"]), @r"
    0004: now depends on 0001
    0004: now depends on 0002
    ");
    insta::assert_snapshot!(read(&dir, "0004-routes.md"));
    assert_eq!(output(&dir, &["link", "4", "1"]), "Nothing to change.\n");
}

#[test]
fn link_refuses_cycles_and_unknown_documents() {
    let dir = sample();
    let before = read(&dir, "0001-purpose.md");
    assert_eq!(
        error(&dir, &["link", "1", "4"]),
        "0001 cannot depend on 0004, because that would create a cycle"
    );
    assert_eq!(
        error(&dir, &["link", "1", "1"]),
        "0001 cannot depend on 0001, because that would create a cycle"
    );
    assert_eq!(read(&dir, "0001-purpose.md"), before);
    // The first edge is valid, but nothing is written because the second is not.
    assert_eq!(
        error(&dir, &["link", "4", "1", "9"]),
        "no document with ID 0009"
    );
    assert_eq!(output(&dir, &["deps", "4"]).lines().count(), 1);
}

#[test]
fn unlink() {
    let dir = sample();
    assert_eq!(
        output(&dir, &["unlink", "3", "1"]),
        "0003: no longer depends on 0001\n"
    );
    assert_eq!(
        output(&dir, &["unlink", "3", "2"]),
        "0003: no longer depends on 0002\n"
    );
    assert!(!read(&dir, "0003-framework.md").contains("depends"));
    assert_eq!(
        error(&dir, &["unlink", "3", "2"]),
        "0003 does not depend on 0002"
    );
}

#[test]
fn ack() {
    let dir = sample();
    assert_eq!(output(&dir, &["ack", "3"]), "0003: acknowledged 0001\n");
    assert_eq!(output(&dir, &["ack", "3"]), "Nothing to change.\n");
    assert_eq!(
        output(&dir, &["ack", "3", "1", "2"]),
        "Nothing to change.\n"
    );
    assert!(output(&dir, &["list", "--suspect"]).is_empty());
    assert_eq!(
        error(&dir, &["ack", "3", "4"]),
        "0003 does not depend on 0004"
    );
}

#[test]
fn ack_dependents_of() {
    let dir = sample();
    write(
        &dir,
        "spec/0001-purpose.md",
        &text("requirement", "Purpose, revised", None, &[]),
    );
    insta::assert_snapshot!(output(&dir, &["ack", "--dependents-of", "1"]), @r"
    0002: acknowledged 0001
    0003: acknowledged 0001
    ");
    assert!(output(&dir, &["list", "--suspect"]).is_empty());
}

#[test]
fn ack_arguments() {
    for arguments in [
        &["rdd", "ack"][..],
        &["rdd", "ack", "1", "--dependents-of", "2"],
        &["rdd", "link", "1"],
        &["rdd", "implement"],
        &["rdd", "set", "1"],
    ] {
        assert!(Options::try_parse_from(arguments).is_err(), "{arguments:?}");
    }
}

#[test]
fn implement() {
    let dir = sample();
    insta::assert_snapshot!(output(&dir, &["implement", "2", "4", "1"]), @r"
    0002: marked implemented
    0004: marked implemented
    ");
    assert!(output(&dir, &["list", "--state", "planned"]).starts_with("0003"));
    assert!(output(&dir, &["list", "--state", "changed"]).is_empty());
    assert!(read(&dir, "0002-language.md").starts_with("---\nkind: decision\nimplemented: \""));
}

#[test]
fn set_kind() {
    let dir = sample();
    assert_eq!(
        output(&dir, &["set", "2", "--kind", "requirement", "--json"]),
        "{\n  \"changes\": [\n    {\n      \"id\": \"0002\",\n      \"path\": \"spec/0002-language.md\",\n      \"description\": \"kind changed from decision to requirement\"\n    }\n  ]\n}\n"
    );
    assert!(read(&dir, "0002-language.md").starts_with("---\nkind: requirement\n"));
}

#[test]
fn writes_refuse_duplicate_ids() {
    let dir = sample();
    write(
        &dir,
        "spec/0002-copy.md",
        &text("decision", "Copy", None, &[]),
    );
    assert_eq!(
        error(&dir, &["implement", "2"]),
        "ID 0002 is used by several documents, resolve the duplicate first"
    );
}
