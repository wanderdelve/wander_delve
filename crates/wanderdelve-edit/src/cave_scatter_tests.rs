use serde_json::{Value, json};
use wanderdelve_ground::baking::Network;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::cave_ops_tests::{dig, entrance};
use crate::cave_scatter::Places;
use crate::growing_tests::objects;
use crate::surface_tests::package;

/// Gives package "bio" a pebble, a wall fungus and a drip, and a grotto cave theme scattering
/// them on floors, walls and ceilings, with `decals` laid on its rock.
fn grotto(installed: &std::path::Path, scatters: Value, decals: Value) {
    let root = installed.join("bio/assets/objects");
    for (id, collection) in [("pebble", "cave"), ("shelf-fungus", "cave"), ("drip", "cave")] {
        let meta = json!({"name": id, "file": format!("{id}.object.json"), "collection": collection});
        std::fs::write(root.join(format!("{id}.json")), meta.to_string()).unwrap();
        let def = json!({"footprint": {"circle": 0.5}, "height": 1});
        std::fs::write(root.join(format!("{id}.object.json")), def.to_string()).unwrap();
    }
    let themes = installed.join("bio/assets/cave-themes");
    std::fs::create_dir_all(&themes).unwrap();
    let meta = json!({"name": "Grotto", "file": "grotto.cave-theme.json"});
    std::fs::write(themes.join("grotto.json"), meta.to_string()).unwrap();
    let def = json!({"rock": [90, 90, 90], "floor": [120, 110, 100], "grain": "smooth",
        "scatters": scatters, "decals": decals, "clutter": [{"kind": "bio:pebble", "per": 1}]});
    std::fs::write(themes.join("grotto.cave-theme.json"), def.to_string()).unwrap();
    // And bare rock, which scatters nothing, for a region.
    let meta = json!({"name": "Bare", "file": "bare.cave-theme.json"});
    std::fs::write(themes.join("bare.json"), meta.to_string()).unwrap();
    let def = json!({"rock": [60, 60, 60], "floor": [70, 70, 70], "grain": "jagged"});
    std::fs::write(themes.join("bare.cave-theme.json"), def.to_string()).unwrap();
}

fn three_ways() -> Value {
    json!([
        {"objects": ["pebble"], "spacing": 6},
        {"objects": ["shelf-fungus"], "spacing": 5, "where": {"surface": ["wall"]}},
        {"objects": ["drip"], "spacing": 6, "where": {"surface": ["ceiling"], "headroom": [[0, 40]]}}
    ])
}

/// A block of ground 50 ft up, a passage dug into it from its west face, drawn in the grotto.
pub(crate) fn dug(scatters: Value) -> (tempfile::TempDir, Editing) {
    dug_with(scatters, json!([]))
}

/// `dug`, its theme laying `decals` too.
fn dug_with(scatters: Value, decals: Value) -> (tempfile::TempDir, Editing) {
    let (dir, installed) = package();
    objects(&installed);
    grotto(&installed, scatters, decals);
    let mut e = Editing::open(&dir.path().join("hills"), None).unwrap();
    e.read_biomes(&[installed]).unwrap();
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.end_stroke();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[920,8,800],"id":"p1"}),
    );
    dig(&mut e, json!({"op":"caveTheme","net":"den","theme":"bio:grotto"}));
    (dir, e)
}

fn in_cave(e: &Editing) -> Vec<Placement> {
    e.package.lands["main"].caves.get("den").unwrap().objects.clone()
}

