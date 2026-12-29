//! A Land's cave networks: each one's air (`caves/<network>.voxels`), in 4 ft voxels, the objects
//! placed in it (`caves/<network>.objects.jsonl`) and the decals laid on its rock
//! (`caves/<network>.decals.jsonl`), all from the network's origin, so moving a network changes only
//! its origin. The network's record, with its entrances, is a record of kind
//! `cave-networks`.

use crate::Error;
use crate::files::Folder;
use crate::grid::{self, HEADER, Layer};
use crate::placements::{Placement, read_lines, write_lines};
use crate::records::is_word;
use std::collections::{BTreeMap, BTreeSet};

/// A voxel's side, feet.
pub const VOXEL_FT: i32 = 4;
/// The most columns a network's box may have: 8,192 ft square.
pub const MOST_COLUMNS: usize = 2048 * 2048;

/// A run of air in a column, with rock under and over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Its floor, voxels over the box's bottom.
    pub floor: u16,
    /// Its height, voxels.
    pub height: u16,
    /// Open to the sky, where an entrance was carved up through the ground.
    pub open: bool,
}

/// A network's air.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voxels {
    /// Its origin in the Land, feet: x and z multiples of 8, y of 4.
    pub origin: [i32; 3],
    /// Its box from the origin, feet, multiples of 4: the low corner (x, y, z) and the high one.
    pub low: [i32; 3],
    pub high: [i32; 3],
    /// Each 4 ft column's spans, lowest first, row by row from the north.
    pub columns: Vec<Vec<Span>>,
}

impl Voxels {
    /// No air, in a box.
    pub fn empty(origin: [i32; 3], low: [i32; 3], high: [i32; 3]) -> Self {
        let mut v = Voxels {
            origin,
            low,
            high,
            columns: Vec::new(),
        };
        let (w, d) = v.size();
        v.columns = vec![Vec::new(); w * d];
        v
    }

    /// Its columns across and down.
    pub fn size(&self) -> (usize, usize) {
        let n = |a: i32, b: i32| usize::try_from((b - a) / VOXEL_FT).unwrap_or(0);
        (n(self.low[0], self.high[0]), n(self.low[2], self.high[2]))
    }

