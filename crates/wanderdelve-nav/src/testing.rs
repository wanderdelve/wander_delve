//! Grounds for tests, as the Go server's pathing tests have them: made-up ground worked out from
//! where you are, ground with slabs, stairs and a dock, and the test package set's Worlds
//! (`wanderdelve_source::testing`), copied into a temp dir and changed, with objects placed by hand.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use wanderdelve_ground::{Entrance, Ground, Result, Sample, Way};
use wanderdelve_source::{Package, Placement, testing};
use wanderdelve_world::source::Source;

use crate::ground::{Keeper, KeptThing, MeshGround, NavGround, StrideGround, StructureGround, Wrap};
use crate::moves::horizontal;
use crate::pathing::{reaches, walk_line};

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

/// A path under the shared testdata.
pub fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

/// World `slug` of the test package set (`wanderdelve_source::testing`), changed by edit, and its
/// main Land's ground.
pub fn testdata_world(slug: &str, edit: impl FnOnce(&mut Package)) -> TestWorld {
    let mut world = testing::world(slug);
    edit(&mut world);
    let (dir, _, set) = testing::set_with(&mut world);
    let source = Source::package(set, slug).unwrap();
    let ground = Ground::of(Arc::new(source), "main");
    TestWorld { ground, _dir: dir }
}

/// The plate world, the fixture World, whose spawn point is at (256, 51.2), changed by edit.
pub fn plate_world_with(edit: impl FnOnce(&mut Package)) -> TestWorld {
    testdata_world(testing::FIXTURE, edit)
}

