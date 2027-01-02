//! `package.json`: what a package is, which version, in which source format, and what it builds on.

use crate::files::{Folder, is_name};
use crate::{Error, FORMAT, check_format};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub const MANIFEST: &str = "package.json";

/// The kind of record that makes a package a World: its settings, `records/world/<id>.json`.
pub const WORLD: &str = "world";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub slug: String,
    pub name: String,
    pub version: Version,
    /// The source format it's in. Packages from before formats had a minor say only the major,
    /// such as `1`, which is `1.0`.
    #[serde(deserialize_with = "format_of")]
    pub format: Version,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    /// What a release holds, so it can be sorted and asked of without opening its records. A
    /// package's source hasn't got it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Holds>,
    /// What releases made while packages had kinds say they are, such as `"world"`: read so they
    /// still open, and never written. Nothing goes by it.
    #[serde(default, rename = "kind", skip_serializing)]
    old_kind: Option<String>,
}

/// The kinds of content a release holds, each list in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holds {
    /// The kinds of its own records.
    pub records: Vec<String>,
    /// Its Lands' keys.
    pub lands: Vec<String>,
    /// The kinds of its assets.
    pub assets: Vec<String>,
}

/// A package this one builds on: by slug and the lowest version it works with, or pinned by its
/// zip's hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    /// The zip's SHA-256, 64 lowercase hex digits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// A version, `major.minor`. A new minor version only adds to what the one before had, and a new
/// major one may take away or change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Manifest {
    /// A new package's manifest, at version 0.1 in this format, with no dependencies.
    pub fn new(slug: &str, name: &str) -> Self {
        Manifest {
            slug: slug.to_string(),
            name: name.to_string(),
            version: Version { major: 0, minor: 1 },
            format: FORMAT,
            dependencies: Vec::new(),
            holds: None,
            old_kind: None,
        }
    }

    /// Whether a release is a World: whether it holds a `world` record. A package's source hasn't
    /// got what it holds; ask its `Package` or `Member`.
    pub fn holds_world(&self) -> bool {
        self.holds
            .as_ref()
            .is_some_and(|h| h.records.iter().any(|k| k == WORLD))
    }

    /// The package's manifest, checked.
    pub fn read(folder: &Folder) -> Result<Self, Error> {
        let bytes = folder
            .read(MANIFEST)?
            .ok_or_else(|| Error::Invalid(MANIFEST.to_string(), "the package hasn't got one".to_string()))?;
        // The format first, so a newer or older package says so rather than failing on a field
        // it changed.
        let format = serde_json::from_slice::<serde_json::Value>(&bytes)
            .map_err(|e| Error::Json(MANIFEST.to_string(), e))?
            .get("format")
            .and_then(|v| format_in(v).ok());
        let older = format.filter(|f| f.major > 0 && f.major + 1 == FORMAT.major && !folder.is_release());
        match (older, format.filter(|f| f.major > 0)) {
            (Some(_), _) => older_source(folder)?,
            (None, Some(format)) => check_format(format)?,
            (None, None) => {}
        }
        let mut manifest: Manifest =
            serde_json::from_slice(&bytes).map_err(|e| Error::Json(MANIFEST.to_string(), e))?;
        if older.is_some() {
            manifest.format = FORMAT;
        }
        manifest.check()?;
        Ok(manifest)
    }

    /// Writes the manifest, once it's checked.
    pub fn write(&self, folder: &Folder) -> Result<(), Error> {
        self.check()?;
        folder.write(
            MANIFEST,
            &crate::pretty(&serde_json::to_value(self).expect("a manifest is JSON")),
        )
    }

    /// What's wrong with it, if anything.
    pub fn check(&self) -> Result<(), Error> {
        let bad = |why: String| Err(Error::Invalid(MANIFEST.to_string(), why));
        if !is_slug(&self.slug) {
            return bad(format!(
                "{:?} isn't a slug: lowercase letters, digits and -",
                self.slug
            ));
        }
        if self.name.trim().is_empty() {
            return bad("it has no name".to_string());
        }
        if self.format.major == 0 {
            return bad(format!("format {} isn't one there's been", self.format));
        }
        check_format(self.format)?;
        for d in &self.dependencies {
            if !is_slug(&d.slug) {
                return bad(format!("dependency {:?} isn't a slug", d.slug));
            }
            if d.slug == self.slug {
                return bad("it depends on itself".to_string());
            }
            match (&d.version, &d.hash) {
                (_, Some(hash)) if !is_hash(hash) => {
                    return bad(format!("{}'s hash {hash:?} isn't a SHA-256 in hex", d.slug));
                }
                (None, None) => {
                    return bad(format!("dependency {} needs a version, a hash or both", d.slug));
                }
                _ => {}
            }
        }
        match &self.holds {
            Some(_) => self.check_pins(self.holds_world()),
            None => Ok(()),
        }
    }

    /// Refused when a package other than a World names the very release it needs, by its hash:
    /// a World pins exact releases, and every other package takes any later minor version.
    pub fn check_pins(&self, world: bool) -> Result<(), Error> {
        match self.dependencies.iter().find(|d| d.hash.is_some()) {
            Some(d) if !world => Err(Error::Invalid(
                MANIFEST.to_string(),
                format!(
                    "it names the very release of {} it needs, and only a World does that",
                    d.slug
                ),
            )),
            _ => Ok(()),
        }
    }

    /// Whether the package in source folder `folder` is a World: it has a `world` record.
    pub fn source_is_world(folder: &Folder) -> bool {
        folder
            .walk(&format!("records/{WORLD}"))
            .is_ok_and(|files| files.iter().any(|f| f.ends_with(".json")))
    }
}