#[test]
fn a_caves_theme_scatters_its_floors_walls_and_ceilings_on_the_shell_and_undoes() {
    let (_dir, mut e) = dug(three_ways());
    let done = dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    let placed = in_cave(&e);
    assert_eq!(done["placed"], json!(placed.len()));
    for surface in ["floors", "walls", "ceilings"] {
        assert!(done[surface].as_u64().unwrap() > 3, "{surface}: {done}");
    }
    // Each is on the shell: the bake's floor under a pebble, its ceiling over a drip.
    let ground = e.cave_ground().unwrap();
    let bake = ground.cave_bake_of("den").unwrap().unwrap();
    let origin = e.package.lands["main"]
        .caves
        .get("den")
        .unwrap()
        .voxels
        .origin
        .map(f64::from);
    let at = |p: &Placement| [p.x() + origin[0], p.y().unwrap() + origin[1], p.z() + origin[2]];
    let mut kinds = std::collections::BTreeSet::new();
    for p in &placed {
        let [x, y, z] = at(p);
        kinds.insert(p.kind.clone());
        let faces = bake.crossings(x, z);
        match p.kind.as_str() {
            "bio:pebble" => assert!(faces.iter().any(|c| c.up > 0.0 && (c.height - y).abs() < 0.3)),
            "bio:drip" => assert!(
                faces.iter().any(|c| c.up < 0.0 && (c.height - y).abs() < 0.3),
                "{p:?} at {y}: {:?}",
                faces.iter().map(|c| (c.height, c.up)).collect::<Vec<_>>()
            ),
            "bio:shelf-fungus" => {
                // Facing into the air: a step along its facing from it is in the air.
                let (s, c) = p.turn.to_radians().sin_cos();
                let out = [x + c * 1.0, y, z - s * 1.0];
                assert!(
                    bake.clear([x + c * 0.3, y, z - s * 0.3], out),
                    "{p:?} faces the rock"
                );
            }
            other => panic!("{other} isn't the grotto's"),
        }
        assert!(!p.by_hand && p.id.is_none());
    }
    assert_eq!(kinds.len(), 3);
    e.undo();
    assert!(in_cave(&e).is_empty());
}

#[test]
fn scattering_again_lays_the_same_from_the_same_seed_keeps_whats_by_hand_and_another_seed_differs() {
    let (_dir, mut e) = dug(three_ways());
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    let first = in_cave(&e);
    let again = dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    assert_eq!(again["cleared"], json!(first.len()));
    assert_eq!(in_cave(&e), first);
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":4}));
    assert_ne!(in_cave(&e), first);
    // One kept by hand stays, and the rest keep clear of it.
    let land = e.package.lands.get_mut("main").unwrap();
    let mut cave = land.caves.get("den").unwrap().clone();
    cave.objects.truncate(1);
    cave.objects[0].by_hand = true;
    let kept = cave.objects[0].clone();
    land.caves.insert("den", cave).unwrap();
    let done = dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    assert_eq!(done["cleared"], 0);
    let now = in_cave(&e);
    assert!(now.contains(&kept));
    let near = now
        .iter()
        .filter(|p| *p != &kept)
        .filter(|p| (p.x() - kept.x()).hypot(p.z() - kept.z()) < 1.0)
        .filter(|p| (p.y().unwrap() - kept.y().unwrap()).abs() < 6.0)
        .count();
    assert_eq!(near, 0);
}

#[test]
fn a_cave_scatter_keeps_to_its_bands() {
    let (_dir, mut e) = dug(json!([
        {"objects": ["pebble"], "spacing": 4, "where": {"wall": [[0, 3]]}},
        {"objects": ["drip"], "spacing": 4, "where": {"surface": ["ceiling"], "mouth": [[40, 9999]]}}
    ]));
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":1}));
    let cave = e.package.lands["main"].caves.get("den").unwrap().clone();
    let places = Places::of(Network::of(&cave.voxels));
    let o = cave.voxels.origin.map(f64::from);
    let b = places.network.bounds;
    let place_of = |p: &Placement| {
        let (x, y, z) = (p.x() + o[0], p.y().unwrap() + o[1], p.z() + o[2]);
        let column = (
            ((x - b[0] as f64) / 4.0).floor() as i64,
            ((z - b[2] as f64) / 4.0).floor() as i64,
        );
        places
            .places
            .iter()
            .filter(|q| q.column == column)
            .min_by(|a, b| (a.floor as f64 - y).abs().total_cmp(&(b.floor as f64 - y).abs()))
            .unwrap_or_else(|| {
                panic!(
                    "{p:?} at {x} {y} {z}: no place in {column:?}, bounds {b:?} origin {o:?}, near {:?}",
                    places
                        .places
                        .iter()
                        .filter(|q| (q.column.0 - column.0).abs() <= 1 && (q.column.1 - column.1).abs() <= 1)
                        .map(|q| (q.column, q.floor))
                        .collect::<Vec<_>>()
                )
            })
            .clone()
    };
    let (mut pebbles, mut drips) = (0, 0);
    for p in &cave.objects {
        let q = place_of(p);
        match p.kind.as_str() {
            "bio:pebble" => {
                pebbles += 1;
                assert!(q.wall <= 3.0, "{q:?}");
            }
            _ => {
                drips += 1;
                assert!(q.mouth >= 40.0, "{q:?}");
            }
        }
    }
    assert!(pebbles > 5 && drips > 5, "{pebbles} pebbles, {drips} drips");
}