    /// What's wrong with it, if anything.
    pub fn check(&self) -> Result<(), String> {
        let [ox, oy, oz] = self.origin;
        if ox % 8 != 0 || oz % 8 != 0 || oy % VOXEL_FT != 0 {
            return Err(format!(
                "its origin {:?} isn't on the 8 ft grid, 4 ft up",
                self.origin
            ));
        }
        if self.low.iter().chain(&self.high).any(|v| v % VOXEL_FT != 0)
            || (0..3).any(|i| self.low[i] >= self.high[i])
        {
            return Err(format!(
                "its box {:?} to {:?} isn't one in whole voxels",
                self.low, self.high
            ));
        }
        let (w, d) = self.size();
        if w.saturating_mul(d) > MOST_COLUMNS {
            return Err(format!("its box is {w} by {d} columns, more than {MOST_COLUMNS}"));
        }
        if self.columns.len() != w * d {
            return Err(format!(
                "it has {} columns, not its box's {}",
                self.columns.len(),
                w * d
            ));
        }
        let tall = (self.high[1] - self.low[1]) / VOXEL_FT;
        for (i, spans) in self.columns.iter().enumerate() {
            if spans.len() > usize::from(u8::MAX) {
                return Err(format!("column {i} has more than 255 spans"));
            }
            let mut above = 0i32;
            for (k, s) in spans.iter().enumerate() {
                let (floor, top) = (i32::from(s.floor), i32::from(s.floor) + i32::from(s.height));
                let rock_under = k == 0 || floor > above;
                if s.height == 0 || !rock_under || top > tall {
                    return Err(format!(
                        "column {i}'s spans overlap, touch, are empty or leave the box"
                    ));
                }
                above = top;
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = grid::header(Layer::Voxels, false, 0, 0);
        for v in self.origin.iter().chain(&self.low).chain(&self.high) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for spans in &self.columns {
            out.push(u8::try_from(spans.len()).expect("checked: at most 255 spans"));
            for s in spans {
                out.extend_from_slice(&s.floor.to_le_bytes());
                out.extend_from_slice(&s.height.to_le_bytes());
                out.extend_from_slice(&u16::from(s.open).to_le_bytes());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8], name: &str) -> Result<Self, Error> {
        let bad = |why: String| Error::Invalid(name.to_string(), why);
        let (one, body) = grid::read_header(bytes, name, Layer::Voxels, 0, 0)?;
        if one || body.len() < 36 {
            return Err(bad("isn't a voxels file".to_string()));
        }
        let int = |i: usize| i32::from_le_bytes(body[i * 4..i * 4 + 4].try_into().expect("4 bytes"));
        let mut v = Voxels {
            origin: [int(0), int(1), int(2)],
            low: [int(3), int(4), int(5)],
            high: [int(6), int(7), int(8)],
            columns: Vec::new(),
        };
        let (w, d) = v.size();
        if w.saturating_mul(d) > MOST_COLUMNS {
            return Err(bad(format!(
                "its box is {w} by {d} columns, more than {MOST_COLUMNS}"
            )));
        }
        let mut at = 36;
        let short = || bad(format!("ends partway, {} bytes in", HEADER + body.len()));
        for _ in 0..w * d {
            let n = usize::from(*body.get(at).ok_or_else(short)?);
            at += 1;
            let raw = body.get(at..at + n * 6).ok_or_else(short)?;
            at += n * 6;
            let mut spans = Vec::with_capacity(n);
            for s in raw.as_chunks::<6>().0 {
                let open = u16::from_le_bytes([s[4], s[5]]);
                if open > 1 {
                    return Err(bad("has a span neither open nor closed".to_string()));
                }
                spans.push(Span {
                    floor: u16::from_le_bytes([s[0], s[1]]),
                    height: u16::from_le_bytes([s[2], s[3]]),
                    open: open == 1,
                });
            }
            v.columns.push(spans);
        }
        if at != body.len() {
            return Err(bad(format!("holds {} bytes past its columns", body.len() - at)));
        }
        v.check().map_err(bad)?;
        Ok(v)
    }
}

/// A cave network: its air, and the objects placed in it, from its origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Cave {
    pub voxels: Voxels,
    pub objects: Vec<Placement>,
    pub decals: Vec<Decal>,
}

/// The kinds of mark a decal can be.
pub const DECAL_MARKS: [&str; 8] = [
    "seams", "runes", "fungus", "embers", "cracks", "soot", "damp", "moss",
];

/// A decal laid on a network's rock: a mark of one of `DECAL_MARKS`, its picture as the surface it
/// lies on, a floor, wall or ceiling, draws that kind. `at` is the middle of its box, from the
/// network's origin; it faces `facing`, into the rock, its picture's top toward `up`, and it's
/// `size` feet across and up its picture. Its box reaches as far into and out of the rock as half
/// its smaller side, and a foot more. One the editor's fill placed says nothing of `byHand`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decal {
    pub id: String,
    pub mark: String,
    pub at: [f64; 3],
    pub facing: [f64; 3],
    pub up: [f64; 3],
    pub size: [f64; 2],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
}

impl Decal {
    /// Why it can't be kept, if it can't.
    pub fn check(&self) -> Result<(), String> {
        if !is_word(&self.id) {
            return Err(format!("decal id {:?} isn't a word", self.id));
        }
        if !DECAL_MARKS.contains(&self.mark.as_str()) {
            return Err(format!(
                "decal {} is a {:?}, not one of {}",
                self.id,
                self.mark,
                DECAL_MARKS.join(", ")
            ));
        }
        let finite = |v: &[f64]| v.iter().all(|n| n.is_finite());
        if !finite(&self.at) || !finite(&self.facing) || !finite(&self.up) {
            return Err(format!("decal {} isn't all numbers", self.id));
        }
        let length = |v: &[f64; 3]| v.iter().map(|n| n * n).sum::<f64>().sqrt();
        if length(&self.facing) < 1e-6 || length(&self.up) < 1e-6 {
            return Err(format!("decal {} faces no way", self.id));
        }
        if !self.size.iter().all(|s| s.is_finite() && *s > 0.0 && *s <= 64.0) {
            return Err(format!("decal {}'s size is 0 to 64 ft each way", self.id));
        }
        Ok(())
    }
}

/// Decals as a file, a line each, in order of id, numbers to a hundredth of a foot.
fn write_decals(decals: &[Decal]) -> Vec<u8> {
    let mut sorted: Vec<&Decal> = decals.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out = Vec::new();
    let round = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
    for d in sorted {
        let mut d = d.clone();
        d.at = d.at.map(round);
        d.facing = d.facing.map(round);
        d.up = d.up.map(round);
        d.size = d.size.map(round);
        out.extend_from_slice(serde_json::to_string(&d).expect("a decal writes").as_bytes());
        out.push(b'\n');
    }
    out
}

/// Decals from a file, a line each, each checked. `name` is for errors.
fn read_decals(bytes: &[u8], name: &str) -> Result<Vec<Decal>, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Invalid(name.to_string(), "isn't UTF-8".to_string()))?;
    let mut out = Vec::new();
    for (n, l) in text.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        let at = format!("{name}:{}", n + 1);
        let d: Decal = serde_json::from_str(l).map_err(|e| Error::Json(at.clone(), e))?;
        d.check().map_err(|why| Error::Invalid(at, why))?;
        out.push(d);
    }
    Ok(out)
}

