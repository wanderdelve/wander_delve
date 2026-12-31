use std::path::{Path, PathBuf};

use serde_json::json;
use wanderdelve_source::land::{Chunk, Land, UNPAINTED};
use wanderdelve_source::manifest::Dependency;
use wanderdelve_source::{Manifest, Package};

use super::Editing;
use crate::biomes::climate::{Area, Climate};
use crate::biomes::kinds::Kind;
use crate::biomes::paint::{Only, Shape};

/// A package of biomes, "bio", in `dir`, each with the tags given.
pub(crate) fn biomes(dir: &Path) {
    let root = dir.join("bio");
    std::fs::create_dir_all(root.join("assets/biomes")).unwrap();
    let manifest = json!({"slug": "bio", "name": "Bio", "version": "1.0", "format": 2});
    std::fs::write(root.join("package.json"), manifest.to_string()).unwrap();
    let biome = |id: &str, tags: &[&str], subs: serde_json::Value| {
        let meta = json!({"name": id, "file": format!("{id}.biome.json")});
        std::fs::write(root.join(format!("assets/biomes/{id}.json")), meta.to_string()).unwrap();
        let ground = match id {
            "grass" => json!({"flat": {"look": "meadow", "patch": "dirt", "share": 0.2},
                "slope": {"look": "meadow"}, "steep": {"look": "rock"}}),
            _ => json!({}),
        };
        let def = json!({"name": id, "tags": tags, "color": "#808080", "ground": ground, "water": null,
            "clutter": [], "subBiomes": subs});
        std::fs::write(
            root.join(format!("assets/biomes/{id}.biome.json")),
            def.to_string(),
        )
        .unwrap();
    };
    biome("grass", &["flat", "temperate"], json!([]));
    biome("crag", &["steep", "temperate"], json!([]));
    biome("snow", &["flat", "cold"], json!([]));
    biome("woods", &["woods"], json!([{"id": 1, "name": "sparse"}]));
}

/// A Land package needing "bio", one flat chunk at 10 ft with nothing painted, and the folder its
/// packages are installed in.
pub(crate) fn package() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    biomes(&installed);
    let mut manifest = Manifest::new("hills", "Hills");
    manifest.dependencies.push(Dependency {
        slug: "bio".into(),
        version: Some("1.0".parse().unwrap()),
        hash: None,
    });
    let mut package = Package::new(manifest);
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(&dir.path().join("hills")).unwrap();
    (dir, installed)
}

/// The Land open to edit, its biomes read and its cells baked.
fn open(dir: &tempfile::TempDir, installed: &Path) -> Editing {
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed.to_path_buf()]).unwrap();
    editing.bake_biomes().unwrap();
    editing.end_stroke();
    editing
}

fn terrain(editing: &Editing, x: f64, z: f64) -> u16 {
    editing
        .terrain()
        .read(|g| g.terrain((x / 8.0) as i64, (z / 8.0) as i64))
        .unwrap()
}

#[test]
fn pools_that_dont_say_are_swamp_on_a_biome_for_wet_ground() {
    let (dir, installed) = package();
    let wet = json!({"name": "grass", "tags": ["flat", "wet", "temperate"], "color": "#808080",
        "ground": {}, "water": null, "clutter": [], "subBiomes": []});
    let kind = |editing: &mut Editing| {
        let pools = json!({"op": "pools", "at": [2000, 2000], "radius": 500});
        let pools = serde_json::from_value(pools).unwrap();
        let first = editing.apply(&pools).unwrap();
        assert!(first > 50);
        assert!(editing.replace_stroke(Some(&pools)).unwrap() > 50);
        let kinds: Vec<u8> = editing.terrain().read(|g| {
            let squares = (0..64 * 64).filter_map(|k| g.water(k % 64, k / 64));
            squares.map(|w| w.kind).filter(|&k| k > 0).collect()
        });
        assert!(
            !kinds.is_empty() && kinds.iter().all(|k| *k == kinds[0]),
            "{kinds:?}"
        );
        kinds[0]
    };
    assert_eq!(kind(&mut open(&dir, &installed)), 3);
    std::fs::write(
        installed.join("bio/assets/biomes/grass.biome.json"),
        wet.to_string(),
    )
    .unwrap();
    assert_eq!(kind(&mut open(&dir, &installed)), 4);
}

