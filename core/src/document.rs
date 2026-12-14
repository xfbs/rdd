//! Parsing of a single document.
// rdd: 0002

use crate::{Fingerprint, Id};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, str::FromStr};

/// Line that opens and closes the frontmatter.
const DELIMITER: &str = "---";

/// Classification of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Requirement,
    Decision,
    Specification,
}

impl Kind {
    /// Returns the name of the kind as written in frontmatter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requirement => "requirement",
            Self::Decision => "decision",
            Self::Specification => "specification",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

/// Error returned when a string does not name a kind.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown kind `{0}`: expected `requirement`, `decision` or `specification`")]
pub struct ParseKindError(String);

impl FromStr for Kind {
    type Err = ParseKindError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "requirement" => Ok(Self::Requirement),
            "decision" => Ok(Self::Decision),
            "specification" => Ok(Self::Specification),
            _ => Err(ParseKindError(s.to_owned())),
        }
    }
}

/// Implementation state of a document.
///
/// The state is derived from the `implemented` field and the current
/// fingerprint. It is never stored.
// rdd: 0010
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Planned,
    Implemented,
    Changed,
}

impl State {
    /// Returns the name of the state.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Implemented => "implemented",
            Self::Changed => "changed",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

/// Error returned when a string does not name a state.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown state `{0}`: expected `planned`, `implemented` or `changed`")]
pub struct ParseStateError(String);

impl FromStr for State {
    type Err = ParseStateError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "planned" => Ok(Self::Planned),
            "implemented" => Ok(Self::Implemented),
            "changed" => Ok(Self::Changed),
            _ => Err(ParseStateError(s.to_owned())),
        }
    }
}

/// Edge from a document to a document it depends on.
// rdd: 0004
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    /// The upstream document.
    pub id: Id,
    /// Fingerprint of the upstream document when the edge was last reviewed.
    ///
    /// An edge that was typed by hand may not have one yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<Fingerprint>,
}

/// Frontmatter of a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub kind: Kind,
    /// Fingerprint the document had when the code last matched it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implemented: Option<Fingerprint>,
    /// Slug to use instead of the one derived from the title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends: Vec<Dependency>,
    /// Fields that the tool does not know. They are kept so that they can be
    /// written back unchanged.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_yaml_ng::Value>,
}

/// Error returned when the text of a document cannot be parsed.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("document does not start with a `---` frontmatter line")]
    MissingFrontmatter,
    #[error("frontmatter is not closed by a `---` line")]
    UnterminatedFrontmatter,
    #[error("invalid frontmatter: {0}")]
    Frontmatter(#[from] serde_yaml_ng::Error),
}

/// A parsed document: its frontmatter and its markdown body.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub metadata: Metadata,
    /// Everything after the line that closes the frontmatter.
    pub body: String,
}

impl Document {
    /// Parses the text of a document file.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (first, mut rest) = split_line(text);
        if first.trim_end() != DELIMITER {
            return Err(ParseError::MissingFrontmatter);
        }
        let frontmatter_start = text.len() - rest.len();
        loop {
            if rest.is_empty() {
                return Err(ParseError::UnterminatedFrontmatter);
            }
            let line_start = text.len() - rest.len();
            let (line, after) = split_line(rest);
            if line.trim_end() == DELIMITER {
                let metadata = serde_yaml_ng::from_str(&text[frontmatter_start..line_start])?;
                return Ok(Self {
                    metadata,
                    body: after.to_owned(),
                });
            }
            rest = after;
        }
    }

    /// Returns the title, which is the text of the first level-1 heading.
    pub fn title(&self) -> Option<String> {
        let mut events = Parser::new(&self.body);
        events.find(|event| {
            matches!(
                event,
                Event::Start(Tag::Heading {
                    level: HeadingLevel::H1,
                    ..
                })
            )
        })?;
        let mut title = String::new();
        for event in events {
            match event {
                Event::End(TagEnd::Heading(_)) => break,
                Event::Text(text) | Event::Code(text) => title.push_str(&text),
                Event::SoftBreak | Event::HardBreak => title.push(' '),
                _ => {}
            }
        }
        Some(title)
    }

    /// Computes the fingerprint of the body.
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(&self.body)
    }

    /// Derives the implementation state.
    // rdd: 0010
    pub fn state(&self) -> State {
        match self.metadata.implemented {
            None => State::Planned,
            Some(stamp) if stamp == self.fingerprint() => State::Implemented,
            Some(_) => State::Changed,
        }
    }
}

