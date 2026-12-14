//! Document identifiers.
// rdd: 0016

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, str::FromStr};

/// Identifier of a document.
///
/// An identifier is a decimal number. It is written zero-padded to at least
/// four digits, and it is accepted with or without leading zeros.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u64);

impl Id {
    /// Creates an identifier from its numeric value.
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the numeric value of the identifier.
    pub fn value(self) -> u64 {
        self.0
    }
}

// rdd: 0003
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}", self.0)
    }
}

/// Error returned when a string is not a valid identifier.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid document ID `{0}`: expected a decimal number such as `0012`")]
pub struct ParseIdError(String);

impl FromStr for Id {
    type Err = ParseIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ParseIdError(s.to_owned()));
        }
        s.parse().map(Self).map_err(|_| ParseIdError(s.to_owned()))
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(IdVisitor)
    }
}

/// Accepts identifiers written as strings or as bare numbers.
struct IdVisitor;

impl de::Visitor<'_> for IdVisitor {
    type Value = Id;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a document ID such as \"0012\"")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Id, E> {
        v.parse().map_err(E::custom)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Id, E> {
        Ok(Id(v))
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Id, E> {
        u64::try_from(v)
            .map(Id)
            .map_err(|_| E::custom(ParseIdError(v.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn displays_zero_padded() {
        assert_eq!(Id::new(7).to_string(), "0007");
        assert_eq!(Id::new(482913).to_string(), "482913");
    }

    #[test]
    fn parses_with_and_without_leading_zeros() {
        assert_eq!("0007".parse(), Ok(Id::new(7)));
        assert_eq!("7".parse(), Ok(Id::new(7)));
    }

    #[test]
    fn rejects_non_numbers() {
        for input in ["", "abc", "12a", "-1", "+1", " 1", "1.0"] {
            assert!(input.parse::<Id>().is_err(), "{input:?}");
        }
    }

    #[test]
    fn deserializes_quoted_and_bare() {
        assert_eq!(serde_yaml_ng::from_str::<Id>("\"0008\"").unwrap(), Id(8));
        assert_eq!(serde_yaml_ng::from_str::<Id>("0008").unwrap(), Id(8));
        assert_eq!(serde_yaml_ng::from_str::<Id>("12").unwrap(), Id(12));
        assert!(serde_yaml_ng::from_str::<Id>("-3").is_err());
    }

    #[test]
    fn serializes_as_padded_string() {
        assert_eq!(serde_yaml_ng::to_string(&Id(8)).unwrap(), "'0008'\n");
    }

    proptest! {
        #[test]
        fn display_round_trips(value: u64) {
            let id = Id::new(value);
            prop_assert_eq!(id.to_string().parse(), Ok(id));
        }
    }
}