/// A Land's cave networks, by slug.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Caves {
    nets: BTreeMap<String, Cave>,
    dirty: BTreeSet<String>,
    gone: BTreeSet<String>,
}

impl Caves {
    pub fn get(&self, net: &str) -> Option<&Cave> {
        self.nets.get(net)
    }

    /// A network to change, marked changed.
    pub fn get_mut(&mut self, net: &str) -> Option<&mut Cave> {
        let cave = self.nets.get_mut(net)?;
        self.dirty.insert(net.to_string());
        Some(cave)
    }

    /// Puts a network in, in place of any with its slug.
    pub fn insert(&mut self, net: &str, cave: Cave) -> Result<(), Error> {
        if !is_word(net) {
            return Err(Error::Name(net.to_string()));
        }
        self.nets.insert(net.to_string(), cave);
        self.dirty.insert(net.to_string());
        self.gone.remove(net);
        Ok(())
    }

    pub fn remove(&mut self, net: &str) -> Option<Cave> {
        let out = self.nets.remove(net)?;
        self.dirty.remove(net);
        self.gone.insert(net.to_string());
        Some(out)
    }

    /// The networks' slugs, in order.
    pub fn nets(&self) -> impl Iterator<Item = &str> {
        self.nets.keys().map(String::as_str)
    }

    pub fn changed(&self) -> bool {
        !self.dirty.is_empty() || !self.gone.is_empty()
    }

    pub(crate) fn read(folder: &Folder, dir: &str) -> Result<Self, Error> {
        let mut out = Caves::default();
        let files = folder.files(dir)?;
        for file in &files {
            let path = format!("{dir}/{file}");
            if let Some(net) = file.strip_suffix(".voxels") {
                if !is_word(net) {
                    return Err(Error::Name(path));
                }
                let voxels =
                    Voxels::decode(&folder.read(&path)?.expect("a file just listed is there"), &path)?;
                let objects_path = format!("{dir}/{net}.objects.jsonl");
                let objects = match folder.read(&objects_path)? {
                    Some(bytes) => read_lines(&bytes, &objects_path)?,
                    None => Vec::new(),
                };
                let decals_path = format!("{dir}/{net}.decals.jsonl");
                let decals = match folder.read(&decals_path)? {
                    Some(bytes) => read_decals(&bytes, &decals_path)?,
                    None => Vec::new(),
                };
                out.nets.insert(
                    net.to_string(),
                    Cave {
                        voxels,
                        objects,
                        decals,
                    },
                );
            } else if let Some(net) = file
                .strip_suffix(".objects.jsonl")
                .or_else(|| file.strip_suffix(".decals.jsonl"))
            {
                if !files.contains(&format!("{net}.voxels")) {
                    return Err(Error::Invalid(path, "is for a network with no air".to_string()));
                }
            } else {
                return Err(Error::Name(path));
            }
        }
        Ok(out)
    }