/// The test mine, a mine network at the continent's origin, changed by edit.
pub fn mine_world_with(edit: impl FnOnce(&mut Package)) -> TestWorld {
    testdata_world("test-mine", edit)
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// Lays slab `slab`, with its id, in World `world`'s main Land.
pub fn add_slab(world: &mut Package, slab: Value) {
    let id = slab["id"].as_str().unwrap().to_string();
    let land = world.lands.get_mut("main").unwrap();
    land.records.insert("slabs", &id, map(slab)).unwrap();
}

/// Gives World `world` structure `structure`, with its id, placed by `placement`, with its id, in
/// its main Land.
pub fn stand_structure(world: &mut Package, structure: &str, placement: Value) {
    let structure: Value = serde_json::from_str(structure).unwrap();
    let id = structure["id"].as_str().unwrap().to_string();
    world.records.insert("structures", &id, map(structure)).unwrap();
    let placed = placement["id"].as_str().unwrap().to_string();
    let land = world.lands.get_mut("main").unwrap();
    land.records
        .insert("placed-structures", &placed, map(placement))
        .unwrap();
}

/// Gives World `world` kinds of its own, by bare id, each defined as `kinds` gives it.
pub fn add_kinds(world: &mut Package, kinds: &[(&str, String)]) {
    for (kind, entry) in kinds {
        testing::own_kind(world, kind, serde_json::from_str(entry).unwrap());
    }
}

/// Places `objects` by hand in World `world`'s main Land.
pub fn place(world: &mut Package, objects: &[Object]) {
    let land = world.lands.get_mut("main").unwrap();
    for o in objects {
        land.placements.add(o.placement()).unwrap();
    }
}

/// Places `objects` by hand in World `world`'s main Land's cave network `net`.
pub fn place_in_cave(world: &mut Package, net: &str, objects: &[Object]) {
    let land = world.lands.get_mut("main").unwrap();
    let cave = land.caves.get_mut(net).unwrap();
    let origin = cave.voxels.origin.map(f64::from);
    for o in objects {
        let mut p = o.placement();
        p.at[0] -= origin[0];
        let last = p.at.len() - 1;
        p.at[last] -= origin[2];
        if p.at.len() == 3 {
            p.at[1] -= origin[1];
        }
        cave.objects.push(p);
    }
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
    plate_world_with(|world| {
        stand_structure(
            world,
            HALL,
            json!({"id": "strc0001", "structure": "stru0001", "at": [440, 18.25, 440], "turn": 0}),
        );
        add_kinds(world, kinds);
        place(world, objects);
    })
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

    /// Its placement, by hand, unturned and at its kind's size.
    fn placement(&self) -> Placement {
        let quarter = |v: f64| (v * 4.0).round() / 4.0;
        let mut p = Placement::new(&self.kind, quarter(self.x), quarter(self.z));
        if let Some(y) = self.y {
            p.at = vec![quarter(self.x), quarter(y), quarter(self.z)];
        }
        p.by_hand = true;
        p
    }
}

/// The plate world with two decks 6 ft over the ground, 15 ft across, with a gap of `gap` ft between
/// them along x.
pub fn decks_world(gap: f64) -> (TestWorld, f64) {
    let top = ground_at(&mesh_world(), 350.0, 472.0)[1] + 6.0;
    let w = plate_world_with(|world| {
        let square = json!([[0, 0], [15, 0], [15, 15], [0, 15]]);
        add_slab(
            world,
            json!({"id": "slab0101", "at": [335, top, 465], "turn": [0, 0, 0], "outline": square, "thickness": 1, "surface": "floorboards"}),
        );
        add_slab(
            world,
            json!({"id": "slab0102", "at": [350.0 + gap, top, 465], "turn": [0, 0, 0], "outline": square, "thickness": 1, "surface": "floorboards"}),
        );
    });
    (w, top)
}

// Stock templates, placed as /create places them (placedTemplate), and walked.

/// On gentle ground, clear of the plate world's own slabs and caves.
pub const TEMPLATE_ANCHOR: [f64; 2] = [290.0, 470.0];

/// The slabs of stock-structures' template with this id, as written.
pub fn stock_template(id: &str) -> Vec<Value> {
    let path = testdata(&format!(
        "packages/stock-structures/assets/templates/{id}.structure.json"
    ));
    let template: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    template["slabs"].as_array().cloned().unwrap_or_default()
}

/// The plate world with a stock template's slabs placed at TEMPLATE_ANCHOR, on the ground there,
/// turned by `turn` degrees, as placedTemplate places them; and where it's anchored.
pub fn template_world(id: &str, turn: f64) -> (StrideGround<TestWorld>, [f64; 3]) {
    let anchor = ground_at(&mesh_world(), TEMPLATE_ANCHOR[0], TEMPLATE_ANCHOR[1]);
    let r = turn.to_radians();
    let (c, s) = (r.cos(), r.sin());
    let mut placed = Vec::new();
    for (i, mut slab) in stock_template(id).into_iter().enumerate() {
        let at: Vec<f64> = slab["at"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let spin: Vec<f64> = slab["turn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let (u, y, v) = (at[0], at[1], at[2]);
        slab["id"] = json!(format!("tmpl{i:04}"));
        slab["at"] = json!([
            anchor[0] + u * c + v * s,
            anchor[1] + y,
            anchor[2] - u * s + v * c
        ]);
        slab["turn"] = json!([spin[0] + turn, spin[1], spin[2]]);
        placed.push(slab);
    }
    let w = plate_world_with(|world| {
        for slab in placed {
            add_slab(world, slab);
        }
    });
    (
        StrideGround {
            ground: w,
            stride: 3.0,
            radius: 1.5,
            mob: false,
        },
        anchor,
    )
}

/// How far apart a flood fill's places are.
pub const FLOOD_FT: f64 = 1.0;

/// Every place a walker gets to from `from` by steps FLOOD_FT across, each as walk_line walks it,
/// within `within` of `around`.
pub fn flood(g: &dyn NavGround, from: [f64; 3], around: [f64; 3], within: f64) -> Vec<[f64; 3]> {
    let key = |p: [f64; 3]| {
        (
            ((p[0] - from[0]) / FLOOD_FT).round() as i64,
            ((p[2] - from[2]) / FLOOD_FT).round() as i64,
            (p[1] / 0.5).round() as i64,
        )
    };
    let mut seen = HashSet::from([key(from)]);
    let (mut todo, mut out) = (vec![from], vec![from]);
    while let Some(at) = todo.pop() {
        for dx in [-1.0, 0.0, 1.0] {
            for dz in [-1.0, 0.0, 1.0] {
                let next = [at[0] + dx * FLOOD_FT, at[1], at[2] + dz * FLOOD_FT];
                if dx == 0.0 && dz == 0.0 || horizontal(next, around) > within {
                    continue;
                }
                let (end, ok, _) = walk_line(g, at, next);
                if ok && seen.insert(key(end)) {
                    todo.push(end);
                    out.push(end);
                }
            }
        }
    }
    out
}

/// Whether the pieces under `at` hold a body `radius` round it, not just its feet, as on the top of
/// a post.
pub fn room_on(g: &dyn NavGround, at: [f64; 3], radius: f64) -> bool {
    let mut inner = g;
    while let Some((wrapped, _)) = inner.wraps() {
        inner = wrapped;
    }
    let Some(m) = inner.meshes() else {
        return false;
    };
    let on = |x: f64, z: f64| {
        let Ok(Some(s)) = m.mesh_at(x, at[1], z) else {
            return false;
        };
        m.mesh_floor(s, x, z)
            .is_ok_and(|floor| (floor - at[1]).abs() <= 0.5)
    };
    [
        [0.0, 0.0],
        [radius, 0.0],
        [-radius, 0.0],
        [0.0, radius],
        [0.0, -radius],
    ]
    .iter()
    .all(|d| on(at[0] + d[0], at[2] + d[1]))
}
