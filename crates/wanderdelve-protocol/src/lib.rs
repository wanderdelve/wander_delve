//! The game's messages, and the characters Rails exports, as types written from `schema/` by
//! wanderdelve-codegen; and a server's status, logging in, making characters and certificates,
//! written by hand.

pub mod create;
pub mod lan;
pub mod login;
pub mod messages;
pub mod rails;
pub mod status;
pub mod tls;

/// The version of the messages client and server speak. A client and server on different
/// versions can't play together: the server refuses the client, saying which it runs. Bump it
/// whenever `messages` changes, which `the_protocol_version_moves_with_the_messages` checks.
pub const PROTOCOL_VERSION: u32 = 3;

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    /// The messages' hash at PROTOCOL_VERSION, their comments left out.
    const MESSAGES_HASH: &str = "4ad91e54308a72d6c715617a63f9880c3969c1538bf464edb8f7470e0591e696";

    #[test]
    fn the_protocol_version_moves_with_the_messages() {
        let code: String = include_str!("messages.rs")
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let hash: String = Sha256::digest(code.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hash, MESSAGES_HASH,
            "the messages changed: bump PROTOCOL_VERSION, and set MESSAGES_HASH to {hash}"
        );
    }
}
