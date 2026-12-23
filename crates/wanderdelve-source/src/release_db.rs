//! A release's `records.sqlite`: its records, each Land's and dungeon's settings and records, and every asset's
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

use std::sync::Arc;

use crate::dungeon::DUNGEONS;
use crate::manifest::Version;
use crate::records::{Records, Texts};
use crate::{Error, FORMAT, check_format};

/// Its name in a release zip.
pub const NAME: &str = "records.sqlite";

/// What marks a SQLite file as a release's records ("WDRC").
pub const APPLICATION_ID: i32 = 0x5744_5243;

/// The longest a record's JSON may be.
const MAX_RECORD: i32 = 16 << 20;

pub(crate) const SCHEMA: [&str; 4] = [
    "CREATE TABLE records (kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (kind, id)) WITHOUT ROWID",
    "CREATE TABLE lands (land TEXT NOT NULL PRIMARY KEY, settings TEXT NOT NULL) WITHOUT ROWID",
    "CREATE TABLE land_records (land TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (land, kind, id)) WITHOUT ROWID",
    "CREATE TABLE assets (kind TEXT NOT NULL, id TEXT NOT NULL, meta TEXT NOT NULL, written TEXT, PRIMARY KEY (kind, id)) WITHOUT ROWID",
];

/// The tables a release with dungeons has besides. One without hasn't got them, so it opens in apps
/// from before there were dungeons.
pub(crate) const DUNGEON_SCHEMA: [&str; 2] = [
    "CREATE TABLE dungeons (dungeon TEXT NOT NULL PRIMARY KEY, settings TEXT NOT NULL) WITHOUT ROWID",
    "CREATE TABLE dungeon_records (dungeon TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, record TEXT NOT NULL, written TEXT, PRIMARY KEY (dungeon, kind, id)) WITHOUT ROWID",
];

/// Lands or dungeons, each one's settings and records by its key.
type Spaces = BTreeMap<String, (Box<str>, Arc<Texts>)>;

/// What a release's records file holds, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    pub records: Records,
    /// Each Land's settings and records, by its key.
    pub lands: BTreeMap<String, (Map<String, Value>, Records)>,
    /// Each dungeon's settings and records, by its id.
    pub dungeons: BTreeMap<String, (Map<String, Value>, Records)>,
    /// Each asset's metadata, its `file` among it, by kind and id.
    pub assets: BTreeMap<(String, String), Map<String, Value>>,
    /// Each asset's metadata's stamp, where it has one, by kind and id.
    pub asset_written: BTreeMap<(String, String), Map<String, Value>>,
}

/// What a release's records file holds, kept as its JSON text and parsed as it's asked for, since a
/// game reads most of it once: a tenth the size of `Contents`.
#[derive(Debug, Default)]
pub struct Stored {
    records: Arc<Texts>,
    /// Each Land's settings and records, by its key.
    lands: Spaces,
    /// Each dungeon's settings and records, by its id.
    dungeons: Spaces,
    /// Each asset's metadata, by kind and id.
    assets: BTreeMap<(String, String), Box<str>>,
    /// Each record's, Land record's and asset's stamp, where it has one: by kind and id, a Land
    /// record's kind `lands/<land>/<kind>`, a dungeon's `dungeons/<id>/<kind>`, an asset's `assets/<kind>`.
    written: BTreeMap<(String, String), Box<str>>,
}

impl Stored {
    /// Its records.
    pub fn records(&self) -> Records {
        self.records.records(&self.stamps(""))
    }

    /// Its records, as text.
    pub fn record_texts(&self) -> Arc<Texts> {
        self.records.clone()
    }

    /// The records in folder `dir` of the package's source: `records`, or a Land's or dungeon's.
    /// None where it hasn't that Land or dungeon.
    pub(crate) fn records_in(&self, dir: &str) -> Records {
        if dir == "records" {
            return self.records();
        }
        let Some(space) = dir.strip_suffix("/records") else {
            return Records::default();
        };
        self.space(space)
            .map(|(_, texts)| texts.records(&self.stamps(&format!("{space}/"))))
            .unwrap_or_default()
    }

    /// As `records_in`, as text.
    pub(crate) fn texts_in(&self, dir: &str) -> Arc<Texts> {
        if dir == "records" {
            return self.record_texts();
        }
        dir.strip_suffix("/records")
            .and_then(|space| self.space(space))
            .map(|(_, texts)| texts.clone())
            .unwrap_or_default()
    }

    /// The Land or dungeon whose folder in the package's source is `dir`.
    fn space(&self, dir: &str) -> Option<&(Box<str>, Arc<Texts>)> {
        match dir.split_once('/')? {
            ("lands", key) => self.lands.get(key),
            (DUNGEONS, id) => self.dungeons.get(id),
            _ => None,
        }
    }