/// Refused where the source in `folder`, in the major before this app's, holds what this major
/// reads otherwise. One that doesn't is this major's but for the format it says, which it's
/// written in next. Format 4.0 has an instanced Land's switches, and what goes by a fight, name
/// groups where 3 named units: a switch's `died` and `phase.unit`, and a switch's `fight` or an
/// object's `present.during` naming a unit. An instanced Land's `players` reads as its one size
/// (`land::sizes_from_players`).
fn older_source(folder: &Folder) -> Result<(), Error> {
    let refused = |path: String, what: &str| {
        Err(Error::Invalid(
            path,
            format!(
                "{what}, where format {FORMAT} names groups: put the unit in a group of its own, name that group instead, then set the package's format to {FORMAT}"
            ),
        ))
    };
    for land in folder.folders("lands")? {
        let dir = format!("lands/{land}");
        let units: Vec<String> = folder
            .files(&format!("{dir}/records/spawns"))?
            .iter()
            .filter_map(|f| f.strip_suffix(".json").map(str::to_string))
            .collect();
        for file in folder.files(&format!("{dir}/records/switches"))? {
            let path = format!("{dir}/records/switches/{file}");
            let Some(bytes) = folder.read(&path)? else {
                continue;
            };
            let switch: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|e| Error::Json(path.clone(), e))?;
            if names_a_unit(switch.get("when")) {
                return refused(path, "its condition names a unit");
            }
            let fight = switch.get("fight").and_then(|f| f.as_str());
            if fight.is_some_and(|f| units.iter().any(|u| u == f)) {
                return refused(path, "it lasts for a unit's fight");
            }
        }
        for file in folder.walk(&dir)? {
            if !file.ends_with(".jsonl") {
                continue;
            }
            let path = format!("{dir}/{file}");
            let Some(bytes) = folder.read(&path)? else {
                continue;
            };
            for line in String::from_utf8_lossy(&bytes).lines() {
                let placed: Option<serde_json::Value> = serde_json::from_str(line).ok();
                let during = placed.as_ref().and_then(|p| {
                    p.pointer("/settings/present/during")?
                        .as_str()
                        .map(str::to_string)
                });
                if during.is_some_and(|d| units.contains(&d)) {
                    return refused(path, "an object in it is present during a unit's fight");
                }
            }
        }
    }
    Ok(())
}

