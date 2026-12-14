---
kind: decision
implemented: "40d89c7c9312"
depends:
  - id: "0004"
    hash: "62980bad4f4d"
  - id: "0008"
    hash: "407bd4e6d5f5"
---

# Fingerprints with sha2

## Decision

The fingerprint (rdd-0004) is computed with the SHA-256 implementation of
the sha2 crate. It is stored in its own type, which keeps the first 6 bytes
of the digest and prints them as 12 lowercase hexadecimal characters.

## Rationale

sha2 is the standard pure-Rust implementation, with no system library to
link against (rdd-0008). A type of its own keeps a fingerprint from being
confused with an ID or another string, and keeps parsing and printing in one
place.

## Alternatives considered

Hashing with git would make fingerprints depend on git, which they are
defined not to. A faster non-cryptographic hash gains nothing, because
documents are small, and SHA-256 is easy to reproduce with standard tools.
