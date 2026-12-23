//! A release, raw: what a step works on.
//!
//! It's read with no knowledge of any format but the container's: a zip of files, one of them the
//! manifest's JSON, and one a SQLite records file, each of whose tables is read whole, row by row.
//! The zip and the records file come from anyone, so they're opened as a release's always are
//! (zipped.rs and release_db.rs in wanderdelve-source), and the records file has to hold nothing
//! but tables.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, MAIN_DB};
use serde_json::{Map, Value};
use wanderdelve_source::files::Folder;
use wanderdelve_source::manifest::{Holds, MANIFEST, Manifest, Version};
use wanderdelve_source::release::{self, Release};
use wanderdelve_source::{FORMAT, assets, release_db};

use crate::Error;

/// A release, raw.
#[derive(Debug, Clone, PartialEq)]
pub struct Raw {
    /// The format it's in.
    pub format: Version,
    /// `package.json`, less its format, which is `format`.
    pub manifest: Map<String, Value>,
    /// Each table of `records.sqlite`, by name.
    pub tables: BTreeMap<String, Table>,
    /// Every other file, by its path in the zip.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// A table of a records file.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// The statement that makes it.
    pub create: String,
    /// Its columns' names, in order.
    pub columns: Vec<String>,
    /// Its rows, each a cell a column, in the order of its key.
    pub rows: Vec<Vec<Cell>>,
}

/// A cell of a table.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

fn sql(e: rusqlite::Error) -> Error {
    Error::Invalid(release_db::NAME.to_string(), e.to_string())
}

/// A format as a manifest gives it: `major.minor`, or a whole number for a major alone.
fn format_in(value: Option<&Value>) -> Result<Version, Error> {
    let bad = || Error::Invalid(MANIFEST.to_string(), "has no format".to_string());
    match value.ok_or_else(bad)? {
        Value::Number(n) => n
            .as_u64()
            .and_then(|major| u32::try_from(major).ok())
            .map(|major| Version { major, minor: 0 })
            .ok_or_else(bad),
        Value::String(s) => s.parse().map_err(|why| Error::Invalid(MANIFEST.to_string(), why)),
        _ => Err(bad()),
    }
}

/// What a release says it is, read from its manifest alone, whatever its format.
#[derive(Debug, Clone, PartialEq)]
pub struct Peeked {
    pub slug: String,
    pub version: Version,
    pub format: Version,
}

/// What the release zip at `path` says it is: its slug, version and format.
pub fn peek(path: &Path) -> Result<Peeked, Error> {
    let zip = Folder::open(path)?;
    if !zip.is_release() {
        return Err(Error::Invalid(
            path.display().to_string(),
            "isn't a release zip".to_string(),
        ));
    }
    let bytes = zip
        .read(MANIFEST)?
        .ok_or_else(|| Error::Invalid(path.display().to_string(), "has no package.json".to_string()))?;
    let manifest: Value = serde_json::from_slice(&bytes)
        .map_err(|e| wanderdelve_source::Error::Json(MANIFEST.to_string(), e))?;
    let field = |name: &str| {
        manifest
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| Error::Invalid(MANIFEST.to_string(), format!("has no {name}")))
    };
    Ok(Peeked {
        slug: field("slug")?,
        version: field("version")?
            .parse()
            .map_err(|why| Error::Invalid(MANIFEST.to_string(), why))?,
        format: format_in(manifest.get("format"))?,
    })
}

impl Raw {
    /// The release zip at `path`, raw.
    pub fn read(path: &Path) -> Result<Raw, Error> {
        let shown = path.display().to_string();
        let zip = Folder::open(path)?;
        let Some(names) = zip.zip_files() else {
            return Err(Error::Invalid(shown, "isn't a release zip".to_string()));
        };
        let mut files = BTreeMap::new();
        for file in names {
            let bytes = zip.read(&file)?.expect("a file just listed is there");
            files.insert(file, bytes);
        }
        let manifest = files
            .remove(MANIFEST)
            .ok_or_else(|| Error::Invalid(shown.clone(), "has no package.json".to_string()))?;
        let mut manifest = match serde_json::from_slice(&manifest) {
            Ok(Value::Object(m)) => m,
            Ok(_) => return Err(Error::Invalid(MANIFEST.to_string(), "isn't a JSON object".into())),
            Err(e) => return Err(wanderdelve_source::Error::Json(MANIFEST.to_string(), e).into()),
        };
        let format = format_in(manifest.get("format"))?;
        manifest.remove("format");
        let records = files
            .remove(release_db::NAME)
            .ok_or_else(|| Error::Invalid(shown, "has no records.sqlite".to_string()))?;
        let (said, db) = release_db::open_untrusted(&records)?;
        if said.major != format.major {
            return Err(Error::Invalid(
                release_db::NAME.to_string(),
                format!("is in format {said}, and the package in {format}"),
            ));
        }
        Ok(Raw {
            format,
            manifest,
            tables: tables_of(&db)?,
            files,
        })
    }

