//! A package's source, as authors keep it in git (`.agents/package-source.md`), read and written whole
//! (`package`): its manifest
//! (`manifest`), its records (`records`), its Lands (`land`), their ground's grid files (`grid`) their placements (`placements`) and their cave networks (`caves`), and the files they're kept in (`files`), read only inside
//! the package's folder.

pub mod caves;
pub mod files;
pub mod grid;
pub mod land;
pub mod manifest;
pub mod package;
pub mod placements;
pub mod records;

pub use caves::{Cave, Caves, Span, Voxels};
pub use land::{Chunk, Ground, Land};
pub use manifest::{Dependency, Kind, Manifest, Version};
pub use package::Package;
pub use placements::{Placement, Placements};
pub use records::Records;

/// The version of the source format this crate reads and writes.
pub const FORMAT: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}: {1}")]
    Json(String, serde_json::Error),
    #[error("{0} isn't a name a package's files may have")]
    Name(String),
    #[error("{0} isn't a path inside the package")]
    Outside(String),
    #[error("{0} holds more than {1} bytes")]
    TooBig(String, u64),
    #[error("{0} holds more than {1} files")]
    TooMany(String, usize),
    #[error("{0}: {1}")]
    Invalid(String, String),
    #[error(
        "the package is in source format {0}, newer than this app's {FORMAT}: upgrade the app to open it"
    )]
    Newer(u32),
}

/// A JSON value as the source writes it: 2 spaces of indent, fields in their order, and a newline at
/// the end.
pub fn pretty(value: &serde_json::Value) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(value).expect("a JSON value writes");
    out.push(b'\n');
    out
}
