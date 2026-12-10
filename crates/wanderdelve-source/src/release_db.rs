//! A release's `records.sqlite`: its records, each Land's settings and records, and every asset's
//! metadata, in one file, so reading them reads one indexed file instead of one small file each.
//!
//! A release comes from anyone, so its file is opened as SQLite advises for untrusted databases: in
//! memory and read-only, in defensive mode with `trusted_schema` off, cell sizes checked, string
//! lengths capped, and an integrity check before any query. Its schema has to be exactly ours, with
//! nothing else in it (no triggers or views), and only our known queries ever run on it.
//!
//! The same contents always write the same bytes: rows go in in order, then the file's vacuumed.
//!
//! Each record and asset keeps its stamp (`$written`, see `written`) in a `written` column beside
//! it, empty where it has none.

use std::collections::BTreeMap;

use rusqlite::config::DbConfig;
use rusqlite::limits::Limit;
use rusqlite::{Connection, MAIN_DB};
use serde_json::{Map, Value};

use crate::records::Records;
use crate::{Error, FORMAT};

/// Its name in a release zip.
pub const NAME: &str = "records.sqlite";

/// What marks a SQLite file as a release's records ("WDRC").
const APPLICATION_ID: i32 = 0x5744_5243;

/// The longest a record's JSON may be.
const MAX_RECORD: i32 = 16 << 20;

const SCHEMA: [&str; 4] = [
    "CREATE TABLE records (kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (kind, id)) WITHOUT ROWID",
    "CREATE TABLE lands (land TEXT NOT NULL PRIMARY KEY, settings TEXT NOT NULL) WITHOUT ROWID",
    "CREATE TABLE land_records (land TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (land, kind, id)) WITHOUT ROWID",
    "CREATE TABLE assets (kind TEXT NOT NULL, id TEXT NOT NULL, meta TEXT NOT NULL, written TEXT, PRIMARY KEY (kind, id)) WITHOUT ROWID",
];

/// What a release's records file holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    pub records: Records,
    /// Each Land's settings and records, by its key.
    pub lands: BTreeMap<String, (Map<String, Value>, Records)>,
    /// Each asset's metadata, its `file` among it, by kind and id.
    pub assets: BTreeMap<(String, String), Map<String, Value>>,
    /// Each asset's metadata's stamp, where it has one, by kind and id.
    pub asset_written: BTreeMap<(String, String), Map<String, Value>>,
}

fn sql(e: rusqlite::Error) -> Error {
    Error::Invalid(NAME.to_string(), e.to_string())
}

