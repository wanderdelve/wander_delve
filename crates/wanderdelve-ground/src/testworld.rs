//! Worlds for tests: the Go server's fixture worlds (game-server/internal/worlds/testdata), read as
//! they are or copied into a temp dir and changed, and objects placed by hand into plate files, as
//! its placetest package writes them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use wanderdelve_world::files::Files;

use crate::Ground;

/// A path under the Go server's testdata.
pub(crate) fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

/// The fixture world's ground, read where it is.
pub(crate) fn fixture_ground() -> Ground {
    Ground::new(Arc::new(Files::open(&testdata("world")).unwrap()), "main")
        .with_biomes(crate::Biomes::stock())
}

/// The files of a world folder under testdata, by their names in it.
pub(crate) fn world_files(name: &str) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel, std::fs::read(&path).unwrap());
        }
    }
    let root = testdata(name);
    let mut out = BTreeMap::new();
    walk(&root, &root, &mut out);
    out
}

/// A world of `files`, written into a temp dir, and its main continent's ground. The dir goes when
/// the first is dropped.
pub(crate) fn ground_of(files: &BTreeMap<String, Vec<u8>>) -> (TempDir, Ground) {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    let ground =
        Ground::new(Arc::new(Files::open(dir.path()).unwrap()), "main").with_biomes(crate::Biomes::stock());
    (dir, ground)
}

/// testdata/world.mjs's heightAt.
pub(crate) fn height_at_fixture(x: f64, z: f64) -> f64 {
    let mut h = 20.0 + 15.0 * (x / 180.0).sin() + 10.0 * (z / 140.0).cos();
    if x > 600.0 {
        h += ((x - 600.0) * 3.0).min(60.0);
    }
    let d = (x - 300.0).hypot(z - 300.0);
    if d < 110.0 {
        h -= 25.0 * (1.0 - d / 110.0);
    }
    (h * 4.0 + 0.5).floor() / 4.0 // as JavaScript rounds
}

pub(crate) fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

const DIGIT_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const TILE_FT: f64 = 512.0;
const PLATE_TILES: i64 = 8;
const HAND: i64 = 1;
const ABSOLUTE: i64 = 2;
const SETTINGS: i64 = 4;
const LIFT_OFFSET: i64 = 32;
const LEVEL_OFFSET: i64 = 32768;
const SCALE_ZERO: f64 = 30.0;
const SCALE_STEPS: f64 = 15.0;
const TURN_STEPS: f64 = 64.0;

/// A tree or object placed by hand. y, when it's given, is the height it stands at; without it, it
/// stands on the ground.
#[derive(Debug, Clone, Default)]
pub(crate) struct Object {
    pub(crate) kind: String,
    pub(crate) x: f64,
    pub(crate) z: f64,
    pub(crate) y: Option<f64>,
    pub(crate) yaw: f64,
    pub(crate) scale: f64,
    /// With settings of its own, its id, 8 characters, and its settings' JSON.
    pub(crate) id: String,
    pub(crate) settings: String,
}

fn digits(mut n: i64, count: usize) -> String {
    let mut out = vec![0u8; count];
    for k in (0..count).rev() {
        out[k] = DIGIT_CHARS[n.rem_euclid(64) as usize];
        n /= 64;
    }
    String::from_utf8(out).unwrap()
}

