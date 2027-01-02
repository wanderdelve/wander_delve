//! Placements: the trees and objects standing in a Land, a JSON line each, a file a 4,096 ft chunk
//! (`placements/<cx>_<cz>.jsonl`), ordered by z, then x, then kind. A cave network's objects are
//! kept the same way in a file of its own.

use crate::Error;
use crate::files::Folder;
use crate::grid::CELLS;
use crate::records::is_word;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// A chunk's side, feet.
pub const CHUNK_FT: f64 = (CELLS * 8) as f64;
/// The smallest step in a placement's turn: a 64th of a turn.
pub const TURN_STEP: f64 = 360.0 / 64.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Placement {
    /// An object: another package's, `<slug>:<id>`, or by bare id one of the package's own.
    pub kind: String,
    /// `[x, z]` on the ground, or `[x, y, z]` at a height of its own; feet, in quarter feet.
    pub at: Vec<f64>,
    /// On the ground, how far over it it stands, feet, -8 to 7.75.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lift: f64,
    /// Its facing: degrees about the world's vertical, in 64ths of a turn.
    pub turn: f64,
    /// Degrees it leans, about its own side-to-side axis: forward, toward where it faces, for more
    /// than 0, back for less. Applied after its spin, before its facing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tilt: f64,
    /// Degrees about its own upright axis, as built, before it's tilted and faced.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spin: f64,
    /// A factor of its kind's size as built.
    pub scale: f64,
    /// How many segments of a repeating kind it has, 1 to 256: its kind's repeated pieces are
    /// put that many times, a step apart.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub segments: u16,
    /// For a ladder, where you're put at each end, in place of its kind's spots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spots: Option<Spots>,
    /// Placed by hand, so tools that fill an area leave it alone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_hand: bool,
    /// Its own blocking, where it overrides its kind's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocking: Option<Blocking>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its settings of its own, with its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Map<String, Value>>,
}

/// Which characters a placement is there for, as its `present` setting says: those with every flag
/// of `if`, and none of `unless`, while every switch of its instanced Land's copy in `on` is on and
/// every one in `off` is off, and with `during` only while that group, a boss's, is fighting.
///
/// The game checks switches and fights as flags its characters have: `@<switch>` while one is on in
/// their copy, `@fight/<group>` while a unit of that group fights where they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Present {
    #[serde(rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub having: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unless: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub during: String,
}

/// The flag a character has while switch `name` is on in its copy.
pub fn switch_flag(name: &str) -> String {
    format!("@{name}")
}

/// The flag a character has while a unit of group `group` fights where it is.
pub fn fight_flag(group: &str) -> String {
    format!("@fight/{group}")
}

impl Present {
    /// What `settings` say, or what's wrong with it; None for one there for everyone.
    pub fn of(settings: &Map<String, Value>) -> Option<Result<Present, String>> {
        let said = settings.get("present")?;
        Some(
            Present::deserialize(said)
                .map_err(|e| format!("its present {said} isn't one: {e}"))
                .and_then(|p| match p.problem() {
                    Some(problem) => Err(problem),
                    None => Ok(p),
                }),
        )
    }

    fn problem(&self) -> Option<String> {
        if self.flags().next().is_none() && self.switches().next().is_none() && self.during.is_empty() {
            return Some("its present names no flag, switch or fight".into());
        }
        if self.flags().any(str::is_empty) {
            return Some("its present names an empty flag".into());
        }
        if self.switches().any(str::is_empty) {
            return Some("its present names an empty switch".into());
        }
        if let Some(both) = self.on.iter().find(|s| self.off.contains(s)) {
            return Some(format!(
                "it's never present: it wants switch {both} both on and off"
            ));
        }
        let both = self.having.iter().find(|f| self.unless.contains(f))?;
        Some(format!("it's never present: it wants {both} both had and not"))
    }