#[test]
fn a_caves_places_know_their_walls_drops_and_mouths() {
    // The passage: open to the sky at its mouth, walled either side further in.
    let (_dir, e) = dug(three_ways());
    let cave = e.package.lands["main"].caves.get("den").unwrap();
    let places = Places::of(Network::of(&cave.voxels));
    assert!(places.places.iter().any(|p| p.open && p.mouth == 0.0));
    let inside: Vec<_> = places
        .places
        .iter()
        .filter(|p| !p.open && p.mouth > 40.0)
        .collect();
    assert!(!inside.is_empty());
    for p in &inside {
        assert!(p.wall < p.width, "{p:?}");
        assert!(p.width < 40.0, "a passage is narrow: {p:?}");
        assert!(p.headroom > 4.0 && p.headroom < 40.0, "{p:?}");
    }
}

#[test]
fn a_cave_scatter_needs_a_network_with_a_theme() {
    let (_dir, mut e) = dug(three_ways());
    for (op, why) in [
        (json!({"op":"caveScatter"}), "needs the net"),
        (json!({"op":"caveScatter","net":"nope"}), "no cave network nope"),
    ] {
        let err = e.cave_op(&op).unwrap_err();
        assert!(err.contains(why), "{err}");
    }
    dig(&mut e, json!({"op":"caveTheme","net":"den","theme":null}));
    let err = e.cave_op(&json!({"op":"caveScatter","net":"den"})).unwrap_err();
    assert!(err.contains("has no theme"), "{err}");
}

#[test]
fn a_spawn_area_in_a_cave_stands_its_mobs_on_the_caves_floors() {
    let (_dir, mut e) = dug(three_ways());
    let wolf = json!({"id": "wolf", "name": "Wolf", "levels": [2, 6]});
    e.package
        .records
        .insert("creatures", "wolf", crate::testing::fields(wolf))
        .unwrap();
    let wolves = crate::spawn_areas::Spawn {
        creature: "wolf".into(),
        density: 2000.0,
        levels: json!(2),
        ..Default::default()
    };
    let outline = vec![[790.0, 780.0], [930.0, 780.0], [930.0, 820.0], [790.0, 820.0]];
    let (area, _) = e
        .add_spawn_area("Den", outline.clone(), vec![wolves.clone()], false, 0)
        .unwrap();
    let cave = Value::from("den");
    let changes = serde_json::Map::from_iter([("cave".to_string(), cave)]);
    e.change_spawn_area(&area.id, &changes).unwrap();
    let mobs = e.scatter_spawn_area(&area.id, 1).unwrap();
    assert!(mobs.len() > 3, "{} mobs", mobs.len());
    let ground = e.cave_ground().unwrap();
    let bake = ground.cave_bake_of("den").unwrap().unwrap();
    for m in &mobs {
        let y = m.at.1.expect("it stands at a height");
        let floors = bake.floors_at(m.at.0, m.at.2);
        assert!(
            floors
                .iter()
                .any(|c| (c.height - y).abs() < 0.5 && c.slope <= 50f64.to_radians().tan()),
            "{:?} on no walkable one of {:?}",
            m.at,
            floors.iter().map(|c| c.height).collect::<Vec<_>>()
        );
        assert!(y < 40.0, "under the hill's top: {y}");
    }
    let nowhere = serde_json::Map::from_iter([("cave".to_string(), Value::from("nope"))]);
    let err = e.change_spawn_area(&area.id, &nowhere).unwrap_err();
    assert!(err.contains("which there isn't"), "{err}");
}