/// Splits off the first line, without its line ending.
fn split_line(text: &str) -> (&str, &str) {
    match text.split_once('\n') {
        Some((line, rest)) => (line.strip_suffix('\r').unwrap_or(line), rest),
        None => (text, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "\
---
kind: decision
implemented: \"2cf24dba5fb0\"
depends:
  - id: \"0006\"
    hash: \"3f9a2c1b7d04\"
  - id: 0012
owner: someone
---

# Use the `axum` framework

Body text.
";

    #[test]
    fn parses_frontmatter_and_body() {
        let document = Document::parse(EXAMPLE).unwrap();
        assert_eq!(document.metadata.kind, Kind::Decision);
        assert_eq!(
            document.body,
            "\n# Use the `axum` framework\n\nBody text.\n"
        );
        let depends = &document.metadata.depends;
        assert_eq!(depends.len(), 2);
        assert_eq!(depends[0].id, Id::new(6));
        assert_eq!(depends[0].hash.unwrap().to_string(), "3f9a2c1b7d04");
        assert_eq!(depends[1].id, Id::new(12));
        assert_eq!(depends[1].hash, None);
    }

    #[test]
    fn keeps_unknown_fields() {
        let document = Document::parse(EXAMPLE).unwrap();
        assert_eq!(
            document.metadata.extra.get("owner"),
            Some(&serde_yaml_ng::Value::String("someone".into()))
        );
    }

    #[test]
    fn accepts_minimal_document() {
        let document = Document::parse("---\nkind: requirement\n---").unwrap();
        assert_eq!(document.metadata.kind, Kind::Requirement);
        assert!(document.metadata.depends.is_empty());
        assert_eq!(document.body, "");
        assert_eq!(document.title(), None);
    }

    #[test]
    fn accepts_windows_line_endings() {
        let document = Document::parse("---\r\nkind: decision\r\n---\r\n# Title\r\n").unwrap();
        assert_eq!(document.title().as_deref(), Some("Title"));
    }

    #[test]
    fn rejects_missing_frontmatter() {
        let error = Document::parse("# Title\n").unwrap_err();
        assert!(matches!(error, ParseError::MissingFrontmatter));
    }

    #[test]
    fn rejects_unterminated_frontmatter() {
        let error = Document::parse("---\nkind: decision\n").unwrap_err();
        assert!(matches!(error, ParseError::UnterminatedFrontmatter));
    }

    #[test]
    fn rejects_missing_or_unknown_kind() {
        for text in [
            "---\nslug: x\n---\n",
            "---\nkind: memo\n---\n",
            "---\n---\n",
        ] {
            let error = Document::parse(text).unwrap_err();
            assert!(matches!(error, ParseError::Frontmatter(_)), "{text:?}");
        }
    }

    #[test]
    fn title_is_first_level_one_heading() {
        let document = Document::parse(EXAMPLE).unwrap();
        assert_eq!(document.title().as_deref(), Some("Use the axum framework"));
    }

    #[test]
    fn title_ignores_headings_in_code_and_lower_levels() {
        let text = "---\nkind: decision\n---\n## Not this\n\n```\n# Nor this\n```\n\nReal\n====\n";
        let document = Document::parse(text).unwrap();
        assert_eq!(document.title().as_deref(), Some("Real"));
    }

    #[test]
    fn state_follows_implemented_stamp() {
        let text = |stamp: &str| format!("---\nkind: decision\n{stamp}---\nhello\n");
        let state = |stamp: &str| Document::parse(&text(stamp)).unwrap().state();
        assert_eq!(state(""), State::Planned);
        assert_eq!(state("implemented: \"2cf24dba5fb0\"\n"), State::Implemented);
        assert_eq!(state("implemented: \"000000000000\"\n"), State::Changed);
    }

    #[test]
    fn kind_and_state_names_round_trip() {
        for kind in [Kind::Requirement, Kind::Decision, Kind::Specification] {
            assert_eq!(kind.to_string().parse(), Ok(kind));
        }
        for state in [State::Planned, State::Implemented, State::Changed] {
            assert_eq!(state.to_string().parse(), Ok(state));
        }
        assert!("draft".parse::<Kind>().is_err());
        assert!("draft".parse::<State>().is_err());
    }
}