    /// Whether it's there for a character with `flags`, its switches and fights among them.
    pub fn for_one_with(&self, flags: &BTreeSet<String>) -> bool {
        self.having.iter().all(|f| flags.contains(f))
            && !self.unless.iter().any(|f| flags.contains(f))
            && self.on.iter().all(|s| flags.contains(&switch_flag(s)))
            && !self.off.iter().any(|s| flags.contains(&switch_flag(s)))
            && (self.during.is_empty() || flags.contains(&fight_flag(&self.during)))
    }

    /// The switches it goes by.
    pub fn switches(&self) -> impl Iterator<Item = &str> {
        self.on.iter().chain(&self.off).map(String::as_str)
    }

    /// The flags it goes by.
    pub fn flags(&self) -> impl Iterator<Item = &str> {
        self.having.iter().chain(&self.unless).map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blocking {
    None,
    Low,
    Full,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Where a ladder puts you at each end, in its own axes at its scale: `foot` from its foot, `top`
/// from its top, past its last segment. You're put on the standable ground nearest each.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spots {
    pub foot: [f64; 3],
    pub top: [f64; 3],
}

/// How far from its end a ladder's spot can be, feet, each way.
pub const SPOT_REACH_FT: f64 = 32.0;

impl Spots {
    /// What's wrong with them, or None.
    pub fn problem(&self) -> Option<String> {
        let within = |v: &[f64; 3]| v.iter().all(|c| c.is_finite() && c.abs() <= SPOT_REACH_FT);
        (!within(&self.foot) || !within(&self.top))
            .then(|| format!("its spots aren't within {SPOT_REACH_FT} ft of its ends"))
    }
}

/// The most segments a placement can have.
pub const MOST_SEGMENTS: u16 = 256;

fn one() -> u16 {
    1
}

fn is_one(v: &u16) -> bool {
    *v == 1
}

fn is_false(v: &bool) -> bool {
    !*v
}

impl Placement {
    /// A placement on the ground at (x, z), unturned and at its kind's size.
    pub fn new(kind: &str, x: f64, z: f64) -> Self {
        Placement {
            kind: kind.to_string(),
            at: vec![x, z],
            lift: 0.0,
            turn: 0.0,
            tilt: 0.0,
            spin: 0.0,
            scale: 1.0,
            segments: 1,
            spots: None,
            by_hand: false,
            blocking: None,
            id: None,
            settings: None,
        }
    }

    pub fn x(&self) -> f64 {
        self.at[0]
    }

    pub fn z(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    /// Its height of its own, if it has one.
    pub fn y(&self) -> Option<f64> {
        (self.at.len() == 3).then(|| self.at[1])
    }

    /// The 4,096 ft chunk it stands in.
    pub fn chunk(&self) -> (i32, i32) {
        let c = |v: f64| (v / CHUNK_FT).floor() as i32;
        (c(self.x()), c(self.z()))
    }

    /// What's wrong with it, if anything.
    pub fn check(&self) -> Result<(), String> {
        let quarter = |v: f64| v.is_finite() && (v * 4.0).fract() == 0.0;
        if self.kind.is_empty() || self.kind.chars().any(char::is_whitespace) {
            return Err(format!("{:?} isn't a kind", self.kind));
        }
        if !(self.at.len() == 2 || self.at.len() == 3) || !self.at.iter().all(|&v| quarter(v)) {
            return Err(format!(
                "its at {:?} isn't [x, z] or [x, y, z] in quarter feet",
                self.at
            ));
        }
        if self.lift != 0.0
            && (self.y().is_some() || !quarter(self.lift) || !(-8.0..=7.75).contains(&self.lift))
        {
            return Err(format!(
                "its lift {} isn't -8 to 7.75 ft in quarters, on the ground",
                self.lift
            ));
        }
        if !(0.0..360.0).contains(&self.turn) || (self.turn / TURN_STEP).fract() != 0.0 {
            return Err(format!("its turn {} isn't 64ths of a turn", self.turn));
        }
        if !(-180.0..=180.0).contains(&self.tilt) {
            return Err(format!("its tilt {} isn't -180 to 180 degrees", self.tilt));
        }
        if !(0.0..360.0).contains(&self.spin) {
            return Err(format!("its spin {} isn't 0 to under 360 degrees", self.spin));
        }
        if !self.scale.is_finite() || !(0.25..=5.0).contains(&self.scale) {
            return Err(format!("its scale {} isn't a quarter to 5", self.scale));
        }
        if !(1..=MOST_SEGMENTS).contains(&self.segments) {
            return Err(format!(
                "its segments {} aren't 1 to {MOST_SEGMENTS}",
                self.segments
            ));
        }
        if let Some(problem) = self.spots.as_ref().and_then(Spots::problem) {
            return Err(problem);
        }
        match (&self.id, &self.settings) {
            (Some(id), Some(_)) if is_word(id) => Ok(()),
            (Some(id), Some(_)) => Err(format!("{id:?} isn't an id")),
            (None, None) => Ok(()),
            _ => Err("it has an id without settings, or settings without an id".to_string()),
        }
    }

    /// The order placements are kept in: by z, then x, then kind, then the rest as written.
    pub fn order(&self, other: &Self) -> Ordering {
        self.z()
            .total_cmp(&other.z())
            .then(self.x().total_cmp(&other.x()))
            .then(self.kind.cmp(&other.kind))
            .then_with(|| line(self).cmp(&line(other)))
    }
}

fn line(p: &Placement) -> String {
    serde_json::to_string(p).expect("a placement is JSON")
}

/// Placements as a file: a line each, in order.
pub fn write_lines(placements: &[Placement]) -> Vec<u8> {
    let mut sorted: Vec<&Placement> = placements.iter().collect();
    sorted.sort_by(|a, b| a.order(b));
    let mut out = Vec::new();
    for p in sorted {
        out.extend_from_slice(line(p).as_bytes());
        out.push(b'\n');
    }
    out
}

/// Reads placements from a file, a line each, each checked. `name` is for errors.
pub fn read_lines(bytes: &[u8], name: &str) -> Result<Vec<Placement>, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Invalid(name.to_string(), "isn't UTF-8".to_string()))?;
    let mut out = Vec::new();
    for (n, l) in text.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        let at = format!("{name}:{}", n + 1);
        let p: Placement = serde_json::from_str(l).map_err(|e| Error::Json(at.clone(), e))?;
        p.check().map_err(|why| Error::Invalid(at, why))?;
        out.push(p);
    }
    Ok(out)
}

