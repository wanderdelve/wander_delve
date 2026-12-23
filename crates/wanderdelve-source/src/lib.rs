//! A package's source, as authors keep it in git (`.agents/package-source.md`), read and written whole
//! (`package`): its manifest
//! (`manifest`), its records (`records`), its assets (`assets`), its dungeons (`dungeon`), its Lands (`land`), their ground's grid files (`grid`) their placements (`placements`) and their cave networks (`caves`), sets of packages played together (`set`), and the files they're kept in (`files`), read only inside
//! the package's folder.

pub mod assets;
pub mod caves;
pub mod dungeon;
pub mod edit;
pub mod files;
pub mod grid;
pub mod icons;
pub mod land;
pub mod manifest;
pub mod names;
pub mod package;
pub mod placements;
pub mod records;
pub mod release;
pub mod release_db;
pub mod set;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod written;
pub mod zipped;

pub use caves::{Cave, Caves, Span, Voxels};
pub use dungeon::Dungeon;
pub use land::{Chunk, Ground, Land};
pub use manifest::{Dependency, Manifest, Version};
pub use package::Package;
pub use placements::{Placement, Placements};
pub use records::Records;
pub use set::{Member, PackageSet};

/// The version of the source format this crate reads and writes, `major.minor`. A new minor
/// version only adds to the format, so this app reads every older minor of its major as it is. A
/// new major version renames, takes away or changes something, and a package in an older major is
/// upgraded to this one before it's read.
pub const FORMAT: Version = Version { major: 1, minor: 0 };

/// Refused where this app can't read a package in format `format`: one newer than this app's, or
/// one of an older major, which has to be upgraded first.
pub fn check_format(format: Version) -> Result<(), Error> {
    if format > FORMAT {
        Err(Error::Newer(format))
    } else if format.major < FORMAT.major {
        Err(Error::Older(format))
    } else {
        Ok(())
    }
}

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
    Newer(Version),
    #[error(
        "the package is in source format {0}, older than this app's {FORMAT}: upgrade the package to open it"
    )]
    Older(Version),
}

/// A JSON value as the source writes it: 2 spaces of indent, fields in their order, an array of plain
/// values (numbers, strings, true, false, null) on one line, and a newline at the end.
pub fn pretty(value: &serde_json::Value) -> Vec<u8> {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out.push('\n');
    out.into_bytes()
}

fn write_value(value: &serde_json::Value, indent: usize, out: &mut String) {
    use serde_json::Value;
    let plain = |v: &Value| !matches!(v, Value::Array(_) | Value::Object(_));
    let scalar = |v: &Value| serde_json::to_string(v).expect("a JSON value writes");
    match value {
        Value::Array(items) if items.iter().all(plain) => {
            out.push('[');
            out.push_str(&items.iter().map(scalar).collect::<Vec<_>>().join(", "));
            out.push(']');
        }
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                write_value(item, indent + 2, out);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        Value::Object(fields) if fields.is_empty() => out.push_str("{}"),
        Value::Object(fields) => {
            out.push_str("{\n");
            for (i, (key, v)) in fields.iter().enumerate() {
                out.push_str(&" ".repeat(indent + 2));
                out.push_str(&scalar(&Value::String(key.clone())));
                out.push_str(": ");
                write_value(v, indent + 2, out);
                out.push_str(if i + 1 < fields.len() { ",\n" } else { "\n" });
            }
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
        v => out.push_str(&scalar(v)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn this_app_reads_its_own_major_up_to_its_own_minor() {
        use super::{Error, FORMAT, Version, check_format};
        let v = |major, minor| Version { major, minor };
        assert!(check_format(FORMAT).is_ok());
        assert!(check_format(v(FORMAT.major, 0)).is_ok());
        let newer = v(FORMAT.major, FORMAT.minor + 1);
        assert!(matches!(check_format(newer), Err(Error::Newer(n)) if n == newer));
        let next = v(FORMAT.major + 1, 0);
        assert!(matches!(check_format(next), Err(Error::Newer(_))));
        let older = v(FORMAT.major - 1, 7);
        assert!(matches!(check_format(older), Err(Error::Older(o)) if o == older));
        assert!(Error::Older(older).to_string().contains("upgrade the package"));
    }

    #[test]
    fn pretty_keeps_plain_arrays_on_a_line() {
        let v = json!({"id": "r1", "points": [[1, 2.5], [3, 4]], "tags": ["a", "b\"c"], "none": [], "deep": {"x": {}, "y": [{"z": null}]}});
        let text = String::from_utf8(super::pretty(&v)).unwrap();
        assert_eq!(
            text,
            "{\n  \"id\": \"r1\",\n  \"points\": [\n    [1, 2.5],\n    [3, 4]\n  ],\n  \"tags\": [\"a\", \"b\\\"c\"],\n  \"none\": [],\n  \"deep\": {\n    \"x\": {},\n    \"y\": [\n      {\n        \"z\": null\n      }\n    ]\n  }\n}\n"
        );
        assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap(), v);
    }
}