    /// Land `key`'s settings, or None where it hasn't that Land.
    pub fn land_settings(&self, key: &str) -> Option<Map<String, Value>> {
        self.lands.get(key).map(|(settings, _)| parse(settings))
    }

    /// Dungeon `id`'s settings, or None where it hasn't that dungeon.
    pub fn dungeon_settings(&self, id: &str) -> Option<Map<String, Value>> {
        self.dungeons.get(id).map(|(settings, _)| parse(settings))
    }

    /// Its Lands' keys, in order.
    pub fn lands(&self) -> impl Iterator<Item = &str> {
        self.lands.keys().map(String::as_str)
    }

    /// Its dungeons' ids, in order.
    pub fn dungeons(&self) -> impl Iterator<Item = &str> {
        self.dungeons.keys().map(String::as_str)
    }

    /// The assets of kind `kind`, by id in order: each one's metadata and stamp.
    pub fn assets(
        &self,
        kind: &str,
    ) -> impl Iterator<Item = (&str, Map<String, Value>, Option<Map<String, Value>>)> {
        let from = (kind.to_string(), String::new());
        self.assets
            .range(from..)
            .take_while(move |((k, _), _)| k == kind)
            .map(move |((_, id), meta)| {
                let written = self.written.get(&(format!("assets/{kind}"), id.clone()));
                (id.as_str(), parse(meta), written.map(|w| parse(w)))
            })
    }

    /// Asset `id` of kind `kind`'s metadata, or None where there isn't one.
    pub fn meta(&self, kind: &str, id: &str) -> Option<Map<String, Value>> {
        self.assets
            .get(&(kind.to_string(), id.to_string()))
            .map(|meta| parse(meta))
    }

    /// All of it, read.
    pub fn contents(&self) -> Contents {
        let mut out = Contents {
            records: self.records(),
            ..Contents::default()
        };
        let read = |dir: &str, spaces: &Spaces| {
            spaces
                .iter()
                .map(|(key, (settings, _))| {
                    let records = self.records_in(&format!("{dir}/{key}/records"));
                    (key.clone(), (parse(settings), records))
                })
                .collect()
        };
        out.lands = read("lands", &self.lands);
        out.dungeons = read(DUNGEONS, &self.dungeons);
        for ((kind, id), meta) in &self.assets {
            out.assets.insert((kind.clone(), id.clone()), parse(meta));
            if let Some(w) = self.written.get(&(format!("assets/{kind}"), id.clone())) {
                out.asset_written.insert((kind.clone(), id.clone()), parse(w));
            }
        }
        out
    }

    /// The stamps of records whose kinds start `prefix`, by kind (less the prefix) and id.
    fn stamps(&self, prefix: &str) -> BTreeMap<(String, String), Map<String, Value>> {
        self.written
            .iter()
            .filter_map(|((kind, id), w)| {
                let kind = kind.strip_prefix(prefix).filter(|k| !k.contains('/'))?;
                Some(((kind.to_string(), id.clone()), parse(w)))
            })
            .collect()
    }
}

/// A JSON object's text, parsed; `read` checked every one is an object.
fn parse(json: &str) -> Map<String, Value> {
    serde_json::from_str(json).unwrap_or_default()
}

fn sql(e: rusqlite::Error) -> Error {
    Error::Invalid(NAME.to_string(), e.to_string())
}

/// A JSON object's text, as the file keeps it.
fn text(m: &Map<String, Value>) -> String {
    Value::Object(m.clone()).to_string()
}

/// Puts `spaces` in tables `<what>s` and `<what>_records`.
fn write_spaces(
    tx: &rusqlite::Transaction,
    what: &str,
    spaces: &BTreeMap<String, (Map<String, Value>, Records)>,
) -> Result<(), Error> {
    for (key, (settings, records)) in spaces {
        tx.execute(
            &format!("INSERT INTO {what}s VALUES (?1, ?2)"),
            (key, text(settings)),
        )
        .map_err(sql)?;
        for kind in records.kinds() {
            for (id, r) in records.of(kind) {
                tx.execute(
                    &format!("INSERT INTO {what}_records VALUES (?1, ?2, ?3, ?4, ?5)"),
                    (key, kind, id, text(r), records.written(kind, id).map(text)),
                )
                .map_err(sql)?;
            }
        }
    }
    Ok(())
}

/// The `user_version` that marks format `format`: its major in the high 16 bits, its minor in
/// the low ones.
pub fn user_version(format: Version) -> u32 {
    (format.major << 16) | (format.minor & 0xffff)
}

/// The format a `user_version` marks. Files from before formats had a minor give only the major,
/// below 65,536.
fn format_of(user_version: u32) -> Version {
    match user_version >> 16 {
        0 => Version {
            major: user_version,
            minor: 0,
        },
        major => Version {
            major,
            minor: user_version & 0xffff,
        },
    }
}

