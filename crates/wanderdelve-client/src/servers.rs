//! The servers you've saved to join, kept in `servers.toml`, and the invites hosts hand out.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A server you've saved: what you call it, and where it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Saved {
    pub name: String,
    /// As `host:port`.
    pub address: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default, rename = "server")]
    servers: Vec<Saved>,
}

/// The servers saved in the file at `path`, none if there's no file or it doesn't read.
pub fn load(path: &Path) -> Vec<Saved> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    match toml::from_str::<File>(&text) {
        Ok(file) => file.servers,
        Err(e) => {
            tracing::warn!("couldn't read the saved servers in {}: {e}", path.display());
            Vec::new()
        }
    }
}

/// Saves `servers` to the file at `path`.
pub fn save(path: &Path, servers: &[Saved]) -> io::Result<()> {
    let file = File {
        servers: servers.to_vec(),
    };
    std::fs::write(path, toml::to_string_pretty(&file).map_err(io::Error::other)?)
}

/// An invite a host handed out, as `wanderdelve://<address>/invite/<code>?fingerprint=<hex>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Invite {
    pub address: String,
    /// The code, which is your password once you join with it.
    pub code: String,
    /// The fingerprint of the server's certificate.
    pub fingerprint: String,
}

impl Invite {
    /// The invite in `text`, if it is one.
    pub fn parse(text: &str) -> Option<Invite> {
        let rest = text.trim().strip_prefix("wanderdelve://")?;
        let (address, rest) = rest.split_once("/invite/")?;
        let (code, query) = rest.split_once('?')?;
        let fingerprint = query.strip_prefix("fingerprint=")?;
        let hex = fingerprint.len() == 64 && fingerprint.bytes().all(|b| b.is_ascii_hexdigit());
        (!address.is_empty() && !code.is_empty() && hex).then(|| Invite {
            address: address.into(),
            code: code.into(),
            fingerprint: fingerprint.to_ascii_lowercase(),
        })
    }
}