    pub(crate) fn write(&mut self, folder: &Folder, dir: &str) -> Result<(), Error> {
        for net in &self.gone {
            folder.remove(&format!("{dir}/{net}.voxels"))?;
            folder.remove(&format!("{dir}/{net}.objects.jsonl"))?;
            folder.remove(&format!("{dir}/{net}.decals.jsonl"))?;
        }
        for net in &self.dirty {
            let cave = &self.nets[net];
            cave.voxels
                .check()
                .map_err(|why| Error::Invalid(format!("{dir}/{net}.voxels"), why))?;
            let objects_path = format!("{dir}/{net}.objects.jsonl");
            if let Some(Err(why)) = cave.objects.iter().map(Placement::check).find(Result::is_err) {
                return Err(Error::Invalid(objects_path, why));
            }
            folder.write(&format!("{dir}/{net}.voxels"), &cave.voxels.encode())?;
            if cave.objects.is_empty() {
                folder.remove(&objects_path)?;
            } else {
                folder.write(&objects_path, &write_lines(&cave.objects))?;
            }
            let decals_path = format!("{dir}/{net}.decals.jsonl");
            if let Some(Err(why)) = cave.decals.iter().map(Decal::check).find(Result::is_err) {
                return Err(Error::Invalid(decals_path, why));
            }
            if cave.decals.is_empty() {
                folder.remove(&decals_path)?;
            } else {
                folder.write(&decals_path, &write_decals(&cave.decals))?;
            }
        }
        self.dirty.clear();
        self.gone.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine() -> Voxels {
        let mut v = Voxels::empty([13848, 76, 12968], [0, 0, 0], [16, 40, 8]);
        v.columns[0] = vec![
            Span {
                floor: 0,
                height: 3,
                open: false,
            },
            Span {
                floor: 5,
                height: 5,
                open: true,
            },
        ];
        v.columns[7] = vec![Span {
            floor: 2,
            height: 1,
            open: false,
        }];
        v
    }

    #[test]
    fn voxels_round_trip() {
        let v = mine();
        assert_eq!(v.size(), (4, 2));
        v.check().unwrap();
        let bytes = v.encode();
        assert_eq!(bytes.len(), HEADER + 36 + 8 + 3 * 6);
        assert_eq!(Voxels::decode(&bytes, "x").unwrap(), v);
    }

    #[test]
    fn bad_voxels_are_refused() {
        let ok = mine();
        let spans = |s: Vec<Span>| {
            let mut v = ok.clone();
            v.columns[1] = s;
            v
        };
        let s = |floor, height| Span {
            floor,
            height,
            open: false,
        };
        let cases = [
            Voxels {
                origin: [4, 0, 0],
                ..ok.clone()
            },
            Voxels {
                origin: [0, 2, 0],
                ..ok.clone()
            },
            Voxels {
                high: [16, 40, 6],
                ..ok.clone()
            },
            Voxels {
                high: [0, 40, 8],
                ..ok.clone()
            },
            Voxels {
                columns: vec![],
                ..ok.clone()
            },
            spans(vec![s(0, 0)]),
            spans(vec![s(0, 2), s(2, 1)]),
            spans(vec![s(3, 2), s(0, 1)]),
            spans(vec![s(8, 3)]),
        ];
        for bad in cases {
            assert!(bad.check().is_err(), "{bad:?}");
            if bad.columns.len() == bad.size().0 * bad.size().1 && bad.columns.iter().all(|c| c.len() < 256) {
                assert!(Voxels::decode(&bad.encode(), "x").is_err(), "{bad:?}");
            }
        }
        let bytes = ok.encode();
        assert!(Voxels::decode(&bytes[..bytes.len() - 1], "x").is_err());
        let mut long = bytes.clone();
        long.push(0);
        assert!(Voxels::decode(&long, "x").is_err());
        let mut open = bytes;
        let last = open.len() - 2;
        open[last] = 2;
        assert!(Voxels::decode(&open, "x").is_err());
        let huge = Voxels {
            high: [1 << 20, 40, 1 << 20],
            ..ok.clone()
        };
        assert!(huge.check().is_err());
        assert!(Voxels::decode(&huge.encode(), "x").is_err());
    }

    #[test]
    fn networks_round_trip_with_their_objects() {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        let mut caves = Caves::default();
        let lamp = Placement::new("stock-objects:bcave019", 12.0, 4.0);
        caves
            .insert(
                "old-mine",
                Cave {
                    decals: Vec::new(),
                    voxels: mine(),
                    objects: vec![lamp.clone()],
                },
            )
            .unwrap();
        caves
            .insert(
                "den",
                Cave {
                    decals: Vec::new(),
                    voxels: Voxels::empty([0, 0, 0], [0, 0, 0], [4, 4, 4]),
                    objects: vec![],
                },
            )
            .unwrap();
        assert!(
            caves
                .insert("Bad Name", caves.get("den").unwrap().clone())
                .is_err()
        );
        caves.write(&f, "caves").unwrap();
        assert_eq!(
            f.files("caves").unwrap(),
            vec!["den.voxels", "old-mine.objects.jsonl", "old-mine.voxels"]
        );
        let mut back = Caves::read(&f, "caves").unwrap();
        assert_eq!(back.nets().collect::<Vec<_>>(), vec!["den", "old-mine"]);
        assert_eq!(back.get("old-mine").unwrap().objects, vec![lamp]);
        assert!(!back.changed());

        back.get_mut("old-mine").unwrap().objects.clear();
        back.remove("den").unwrap();
        back.write(&f, "caves").unwrap();
        assert_eq!(f.files("caves").unwrap(), vec!["old-mine.voxels"]);

        f.write("caves/ghost.objects.jsonl", b"").unwrap();
        assert!(matches!(Caves::read(&f, "caves"), Err(Error::Invalid(..))));
        f.remove("caves/ghost.objects.jsonl").unwrap();
        f.write("caves/notes.txt", b"").unwrap();
        assert!(matches!(Caves::read(&f, "caves"), Err(Error::Name(..))));
        f.remove("caves/notes.txt").unwrap();

        back.get_mut("old-mine").unwrap().voxels.columns.pop();
        assert!(back.write(&f, "caves").is_err());
    }

    fn seam(id: &str) -> Decal {
        Decal {
            id: id.into(),
            mark: "seams".into(),
            at: [10.123_456, 2.0, 4.0],
            facing: [0.0, -1.0, 0.0],
            up: [0.0, 0.0, -1.0],
            size: [6.0, 4.0],
            by_hand: false,
        }
    }

    #[test]
    fn networks_round_trip_with_their_decals_to_a_hundredth_of_a_foot() {
        let dir = tempfile::tempdir().unwrap();
        let f = Folder::open(dir.path()).unwrap();
        let mut caves = Caves::default();
        let placed = Decal {
            by_hand: true,
            mark: "runes".into(),
            ..seam("a1")
        };
        let cave = Cave {
            voxels: mine(),
            objects: Vec::new(),
            decals: vec![seam("b2"), placed.clone()],
        };
        caves.insert("old-mine", cave).unwrap();
        caves.write(&f, "caves").unwrap();
        assert_eq!(
            f.files("caves").unwrap(),
            vec!["old-mine.decals.jsonl", "old-mine.voxels"]
        );
        let text = String::from_utf8(f.read("caves/old-mine.decals.jsonl").unwrap().unwrap()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(
            lines[0].contains(r#""id":"a1""#) && lines[0].contains(r#""byHand":true"#),
            "in order of id"
        );
        assert!(
            !lines[1].contains("byHand"),
            "the fill's say nothing of it: {}",
            lines[1]
        );
        assert!(lines[1].contains("[10.12,2.0,4.0]"), "{}", lines[1]);
        let back = Caves::read(&f, "caves").unwrap();
        let decals = &back.get("old-mine").unwrap().decals;
        assert_eq!(
            decals[0],
            Decal {
                at: [10.12, 2.0, 4.0],
                ..placed
            }
        );
        assert_eq!(decals[1].mark, "seams");

        // One of no kind there is, or facing no way, isn't kept or read.
        for bad in [
            Decal {
                mark: "graffiti".into(),
                ..seam("c3")
            },
            Decal {
                facing: [0.0; 3],
                ..seam("c3")
            },
            Decal {
                size: [0.0, 4.0],
                ..seam("c3")
            },
            Decal {
                id: "Not Word".into(),
                ..seam("c3")
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
            f.write("caves/old-mine.decals.jsonl", &write_decals(&[bad]))
                .unwrap();
            assert!(Caves::read(&f, "caves").is_err());
        }
        f.write("caves/ghost.decals.jsonl", b"").unwrap();
        f.remove("caves/old-mine.decals.jsonl").unwrap();
        assert!(
            matches!(Caves::read(&f, "caves"), Err(Error::Invalid(..))),
            "decals with no air"
        );
    }
}
