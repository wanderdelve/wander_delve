//! The game's messages, and the characters Rails exports, as types written from `schema/` by
//! wanderdelve-codegen; and a server's status, logging in, making characters and certificates,
//! written by hand.

pub mod create;
pub mod lan;
pub mod login;
pub mod messages;
pub mod rails;
pub mod status;
pub mod things;
pub mod tls;

/// The version of the messages client and server speak. A client and server on different
/// versions can't play together: the server refuses the client, saying which it runs. Bump it
/// whenever `messages` changes, which `the_protocol_version_moves_with_the_messages` checks.
pub const PROTOCOL_VERSION: u32 = 44;

/// The port a server listens on unless told otherwise, and the one an address typed without a
/// port goes to.
pub const DEFAULT_PORT: u16 = 8090;

/// `addr` as `host:port`, with the default port when it names none, as in `play.example.com` or
/// `::1`.
pub fn with_port(addr: &str) -> String {
    let addr = addr.trim();
    if addr.parse::<std::net::SocketAddr>().is_ok() {
        addr.to_string()
    } else if addr.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{addr}]:{DEFAULT_PORT}")
    } else if addr.starts_with('[') {
        if addr.ends_with(']') {
            format!("{addr}:{DEFAULT_PORT}")
        } else {
            addr.to_string()
        }
    } else {
        match addr.rsplit_once(':') {
            Some((_, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
                addr.to_string()
            }
            _ => format!("{addr}:{DEFAULT_PORT}"),
        }
    }
}

#[cfg(test)]
mod port_tests {
    use super::with_port;

    #[test]
    fn an_address_without_a_port_gets_the_default_one() {
        assert_eq!(with_port("play.example.com"), "play.example.com:8090");
        assert_eq!(with_port(" 10.0.0.2 "), "10.0.0.2:8090");
        assert_eq!(with_port("::1"), "[::1]:8090");
        assert_eq!(with_port("[::1]"), "[::1]:8090");
    }

    #[test]
    fn an_address_with_a_port_keeps_it() {
        assert_eq!(with_port("play.example.com:9000"), "play.example.com:9000");
        assert_eq!(with_port("10.0.0.2:1"), "10.0.0.2:1");
        assert_eq!(with_port("[::1]:9000"), "[::1]:9000");
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    /// The messages' hash at PROTOCOL_VERSION, their comments left out.
    const MESSAGES_HASH: &str = "d4895f3ad1754c3a514588bd6e7041a0b43416051ddb649cddf961bec80fb1f4";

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
            "the messages changed: bump PROTOCOL_VERSION, set MESSAGES_HASH to {hash}, and set FORMAT_PROTOCOL in wanderdelve-formats/tests/protocol.rs to the new version"
        );
    }
}