/// The file `contents` makes.
pub fn write(contents: &Contents) -> Result<Vec<u8>, Error> {
    let mut db = Connection::open_in_memory().map_err(sql)?;
    db.execute_batch("PRAGMA page_size = 4096").map_err(sql)?;
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .map_err(sql)?;
    db.pragma_update(None, "user_version", FORMAT).map_err(sql)?;
    let text = |m: &Map<String, Value>| Value::Object(m.clone()).to_string();
    let stamp = |m: Option<&Map<String, Value>>| m.map(text);
    {
        let tx = db.transaction().map_err(sql)?;
        for create in SCHEMA {
            tx.execute(create, []).map_err(sql)?;
        }
        for kind in contents.records.kinds() {
            for (id, r) in contents.records.of(kind) {
                let written = stamp(contents.records.written(kind, id));
                tx.execute(
                    "INSERT INTO records VALUES (?1, ?2, ?3, ?4)",
                    (kind, id, text(r), written),
                )
                .map_err(sql)?;
            }
        }
        for (land, (settings, records)) in &contents.lands {
            tx.execute("INSERT INTO lands VALUES (?1, ?2)", (land, text(settings)))
                .map_err(sql)?;
            for kind in records.kinds() {
                for (id, r) in records.of(kind) {
                    tx.execute(
                        "INSERT INTO land_records VALUES (?1, ?2, ?3, ?4, ?5)",
                        (land, kind, id, text(r), stamp(records.written(kind, id))),
                    )
                    .map_err(sql)?;
                }
            }
        }
        for ((kind, id), meta) in &contents.assets {
            let written = stamp(contents.asset_written.get(&(kind.clone(), id.clone())));
            tx.execute(
                "INSERT INTO assets VALUES (?1, ?2, ?3, ?4)",
                (kind, id, text(meta), written),
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
    }
    db.execute_batch("VACUUM").map_err(sql)?;
    let data = db.serialize(MAIN_DB).map_err(sql)?;
    Ok(data.to_vec())
}

/// The contents of a release's records file, checked as the module says.
pub fn read(bytes: &[u8]) -> Result<Contents, Error> {
    let bad = |why: &str| Error::Invalid(NAME.to_string(), why.to_string());
    let mut db = Connection::open_in_memory().map_err(sql)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .map_err(sql)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)
        .map_err(sql)?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, MAX_RECORD)
        .map_err(sql)?;
    db.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0).map_err(sql)?;
    db.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), true)
        .map_err(sql)?;
    db.execute_batch("PRAGMA cell_size_check = ON; PRAGMA mmap_size = 0")
        .map_err(sql)?;
    let id: i32 = db
        .pragma_query_value(None, "application_id", |r| r.get(0))
        .map_err(sql)?;
    if id != APPLICATION_ID {
        return Err(bad("isn't a release's records file"));
    }
    let format: u32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(sql)?;
    if format > FORMAT {
        return Err(Error::Newer(format));
    }
    let mut check = db.prepare("PRAGMA integrity_check").map_err(sql)?;
    let said: Vec<String> = check
        .query_map([], |r| r.get(0))
        .map_err(sql)?
        .collect::<Result<_, _>>()
        .map_err(sql)?;
    drop(check);
    if said != ["ok"] {
        return Err(Error::Invalid(
            NAME.to_string(),
            format!("is damaged: {}", said.join("; ")),
        ));
    }
    let mut schema = db
        .prepare("SELECT sql FROM sqlite_schema ORDER BY name")
        .map_err(sql)?;
    let have: Vec<Option<String>> = schema
        .query_map([], |r| r.get(0))
        .map_err(sql)?
        .collect::<Result<_, _>>()
        .map_err(sql)?;
    drop(schema);
    let mut want: Vec<&str> = SCHEMA.to_vec();
    want.sort_by_key(|s| s.split(' ').nth(2).unwrap_or(""));
    if have.iter().map(Option::as_deref).collect::<Vec<_>>()
        != want.iter().map(|s| Some(*s)).collect::<Vec<_>>()
    {
        return Err(bad("holds tables other than a release's"));
    }
    let object = |at: String, json: String| -> Result<Map<String, Value>, Error> {
        match serde_json::from_str(&json) {
            Ok(Value::Object(m)) => Ok(m),
            Ok(_) => Err(Error::Invalid(at, "isn't a JSON object".into())),
            Err(e) => Err(Error::Json(at, e)),
        }
    };
    let rows = |query: &str, columns: usize| -> Result<Vec<Vec<String>>, Error> {
        let mut st = db.prepare(query).map_err(sql)?;
        let out: Vec<Vec<String>> = st
            .query_map([], |r| {
                (0..columns).map(|i| r.get(i)).collect::<Result<Vec<String>, _>>()
            })
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        Ok(out)
    };
    let mut out = Contents::default();
    // A stamp, from its cell: none where it's empty.
    let stamp = |at: String, cell: String| -> Result<Option<Map<String, Value>>, Error> {
        if cell.is_empty() {
            return Ok(None);
        }
        object(format!("{at}'s {}", crate::written::FIELD), cell).map(Some)
    };
    for row in rows(
        "SELECT kind, id, record, COALESCE(written, '') FROM records ORDER BY kind, id",
        4,
    )? {
        let [kind, id, json, written] = <[String; 4]>::try_from(row).map_err(|_| bad("a row is short"))?;
        let record = object(format!("{kind}/{id}"), json)?;
        out.records.insert(&kind, &id, record)?;
        if let Some(written) = stamp(format!("{kind}/{id}"), written)? {
            out.records.set_written(&kind, &id, written);
        }
    }
    for row in rows("SELECT land, settings FROM lands ORDER BY land", 2)? {
        let [land, json] = <[String; 2]>::try_from(row).map_err(|_| bad("a row is short"))?;
        if !crate::records::is_word(&land) {
            return Err(Error::Name(land));
        }
        let settings = object(format!("lands/{land}"), json)?;
        out.lands.insert(land, (settings, Records::default()));
    }
    for row in rows(
        "SELECT land, kind, id, record, COALESCE(written, '') FROM land_records ORDER BY land, kind, id",
        5,
    )? {
        let [land, kind, id, json, written] =
            <[String; 5]>::try_from(row).map_err(|_| bad("a row is short"))?;
        let record = object(format!("lands/{land}/{kind}/{id}"), json)?;
        let written = stamp(format!("lands/{land}/{kind}/{id}"), written)?;
        let Some((_, records)) = out.lands.get_mut(&land) else {
            return Err(Error::Invalid(land, "has records but isn't a Land".into()));
        };
        records.insert(&kind, &id, record)?;
        if let Some(written) = written {
            records.set_written(&kind, &id, written);
        }
    }
    for row in rows(
        "SELECT kind, id, meta, COALESCE(written, '') FROM assets ORDER BY kind, id",
        4,
    )? {
        let [kind, id, json, written] = <[String; 4]>::try_from(row).map_err(|_| bad("a row is short"))?;
        if !crate::records::is_word(&kind) || !crate::records::is_id(&id) {
            return Err(Error::Name(format!("{kind}/{id}")));
        }
        let meta = object(format!("assets/{kind}/{id}"), json)?;
        if !meta
            .get("file")
            .and_then(Value::as_str)
            .is_some_and(crate::files::is_name)
        {
            return Err(Error::Invalid(
                format!("assets/{kind}/{id}"),
                "names no file".into(),
            ));
        }
        if let Some(written) = stamp(format!("assets/{kind}/{id}"), written)? {
            out.asset_written.insert((kind.clone(), id.clone()), written);
        }
        out.assets.insert((kind, id), meta);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use rusqlite::{Connection, MAIN_DB};
    use serde_json::{Map, Value, json};

    use super::{Contents, read, write};
    use crate::Error;

    fn map(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => unreachable!(),
        }
    }

    fn contents() -> Contents {
        let mut c = Contents::default();
        c.records
            .insert("items", "mine/ring", map(json!({"name": "Ring", "a": 1})))
            .unwrap();
        c.records
            .insert("world", "settings", map(json!({"name": "Small"})))
            .unwrap();
        let mut land = crate::records::Records::default();
        land.insert("quests", "q1", map(json!({"id": "q1"}))).unwrap();
        c.lands
            .insert("main".into(), (map(json!({"name": "Main"})), land));
        c.lands.insert("isle".into(), (Map::new(), Default::default()));
        c.assets
            .insert(("scores".into(), "vale/a".into()), map(json!({"file": "a.mid"})));
        let stamp = |build: &str| map(json!({"build": build, "at": "2026-12-10T07:30:00Z"}));
        c.records
            .set_written("items", "mine/ring", stamp("0.1.0+aaaaaaa"));
        c.lands
            .get_mut("main")
            .unwrap()
            .1
            .set_written("quests", "q1", stamp("0.1.0+bbbbbbb"));
        c.asset_written
            .insert(("scores".into(), "vale/a".into()), stamp("0.1.0+ccccccc"));
        c
    }

    /// `bytes` with `sql` run on them.
    fn altered(bytes: &[u8], sql: &str) -> Vec<u8> {
        let mut db = Connection::open_in_memory().unwrap();
        db.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), false)
            .unwrap();
        db.execute_batch(sql).unwrap();
        db.serialize(MAIN_DB).unwrap().to_vec()
    }

    #[test]
    fn a_releases_records_come_back_as_they_went_in_from_the_same_bytes() {
        let bytes = write(&contents()).unwrap();
        assert_eq!(bytes, write(&contents()).unwrap(), "the same every time");
        let back = read(&bytes).unwrap();
        assert_eq!(back, contents());
        let ring = back.records.get("items", "mine/ring").unwrap();
        assert_eq!(
            ring.keys().collect::<Vec<_>>(),
            ["name", "a"],
            "fields in their order"
        );
        assert!(
            !ring.contains_key(crate::written::FIELD),
            "the stamp's kept apart"
        );
        let build = |w: Option<&Map<String, Value>>| w.unwrap()["build"].clone();
        assert_eq!(build(back.records.written("items", "mine/ring")), "0.1.0+aaaaaaa");
        assert!(back.records.written("world", "settings").is_none());
        assert_eq!(
            build(back.lands["main"].1.written("quests", "q1")),
            "0.1.0+bbbbbbb"
        );
        let key = ("scores".to_string(), "vale/a".to_string());
        assert_eq!(build(back.asset_written.get(&key)), "0.1.0+ccccccc");
    }

    #[test]
    fn a_stamp_that_isnt_an_object_is_refused() {
        let bytes = write(&contents()).unwrap();
        let bad = altered(
            &bytes,
            "UPDATE records SET written = '[1]' WHERE id = 'mine/ring'",
        );
        assert!(read(&bad).is_err());
    }

    #[test]
    fn a_records_file_not_quite_a_releases_is_refused() {
        let bytes = write(&contents()).unwrap();
        let refused = |b: &[u8], says: &str| {
            let e = read(b).unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        };
        refused(
            &altered(&bytes, "PRAGMA application_id = 1"),
            "isn't a release's records file",
        );
        assert!(matches!(
            read(&altered(&bytes, "PRAGMA user_version = 99")),
            Err(Error::Newer(99))
        ));
        refused(
            &altered(
                &bytes,
                "CREATE TRIGGER t AFTER INSERT ON records BEGIN SELECT 1; END",
            ),
            "holds tables other than a release's",
        );
        refused(
            &altered(&bytes, "CREATE VIEW v AS SELECT 1"),
            "holds tables other than a release's",
        );
        refused(
            &altered(&bytes, "UPDATE records SET record = '[1]' WHERE id = 'mine/ring'"),
            "isn't a JSON object",
        );
        refused(
            &altered(&bytes, "UPDATE records SET id = '../x' WHERE id = 'mine/ring'"),
            "isn't a name",
        );
        refused(&altered(&bytes, "UPDATE assets SET meta = '{}'"), "names no file");
        refused(
            &altered(
                &bytes,
                "INSERT INTO land_records VALUES ('nowhere', 'quests', 'q', '{}', NULL)",
            ),
            "isn't a Land",
        );
        // Damaged pages: whatever's wrong, it's an error, never a crash.
        let mut damaged = bytes.clone();
        for b in &mut damaged[4096..] {
            *b ^= 0x5a;
        }
        assert!(read(&damaged).is_err());
        assert!(read(b"not sqlite at all").is_err());
    }
}
