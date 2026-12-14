//! References to documents written in text.
//!
//! Code tags and body references share one syntax. This module finds them in
//! source text and in the prose of a markdown body.
// rdd: 0018, 0019

use crate::Id;
use pulldown_cmark::{Event, Parser, Tag};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

/// Pattern of a tag. It is the pattern from the specification, with `\d`
/// narrowed to ASCII digits.
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:rdd|RDD)(?::\s*[0-9]{4,}(?:\s*,\s*[0-9]{4,})*|-?[0-9]{4,})\b")
        .expect("tag pattern is valid")
});

/// Pattern of one ID within a tag.
static DIGITS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[0-9]+").expect("digits pattern is valid"));

/// One ID named in a piece of text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub id: Id,
    /// Byte range of the digits of the ID in the text.
    pub span: Range<usize>,
}

/// Finds every ID named by a tag anywhere in a text.
///
/// A tag that names several IDs yields one reference for each.
pub fn find(text: &str) -> Vec<Reference> {
    let mut references = Vec::new();
    for tag in TAG.find_iter(text) {
        for digits in DIGITS.find_iter(tag.as_str()) {
            // An ID too large for the numeric type cannot name a document.
            if let Ok(id) = digits.as_str().parse() {
                let start = tag.start() + digits.start();
                references.push(Reference {
                    id,
                    span: start..start + digits.len(),
                });
            }
        }
    }
    references
}

/// Finds the references in the prose of a markdown text.
///
/// Code blocks and inline code spans are skipped, so that a document can
/// show example tags without referencing anything.
// rdd: 0011
pub fn find_in_prose(markdown: &str) -> Vec<Reference> {
    let mut masked = markdown.as_bytes().to_vec();
    for (event, range) in Parser::new(markdown).into_offset_iter() {
        if matches!(event, Event::Start(Tag::CodeBlock(_)) | Event::Code(_)) {
            for byte in &mut masked[range] {
                if *byte != b'\n' {
                    *byte = b' ';
                }
            }
        }
    }
    // The ranges are on character boundaries and every byte in them was
    // replaced by an ASCII space, so the text is still valid UTF-8, and
    // offsets are unchanged.
    let masked = String::from_utf8(masked).expect("masking keeps text valid");
    find(&masked)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the IDs found in a text.
    fn ids(text: &str) -> Vec<u64> {
        find(text)
            .iter()
            .map(|reference| reference.id.value())
            .collect()
    }

    // Tags in these tests are assembled with `concat!`, so that scanning this
    // repository does not mistake them for real tags.

    #[test]
    fn finds_every_form() {
        assert_eq!(ids(concat!("// rdd", ": 0028")), [28]);
        assert_eq!(ids(concat!("// rdd", ": 0028, 0031")), [28, 31]);
        assert_eq!(ids(concat!("RDD", ":0028,0031")), [28, 31]);
        assert_eq!(ids(concat!("implements rdd", "-0512.")), [512]);
        assert_eq!(ids(concat!("RDD", "-0512")), [512]);
        assert_eq!(ids(concat!("implements rdd", "1234.")), [1234]);
        assert_eq!(ids(concat!("relates to RDD", "1231.")), [1231]);
        assert_eq!(ids(concat!("rdd", "-482913")), [482913]);
    }

    #[test]
    fn ignores_lookalikes() {
        for text in [
            "rdd-core",
            "rdd_0001",
            "xrdd1234",
            "rdd123",
            "rdd1234abc",
            "Rdd1234",
            "rdd: abc",
            "rdd - 0001",
            "use rdd_core::*;",
        ] {
            assert_eq!(ids(text), [0; 0], "{text:?}");
        }
    }

    #[test]
    fn spans_point_at_digits() {
        let text = concat!("x rdd", ": 0028, 0031");
        let spans: Vec<&str> = find(text).iter().map(|r| &text[r.span.clone()]).collect();
        assert_eq!(spans, ["0028", "0031"]);
    }

    #[test]
    fn prose_skips_code() {
        let markdown = concat!(
            "Depends on rdd",
            "-0004.\n\n",
            "Inline `rdd",
            "-0005` is skipped.\n\n",
            "```\n// rdd",
            ": 0006\n```\n\n",
            "    indented rdd",
            "-0007\n\n",
            "- a list item naming rdd",
            "-0008\n",
        );
        assert_eq!(
            find_in_prose(markdown)
                .iter()
                .map(|r| r.id.value())
                .collect::<Vec<_>>(),
            [4, 8]
        );
    }

    #[test]
    fn prose_keeps_offsets_with_multibyte_code() {
        let markdown = concat!("`é` and rdd", "-0004");
        let found = find_in_prose(markdown);
        assert_eq!(&markdown[found[0].span.clone()], "0004");
    }
}