#[test]
fn theming_a_cave_with_clutter_draws_the_clutter_again_wherever_its_box_reaches() {
    let (dir, installed) = package();
    objects(&installed);
    grotto(&installed, json!([]), json!([]));
    let mut e = Editing::open(&dir.path().join("hills"), None).unwrap();
    e.read_biomes(&[installed]).unwrap();
    for x in 101..=135 {
        for z in 90..=125 {
            e.set_height((x, z), 200);
        }
    }
    e.end_stroke();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(
        &mut e,
        json!({"op":"cavePassage","from":"e1","to":[1060,8,800],"id":"p1"}),
    );
    use crate::terrain::Draws;
    e.terrain.take_changed_for(Draws::Clutter);
    e.terrain.take_changed_for(Draws::Ground);
    dig(&mut e, json!({"op":"caveTheme","net":"den","theme":"bio:grotto"}));
    let clutter = e.terrain.take_changed_for(Draws::Clutter);
    assert!(clutter.contains(&(2, 1)), "the passage's far end: {clutter:?}");
    let ground = e.terrain.take_changed_for(Draws::Ground);
    assert!(!ground.contains(&(2, 1)), "its ground is as it was: {ground:?}");
}

fn decals_in(e: &Editing) -> Vec<wanderdelve_source::caves::Decal> {
    e.package.lands["main"].caves.get("den").unwrap().decals.clone()
}

#[test]
fn a_caves_theme_lays_decals_on_its_rock_as_it_scatters_and_keeps_those_laid_by_hand() {
    let decals = json!([
        {"marks": ["seams", "embers"], "spacing": 10, "size": [3, 5]},
        {"marks": ["fungus"], "spacing": 8, "where": {"surface": ["wall", "ceiling"]}},
        {"marks": ["graffiti"], "spacing": 4}
    ]);
    let (_dir, mut e) = dug_with(three_ways(), decals);
    let done = dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    let laid = decals_in(&e);
    assert_eq!(done["decals"], json!(laid.len()));
    assert!(laid.len() > 6, "{done}");
    let ground = e.cave_ground().unwrap();
    let bake = ground.cave_bake_of("den").unwrap().unwrap();
    let origin = e.package.lands["main"]
        .caves
        .get("den")
        .unwrap()
        .voxels
        .origin
        .map(f64::from);
    let (mut floors, mut walls, mut ceilings) = (0, 0, 0);
    for d in &laid {
        let [x, y, z] = std::array::from_fn(|i| d.at[i] + origin[i]);
        match d.mark.as_str() {
            "seams" | "embers" => {
                assert_eq!(d.facing, [0.0, -1.0, 0.0], "{d:?}");
                assert!((3.0..=5.0).contains(&d.size[0]));
                let faces = bake.crossings(x, z);
                assert!(
                    faces.iter().any(|c| c.up > 0.0 && (c.height - y).abs() < 0.3),
                    "on the floor"
                );
                floors += 1;
            }
            "fungus" if d.facing[1] > 0.5 => ceilings += 1,
            "fungus" => {
                // Facing into the rock: a step back along it from the decal is in the air.
                let back = [x - d.facing[0], y, z - d.facing[2]];
                assert!(
                    bake.clear([x - d.facing[0] * 0.3, y, z - d.facing[2] * 0.3], back),
                    "{d:?}"
                );
                walls += 1;
            }
            other => panic!("{other} isn't one the theme lays"),
        }
        assert!(!d.by_hand);
    }
    assert!(
        floors > 2 && walls > 2 && ceilings > 2,
        "{floors} {walls} {ceilings}"
    );
    // Again from the same seed, the same; one kept by hand stays.
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    assert_eq!(decals_in(&e), laid);
    let land = e.package.lands.get_mut("main").unwrap();
    let mut cave = land.caves.get("den").unwrap().clone();
    cave.decals.truncate(1);
    cave.decals[0].by_hand = true;
    let kept = cave.decals[0].clone();
    land.caves.insert("den", cave).unwrap();
    let done = dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    assert_eq!(done["decalsCleared"], 0);
    let now = decals_in(&e);
    assert!(now.contains(&kept));
    assert_eq!(
        now.iter().filter(|d| d.id == kept.id).count(),
        1,
        "ids stay their own"
    );
    e.undo();
    assert_eq!(decals_in(&e).len(), 1);
}