#[test]
fn reading_the_biomes_picks_each_climates_and_bakes_unpainted_ground_with_them() {
    let (dir, installed) = package();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(std::slice::from_ref(&installed)).unwrap();
    assert_eq!(
        editing.picked(Climate::Temperate, Kind::Flat).as_deref(),
        Some("bio:grass")
    );
    assert_eq!(
        editing.picked(Climate::Cold, Kind::Flat).as_deref(),
        Some("bio:snow")
    );
    assert_eq!(editing.climate(), Climate::Temperate);
    assert_eq!(
        editing.fitting_biomes(Climate::Temperate, Kind::Steep),
        ["bio:crag"]
    );
    assert_eq!(editing.biome_names().len(), 4);
    assert_eq!(
        editing.bake_biomes().unwrap(),
        0,
        "a Land listing none is worked out on reading"
    );
    assert!(!editing.can_undo(), "outside undo");
    let grass = editing.biome_code("bio:grass", false).unwrap();
    assert_eq!(terrain(&editing, 100.0, 100.0), grass);
    assert_ne!(grass, 0, "climates are listed in order, cold's first");
    editing.save().unwrap();
    let list = std::fs::read_to_string(dir.path().join("hills/lands/main/biomes.json")).unwrap();
    assert!(list.contains("bio:grass") && list.contains("bio:crag"), "{list}");
}

#[test]
fn painting_a_biome_bakes_the_cells_round_it_and_undoes_whole() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let circle = Shape::Circle {
        at: [2048.0, 2048.0],
        radius: 600.0,
    };
    let painted = editing
        .paint_biome(&circle, &Only::default(), Some(("bio:woods", false)))
        .unwrap();
    assert!(painted > 250);
    let woods = editing.biome_code("bio:woods", false).unwrap();
    assert_eq!(terrain(&editing, 2048.0, 2048.0), woods);
    assert_ne!(terrain(&editing, 200.0, 200.0), woods);
    editing.undo();
    assert_ne!(terrain(&editing, 2048.0, 2048.0), woods);
    assert_eq!(editing.terrain().read(|g| g.seed(32, 32)), Some(UNPAINTED));
    editing.redo();
    let sparse = Shape::Circle {
        at: [2048.0, 2048.0],
        radius: 450.0,
    };
    editing
        .paint_biome(&sparse, &Only::default(), Some(("bio:woods", true)))
        .unwrap();
    assert_eq!(terrain(&editing, 2048.0, 2048.0), woods + 1);
    editing.paint_biome(&circle, &Only::default(), None).unwrap();
    assert_ne!(
        terrain(&editing, 2048.0, 2048.0) / 16,
        woods / 16,
        "erased back to its climate's"
    );
    assert!(
        editing
            .paint_biome(&circle, &Only::default(), Some(("bio:moss", false)))
            .is_err()
    );
    assert!(
        editing.biome_code("bio:grass", true).is_err(),
        "grass has no sparse ground"
    );
}

#[test]
fn climates_and_their_areas_change_unpainted_ground() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let snow = editing.biome_code("bio:snow", false).unwrap();
    let east = Area {
        climate: Climate::Cold,
        points: vec![
            (3000.0, -500.0),
            (5000.0, -500.0),
            (5000.0, 5000.0),
            (3000.0, 5000.0),
        ],
    };
    let id = editing.add_climate_area(east).unwrap();
    assert_eq!(terrain(&editing, 3900.0, 2048.0), snow);
    assert_ne!(terrain(&editing, 500.0, 2048.0), snow);
    assert_eq!(editing.climate_areas().len(), 1);
    editing.remove_climate_area(&id).unwrap();
    assert_ne!(terrain(&editing, 3900.0, 2048.0), snow);
    assert!(editing.remove_climate_area(&id).is_err());
    editing.set_climate(Climate::Cold).unwrap();
    assert_eq!(terrain(&editing, 500.0, 2048.0), snow);
    editing.set_pick(Climate::Cold, Kind::Flat, "bio:woods").unwrap();
    let woods = editing.biome_code("bio:woods", false).unwrap();
    assert_eq!(terrain(&editing, 500.0, 2048.0), woods);
    assert!(editing.set_pick(Climate::Cold, Kind::Flat, "bio:moss").is_err());
    editing.save().unwrap();
    let land = std::fs::read_to_string(dir.path().join("hills/lands/main/land.json")).unwrap();
    assert!(
        land.contains("\"climate\": \"cold\"") && land.contains("bio:woods"),
        "{land}"
    );
}

#[test]
fn unpainted_ground_follows_the_ground_as_a_stroke_shapes_it() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let crag = editing.biome_code("bio:crag", false).unwrap();
    assert_ne!(terrain(&editing, 2000.0, 2000.0), crag);
    // A bank at 45°, 800 ft across.
    for gz in 200..=300 {
        for gx in 200..=300 {
            editing.set_height((gx, gz), 40 + (gx as i32 - 200) * 32);
        }
    }
    editing.end_stroke();
    assert_eq!(terrain(&editing, 2000.0, 2000.0), crag);
    editing.undo();
    assert_ne!(
        terrain(&editing, 2000.0, 2000.0),
        crag,
        "the cells undo with the ground"
    );
}