/// A Land's placements, by the chunk they stand in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placements {
    chunks: BTreeMap<(i32, i32), Vec<Placement>>,
    /// The chunks changed since they were read or saved.
    dirty: BTreeSet<(i32, i32)>,
}

impl Placements {
    /// The placements in chunk (cx, cz), in no set order.
    pub fn chunk(&self, cx: i32, cz: i32) -> &[Placement] {
        self.chunks.get(&(cx, cz)).map_or(&[], Vec::as_slice)
    }

    /// Chunk (cx, cz)'s placements to change, marked changed. Each has to stay in the chunk.
    pub fn chunk_mut(&mut self, cx: i32, cz: i32) -> &mut Vec<Placement> {
        self.dirty.insert((cx, cz));
        self.chunks.entry((cx, cz)).or_default()
    }

    /// Adds a placement, checked, to the chunk it stands in.
    pub fn add(&mut self, p: Placement) -> Result<(), String> {
        p.check()?;
        let (cx, cz) = p.chunk();
        self.chunk_mut(cx, cz).push(p);
        Ok(())
    }

    /// The chunks that have placements, in order.
    pub fn chunks(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.chunks.iter().filter(|(_, v)| !v.is_empty()).map(|(k, _)| *k)
    }

    /// Every placement, chunk by chunk.
    pub fn all(&self) -> impl Iterator<Item = &Placement> {
        self.chunks.values().flatten()
    }

