//! Tests of every command, run against temporary repositories.
// rdd: 0015

use super::*;
use anyhow::Result;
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

/// Runs a command with standard input and, if given, an editor command,
/// in which case standard output counts as a terminal.
fn run_in(dir: &TempDir, arguments: &[&str], stdin: &str, editor: Option<&str>) -> Result<String> {
    let options = Options::try_parse_from([&["rdd"], arguments].concat()).unwrap();
    let mut env = Environment {
        dir: dir.path().to_owned(),
        stdin: Box::new(io::Cursor::new(stdin.to_owned())),
        interactive: editor.is_some(),
        editor: editor.unwrap_or("false").to_owned(),
        config_dir: None,
    };
    let mut out = Vec::new();
    options.execute_in(&mut env, &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// Returns an editor command that replaces the file with the given text.
fn editor(text: &str) -> String {
    format!("f() {{ cat > \"$1\" <<'END'\n{text}END\n}}; f")
}

/// Lists the names of the files and directories in `spec`.
fn names(dir: &TempDir) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.path().join("spec"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn new_writes_template() {
    let dir = sample();
    let arguments = [
        "new",
        "Use the axum framework!",
        "--kind",
        "decision",
        "--depends",
        "1",
        "--no-edit",
    ];
    assert_eq!(
        output(&dir, &arguments),
        "spec/0005-use-the-axum-framework.md\n"
    );
    insta::assert_snapshot!(read(&dir, "0005-use-the-axum-framework.md"));
    // Without a terminal, no editor is opened even without `--no-edit`.
    assert_eq!(output(&dir, &["new", "Next"]), "spec/0006-next.md\n");
    assert!(read(&dir, "0006-next.md").starts_with("---\nkind: specification\n---\n\n# Next\n"));
}

#[test]
fn new_in_directory() {
    let dir = sample();
    assert_eq!(
        output(&dir, &["new", "Diagram", "--dir"]),
        "spec/0005-diagram/README.md\n"
    );
    assert_eq!(
        output(&dir, &["show", "5"]).lines().next(),
        Some("0005  Diagram")
    );
}

#[test]
fn new_from_stdin() {
    let dir = sample();
    let body = concat!("Builds on rdd", "-0002.\n");
    let json = run_in(&dir, &["new", "Title", "--stdin", "--json"], body, None).unwrap();
    insta::assert_snapshot!(json);
    let text = read(&dir, "0005-title.md");
    assert!(text.starts_with("---\nkind: specification\ndepends:\n  - id: \"0002\"\n"));
    assert!(text.ends_with(&format!("---\n\n# Title\n\n{body}")));

    let body = "# From the body\n\nText.\n";
    let path = run_in(&dir, &["new", "--stdin"], body, None).unwrap();
    assert_eq!(path, "spec/0006-from-the-body.md\n");

    let error = run_in(&dir, &["new", "--stdin"], "No heading.\n", None).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the document has no level-1 heading to take its title from"
    );
    assert_eq!(names(&dir).len(), 6);
}

#[test]
fn new_requires_title_without_editor() {
    let dir = sample();
    assert_eq!(
        error(&dir, &["new"]),
        "a title is required when no editor is opened"
    );
    let editor = Some("true");
    let error = run_in(&dir, &["new", "--no-edit"], "", editor).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a title is required when no editor is opened"
    );
    assert_eq!(names(&dir).len(), 4);
}

#[test]
fn new_without_title_is_named_after_editing() {
    let dir = sample();
    let text = "---\nkind: specification\n---\n\n# Written in the editor\n";
    let path = run_in(&dir, &["new"], "", Some(&editor(text))).unwrap();
    assert_eq!(path, "spec/0005-written-in-the-editor.md\n");
    assert!(!names(&dir).contains(&"0005.md".to_owned()));
}

#[test]
fn new_without_title_starts_with_empty_heading() {
    let dir = sample();
    // An editor that saves the file unchanged.
    let json = run_in(&dir, &["new", "--json"], "", Some("true")).unwrap();
    assert!(json.contains("\"path\": \"spec/0005.md\""), "{json}");
    assert!(
        json.contains("has no title, so its file name has no slug"),
        "{json}"
    );
    assert_eq!(
        read(&dir, "0005.md"),
        "---\nkind: specification\n---\n\n# \n"
    );
}

#[test]
fn new_in_editor_renames_after_title() {
    let dir = sample();
    let text = concat!(
        "---\nkind: decision\n---\n\n# Renamed in the editor\n\nUses rdd",
        "-0003.\n"
    );
    let path = run_in(&dir, &["new", "Draft"], "", Some(&editor(text))).unwrap();
    assert_eq!(path, "spec/0005-renamed-in-the-editor.md\n");
    assert!(read(&dir, "0005-renamed-in-the-editor.md").contains("  - id: \"0003\"\n"));
    assert!(!names(&dir).contains(&"0005-draft.md".to_owned()));
}

#[test]
fn new_in_editor_uses_pinned_slug() {
    let dir = sample();
    let text = "---\nkind: decision\nslug: short\n---\n\n# A long title\n";
    let path = run_in(&dir, &["new", "Draft", "--dir"], "", Some(&editor(text))).unwrap();
    assert_eq!(path, "spec/0005-short/README.md\n");
}

#[test]
fn new_removes_document_when_editor_fails() {
    let dir = sample();
    let error = run_in(&dir, &["new", "Draft", "--dir"], "", Some("false")).unwrap_err();
    assert!(
        format!("{error:#}").starts_with("the document was not created: editor `false` failed")
    );
    assert_eq!(names(&dir).len(), 4);
}

#[test]
fn new_keeps_document_that_does_not_parse() {
    let dir = sample();
    let error = run_in(
        &dir,
        &["new", "Draft"],
        "",
        Some(&editor("kind: decision\n")),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("the document was saved as"),
        "{error:#}"
    );
    assert_eq!(read(&dir, "0005-draft.md"), "kind: decision\n");
}

#[test]
fn edit_from_stdin() {
    let dir = sample();
    let body = concat!("\n# Use Rust\n\nAs rdd", "-0001 requires.\n");
    let json = run_in(&dir, &["edit", "2", "--stdin", "--json"], body, None).unwrap();
    assert!(json.contains("\"changes\": []"), "{json}");
    let text = read(&dir, "0002-language.md");
    assert!(text.ends_with(body));
    assert!(text.starts_with("---\nkind: decision\ndepends:\n  - id: \"0001\"\n"));
    // The body changed, so the edge from 0003 to it is now suspect.
    assert!(output(&dir, &["show", "3"]).contains("  0002  suspect  Use Rust\n"));
}

#[test]
fn edit_requires_terminal_or_stdin() {
    let dir = sample();
    let error = run_in(&dir, &["edit", "2"], "", None).unwrap_err();
    assert_eq!(
        error.to_string(),
        "standard output is not a terminal, use --stdin to pass the new body"
    );
}

#[test]
fn edit_in_editor_keeps_file_name() {
    let dir = sample();
    let text = concat!("---\nkind: decision\n---\n# Use Go\n\nSee rdd", "-0001.\n");
    let path = run_in(&dir, &["edit", "2"], "", Some(&editor(text))).unwrap();
    assert_eq!(path, "spec/0002-language.md\n");
    assert!(read(&dir, "0002-language.md").contains("depends:\n  - id: \"0001\"\n    hash: \""));
}

#[test]
fn edit_refuses_cycles_but_keeps_text() {
    let dir = sample();
    let text = concat!(
        "---\nkind: requirement\n---\n# Purpose\n\nNow needs rdd",
        "-0004.\n"
    );
    let error = run_in(&dir, &["edit", "1"], "", Some(&editor(text))).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        format!(
            "the document was saved as `{}`, fix it there: 0001 cannot depend on 0004, because that would create a cycle",
            dir.path().join("spec/0001-purpose.md").display()
        )
    );
    assert_eq!(read(&dir, "0001-purpose.md"), text);
}