#[test]
fn a_region_is_filled_from_its_own_theme_and_the_rest_from_the_networks() {
    let decals = json!([{"marks": ["seams"], "spacing": 8}]);
    let (_dir, mut e) = dug_with(three_ways(), decals);
    let bare = json!({"op":"caveRegion","net":"den","theme":"bio:bare",
        "prism":{"points":[[860, 700], [1000, 700], [1000, 900], [860, 900]],"low":-100,"high":100}});
    dig(&mut e, bare);
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":3}));
    let origin = e.package.lands["main"]
        .caves
        .get("den")
        .unwrap()
        .voxels
        .origin
        .map(f64::from);
    let placed = in_cave(&e);
    let laid = decals_in(&e);
    assert!(
        placed.len() > 3 && laid.len() > 3,
        "{} placed, {} laid",
        placed.len(),
        laid.len()
    );
    // Bare rock's 4 ft blend aside, nothing's in it.
    assert!(placed.iter().all(|p| p.x() + origin[0] < 864.0), "{placed:?}");
    assert!(laid.iter().all(|d| d.at[0] + origin[0] < 864.0));
}

#[test]
fn a_cave_scatter_keeps_to_its_bands_from_lava_and_hangs_over_it() {
    let (_dir, mut e) = dug(json!([
        {"objects": ["pebble"], "spacing": 3, "where": {"lava": [[0, 6]]}},
        {"objects": ["drip"], "spacing": 3, "where": {"surface": ["ceiling"], "lava": [[0, 0]]}}
    ]));
    let floor = e
        .cave_ground()
        .unwrap()
        .cave_bake_of("den")
        .unwrap()
        .unwrap()
        .floors_at(900.0, 800.0)[0]
        .height;
    dig(
        &mut e,
        json!({"op":"cavePool","net":"den","at":[900, floor + 1.0, 800],"level":floor + 3.0,"liquid":"lava"}),
    );
    dig(&mut e, json!({"op":"caveScatter","net":"den","seed":2}));
    let cave = e.package.lands["main"].caves.get("den").unwrap().clone();
    let o = cave.voxels.origin.map(f64::from);
    let lava = e
        .terrain
        .caves()
        .iter()
        .find(|c| c.slug == "den")
        .unwrap()
        .pools
        .clone();
    let hot: Vec<[f64; 2]> = lava.columns().map(|(c, _)| [c[0] + 2.0, c[1] + 2.0]).collect();
    assert!(!hot.is_empty());
    let to_lava = |x: f64, z: f64| {
        hot.iter()
            .map(|c| (c[0] - x).hypot(c[1] - z))
            .fold(f64::INFINITY, f64::min)
    };
    let (mut pebbles, mut drips) = (0, 0);
    for p in &cave.objects {
        let (x, z) = (p.x() + o[0], p.z() + o[2]);
        if p.kind == "bio:pebble" {
            pebbles += 1;
            // Column middles, each up to a column's diagonal off.
            assert!(
                to_lava(x, z) <= 6.0 + 4.0 * 2f64.sqrt(),
                "a pebble {} ft from lava",
                to_lava(x, z)
            );
        } else {
            drips += 1;
            assert!(!lava.at(x, z).is_empty(), "a drip hangs over lava at {x} {z}");
        }
    }
    assert!(pebbles > 5 && drips > 2, "{pebbles} pebbles, {drips} drips");
    // Nothing's near water here.
    let places = Places::of(Network::of(&cave.voxels));
    assert!(
        places
            .places
            .iter()
            .all(|p| p.water == crate::scatter::FAR_FT && p.lava == crate::scatter::FAR_FT),
        "no pools given"
    );
}

#[test]
fn a_cave_scatter_with_stands_grows_like_with_like() {
    // How often a thing's nearest neighbour is the same kind, scattering pebbles and drips on the
    // floor together.
    let alike = |stands: Value| {
        let (_dir, mut e) = dug(json!([
            {"objects": ["pebble", "drip"], "spacing": 3, "stands": stands}
        ]));
        dig(&mut e, json!({"op":"caveScatter","net":"den","seed":4}));
        let placed = in_cave(&e);
        let same = placed
            .iter()
            .filter(|p| {
                let nearest = placed
                    .iter()
                    .filter(|q| q != p)
                    .min_by(|a, b| {
                        let d = |q: &Placement| (q.x() - p.x()).hypot(q.z() - p.z());
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap();
                nearest.kind == p.kind
            })
            .count();
        assert!(placed.len() > 30, "{} placed", placed.len());
        same as f64 / placed.len() as f64
    };
    let (even, stood) = (alike(Value::Null), alike(json!(30)));
    assert!(even < 0.7, "mixed evenly, {even} alike");
    assert!(
        stood > 0.8 && stood > even + 0.15,
        "in stands, {stood} alike, {even} without"
    );
}