#[test]
fn a_brush_paints_squares_as_it_goes_and_their_cells_when_its_stroke_ends() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let before = terrain(&editing, 2048.0, 2048.0);
    for x in [1900.0, 2048.0, 2200.0] {
        let dab = Shape::Circle {
            at: [x, 2048.0],
            radius: 400.0,
        };
        editing
            .paint_biome_later(&dab, &Only::default(), Some(("bio:woods", false)))
            .unwrap();
    }
    let woods = editing.biome_code("bio:woods", false).unwrap();
    assert_eq!(editing.terrain().read(|g| g.seed(32, 32)), Some(woods));
    assert_eq!(terrain(&editing, 2048.0, 2048.0), before, "not yet");
    editing.end_stroke();
    assert_eq!(terrain(&editing, 2048.0, 2048.0), woods);
    editing.undo();
    assert_eq!(terrain(&editing, 2048.0, 2048.0), before);
    assert_eq!(editing.terrain().read(|g| g.seed(32, 32)), Some(UNPAINTED));
}

#[test]
fn a_cells_biome_says_the_looks_it_gives_its_ground() {
    let (dir, installed) = package();
    let editing = open(&dir, &installed);
    let mut looks = editing.biome_looks(100.0, 100.0);
    looks.sort();
    assert_eq!(
        looks,
        ["dirt", "meadow", "rock"],
        "temperate flat ground is grass"
    );
    assert_eq!(
        editing.biome_looks(-100.0, 100.0),
        Vec::<String>::new(),
        "off the ground"
    );
}

#[test]
fn baking_a_zone_works_out_its_cells_alone_and_leaves_the_rest_as_they_were() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let id = editing
        .add_zone("West", &[[0.0, 0.0], [200.0, 0.0], [200.0, 512.0], [0.0, 512.0]])
        .unwrap()
        .zone
        .id;
    let grass = editing.biome_code("bio:grass", false).unwrap();
    editing.save().unwrap();
    // The climate changes outside the editor, so nothing's worked out again yet.
    let folder = dir.path().join("hills");
    let mut package = Package::read(&folder).unwrap();
    let land = package.lands.get_mut("main").unwrap();
    land.settings.insert("climate".into(), json!("cold"));
    package.write(&folder).unwrap();
    let mut editing = Editing::open(&folder, None).unwrap();
    editing.read_biomes(std::slice::from_ref(&installed)).unwrap();
    let snow = editing.biome_code("bio:snow", false).unwrap();
    assert_eq!(terrain(&editing, 300.0, 100.0), grass);
    let changed = editing.bake_zone_biomes(&id).unwrap();
    assert!(changed > 0);
    assert_eq!(terrain(&editing, 100.0, 100.0), snow, "inside the zone");
    assert_eq!(terrain(&editing, 300.0, 100.0), grass, "outside it");
    // Across its east edge, at x 200, the fresh snow is dithered into the old grass.
    let column = |x: f64| -> Vec<u16> {
        (0..40)
            .map(|k| terrain(&editing, x, 100.0 + f64::from(k) * 8.0))
            .collect()
    };
    for x in [100.0, 164.0] {
        assert!(
            column(x).iter().all(|&t| t == snow),
            "all snow {} ft in",
            200.0 - x
        );
    }
    for x in [236.0, 300.0] {
        assert!(
            column(x).iter().all(|&t| t == grass),
            "all grass {} ft out",
            x - 200.0
        );
    }
    // 20 ft in, mostly snow with some grass; 20 ft out, mostly grass with some snow.
    for (x, mostly, some) in [(180.0, snow, grass), (220.0, grass, snow)] {
        let c = column(x);
        let n = c.iter().filter(|&&t| t == mostly).count();
        assert!(n > c.len() / 2 && c.contains(&some), "at x {x}: {c:?}");
    }
    assert!(editing.bake_zone_biomes("nowhere").is_err());
}

#[test]
fn baking_an_area_works_out_its_cells_and_leaves_the_rest() {
    let (dir, installed) = package();
    let mut editing = open(&dir, &installed);
    let id = editing
        .add_area(&[[0.0, 0.0], [200.0, 0.0], [200.0, 512.0], [0.0, 512.0]], None)
        .unwrap()
        .id;
    let grass = editing.biome_code("bio:grass", false).unwrap();
    editing.save().unwrap();
    let folder = dir.path().join("hills");
    let mut package = Package::read(&folder).unwrap();
    let land = package.lands.get_mut("main").unwrap();
    land.settings.insert("climate".into(), json!("cold"));
    package.write(&folder).unwrap();
    let mut editing = Editing::open(&folder, None).unwrap();
    editing.read_biomes(std::slice::from_ref(&installed)).unwrap();
    let snow = editing.biome_code("bio:snow", false).unwrap();
    assert!(editing.bake_area_biomes(&id).unwrap() > 0);
    assert_eq!(terrain(&editing, 100.0, 100.0), snow, "inside the area");
    assert_eq!(terrain(&editing, 300.0, 100.0), grass, "outside it");
    assert!(editing.bake_area_biomes("nowhere").is_err());
}