#[test]
fn edit_repairs_malformed_document() {
    let dir = sample();
    write(&dir, "spec/0005-broken.md", "no frontmatter\n");
    let text = "---\nkind: decision\n---\n# Fixed\n";
    run_in(&dir, &["edit", "5"], "", Some(&editor(text))).unwrap();
    assert_eq!(
        output(&dir, &["show", "5"]).lines().next(),
        Some("0005  Fixed")
    );
}

#[test]
fn reslug() {
    let dir = sample();
    write(
        &dir,
        "spec/0005-old/README.md",
        "---\nkind: decision\n---\n# New name\n",
    );
    write(
        &dir,
        "spec/6-unpadded.md",
        "---\nkind: decision\nslug: pinned\n---\n# Title\n",
    );
    insta::assert_snapshot!(output(&dir, &["reslug"]));
    insta::assert_snapshot!(names(&dir).join("\n"));
    assert_eq!(output(&dir, &["reslug"]), "Nothing to change.\n");
}

#[test]
fn reslug_refuses_conflicts_and_invalid_slugs() {
    let dir = sample();
    write(
        &dir,
        "spec/0002-use-rust.md",
        &text("decision", "Other", None, &[]),
    );
    assert_eq!(
        error(&dir, &["reslug"]),
        "cannot rename `spec/0002-language.md`, because `spec/0002-use-rust.md` already exists"
    );
    let dir = sample();
    write(
        &dir,
        "spec/0005-x.md",
        "---\nkind: decision\nslug: ../escape\n---\n# X\n",
    );
    assert_eq!(
        error(&dir, &["reslug", "5"]),
        "cannot rename 0005: slug `../escape` may only contain lowercase letters, digits and single hyphens"
    );
}