/// The file `contents` makes.
pub fn write(contents: &Contents) -> Result<Vec<u8>, Error> {
    let mut db = Connection::open_in_memory().map_err(sql)?;
    db.execute_batch("PRAGMA page_size = 4096").map_err(sql)?;
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .map_err(sql)?;
    db.pragma_update(None, "user_version", user_version(FORMAT))
        .map_err(sql)?;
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
        write_spaces(&tx, "land", &contents.lands)?;
        if !contents.dungeons.is_empty() {
            for create in DUNGEON_SCHEMA {
                tx.execute(create, []).map_err(sql)?;
            }
            write_spaces(&tx, "dungeon", &contents.dungeons)?;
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

/// A release's records file in `bytes`, opened as the module says and checked as far as any format
/// of it is: its mark and its integrity. Its format is left to the caller: the format it says, and
/// the connection.
pub fn open_untrusted(bytes: &[u8]) -> Result<(Version, Connection), Error> {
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
    let format = format_of(format);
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
    Ok((format, db))
}

/// What a release's records file holds, checked as the module says.
pub fn read(bytes: &[u8]) -> Result<Stored, Error> {
    let bad = |why: &str| Error::Invalid(NAME.to_string(), why.to_string());
    let (format, db) = open_untrusted(bytes)?;
    check_format(format)?;
    let mut schema = db
        .prepare("SELECT sql FROM sqlite_schema ORDER BY name")
        .map_err(sql)?;
    let have: Vec<Option<String>> = schema
        .query_map([], |r| r.get(0))
        .map_err(sql)?
        .collect::<Result<_, _>>()
        .map_err(sql)?;
    drop(schema);
    let has_dungeons = have.len() > SCHEMA.len();
    let mut want: Vec<&str> = SCHEMA.to_vec();
    if has_dungeons {
        want.extend(DUNGEON_SCHEMA);
    }
    want.sort_by_key(|s| s.split(' ').nth(2).unwrap_or(""));
    if have.iter().map(Option::as_deref).collect::<Vec<_>>()
        != want.iter().map(|s| Some(*s)).collect::<Vec<_>>()
    {
        return Err(bad("holds tables other than a release's"));
    }
    // Each JSON object's text, checked.
    let object = |at: String, json: String| -> Result<String, Error> {
        match serde_json::from_str::<Value>(&json) {
            Ok(Value::Object(_)) => Ok(json),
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
    let mut out = Stored::default();
    let mut records = Texts::default();
    // A stamp from its cell, kept by `kind` and `id`; none where the cell's empty.
    let mut stamp = |at: String, kind: String, id: &str, cell: String| -> Result<(), Error> {
        if !cell.is_empty() {
            let w = object(format!("{at}'s {}", crate::written::FIELD), cell)?;
            out.written.insert((kind, id.to_string()), w.into());
        }
        Ok(())
    };
    for row in rows(
        "SELECT kind, id, record, COALESCE(written, '') FROM records ORDER BY kind, id",
        4,
    )? {
        let [kind, id, json, written] = <[String; 4]>::try_from(row).map_err(|_| bad("a row is short"))?;
        check_name(&kind, &id)?;
        records.insert(&kind, &id, &object(format!("{kind}/{id}"), json)?);
        stamp(format!("{kind}/{id}"), kind, &id, written)?;
    }
    // The Lands or dungeons of tables `<what>s` and `<what>_records`.
    let mut spaces = |what: &str| -> Result<Spaces, Error> {
        let mut found: BTreeMap<String, (Box<str>, Texts)> = BTreeMap::new();
        for row in rows(
            &format!("SELECT {what}, settings FROM {what}s ORDER BY {what}"),
            2,
        )? {
            let [key, json] = <[String; 2]>::try_from(row).map_err(|_| bad("a row is short"))?;
            if !crate::records::is_word(&key) {
                return Err(Error::Name(key));
            }
            let settings = object(format!("{what}s/{key}"), json)?;
            found.insert(key, (settings.into(), Texts::default()));
        }
        for row in rows(
            &format!(
                "SELECT {what}, kind, id, record, COALESCE(written, '') FROM {what}_records ORDER BY {what}, kind, id"
            ),
            5,
        )? {
            let [key, kind, id, json, written] =
                <[String; 5]>::try_from(row).map_err(|_| bad("a row is short"))?;
            check_name(&kind, &id)?;
            let at = format!("{what}s/{key}/{kind}/{id}");
            let record = object(at.clone(), json)?;
            let Some((_, texts)) = found.get_mut(&key) else {
                let named = if what == "land" { "Land" } else { what };
                return Err(Error::Invalid(key, format!("has records but isn't a {named}")));
            };
            texts.insert(&kind, &id, &record);
            stamp(at, format!("{what}s/{key}/{kind}"), &id, written)?;
        }
        Ok(found
            .into_iter()
            .map(|(key, (settings, texts))| (key, (settings, Arc::new(texts))))
            .collect())
    };
    let lands = spaces("land")?;
    let dungeons = match has_dungeons {
        true => spaces("dungeon")?,
        false => Spaces::new(),
    };
    for row in rows(
        "SELECT kind, id, meta, COALESCE(written, '') FROM assets ORDER BY kind, id",
        4,
    )? {
        let [kind, id, json, written] = <[String; 4]>::try_from(row).map_err(|_| bad("a row is short"))?;
        if !crate::records::is_word(&kind) || !crate::records::is_id(&id) {
            return Err(Error::Name(format!("{kind}/{id}")));
        }
        let at = format!("assets/{kind}/{id}");
        let meta = object(at.clone(), json)?;
        if !parse(&meta)
            .get("file")
            .and_then(Value::as_str)
            .is_some_and(crate::files::is_name)
        {
            return Err(Error::Invalid(at, "names no file".into()));
        }
        stamp(at, format!("assets/{kind}"), &id, written)?;
        out.assets.insert((kind, id), meta.into());
    }
    out.records = Arc::new(records);
    out.lands = lands;
    out.dungeons = dungeons;
    Ok(out)
}

/// Checks a record's kind and id are as `Records` would have them.
fn check_name(kind: &str, id: &str) -> Result<(), Error> {
    if !crate::records::is_word(kind) {
        return Err(Error::Name(kind.to_string()));
    }
    if !crate::records::is_id(id) {
        return Err(Error::Name(format!("{kind}/{id}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::{Connection, MAIN_DB};
    use serde_json::{Map, Value, json};

    use super::{Contents, FORMAT, Version, format_of, read, user_version, write};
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
        let mut cellar = crate::records::Records::default();
        cellar.insert("spawns", "s1", map(json!({"id": "s1"}))).unwrap();
        cellar.set_written("spawns", "s1", map(json!({"build": "0.1.0+ddddddd"})));
        c.dungeons
            .insert("cellar".into(), (map(json!({"name": "Cellar"})), cellar));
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
        let back = read(&bytes).unwrap().contents();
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
        // Written out, a record without a stamp stays without one; one with keeps its own.
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::files::Folder::open(dir.path()).unwrap();
        back.records.write(&folder, "records").unwrap();
        let text = |path: &str| String::from_utf8(folder.read(path).unwrap().unwrap()).unwrap();
        assert!(!text("records/world/settings.json").contains(crate::written::FIELD));
        assert!(text("records/items/mine/ring.json").contains("0.1.0+aaaaaaa"));
        assert_eq!(
            build(back.lands["main"].1.written("quests", "q1")),
            "0.1.0+bbbbbbb"
        );
        let key = ("scores".to_string(), "vale/a".to_string());
        assert_eq!(build(back.asset_written.get(&key)), "0.1.0+ccccccc");
    }

    #[test]
    fn only_a_release_with_dungeons_has_their_tables() {
        let mut none = contents();
        none.dungeons.clear();
        let bytes = write(&none).unwrap();
        let back = read(&bytes).unwrap();
        assert_eq!(back.contents(), none);
        assert_eq!(back.dungeons().count(), 0);
        let has = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains("CREATE TABLE dungeons");
        assert!(!has(&bytes));
        assert!(has(&write(&contents()).unwrap()));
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
        let newer = user_version(Version { major: 99, minor: 0 });
        assert!(matches!(
            read(&altered(&bytes, &format!("PRAGMA user_version = {newer}"))),
            Err(Error::Newer(v)) if v.major == 99
        ));
        let newer_minor = user_version(Version {
            minor: FORMAT.minor + 1,
            ..FORMAT
        });
        assert!(matches!(
            read(&altered(&bytes, &format!("PRAGMA user_version = {newer_minor}"))),
            Err(Error::Newer(_))
        ));
        // A file from before formats had a minor reads as that major's first.
        assert!(read(&altered(&bytes, "PRAGMA user_version = 1")).is_ok());
        assert_eq!(format_of(1), Version { major: 1, minor: 0 });
        assert_eq!(
            format_of(user_version(Version { major: 3, minor: 7 })),
            Version { major: 3, minor: 7 }
        );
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
        refused(
            &altered(
                &bytes,
                "INSERT INTO dungeon_records VALUES ('nowhere', 'spawns', 's', '{}', NULL)",
            ),
            "isn't a dungeon",
        );
        refused(
            &altered(&bytes, "DROP TABLE dungeon_records"),
            "holds tables other than a release's",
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
