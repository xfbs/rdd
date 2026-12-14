---
kind: decision
implemented: "f6b54b699f76"
depends:
  - id: "0004"
    hash: "4513b17a0680"
  - id: "0008"
    hash: "b9a13a4dc976"
---

# Fingerprints with sha2

## Decision

The fingerprint (rdd-0004) is computed with the SHA-256 implementation of
the sha2 crate. It is stored in its own type, which keeps the first 6 bytes
of the digest and prints them as 12 lowercase hexadecimal characters.

## Rationale

- sha2 is the standard pure-Rust implementation, with no system library to
  link against (rdd-0008).
- A type of its own makes it impossible to confuse a fingerprint with an
  ID or with other strings, and keeps parsing and printing in one place.

## Alternatives considered

- **Hashing with git**: would make fingerprints depend on git, which the
  fingerprint is defined not to.
- **A faster non-cryptographic hash**: documents are small, so speed does
  not matter, and SHA-256 is easy to reproduce with standard tools.