    pub fn len(&self) -> usize {
        self.chunks.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn changed(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Chunk (cx, cz)'s placements of Land `land` in `folder`, read alone; none where it has no
    /// file.
    pub fn read_chunk(folder: &Folder, land: &str, cx: i32, cz: i32) -> Result<Vec<Placement>, Error> {
        Self::read_chunk_in(folder, &format!("lands/{land}/placements"), cx, cz)
    }

    /// Chunk (cx, cz)'s placements in folder `dir` of `folder`, read alone; none where it has no
    /// file.
    pub fn read_chunk_in(folder: &Folder, dir: &str, cx: i32, cz: i32) -> Result<Vec<Placement>, Error> {
        let path = format!("{dir}/{cx}_{cz}.jsonl");
        let Some(bytes) = folder.read(&path)? else {
            return Ok(Vec::new());
        };
        let placements = read_lines(&bytes, &path)?;
        if let Some(p) = placements.iter().find(|p| p.chunk() != (cx, cz)) {
            return Err(Error::Invalid(
                path,
                format!("holds a {} at {:?}, outside its chunk", p.kind, p.at),
            ));
        }
        Ok(placements)
    }

    pub(crate) fn read(folder: &Folder, dir: &str) -> Result<Self, Error> {
        let mut out = Placements::default();
        for file in folder.files(dir)? {
            let path = format!("{dir}/{file}");
            let at = file
                .strip_suffix(".jsonl")
                .and_then(crate::land::chunk_coords)
                .ok_or_else(|| Error::Name(path.clone()))?;
            let bytes = folder.read(&path)?.expect("a file just listed is there");
            let placements = read_lines(&bytes, &path)?;
            if let Some(p) = placements.iter().find(|p| p.chunk() != at) {
                return Err(Error::Invalid(
                    path,
                    format!("holds a {} at {:?}, outside its chunk", p.kind, p.at),
                ));
            }
            out.chunks.insert(at, placements);
        }
        Ok(out)
    }

    pub(crate) fn write(&mut self, folder: &Folder, dir: &str) -> Result<(), Error> {
        for &(cx, cz) in &self.dirty {
            let path = format!("{dir}/{cx}_{cz}.jsonl");
            let placements = self.chunks.get(&(cx, cz)).map_or(&[][..], Vec::as_slice);
            if let Some(p) = placements.iter().find(|p| p.chunk() != (cx, cz)) {
                return Err(Error::Invalid(
                    path,
                    format!("would hold a {} at {:?}, outside its chunk", p.kind, p.at),
                ));
            }
            if placements.is_empty() {
                folder.remove(&path)?;
            } else {
                folder.write(&path, &write_lines(placements))?;
            }
        }
        self.chunks.retain(|_, v| !v.is_empty());
        self.dirty.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tree(x: f64, z: f64) -> Placement {
        Placement::new("stock-objects:b0mt8cr7", x, z)
    }

    #[test]
    fn lines_round_trip_in_order() {
        let mut chair = Placement::new("bfur0035", 12040.0, 18226.0);
        chair.at = vec![12040.0, 61.5, 18226.0];
        chair.by_hand = true;
        chair.blocking = Some(Blocking::Low);
        chair.id = Some("objpfz92".to_string());
        chair.settings = Some(
            json!({"template": "bfur0035", "plain": false})
                .as_object()
                .unwrap()
                .clone(),
        );
        let mut lifted = tree(12034.25, 18220.5);
        lifted.turn = 90.0;
        lifted.tilt = -12.5;
        lifted.spin = 270.0;
        lifted.lift = -1.5;
        lifted.scale = 1.2311444133449163;
        lifted.segments = 12;
        lifted.spots = Some(Spots {
            foot: [0.0, 0.0, -2.5],
            top: [0.0, 1.0, 2.0],
        });
        let bytes = write_lines(&[chair.clone(), lifted.clone()]);
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(
            text,
            "{\"kind\":\"stock-objects:b0mt8cr7\",\"at\":[12034.25,18220.5],\"lift\":-1.5,\"turn\":90.0,\"tilt\":-12.5,\"spin\":270.0,\"scale\":1.2311444133449163,\"segments\":12,\"spots\":{\"foot\":[0.0,0.0,-2.5],\"top\":[0.0,1.0,2.0]}}\n\
             {\"kind\":\"bfur0035\",\"at\":[12040.0,61.5,18226.0],\"turn\":0.0,\"scale\":1.0,\"byHand\":true,\"blocking\":\"low\",\"id\":\"objpfz92\",\"settings\":{\"template\":\"bfur0035\",\"plain\":false}}\n"
        );
        assert_eq!(read_lines(&bytes, "x").unwrap(), vec![lifted, chair]);
    }

    #[test]
    fn bad_placements_are_refused() {
        let ok = tree(1.0, 2.0);
        assert!(ok.check().is_ok());
        let cases = [
            Placement {
                kind: String::new(),
                ..ok.clone()
            },
            Placement {
                at: vec![1.0],
                ..ok.clone()
            },
            Placement {
                at: vec![1.1, 2.0],
                ..ok.clone()
            },
            Placement {
                at: vec![f64::NAN, 2.0],
                ..ok.clone()
            },
            Placement {
                lift: 9.0,
                ..ok.clone()
            },
            Placement {
                lift: 1.0,
                at: vec![1.0, 2.0, 3.0],
                ..ok.clone()
            },
            Placement {
                turn: 360.0,
                ..ok.clone()
            },
            Placement {
                turn: 1.0,
                ..ok.clone()
            },
            Placement {
                tilt: 181.0,
                ..ok.clone()
            },
            Placement {
                tilt: f64::NAN,
                ..ok.clone()
            },
            Placement {
                spin: 360.0,
                ..ok.clone()
            },
            Placement {
                segments: 0,
                ..ok.clone()
            },
            Placement {
                segments: 257,
                ..ok.clone()
            },
            Placement {
                spots: Some(Spots {
                    foot: [0.0, 0.0, -40.0],
                    top: [0.0; 3],
                }),
                ..ok.clone()
            },
            Placement {
                spots: Some(Spots {
                    foot: [0.0; 3],
                    top: [f64::NAN, 0.0, 0.0],
                }),
                ..ok.clone()
            },
            Placement {
                spin: -1.0,
                ..ok.clone()
            },
            Placement {
                scale: 0.0,
                ..ok.clone()
            },
            Placement {
                id: Some("a".to_string()),
                ..ok.clone()
            },
            Placement {
                settings: Some(Map::new()),
                ..ok.clone()
            },
            Placement {
                id: Some("A B".to_string()),
                settings: Some(Map::new()),
                ..ok.clone()
            },
        ];
        for bad in cases {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        assert!(matches!(
            read_lines(
                b"{\"kind\":\"k\",\"at\":[0,0],\"turn\":0,\"scale\":1,\"x\":1}",
                "f"
            ),
            Err(Error::Json(..))
        ));
        assert!(matches!(
            read_lines(b"{\"kind\":\"k\",\"at\":[0,0],\"turn\":7,\"scale\":1}", "f"),
            Err(Error::Invalid(..))
        ));
        assert!(matches!(read_lines(&[0xff], "f"), Err(Error::Invalid(..))));
        assert!(read_lines(b"\n\n", "f").unwrap().is_empty());
    }

    #[test]
    fn chunks_go_by_where_they_stand() {
        assert_eq!(tree(0.0, 4095.75).chunk(), (0, 0));
        assert_eq!(tree(4096.0, -0.25).chunk(), (1, -1));
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        let mut p = Placements::default();
        p.add(tree(5.0, 5.0)).unwrap();
        p.add(tree(-5.0, 5.0)).unwrap();
        assert!(p.add(tree(0.1, 0.0)).is_err());
        p.write(&f, "places").unwrap();
        assert_eq!(f.files("places").unwrap(), vec!["-1_0.jsonl", "0_0.jsonl"]);
        let mut back = Placements::read(&f, "places").unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back.chunk(-1, 0)[0].x(), -5.0);
        assert!(!back.changed());

        // A placement moved out of its chunk isn't written there.
        back.chunk_mut(0, 0)[0].at = vec![5000.0, 5.0];
        assert!(back.write(&f, "places").is_err());
        back.chunk_mut(0, 0).clear();
        back.write(&f, "places").unwrap();
        assert_eq!(f.files("places").unwrap(), vec!["-1_0.jsonl"]);
        assert_eq!(back.all().count(), 1);

        // Nor read from one.
        f.write("places/3_0.jsonl", &write_lines(&[tree(5.0, 5.0)]))
            .unwrap();
        assert!(matches!(Placements::read(&f, "places"), Err(Error::Invalid(..))));
        f.remove("places/3_0.jsonl").unwrap();
        f.write("places/x.jsonl", b"").unwrap();
        assert!(matches!(Placements::read(&f, "places"), Err(Error::Name(..))));
    }

    #[test]
    fn present_goes_by_the_flags_a_character_has() {
        let of = |present: Value| {
            let settings = serde_json::json!({ "present": present });
            Present::of(settings.as_object().unwrap()).unwrap()
        };
        let there =
            |p: &Present, flags: &[&str]| p.for_one_with(&flags.iter().map(|f| f.to_string()).collect());
        let p = of(serde_json::json!({"if": ["a", "b"], "unless": ["c"]})).unwrap();
        assert!(there(&p, &["a", "b", "d"]));
        assert!(!there(&p, &["a"]), "it wants both");
        assert!(!there(&p, &["a", "b", "c"]));
        assert!(there(&of(serde_json::json!({"unless": ["c"]})).unwrap(), &[]));
        assert!(Present::of(&Map::new()).is_none(), "there for everyone");
        for (bad, why) in [
            (serde_json::json!({}), "names no flag, switch or fight"),
            (serde_json::json!({"if": [""]}), "empty flag"),
            (serde_json::json!({"if": ["a"], "unless": ["a"]}), "never present"),
            (serde_json::json!({"when": ["a"]}), "unknown field"),
            (serde_json::json!("a"), "isn't one"),
        ] {
            let said = of(bad).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }

    #[test]
    fn present_goes_by_its_copy_s_switches_and_a_unit_s_fight() {
        let of = |present: Value| {
            let settings = serde_json::json!({ "present": present });
            Present::of(settings.as_object().unwrap()).unwrap()
        };
        let there = |p: &Present, flags: &[String]| p.for_one_with(&flags.iter().cloned().collect());
        let gate = of(serde_json::json!({"off": ["raised"]})).unwrap();
        assert!(there(&gate, &[]));
        assert!(!there(&gate, &[switch_flag("raised")]), "gone once it's raised");
        let plank = of(serde_json::json!({"on": ["lowered"], "if": ["a"]})).unwrap();
        assert!(!there(&plank, &[switch_flag("lowered")]), "and the flag too");
        assert!(there(&plank, &[switch_flag("lowered"), "a".into()]));
        let door = of(serde_json::json!({"during": "boss"})).unwrap();
        assert!(!there(&door, &[]));
        assert!(there(&door, &[fight_flag("boss")]));
        for (bad, why) in [
            (serde_json::json!({"on": [""]}), "empty switch"),
            (serde_json::json!({"on": ["x"], "off": ["x"]}), "both on and off"),
        ] {
            let said = of(bad).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }
}