    /// It written as a release in this app's format, which it has to be in this app's major for,
    /// at this app's minor or one before, which a minor only adds to: its manifest with what it
    /// holds, read afresh from what it has, and its records file written as this app writes one,
    /// so the same contents always make the same bytes.
    pub fn write(self) -> Result<Release, Error> {
        if self.format.major != FORMAT.major || self.format > FORMAT {
            return Err(Error::Invalid(
                self.manifest_name(),
                format!("is in format {}, not this app's {FORMAT}", self.format),
            ));
        }
        let contents = release_db::read(&self.records_file()?)?.contents();
        let mut manifest = self.manifest.clone();
        manifest.insert("format".to_string(), Value::String(FORMAT.to_string()));
        manifest.remove("holds");
        let mut manifest: Manifest = serde_json::from_value(Value::Object(manifest))
            .map_err(|e| wanderdelve_source::Error::Json(MANIFEST.to_string(), e))?;
        let asset_kinds: BTreeSet<String> = self
            .files
            .keys()
            .filter_map(|f| f.strip_prefix(&format!("{}/", assets::DIR)))
            .filter_map(|f| f.split_once('/').map(|(kind, _)| kind.to_string()))
            .collect();
        manifest.holds = Some(Holds {
            records: contents.records.kinds().map(str::to_string).collect(),
            lands: contents.lands.keys().cloned().collect(),
            dungeons: contents.dungeons.keys().cloned().collect(),
            assets: asset_kinds.into_iter().collect(),
        });
        Ok(release::assemble(
            manifest,
            &contents,
            self.files.into_iter().collect(),
        )?)
    }

    /// Its zip, as it is, in whatever format it's in: for tests, and for fixtures of an older
    /// format. Its records file is marked as the format, a major 0 with 0.
    pub fn zip_as_is(&self) -> Result<Vec<u8>, Error> {
        let mut manifest = self.manifest.clone();
        manifest.insert("format".to_string(), Value::String(self.format.to_string()));
        let mut files: Vec<(String, Vec<u8>)> = vec![
            (
                MANIFEST.to_string(),
                wanderdelve_source::pretty(&Value::Object(manifest)),
            ),
            (release_db::NAME.to_string(), self.records_file_as(self.format)?),
        ];
        files.extend(self.files.clone());
        files.sort_by(|a, b| a.0.cmp(&b.0));
        release::zip_of(&files).map_err(|e| Error::Invalid(self.manifest_name(), e.to_string()))
    }

    /// Its package's slug, to name it by, or `package.json` if it hasn't one.
    fn manifest_name(&self) -> String {
        self.manifest
            .get("slug")
            .and_then(Value::as_str)
            .unwrap_or(MANIFEST)
            .to_string()
    }

    /// Its tables, as a records file in this app's format, to be read as one.
    fn records_file(&self) -> Result<Vec<u8>, Error> {
        self.records_file_as(FORMAT)
    }

    /// Its tables, as a records file marked as in format `format`.
    fn records_file_as(&self, format: Version) -> Result<Vec<u8>, Error> {
        let mut db = Connection::open_in_memory().map_err(sql)?;
        db.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
            .map_err(sql)?;
        db.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_ATTACHED, 0)
            .map_err(sql)?;
        db.pragma_update(None, "application_id", release_db::APPLICATION_ID)
            .map_err(sql)?;
        let marked = match format.major {
            0 => 0,
            _ => release_db::user_version(format),
        };
        db.pragma_update(None, "user_version", marked).map_err(sql)?;
        let tx = db.transaction().map_err(sql)?;
        for (name, table) in &self.tables {
            tx.execute(&table.create, []).map_err(sql)?;
            let marks = vec!["?"; table.columns.len()].join(", ");
            let mut insert = tx
                .prepare(&format!("INSERT INTO \"{name}\" VALUES ({marks})"))
                .map_err(sql)?;
            for row in &table.rows {
                insert
                    .execute(rusqlite::params_from_iter(row.iter().map(Cell::value)))
                    .map_err(sql)?;
            }
        }
        tx.commit().map_err(sql)?;
        Ok(db.serialize(MAIN_DB).map_err(sql)?.to_vec())
    }
}

impl Cell {
    fn value(&self) -> rusqlite::types::Value {
        use rusqlite::types::Value as V;
        match self {
            Cell::Null => V::Null,
            Cell::Integer(i) => V::Integer(*i),
            Cell::Real(r) => V::Real(*r),
            Cell::Text(t) => V::Text(t.clone()),
            Cell::Blob(b) => V::Blob(b.clone()),
        }
    }
}

/// Every table of records file `db`, which has to hold nothing else.
fn tables_of(db: &Connection) -> Result<BTreeMap<String, Table>, Error> {
    let bad = |why: String| Error::Invalid(release_db::NAME.to_string(), why);
    let mut schema = db
        .prepare("SELECT type, name, sql FROM sqlite_schema ORDER BY name")
        .map_err(sql)?;
    let entries: Vec<(String, String, Option<String>)> = schema
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(sql)?
        .collect::<Result<_, _>>()
        .map_err(sql)?;
    let mut tables = BTreeMap::new();
    for (kind, name, create) in entries {
        if kind != "table" {
            return Err(bad(format!(
                "holds a {kind}, {name}, and a release holds only tables"
            )));
        }
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err(bad(format!("holds a table named {name:?}")));
        }
        let create = create.ok_or_else(|| bad(format!("table {name} has no statement")))?;
        let mut info = db
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{name}') ORDER BY cid"
            ))
            .map_err(sql)?;
        let columns: Vec<String> = info
            .query_map([], |r| r.get(0))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let mut select = db.prepare(&format!("SELECT * FROM \"{name}\"")).map_err(sql)?;
        let rows: Vec<Vec<Cell>> = select
            .query_map([], |r| {
                (0..columns.len())
                    .map(|i| {
                        Ok(match r.get_ref(i)? {
                            ValueRef::Null => Cell::Null,
                            ValueRef::Integer(n) => Cell::Integer(n),
                            ValueRef::Real(n) => Cell::Real(n),
                            ValueRef::Text(t) => Cell::Text(String::from_utf8_lossy(t).into_owned()),
                            ValueRef::Blob(b) => Cell::Blob(b.to_vec()),
                        })
                    })
                    .collect()
            })
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        tables.insert(
            name,
            Table {
                create,
                columns,
                rows,
            },
        );
    }
    Ok(tables)
}
