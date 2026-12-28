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
/// upgraded to this one before it's read. Bump it whenever what defines the format changes,
/// which `the_format_moves_with_what_defines_it` checks: the record schemas in `schema/`, the
/// records file's tables and the manifest's fields.
pub const FORMAT: Version = Version { major: 1, minor: 17 };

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

    /// The format `FORMAT_HASH` was taken in, and the hash of what defined it then.
    const FORMAT_HASH: (&str, &str) = (
        "1.17",
        "6e3640e58bbd59b4342200b93039d02d1f4ae0769355284ac44fcedc2bc5f5b7",
    );

    /// The schemas that aren't a package's: the messages client and server speak.
    const NOT_THE_FORMAT: [&str; 2] = ["messages.schema.json", "internal-api.schema.json"];

    /// A schema less what's only said about it, which doesn't change what a package may hold.
    fn shape_of(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                for said in ["description", "title", "$comment", "examples"] {
                    fields.remove(said);
                }
                fields.values_mut().for_each(shape_of);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(shape_of),
            _ => {}
        }
    }

    /// What defines the package format, as text: each record schema's shape, the records file's
    /// tables, and the fields of a manifest that has them all.
    fn what_defines_the_format() -> String {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".schema.json") && !NOT_THE_FORMAT.contains(&n.as_str()))
            .collect();
        names.sort();
        let mut text = String::new();
        for name in names {
            let mut schema: serde_json::Value =
                serde_json::from_slice(&std::fs::read(dir.join(&name)).unwrap()).unwrap();
            shape_of(&mut schema);
            text.push_str(&format!("{name}\n{schema}\n"));
        }
        for create in crate::release_db::SCHEMA
            .iter()
            .chain(&crate::release_db::DUNGEON_SCHEMA)
        {
            text.push_str(&format!("{create}\n"));
        }
        let mut manifest = crate::Manifest::new("x", "X");
        manifest.dependencies.push(crate::Dependency {
            slug: "y".into(),
            version: Some(manifest.version),
            hash: Some("a".repeat(64)),
        });
        manifest.holds = Some(crate::manifest::Holds {
            dungeons: vec!["d".into()],
            ..Default::default()
        });
        let mut fields = serde_json::to_value(&manifest).unwrap();
        fields["format"] = json!("");
        text.push_str(&fields.to_string());
        text
    }

    #[test]
    fn what_s_only_said_about_a_schema_leaves_its_shape() {
        let mut said = json!({"title": "A", "description": "a", "properties": {"x": {"type": "string", "description": "b", "examples": ["c"]}}, "items": [{"$comment": "d", "type": "integer"}]});
        shape_of(&mut said);
        assert_eq!(
            said,
            json!({"properties": {"x": {"type": "string"}}, "items": [{"type": "integer"}]})
        );
    }

    #[test]
    fn the_format_moves_with_what_defines_it() {
        use sha2::{Digest, Sha256};
        let hash: String = Sha256::digest(what_defines_the_format().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let format = super::FORMAT.to_string();
        if hash != FORMAT_HASH.1 && format == FORMAT_HASH.0 {
            panic!(
                "what defines the package format changed. Bump FORMAT: its minor if the change only adds, \
                 or its major if it renames, takes away or changes something, with a step in \
                 wanderdelve-formats and a fixture (.agents/workflows.md). Then set FORMAT_HASH to \
                 (\"{{new format}}\", \"{hash}\")."
            );
        }
        assert_eq!(
            (format.as_str(), hash.as_str()),
            FORMAT_HASH,
            "set FORMAT_HASH to (\"{format}\", \"{hash}\")"
        );
    }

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