impl Object {
    /// Its placement, as an `o` line keeps it, naming kind `kind`.
    fn placement(&self, kind: i64) -> String {
        let (tx, tz) = ((self.x / TILE_FT).floor(), (self.z / TILE_FT).floor());
        let scale = if self.scale == 0.0 { 1.0 } else { self.scale };
        let turn = (((self.yaw * TURN_STEPS / (2.0 * std::f64::consts::PI)).round() as i64) % 64 + 64) % 64;
        let mut flags = HAND;
        if self.y.is_some() {
            flags |= ABSOLUTE;
        }
        if !self.id.is_empty() {
            flags |= SETTINGS;
        }
        let at = |v: f64, t: f64| (((v - t * TILE_FT) * 4.0).round() as i64).clamp(0, TILE_FT as i64 * 4 - 1);
        let mut s = digits(at(self.x, tx), 2)
            + &digits(at(self.z, tz), 2)
            + &digits(kind, 2)
            + &digits(turn, 1)
            + &digits(
                ((SCALE_ZERO + SCALE_STEPS * scale.log2()).round() as i64).clamp(0, 63),
                1,
            )
            + &digits(flags, 1);
        match self.y {
            Some(y) => s += &digits((y * 4.0).round() as i64 + LEVEL_OFFSET, 3),
            None => s += &digits(LIFT_OFFSET, 1),
        }
        s + &self.id
    }

    fn tile(&self) -> (i64, i64) {
        (
            (self.x / TILE_FT).floor() as i64,
            (self.z / TILE_FT).floor() as i64,
        )
    }
}

/// Plate file `plate` with `objects` placed in it too, each after those its tile has, in a tile the
/// plate gives no lines yet in a tile of its own (placetest.Into).
pub(crate) fn place_into(plate: &str, objects: &[Object]) -> String {
    let mut lines: Vec<String> = plate
        .trim_end_matches('\n')
        .split('\n')
        .map(String::from)
        .collect();
    let head: Vec<&str> = lines[0].split_whitespace().collect();
    assert!(head.len() == 4 && head[0] == "plate", "not a plate file");
    let (px, pz): (i64, i64) = (head[2].parse().unwrap(), head[3].parse().unwrap());
    let mut kinds: Vec<String> = Vec::new();
    let mut kline = None;
    for (n, line) in lines.iter().enumerate() {
        if let Some(rest) = line.strip_prefix("k ") {
            kinds = rest.split_whitespace().map(String::from).collect();
            kline = Some(n);
        }
    }
    let mut by_tile: BTreeMap<i64, Vec<&Object>> = BTreeMap::new();
    for o in objects {
        let (tx, tz) = o.tile();
        assert!(
            tx.div_euclid(PLATE_TILES) == px && tz.div_euclid(PLATE_TILES) == pz,
            "{} at {}, {} isn't in plate {px},{pz}",
            o.kind,
            o.x,
            o.z
        );
        by_tile
            .entry((tz - pz * PLATE_TILES) * PLATE_TILES + tx - px * PLATE_TILES)
            .or_default()
            .push(o);
    }
    for (index, objects) in by_tile {
        let mut added = String::new();
        let mut details = Vec::new();
        for o in objects {
            if !o.id.is_empty() {
                details.push(format!("d {} {}", o.id, o.settings));
            }
            let kind = match kinds.iter().position(|k| *k == o.kind) {
                Some(n) => n,
                None => {
                    kinds.push(o.kind.clone());
                    kinds.len() - 1
                }
            };
            added += &o.placement(kind as i64);
        }
        let tile = format!("tile {index}");
        let start = match lines.iter().rposition(|l| *l == tile) {
            Some(n) => n,
            None => {
                lines.push(tile);
                lines.len() - 1
            }
        };
        let end = (start + 1..lines.len())
            .find(|&n| lines[n].starts_with("tile ") || lines[n].is_empty())
            .unwrap_or(lines.len());
        let oline = match (start + 1..end).rev().find(|&n| lines[n].starts_with("o ")) {
            Some(oline) => {
                lines[oline] += &added;
                oline
            }
            None => {
                lines.insert(end, format!("o {added}"));
                end
            }
        };
        for (k, d) in details.into_iter().enumerate() {
            lines.insert(oline + 1 + k, d);
        }
    }
    let kline2 = format!("k {}", kinds.join(" "));
    match kline {
        Some(n) => lines[n] = kline2,
        None if !kinds.is_empty() => lines.insert(1, kline2),
        None => {}
    }
    lines.join("\n") + "\n"
}