/// Whether a switch's condition, as format 3 wrote it, names a unit.
fn names_a_unit(when: Option<&serde_json::Value>) -> bool {
    let Some(when) = when.and_then(|w| w.as_object()) else {
        return false;
    };
    if when.contains_key("died") || when.get("phase").is_some_and(|p| p.get("unit").is_some()) {
        return true;
    }
    let sums = ["and", "or", "xor"]
        .iter()
        .filter_map(|k| when.get(*k)?.as_array());
    sums.flatten().any(|c| names_a_unit(Some(c))) || names_a_unit(when.get("not"))
}

/// A format as a manifest gives it: `major.minor`, or a whole number for a major alone.
pub fn format_in(value: &serde_json::Value) -> Result<Version, String> {
    match value {
        serde_json::Value::Number(n) => n
            .as_u64()
            .and_then(|major| u32::try_from(major).ok())
            .map(|major| Version { major, minor: 0 })
            .ok_or_else(|| format!("{n} isn't a format")),
        serde_json::Value::String(s) => s.parse(),
        other => Err(format!("{other} isn't a format")),
    }
}

fn format_of<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Version, D::Error> {
    format_in(&serde_json::Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

/// Lowercase letters, digits and `-`, starting with a letter.
pub fn is_slug(slug: &str) -> bool {
    is_name(slug)
        && slug.starts_with(|c: char| c.is_ascii_lowercase())
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Version {
    /// Whether it serves a dependency that names version `least`: `least` or newer of the same
    /// major. A new minor version only adds, and a new major one may take away or change what an
    /// older one had.
    pub fn meets(self, least: Version) -> bool {
        self >= least && self.major == least.major
    }

    /// The versions that serve a dependency naming it: those of its major, `1.x`.
    pub fn series(self) -> String {
        format!("{}.x", self.major)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split('.').collect();
        let number = |p: &str| {
            // No leading zeros, signs or spaces.
            if p.is_empty() || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            p.parse().ok()
        };
        match parts[..] {
            [a, b] => match (number(a), number(b)) {
                (Some(major), Some(minor)) => Ok(Version { major, minor }),
                _ => Err(format!("{s:?} isn't a version, major.minor")),
            },
            _ => Err(format!("{s:?} isn't a version, major.minor")),
        }
    }
}

impl Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> (tempfile::TempDir, Folder) {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        (dir, f)
    }

    #[test]
    fn round_trips() {
        let (_dir, f) = folder();
        let mut m = Manifest::new("emberwake", "Emberwake");
        m.dependencies.push(Dependency {
            slug: "stock-objects".to_string(),
            version: None,
            hash: Some("ab".repeat(32)),
        });
        m.dependencies.push(Dependency {
            slug: "system".to_string(),
            version: Some("1.2".parse().unwrap()),
            hash: None,
        });
        m.write(&f).unwrap();
        assert_eq!(Manifest::read(&f).unwrap(), m);
        let text = String::from_utf8(f.read(MANIFEST).unwrap().unwrap()).unwrap();
        assert!(text.starts_with("{\n  \"slug\": \"emberwake\",\n  \"name\": \"Emberwake\",\n"));
        assert!(text.contains("\"version\": \"0.1\""));
        assert!(text.ends_with("}\n"));
    }

    #[test]
    fn versions_are_a_major_and_a_minor() {
        assert_eq!("10.2".parse::<Version>().unwrap().to_string(), "10.2");
        for bad in ["1", "1.2.3", "01.2", "1.-2", "1.x", " 1.2", ""] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
        assert!("1.10".parse::<Version>().unwrap() > "1.9".parse().unwrap());
    }

    #[test]
    fn a_version_meets_a_dependency_in_its_series() {
        let v = |s: &str| s.parse::<Version>().unwrap();
        assert!(v("1.3").meets(v("1.3")));
        assert!(v("1.9").meets(v("1.3")));
        assert!(!v("1.2").meets(v("1.3")));
        assert!(!v("2.0").meets(v("1.3")));
        assert!(v("0.5").meets(v("0.2")));
        assert!(!v("1.0").meets(v("0.2")));
        assert_eq!(v("1.3").series(), "1.x");
        assert_eq!(v("0.2").series(), "0.x");
    }

    #[test]
    fn a_newer_format_says_to_upgrade() {
        let (_dir, f) = folder();
        f.write(
            MANIFEST,
            br#"{"slug":"x","name":"X","version":"1.0","format":"999.0","shiny":true}"#,
        )
        .unwrap();
        assert!(matches!(Manifest::read(&f), Err(Error::Newer(v)) if v.major == 999));
        let newer_minor = format!(
            r#"{{"slug":"x","name":"X","version":"1.0","format":"{}.{}","shiny":true}}"#,
            FORMAT.major,
            FORMAT.minor + 1
        );
        f.write(MANIFEST, newer_minor.as_bytes()).unwrap();
        assert!(matches!(Manifest::read(&f), Err(Error::Newer(_))));
    }

    #[test]
    fn a_source_two_majors_back_isnt_read() {
        let (_dir, f) = folder();
        let older = format!(
            r#"{{"slug":"x","name":"X","version":"1.0","format":"{}.17"}}"#,
            FORMAT.major - 2
        );
        f.write(MANIFEST, older.as_bytes()).unwrap();
        assert!(matches!(Manifest::read(&f), Err(Error::Older(v)) if v.major + 2 == FORMAT.major));
    }

    #[test]
    fn a_source_of_the_major_before_is_read_as_this_one_but_for_a_switch_naming_a_unit() {
        let (_dir, f) = folder();
        let before = format!(
            r#"{{"slug":"x","name":"X","version":"1.0","format":"{}.12"}}"#,
            FORMAT.major - 1
        );
        f.write(MANIFEST, before.as_bytes()).unwrap();
        f.write(
            "lands/fen/records/spawns/boss.json",
            br#"{"id":"boss","group":"court"}"#,
        )
        .unwrap();
        f.write(
            "lands/fen/records/switches/kept.json",
            br#"{"when":{"groupDead":"court"},"fight":"court"}"#,
        )
        .unwrap();
        f.write(
            "lands/fen/placements/0_0.jsonl",
            br#"{"kind":"door","at":[1,1],"settings":{"present":{"during":"court"}}}"#,
        )
        .unwrap();
        let m = Manifest::read(&f).unwrap();
        assert_eq!(m.format, FORMAT, "written in this one next");
        for (file, bytes, says) in [
            (
                "lands/fen/records/switches/gate.json",
                &br#"{"when":{"not":{"and":[{"died":"boss"}]}}}"#[..],
                "names a unit",
            ),
            (
                "lands/fen/records/switches/gate.json",
                br#"{"when":{"phase":{"unit":"boss","phase":"burn"}}}"#,
                "names a unit",
            ),
            (
                "lands/fen/records/switches/gate.json",
                br#"{"when":{"groupDead":"court"},"fight":"boss"}"#,
                "a unit's fight",
            ),
            (
                "lands/fen/placements/0_0.jsonl",
                br#"{"kind":"door","at":[1,1],"settings":{"present":{"during":"boss"}}}"#,
                "present during a unit's fight",
            ),
        ] {
            let was = f.read(file).unwrap();
            f.write(file, bytes).unwrap();
            let why = Manifest::read(&f).unwrap_err().to_string();
            assert!(
                why.contains(file) && why.contains(says) && why.contains("group"),
                "{why}"
            );
            match was {
                Some(was) => f.write(file, &was).unwrap(),
                None => f.remove(file).unwrap(),
            }
        }
    }

    #[test]
    fn a_format_of_a_major_alone_is_its_first_minor() {
        let (_dir, f) = folder();
        let whole = format!(
            r#"{{"slug":"x","name":"X","version":"1.0","format":{}}}"#,
            FORMAT.major
        );
        f.write(MANIFEST, whole.as_bytes()).unwrap();
        let m = Manifest::read(&f).unwrap();
        assert_eq!(
            m.format,
            Version {
                major: FORMAT.major,
                minor: 0
            }
        );
        m.write(&f).unwrap();
        let text = String::from_utf8(f.read(MANIFEST).unwrap().unwrap()).unwrap();
        assert!(
            text.contains(&format!("\"format\": \"{}.0\"", FORMAT.major)),
            "{text}"
        );
        for bad in [r#""1""#, r#""x.y""#, "-1", "true"] {
            let text = format!(r#"{{"slug":"x","name":"X","version":"1.0","format":{bad}}}"#);
            f.write(MANIFEST, text.as_bytes()).unwrap();
            assert!(Manifest::read(&f).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_dependency_names_a_version_a_hash_or_both() {
        let (_dir, f) = folder();
        let hash = "a".repeat(64);
        for dep in [
            r#"{"slug":"y","version":"1.0"}"#.to_string(),
            format!(r#"{{"slug":"y","hash":"{hash}"}}"#),
            format!(r#"{{"slug":"y","version":"1.0","hash":"{hash}"}}"#),
        ] {
            let text =
                format!(r#"{{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{dep}]}}"#);
            f.write(MANIFEST, text.as_bytes()).unwrap();
            assert!(Manifest::read(&f).is_ok(), "{dep}");
        }
    }

    #[test]
    fn only_a_worlds_release_names_the_very_release_it_needs() {
        let (_dir, f) = folder();
        let hash = "a".repeat(64);
        let release = |records: &str| {
            format!(
                r#"{{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{{"slug":"y","version":"1.0","hash":"{hash}"}}],"holds":{{"records":[{records}],"lands":[],"assets":[]}}}}"#
            )
        };
        f.write(MANIFEST, release(r#""world""#).as_bytes()).unwrap();
        assert!(Manifest::read(&f).is_ok());
        f.write(MANIFEST, release(r#""items""#).as_bytes()).unwrap();
        let err = Manifest::read(&f).unwrap_err().to_string();
        assert!(err.contains("only a World does that"), "{err}");
    }

    #[test]
    fn bad_manifests_are_refused() {
        let (_dir, f) = folder();
        assert!(matches!(Manifest::read(&f), Err(Error::Invalid(..))));
        let cases = [
            r#"{"slug":"Bad","name":"X","version":"1.0","format":4}"#,
            r#"{"slug":"x","name":" ","version":"1.0","format":4}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":0}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{"slug":"y"}]}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{"slug":"x","version":"1.0"}]}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{"slug":"y","hash":"abc"}]}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":4,"dependencies":[{"slug":"y","version":"1.0","hash":"abc"}]}"#,
        ];
        for case in cases {
            f.write(MANIFEST, case.as_bytes()).unwrap();
            assert!(matches!(Manifest::read(&f), Err(Error::Invalid(..))), "{case}");
        }
        for case in [
            r#"{"slug":"x","name":"X","version":"1.0.0","format":4}"#,
            r#"{"slug":"x","name":"X","version":"1.0","format":4,"extra":1}"#,
        ] {
            f.write(MANIFEST, case.as_bytes()).unwrap();
            assert!(matches!(Manifest::read(&f), Err(Error::Json(..))), "{case}");
        }
    }

    #[test]
    fn an_old_release_s_kind_is_read_and_never_written() {
        let (_dir, f) = folder();
        f.write(
            MANIFEST,
            br#"{"slug":"x","kind":"world","name":"X","version":"1.0","format":4}"#,
        )
        .unwrap();
        let m = Manifest::read(&f).unwrap();
        assert_eq!(m, {
            let mut m = Manifest::new("x", "X");
            m.version = "1.0".parse().unwrap();
            m.format = "4.0".parse().unwrap();
            m.old_kind = Some("world".to_string());
            m
        });
        m.write(&f).unwrap();
        let text = String::from_utf8(f.read(MANIFEST).unwrap().unwrap()).unwrap();
        assert!(!text.contains("kind"), "{text}");
    }

    #[test]
    fn a_release_is_a_world_when_it_holds_a_world_record() {
        let mut m = Manifest::new("x", "X");
        assert!(!m.holds_world());
        m.holds = Some(Holds {
            records: vec!["items".to_string()],
            ..Holds::default()
        });
        assert!(!m.holds_world());
        m.holds = Some(Holds {
            records: vec!["items".to_string(), WORLD.to_string()],
            ..Holds::default()
        });
        assert!(m.holds_world());
    }
}
