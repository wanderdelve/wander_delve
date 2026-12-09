//! Encrypted connections: a server's certificate is its own, made on first start, so the app
//! knows it by its fingerprint rather than by any authority.

use sha2::{Digest, Sha256};

/// A certificate's fingerprint: the SHA-256 of its DER bytes, in lowercase hex.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|b| format!("{b:02x}")).collect()
}

/// A fingerprint for people to compare, its first 16 letters in groups of four, as
/// `3f2a 9c01 77be 0d4e`.
pub fn short(fingerprint: &str) -> String {
    let head: Vec<char> = fingerprint.chars().take(16).collect();
    head.chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_the_hex_of_its_sha256() {
        let print = fingerprint(b"abc");
        assert_eq!(
            print,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(short(&print), "ba78 16bf 8f01 cfea");
    }
}