#[test]
fn remove_leaf() {
    let dir = sample();
    assert_eq!(
        output(&dir, &["remove", "4"]),
        "0004: removed `spec/0004-routes.md`\n"
    );
    assert_eq!(
        names(&dir),
        ["0001-purpose.md", "0002-language.md", "0003-framework.md"]
    );
}

#[test]
fn remove_refuses_while_referenced() {
    let dir = tagged();
    write(
        &dir,
        "spec/0005-notes.md",
        concat!("---\nkind: decision\n---\n# Notes\n\nSee rdd", "-0004.\n"),
    );
    insta::assert_snapshot!(error(&dir, &["remove", "3"]), @r"
    cannot remove 0003, because:
      0004 depends on 0003
      src/http/routes.rs:2 is tagged with 0003
      src/http/server.rs:1 is tagged with 0003
    With --recursive, the documents that depend on it are removed as well.
    ");
    insta::assert_snapshot!(error(&dir, &["remove", "3", "--recursive"]), @r"
    cannot remove 0003, because:
      0005 mentions 0004 in its body
      src/http/routes.rs:2 is tagged with 0003
      src/http/routes.rs:2 is tagged with 0004
      src/http/server.rs:1 is tagged with 0003
    ");
    assert_eq!(names(&dir).len(), 5);
}

#[test]
fn remove_recursive() {
    let dir = sample();
    write(&dir, "spec/0003-framework/diagram.svg", "<svg/>");
    fs::rename(
        dir.path().join("spec/0003-framework.md"),
        dir.path().join("spec/0003-framework/README.md"),
    )
    .unwrap();
    insta::assert_snapshot!(output(&dir, &["remove", "2", "--recursive"]), @r"
    0002: removed `spec/0002-language.md`
    0003: removed `spec/0003-framework`
    0004: removed `spec/0004-routes.md`
    ");
    assert_eq!(names(&dir), ["0001-purpose.md"]);
}

#[test]
fn remove_refuses_with_malformed_documents() {
    let dir = sample();
    write(&dir, "spec/0005-broken.md", "broken");
    assert_eq!(
        error(&dir, &["remove", "4"]),
        "`spec/0005-broken.md` cannot be parsed, so it is unknown whether it references 0004"
    );
}

#[test]
fn renumber() {
    let dir = tagged();
    write(
        &dir,
        "spec/0005-notes.md",
        concat!("---\nkind: decision\n---\n# Notes\n\nSee rdd", "-0003.\n"),
    );
    run(&dir, &["ack", "3"]);
    let before: Vec<String> = output(&dir, &["status"])
        .lines()
        .map(str::to_owned)
        .collect();
    insta::assert_snapshot!(output(&dir, &["renumber", "3", "30"]), @r"
    0030: rewrote 1 reference in `spec/0004-routes.md`
    0030: rewrote 1 reference in `spec/0005-notes.md`
    0030: rewrote 1 reference in `src/http/routes.rs`
    0030: rewrote 1 reference in `src/http/server.rs`
    0030: renamed `spec/0003-framework.md` to `spec/0030-framework.md`
    ");
    assert!(names(&dir).contains(&"0030-framework.md".to_owned()));
    assert!(read(&dir, "0004-routes.md").contains("  - id: \"0030\"\n"));
    assert_eq!(output(&dir, &["refs", "30"]).lines().count(), 2);
    // Renumbering changes no meaning, so nothing becomes suspect or changed.
    let after: Vec<String> = output(&dir, &["status"])
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(after, before);
}

#[test]
fn renumber_to_next_free_id() {
    let dir = sample();
    let output = output(&dir, &["renumber", "1"]);
    assert!(output.ends_with("0005: renamed `spec/0001-purpose.md` to `spec/0005-purpose.md`\n"));
    let (clean, _) = run(&dir, &["check", "--allow-suspect", "--allow-changed"]);
    assert!(clean);
}

#[test]
fn renumber_refuses_taken_ids() {
    let dir = sample();
    assert_eq!(
        error(&dir, &["renumber", "1", "2"]),
        "ID 0002 is already taken"
    );
    assert_eq!(names(&dir).len(), 4);
}

/// The sample repository with an edge to a document that does not exist and
/// a title that needs escaping.
fn graph_sample() -> TempDir {
    let dir = sample();
    let title = r#"Say "hi" \ wave"#;
    write(
        &dir,
        "spec/0005-quote.md",
        &text("decision", title, None, &[("0009", "000000000000")]),
    );
    dir
}

#[test]
fn graph_mermaid() {
    insta::assert_snapshot!(output(&graph_sample(), &["graph", "--format", "mermaid"]));
}

#[test]
fn graph_dot() {
    insta::assert_snapshot!(output(&graph_sample(), &["graph", "--format", "dot"]));
}

#[test]
fn graph_json() {
    let json = output(&graph_sample(), &["graph", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["nodes"].as_array().unwrap().len(), 6);
    assert_eq!(value["nodes"][5]["exists"], false);
    assert_eq!(
        value["edges"][1],
        serde_json::json!({"from": "0001", "to": "0003", "state": "suspect"})
    );
}

#[test]
fn search() {
    let dir = sample();
    write(
        &dir,
        "spec/0003-framework.md",
        &text("decision", "Use axum", None, &[]).replace(
            "# Use axum\n",
            "# Use axum\n\nWe use AXUM for routing.\nRouting is fast.\n",
        ),
    );
    insta::assert_snapshot!(output(&dir, &["search", "axum", "ROUTING"]), @r"
    0003  Use axum
      5: # Use axum
      7: We use AXUM for routing.
      8: Routing is fast.
    ");
    assert_eq!(
        output(&dir, &["search", "routes"]),
        "0004  Routes\n  9: # Routes\n"
    );
    assert_eq!(output(&dir, &["search", "nothing", "like", "this"]), "");
    assert!(Options::try_parse_from(["rdd", "search"]).is_err());
}

#[test]
fn unlink_refuses_edge_required_by_body() {
    let dir = sample();
    let mentioning = text("decision", "Use Rust", None, &[("0001", &hash("Purpose"))]).replace(
        "# Use Rust\n",
        concat!("# Use Rust\n\nAs rdd", "-0001 says.\n"),
    );
    write(&dir, "spec/0002-language.md", &mentioning);
    assert_eq!(
        error(&dir, &["unlink", "2", "1"]),
        "0002 mentions 0001 in its body, remove the mention first"
    );
    assert!(read(&dir, "0002-language.md").contains("depends:"));
}

#[test]
fn graph_tree() {
    insta::assert_snapshot!(output(&graph_sample(), &["graph", "--format", "tree"]), @r#"
    0001 Purpose
    └─ 0002 Use Rust
       └─ 0003 Use axum [suspect]
          └─ 0004 Routes
    0009 (missing)
    └─ 0005 Say "hi" \ wave
    "#);
}

#[test]
fn graph_tree_repeats_and_cycles() {
    let dir = repository(&[
        ("0001-a.md", text("requirement", "A", None, &[])),
        (
            "0002-b.md",
            text("decision", "B", None, &[("0001", &hash("A"))]),
        ),
        (
            "0003-c.md",
            text("decision", "C", None, &[("0001", &hash("A"))]),
        ),
        (
            "0004-d.md",
            text(
                "decision",
                "D",
                None,
                &[("0002", &hash("B")), ("0003", &hash("C"))],
            ),
        ),
        (
            "0005-e.md",
            text(
                "decision",
                "E",
                None,
                &[("0004", &hash("D")), ("0001", &hash("A"))],
            ),
        ),
        (
            "0006-f.md",
            text("decision", "F", None, &[("0007", &hash("G"))]),
        ),
        (
            "0007-g.md",
            text("decision", "G", None, &[("0006", &hash("F"))]),
        ),
    ]);
    insta::assert_snapshot!(output(&dir, &["graph", "--format", "tree"]), @r"
    0001 A
    ├─ 0002 B
    │  └─ 0004 D
    │     └─ 0005 E
    └─ 0003 C
       └─ 0004 D (shown above)
    0006 F
    └─ 0007 G
       └─ 0006 F (shown above)
    ");
}

/// The path of the skill installed into a project.
const PROJECT_SKILL: &str = ".claude/skills/rdd/SKILL.md";

#[test]
fn init_at_git_root() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join(".git")).unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    let options = Options::try_parse_from(["rdd", "init"]).unwrap();
    let mut out = Vec::new();
    assert!(options.execute(&dir.path().join("src"), &mut out).unwrap());
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("Created spec/0001-purpose.md\n"), "{out}");
    assert!(
        out.contains(&format!("Installed {PROJECT_SKILL}\n")),
        "{out}"
    );
    assert!(
        read(&dir, "0001-purpose.md").starts_with("---\nkind: requirement\n---\n\n# Purpose\n")
    );
    let skill = fs::read_to_string(dir.path().join(PROJECT_SKILL)).unwrap();
    assert_eq!(skill, setup::SKILL);
    // The new repository is consistent.
    assert!(run(&dir, &["check"]).0);
}

#[test]
fn init_outside_git_without_skill() {
    let dir = TempDir::new().unwrap();
    let out = output(&dir, &["init", "--no-skill"]);
    assert!(!out.contains("skill"), "{out}");
    assert!(dir.path().join("spec/0001-purpose.md").is_file());
    assert!(!dir.path().join(".claude").exists());
}

#[test]
fn init_refuses_existing_repository() {
    let dir = sample();
    let message = error(&dir, &["init"]);
    assert!(message.contains("already exists"), "{message}");
    assert!(!dir.path().join(".claude").exists());
}

#[test]
fn skill_install_into_project() {
    let dir = sample();
    let subdir = dir.path().join("spec");
    let install = |dir: &Path| {
        let options = Options::try_parse_from(["rdd", "skill", "install"]).unwrap();
        let mut out = Vec::new();
        options.execute(dir, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    };
    assert_eq!(install(&subdir), format!("Installed {PROJECT_SKILL}\n"));
    assert_eq!(install(&subdir), format!("{PROJECT_SKILL} is up to date\n"));
    write(&dir, PROJECT_SKILL, "outdated");
    assert_eq!(install(&subdir), format!("Updated {PROJECT_SKILL}\n"));
    let skill = fs::read_to_string(dir.path().join(PROJECT_SKILL)).unwrap();
    assert_eq!(skill, setup::SKILL);
}

#[test]
fn skill_install_for_user() {
    let dir = TempDir::new().unwrap();
    let config = dir.path().join("config");
    let options = Options::try_parse_from(["rdd", "--json", "skill", "install", "--user"]).unwrap();
    let mut env = Environment::at(dir.path());
    env.config_dir = Some(config.clone());
    let mut out = Vec::new();
    options.execute_in(&mut env, &mut out).unwrap();
    let path = config.join("skills/rdd/SKILL.md");
    let value: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(value["path"], path.display().to_string());
    assert_eq!(value["outcome"], "installed");
    assert_eq!(fs::read_to_string(path).unwrap(), setup::SKILL);
    assert!(!dir.path().join(".claude").exists());

    env.config_dir = None;
    let error = options.execute_in(&mut env, &mut Vec::new()).unwrap_err();
    assert!(error.to_string().contains("CLAUDE_CONFIG_DIR"), "{error}");
}

#[test]
fn skill_show() {
    let dir = TempDir::new().unwrap();
    assert_eq!(output(&dir, &["skill", "show"]), setup::SKILL);
    let value: serde_json::Value =
        serde_json::from_str(&output(&dir, &["--json", "skill", "show"])).unwrap();
    assert_eq!(value["content"], setup::SKILL);
}

#[test]
fn skill_describes_commands() {
    // Every command the skill names must exist.
    let names: Vec<String> = <Options as clap::CommandFactory>::command()
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .collect();
    for line in setup::SKILL.lines() {
        // Global options such as `--help` come before any command.
        let words = line.split("`rdd ").skip(1);
        for word in words.filter(|word| !word.starts_with('-')) {
            let name: String = word
                .chars()
                .take_while(|c| c.is_ascii_lowercase())
                .collect();
            assert!(
                names.contains(&name),
                "unknown command `rdd {name}` in the skill"
            );
        }
    }
}
