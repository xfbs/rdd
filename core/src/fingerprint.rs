//! Content fingerprints of documents.
// rdd: 0016, 0017

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use sha2::{Digest, Sha256};
use std::{fmt, str::FromStr};

/// Number of bytes kept from the digest, which is 12 hexadecimal characters.
const LENGTH: usize = 6;

/// Fingerprint of the body of a document.
///
/// The fingerprint is a truncated SHA-256 digest of the normalised body. It
/// is written as 12 lowercase hexadecimal characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fingerprint([u8; LENGTH]);

impl Fingerprint {
    /// Computes the fingerprint of a document body.
    ///
    /// Line endings are converted to LF and surrounding whitespace is
    /// trimmed first, so that neither affects the result.
    pub fn of(body: &str) -> Self {
        let normalised = body.replace("\r\n", "\n");
        let digest = Sha256::digest(normalised.trim().as_bytes());
        let mut bytes = [0; LENGTH];
        bytes.copy_from_slice(&digest[..LENGTH]);
        Self(bytes)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

/// Error returned when a string is not a valid fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid hash `{0}`: expected 12 hexadecimal characters")]
pub struct ParseFingerprintError(String);

impl FromStr for Fingerprint {
    type Err = ParseFingerprintError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let error = || ParseFingerprintError(s.to_owned());
        if s.len() != LENGTH * 2 || !s.is_ascii() {
            return Err(error());
        }
        let mut bytes = [0; LENGTH];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let pair = &s[index * 2..index * 2 + 2];
            if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(error());
            }
            *byte = u8::from_str_radix(pair, 16).map_err(|_| error())?;
        }
        Ok(Self(bytes))
    }
}

impl Serialize for Fingerprint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Fingerprint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(FingerprintVisitor)
    }
}

/// Accepts fingerprints written as strings, and bare ones where recoverable.
///
/// A fingerprint that consists of digits only is read as an integer by YAML
/// when it is not quoted. The integer is padded back to full length. A value
/// that YAML reads as a float cannot be recovered and is rejected.
struct FingerprintVisitor;

impl de::Visitor<'_> for FingerprintVisitor {
    type Value = Fingerprint;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a quoted hash of 12 hexadecimal characters")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Fingerprint, E> {
        v.parse().map_err(E::custom)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Fingerprint, E> {
        format!("{v:012}").parse().map_err(E::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn matches_reference_digest() {
        // printf 'hello' | sha256sum
        assert_eq!(Fingerprint::of("hello").to_string(), "2cf24dba5fb0");
    }

    #[test]
    fn ignores_line_endings_and_surrounding_whitespace() {
        let reference = Fingerprint::of("# Title\n\nText");
        assert_eq!(Fingerprint::of("\n# Title\r\n\r\nText\r\n\n"), reference);
        assert_ne!(Fingerprint::of("# Title\n\nText."), reference);
    }

    #[test]
    fn parses_hexadecimal() {
        let fingerprint: Fingerprint = "0C553a36d518".parse().unwrap();
        assert_eq!(fingerprint.to_string(), "0c553a36d518");
    }

    #[test]
    fn rejects_malformed() {
        for input in [
            "",
            "0c553a36d51",
            "0c553a36d5180",
            "0c553a36d51g",
            "+c553a36d518",
        ] {
            assert!(input.parse::<Fingerprint>().is_err(), "{input:?}");
        }
    }

    #[test]
    fn deserializes_quoted_and_bare() {
        let parse = serde_yaml_ng::from_str::<Fingerprint>;
        assert_eq!(
            parse("\"0c553a36d518\"").unwrap().to_string(),
            "0c553a36d518"
        );
        assert_eq!(parse("0c553a36d518").unwrap().to_string(), "0c553a36d518");
        assert_eq!(parse("123456789012").unwrap().to_string(), "123456789012");
        assert_eq!(
            parse("\"001234567890\"").unwrap().to_string(),
            "001234567890"
        );
    }

    #[test]
    fn rejects_bare_value_read_as_float() {
        assert!(serde_yaml_ng::from_str::<Fingerprint>("1234567890e1").is_err());
    }

    proptest! {
        #[test]
        fn display_round_trips(bytes: [u8; LENGTH]) {
            let fingerprint = Fingerprint(bytes);
            prop_assert_eq!(fingerprint.to_string().parse(), Ok(fingerprint));
        }

        #[test]
        fn is_stable_under_normalisation(body in "[ -~\n]{0,200}", padding in "[ \t\n]{0,5}") {
            let windows = body.replace('\n', "\r\n");
            prop_assert_eq!(Fingerprint::of(&body), Fingerprint::of(&windows));
            let padded = format!("{padding}{body}{padding}");
            prop_assert_eq!(Fingerprint::of(&body), Fingerprint::of(&padded));
        }
    }
}
