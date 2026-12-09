//! Grounds for tests, as the Go server's pathing tests have them: made-up ground worked out from
//! where you are, ground with slabs, stairs and a dock, and the Go server's fixture worlds
//! (game-server/internal/worlds/testdata), copied into a temp dir and changed, with objects placed
//! by hand into plate files as its placetest package writes them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tempfile::TempDir;
use wanderdelve_ground::{Entrance, Ground, Result, Sample, Way};
use wanderdelve_world::files::Files;

use crate::ground::{Keeper, KeptThing, MeshGround, NavGround, StrideGround, StructureGround, Wrap};
use crate::pathing::reaches;

/// A sample of ground at a height, with water at another, NaN for none.
pub fn sample(ground: f64, water: f64) -> Sample {
    Sample {
        ground,
        water,
        ..Default::default()
    }
}

/// Ground worked out from where you are: its height, and the water's (NaN for none). West of x 0 is
/// off the land.
pub struct GroundOf(Box<dyn Fn(f64, f64) -> (f64, f64) + Send + Sync>);

impl GroundOf {
    pub fn new(f: impl Fn(f64, f64) -> (f64, f64) + Send + Sync + 'static) -> GroundOf {
        GroundOf(Box::new(f))
    }
}

impl NavGround for GroundOf {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        if x < 0.0 {
            return Ok(None); // off the land
        }
        let (g, w) = (self.0)(x, z);
        Ok(Some(sample(g, w)))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

const NAN: f64 = f64::NAN;

/// A wall 250 ft high across x = 100 to 104, with a gap in it from z = 40 to 56.
pub fn gapped() -> GroundOf {
    GroundOf::new(|x, z| {
        if (100.0..104.0).contains(&x) && !(40.0..56.0).contains(&z) {
            return (300.0, NAN);
        }
        (50.0, NAN)
    })
}

/// A ledge 30 ft up east of x = 100, with a ramp up to it from x = 40, between z = 0 and 12.
pub fn ramped() -> GroundOf {
    GroundOf::new(|x, z| {
        if x >= 100.0 {
            return (80.0, NAN);
        }
        if x >= 40.0 && (0.0..12.0).contains(&z) {
            return (50.0 + (x - 40.0) / 2.0, NAN);
        }
        (50.0, NAN)
    })
}

/// The same wall as gapped's with no gap.
pub fn sealed() -> GroundOf {
    GroundOf::new(|x, _| {
        if (100.0..104.0).contains(&x) {
            return (300.0, NAN);
        }
        (50.0, NAN)
    })
}

/// A ditch 6 ft deep and 3 ft wide, with sheer sides, across x = 100 to 103.
pub fn ditched() -> GroundOf {
    GroundOf::new(|x, _| {
        if (100.0..103.0).contains(&x) {
            (44.0, NAN)
        } else {
            (50.0, NAN)
        }
    })
}

/// A sheer step 4 ft up at x = 100.
pub fn stepped() -> GroundOf {
    GroundOf::new(|x, _| if x >= 100.0 { (54.0, NAN) } else { (50.0, NAN) })
}

/// A sheer step 3.5 ft up at x = 100.
pub fn riser() -> GroundOf {
    GroundOf::new(|x, _| if x >= 100.0 { (53.5, NAN) } else { (50.0, NAN) })
}

/// Ground rising at 66° from x = 100 to 104, then flat again.
pub fn steep() -> GroundOf {
    GroundOf::new(|x, _| {
        let rise = (66f64).to_radians().tan();
        (50.0 + rise * (x - 100.0).clamp(0.0, 4.0), NAN)
    })
}

/// A wall like gapped's, with its gap 150 ft along it, too far round for a search by its own steps.
pub fn far_gapped() -> GroundOf {
    GroundOf::new(|x, z| {
        if (100.0..104.0).contains(&x) && !(150.0..162.0).contains(&z) {
            return (300.0, NAN);
        }
        (50.0, NAN)
    })
}

/// Level ground at 50 with a floor over it, its top at 60, from x = 100 to 200, and a wall standing
/// across x = 300.
pub struct Slabbed;

impl NavGround for Slabbed {
    fn at(&self, x: f64, _: f64) -> Result<Option<Sample>> {
        let mut s = sample(50.0, NAN);
        if (100.0..=200.0).contains(&x) {
            s.footholds = vec![60.0];
        }
        Ok(Some(s))
    }
    fn enters(&self, from: [f64; 3], to: [f64; 3]) -> Result<Option<String>> {
        if (from[0] < 300.0) != (to[0] < 300.0) && from[1].min(to[1]) < 70.0 {
            return Ok(Some("a slab".into()));
        }
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// Level ground with a slab wall across x = 300, but for a doorway from z = 40 to 56.
pub struct SlabGap;

impl NavGround for SlabGap {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Slabbed.at(x, z)
    }
    fn enters(&self, from: [f64; 3], to: [f64; 3]) -> Result<Option<String>> {
        let door = |p: [f64; 3]| (40.0..56.0).contains(&p[2]);
        if (from[0] < 300.0) != (to[0] < 300.0) && (!door(from) || !door(to)) {
            return Ok(Some("a slab".into()));
        }
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A house on level ground at 50, from x = 100 to 160 and z = -20 to 20, walled but for a door in
/// its west wall from z = -4 to 4. Its upper floor's top is at 66, but for a stairwell from x = 104 to
/// 144 and z = 12 to 20, where a flight climbs from the ground floor going east.
pub struct Storied;

impl NavGround for Storied {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let mut s = sample(50.0, NAN);
        if !(x < 100.0 || x > 160.0 || !(-20.0..=20.0).contains(&z)) {
            if (104.0..144.0).contains(&x) && z >= 12.0 {
                s.footholds = vec![50.0 + (x - 104.0) * 16.0 / 40.0];
            } else {
                s.footholds = vec![66.0];
            }
        }
        Ok(Some(s))
    }
    fn enters(&self, from: [f64; 3], to: [f64; 3]) -> Result<Option<String>> {
        let inside = |p: [f64; 3]| (100.0..=160.0).contains(&p[0]) && (-20.0..=20.0).contains(&p[2]);
        let door = |p: [f64; 3]| p[0] < 130.0 && p[2] > -4.0 && p[2] < 4.0 && from[1].max(to[1]) < 58.0;
        if inside(from) != inside(to) && (!door(from) || !door(to)) {
            return Ok(Some("a wall".into()));
        }
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// A shore at 50 west of x = 300 and a lake east of it, its surface at 49 and its bottom at 35, with
/// a dock 10 ft wide, its top at 51, from x = 290 to 380 and z = 0 to 10.
pub struct Docked;

impl NavGround for Docked {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let mut s = sample(50.0, NAN);
        if x >= 300.0 {
            (s.ground, s.water) = (35.0, 49.0);
        }
        if (290.0..=380.0).contains(&x) && (0.0..=10.0).contains(&z) {
            s.footholds = vec![51.0];
        }
        Ok(Some(s))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// Level ground at 50 with a slab ramp on it rising at 60° from x = 100 to 104, too steep for a
/// character to stand on, and a deck at the top of it from there to x = 110.
pub struct SteepRamp;

pub fn steep_ramp_top() -> f64 {
    50.0 + 4.0 * (60f64).to_radians().tan()
}

impl NavGround for SteepRamp {
    fn at(&self, x: f64, _: f64) -> Result<Option<Sample>> {
        let mut s = sample(50.0, NAN);
        if (100.0..104.0).contains(&x) {
            s.steep_footholds = vec![50.0 + (x - 100.0) * (60f64).to_radians().tan()];
        } else if (104.0..=110.0).contains(&x) {
            s.footholds = vec![steep_ramp_top()];
        }
        Ok(Some(s))
    }
    fn enters(&self, _: [f64; 3], _: [f64; 3]) -> Result<Option<String>> {
        Ok(None)
    }
    fn sees(&self, _: [f64; 3], _: [f64; 3]) -> Result<bool> {
        Ok(true)
    }
}

/// Ground that both ends of every way stand in one structure on, or not, with the way through it
/// given, keeping the radius it was last asked for one.
pub struct InsideOf<G> {
    pub ground: G,
    pub way: Way,
    pub inside: bool,
    pub asked: Arc<Mutex<f64>>,
}

impl<G: NavGround> NavGround for InsideOf<G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        self.ground.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        self.ground.sees(a, b)
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        Some(self)
    }
}

impl<G: NavGround> StructureGround for InsideOf<G> {
    fn way_inside(&self, _: [f64; 3], _: [f64; 3], radius: f64) -> Result<(Way, bool)> {
        *self.asked.lock().unwrap() = radius;
        Ok((self.way.clone(), self.inside))
    }
    fn entrances_near(&self, _: f64, _: f64, _: f64) -> Result<Vec<Entrance>> {
        Ok(Vec::new())
    }
    fn in_structure(&self, _: f64, _: f64) -> Result<bool> {
        Ok(false)
    }
}

/// Ground that keeps what's worked out about it, as a world's does.
pub struct Keeping<G> {
    pub ground: G,
    kept: Mutex<HashMap<String, KeptThing>>,
}

pub fn keeping<G: NavGround>(ground: G) -> Keeping<G> {
    Keeping {
        ground,
        kept: Mutex::default(),
    }
}

impl<G: NavGround> NavGround for Keeping<G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        self.ground.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        self.ground.sees(a, b)
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        Some(self)
    }
}

impl<G: NavGround> Keeper for Keeping<G> {
    fn keep(&self, name: &str, start: &mut dyn FnMut() -> KeptThing) -> KeptThing {
        self.kept
            .lock()
            .unwrap()
            .entry(name.to_string())
            .or_insert_with(start)
            .clone()
    }
}

/// A world's main continent's ground, in a temp dir of its files that goes with it.
pub struct TestWorld {
    pub ground: Ground,
    _dir: TempDir,
}

impl NavGround for TestWorld {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        NavGround::at(&self.ground, x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        NavGround::enters(&self.ground, a, b)
    }
    fn sees(&self, a: [f64; 3], b: [f64; 3]) -> Result<bool> {
        NavGround::sees(&self.ground, a, b)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        None
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        Some(&self.ground)
    }
    fn meshes(&self) -> Option<&dyn MeshGround> {
        Some(&self.ground)
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        Some(&self.ground)
    }
}

/// A path under the Go server's testdata.
pub fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

/// The files of a world folder under testdata, by their names in it.
fn world_files(name: &str) -> BTreeMap<String, Vec<u8>> {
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

pub type WorldFiles = BTreeMap<String, Vec<u8>>;

/// The world in testdata/<name>, with its files changed by edit.
pub fn testdata_world(name: &str, edit: impl FnOnce(&mut WorldFiles)) -> TestWorld {
    let mut files = world_files(name);
    edit(&mut files);
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in &files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    let ground = Ground::new(Arc::new(Files::open(dir.path()).unwrap()), "main");
    TestWorld { ground, _dir: dir }
}

/// The plate world, testdata/world, whose spawn point is at (256, 51.2), with its files changed by
/// edit.
pub fn plate_world_with(edit: impl FnOnce(&mut WorldFiles)) -> TestWorld {
    testdata_world("world", edit)
}

pub const PLACED: &str = "places/continents/main/placed/0_0.json";
const PLATE: &str = "places/continents/main/plates/0_0.plate";

/// Changes plate 0,0's placed file.
pub fn edit_placed(files: &mut WorldFiles, edit: impl FnOnce(&mut Value)) {
    let mut placed: Value = serde_json::from_slice(&files[PLACED]).unwrap();
    edit(&mut placed);
    files.insert(PLACED.into(), serde_json::to_vec(&placed).unwrap());
}

/// The plate world's ground, with its caves and slabs, as a person-sized character walks it. Its
/// deck (slab0001) is 30 ft square at (100, 500), 1.5 ft over the ground and walled on the west, and a
/// slab tilted up off its east side (slab0003) is the way onto it.
pub fn mesh_world() -> StrideGround<TestWorld> {
    StrideGround {
        ground: plate_world_with(|_| {}),
        stride: 3.0,
        radius: 1.5,
        mob: false,
    }
}

pub const DECK_TOP: [f64; 3] = [115.0, 19.75, 515.0];

/// The hall: 40 ft east by 20 south, split down the middle by a wall, a door out of each half.
const HALL: &str = r#"{"id": "stru0001", "floors": [{"id": "g", "height": 10,
    "areas": [[[0, 0], [40, 0], [40, 20], [0, 20]]],
    "walls": [
        {"from": [0, 0], "to": [40, 0]},
        {"from": [40, 20], "to": [0, 20]},
        {"from": [0, 20], "to": [0, 0], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
        {"from": [40, 0], "to": [40, 20], "openings": [{"kind": "door", "along": 10, "width": 4, "height": 8}]},
        {"from": [20, 0], "to": [20, 20]}]}]}"#;

/// The fixture's world with a hall standing on its ground at (440, 440): 40 ft east by 20 south,
/// split down the middle at x 460 by a wall, a door out of each half, the west one's outside at
/// (439, 448) and the east one's at (481, 452).
pub fn hall_world() -> TestWorld {
    hall_world_with(&[], &[])
}

/// hall_world with objects placed by hand round it, of built kinds whose footprints and heights
/// `kinds` gives, as objects/kinds.json keeps them.
pub fn hall_world_with(kinds: &[(&str, String)], objects: &[Object]) -> TestWorld {
    plate_world_with(|files| {
        edit_placed(files, |placed| {
            placed["structures"] = json!([{"id": "strc0001", "structure": "stru0001",
                "at": [440, 18.25, 440], "turn": 0, "tiles": [[0, 0]]}]);
        });
        files.insert("structures/stru0001.json".into(), HALL.as_bytes().to_vec());
        if objects.is_empty() {
            return;
        }
        add_kinds(files, kinds);
        let plate = String::from_utf8(files[PLATE].clone()).unwrap();
        files.insert(PLATE.into(), place_into(&plate, objects).into_bytes());
    })
}

/// Puts kinds in a world's objects/kinds.json, made if it has none.
pub fn add_kinds(files: &mut WorldFiles, kinds: &[(&str, String)]) {
    const KINDS: &str = "objects/kinds.json";
    let mut kept = match files.get(KINDS) {
        Some(body) => serde_json::from_slice(body).unwrap(),
        None => json!({"version": 1, "kinds": {}}),
    };
    for (kind, entry) in kinds {
        kept["kinds"][*kind] = serde_json::from_str(entry).unwrap();
    }
    files.insert(KINDS.into(), serde_json::to_vec(&kept).unwrap());
}

/// A box kind h ft tall and 4 ft across, solid.
pub fn block_kind(h: f64) -> String {
    format!(
        r#"{{"footprint":{{"rect":[4,4]}},"height":{h},"sink":0,"solid":{{"pieces":[{{"type":"box","size":[4,{h},4],"at":[0,{},0],"turn":[0,0,0]}}]}}}}"#,
        h / 2.0
    )
}

/// (x, z) on the ground there.
pub fn ground_at(g: &dyn NavGround, x: f64, z: f64) -> [f64; 3] {
    let s = g.at(x, z).unwrap().unwrap();
    [x, s.ground, z]
}

/// The one foothold at (x, z).
pub fn top_at(g: &dyn NavGround, x: f64, z: f64) -> [f64; 3] {
    let s = g.at(x, z).unwrap().unwrap();
    assert_eq!(s.footholds.len(), 1, "at ({x}, {z}): {s:?}");
    [x, s.footholds[0], z]
}

/// Asserts a path can be walked from `from`, each leg straight.
pub fn walkable(g: &dyn NavGround, from: [f64; 3], path: &[[f64; 3]]) {
    let mut at = from;
    for &next in path {
        assert!(
            reaches(g, at, next),
            "can't walk from {at:?} to {next:?}, in {path:?}"
        );
        at = next;
    }
}

/// Whether a way goes west of x somewhere along it.
pub fn west_of(way: &[[f64; 3]], x: f64) -> bool {
    way.iter().any(|p| p[0] < x)
}

/// Whether two ways go through the same places, to within a thousandth of a foot.
pub fn same_way(a: &[[f64; 3]], b: &[[f64; 3]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| crate::moves::distance(*p, *q) <= 1e-3)
}

const DIGIT_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const TILE_FT: f64 = 512.0;
const PLATE_TILES: i64 = 8;
const HAND: i64 = 1;
const ABSOLUTE: i64 = 2;
const LIFT_OFFSET: i64 = 32;
const LEVEL_OFFSET: i64 = 32768;
const SCALE_ZERO: f64 = 30.0;
const SCALE_STEPS: f64 = 15.0;
const TURN_STEPS: f64 = 64.0;

/// A tree or object placed by hand (the Go server's placetest.Object). y, when it's given, is the
/// height it stands at; without it, it stands on the ground.
#[derive(Debug, Clone, Default)]
pub struct Object {
    pub kind: String,
    pub x: f64,
    pub z: f64,
    pub y: Option<f64>,
}

impl Object {
    pub fn new(kind: &str, x: f64, z: f64) -> Object {
        Object {
            kind: kind.into(),
            x,
            z,
            y: None,
        }
    }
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
        let turn = 0;
        let mut flags = HAND;
        if self.y.is_some() {
            flags |= ABSOLUTE;
        }
        let at = |v: f64, t: f64| (((v - t * TILE_FT) * 4.0).round() as i64).clamp(0, TILE_FT as i64 * 4 - 1);
        let scale = ((SCALE_ZERO + SCALE_STEPS * 1f64.log2()).round() as i64).clamp(0, 63);
        let _ = TURN_STEPS;
        let mut s = digits(at(self.x, tx), 2)
            + &digits(at(self.z, tz), 2)
            + &digits(kind, 2)
            + &digits(turn, 1)
            + &digits(scale, 1)
            + &digits(flags, 1);
        match self.y {
            Some(y) => s += &digits((y * 4.0).round() as i64 + LEVEL_OFFSET, 3),
            None => s += &digits(LIFT_OFFSET, 1),
        }
        s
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
pub fn place_into(plate: &str, objects: &[Object]) -> String {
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
        assert!(tx.div_euclid(PLATE_TILES) == px && tz.div_euclid(PLATE_TILES) == pz);
        by_tile
            .entry((tz - pz * PLATE_TILES) * PLATE_TILES + tx - px * PLATE_TILES)
            .or_default()
            .push(o);
    }
    for (index, objects) in by_tile {
        let mut added = String::new();
        for o in objects {
            let kind = kind_of(&mut kinds, &o.kind);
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
        match (start + 1..end).rev().find(|&n| lines[n].starts_with("o ")) {
            Some(oline) => lines[oline] += &added,
            None => lines.insert(end, format!("o {added}")),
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

fn kind_of(kinds: &mut Vec<String>, kind: &str) -> usize {
    match kinds.iter().position(|k| k == kind) {
        Some(n) => n,
        None => {
            kinds.push(kind.to_string());
            kinds.len() - 1
        }
    }
}

/// The objects file of a cave network whose origin is at the continent's, holding `objects`'
/// placements, each in its tile (placetest.CaveObjects).
pub fn cave_objects(objects: &[Object]) -> String {
    let mut kinds = Vec::new();
    let mut by_tile: BTreeMap<(i64, i64), String> = BTreeMap::new();
    let mut tiles = Vec::new();
    for o in objects {
        let kind = kind_of(&mut kinds, &o.kind);
        let k = o.tile();
        if !by_tile.contains_key(&k) {
            tiles.push(k);
        }
        *by_tile.entry(k).or_default() += &o.placement(kind as i64);
    }
    let mut lines = vec!["objects 3".to_string(), format!("k {}", kinds.join(" "))];
    for k in tiles {
        lines.push(format!("t {} {}", k.0, k.1));
        lines.push(format!("o {}", by_tile[&k]));
    }
    lines.join("\n") + "\n"
}

/// The plate world with two decks 6 ft over the ground, 15 ft across, with a gap of `gap` ft between
/// them along x.
pub fn decks_world(gap: f64) -> (TestWorld, f64) {
    let top = ground_at(&mesh_world(), 350.0, 472.0)[1] + 6.0;
    let w = plate_world_with(|files| {
        edit_placed(files, |placed| {
            let square = serde_json::json!([[0, 0], [15, 0], [15, 15], [0, 15]]);
            let slabs = placed["slabs"].as_array_mut().unwrap();
            slabs.push(serde_json::json!({"id": "slab0101", "at": [335, top, 465], "turn": [0, 0, 0], "outline": square, "thickness": 1, "surface": "floorboards"}));
            slabs.push(serde_json::json!({"id": "slab0102", "at": [350.0 + gap, top, 465], "turn": [0, 0, 0], "outline": square, "thickness": 1, "surface": "floorboards"}));
        });
    });
    (w, top)
}
