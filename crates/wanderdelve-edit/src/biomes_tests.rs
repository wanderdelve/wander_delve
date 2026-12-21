use std::collections::HashMap;

use super::biomes::*;

/// Plate (0, 0)'s 64 x 64 squares: code 0 with a block of 3, a strip of 50 with narrow borders,
/// and a disc of 6; every other square 0. The old browser editor's `v2/seedMap.js` gave
/// `biomes/reference.txt` for this layout, with these numbers as its biome indices.
fn layout(sx: i64, sz: i64) -> u16 {
    if !(0..64).contains(&sx) || !(0..64).contains(&sz) {
        return 0;
    }
    if (sx - 20).pow(2) + (sz - 48).pow(2) < 64 {
        6
    } else if (40..43).contains(&sx) {
        50
    } else if (10..30).contains(&sx) && (10..30).contains(&sz) {
        3
    } else {
        0
    }
}

fn map() -> SeedMap<fn(i64, i64) -> u16> {
    // Sandy beach's borders are 40 ft; codes 48 to 63 are its terrains here.
    SeedMap::new(
        layout as fn(i64, i64) -> u16,
        PAINTED,
        HashMap::from([(48, 40.0)]),
    )
}

fn runs(cells: &[u16]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let n = cells[i..].iter().take_while(|&&c| c == cells[i]).count();
        out.push(format!("{}x{n}", cells[i]));
        i += n;
    }
    out.join(",")
}

#[test]
fn cells_come_out_as_the_old_editor_worked_them_out() {
    let map = map();
    let mut tiles = 0;
    for line in include_str!("biomes/reference.txt").lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if words[0] == "at" {
            let (x, z): (f64, f64) = (words[1].parse().unwrap(), words[2].parse().unwrap());
            assert_eq!(map.at(x, z).to_string(), words[3], "at {x}, {z}");
        } else {
            let (tx, tz): (i64, i64) = (words[0].parse().unwrap(), words[1].parse().unwrap());
            assert_eq!(runs(&map.tile(tx, tz)), words[2], "tile {tx}, {tz}");
            tiles += 1;
        }
    }
    assert_eq!(tiles, 8);
}

#[test]
fn a_tile_keeps_its_four_commonest_biomes() {
    // Five biomes in stripes, the narrowest, biome 4's, taken over by its neighbours.
    let side = 10;
    let mut cells: Vec<u16> = (0..side * side)
        .map(|k| match k % side {
            0..=1 => 0,
            2..=3 => 16,
            4 => 64,
            5..=6 => 32,
            _ => 48 + 1,
        })
        .collect();
    limit_biomes(&mut cells, side);
    assert!(!cells.contains(&64));
    assert_eq!(cells[4], 16, "the stripe west of it spreads first, being earlier");
    assert_eq!(
        cells[9], 49,
        "sub-biomes count with their biome and keep their code"
    );
}

#[test]
fn a_tile_with_four_biomes_is_left_alone() {
    let mut cells = vec![0, 16, 32, 48];
    limit_biomes(&mut cells, 2);
    assert_eq!(cells, [0, 16, 32, 48]);
}

mod kinds {
    use wanderdelve_source::grid::Water;
    use wanderdelve_source::land::{Chunk, Ground};

    use crate::biomes::kinds::{Kind, sort};

    /// One chunk of ground, 4,096 ft a side, its corners' heights in feet by `h`.
    fn ground(h: impl Fn(f64, f64) -> f64) -> Ground {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(0));
        for gz in 0..=512 {
            for gx in 0..=512 {
                g.set_height(gx, gz, (h(gx as f64 * 8.0, gz as f64 * 8.0) * 4.0).round() as i32);
            }
        }
        g
    }

    /// The kind of the square at (x, z) ft.
    fn kind(kinds: &[Kind], x: f64, z: f64) -> Kind {
        kinds[(z / 64.0) as usize * 64 + (x / 64.0) as usize]
    }

    /// Ground falling gently west, at 100 ft over the middle.
    fn gentle(x: f64) -> f64 {
        50.0 + x * 0.025
    }

    #[test]
    fn gentle_ground_is_flat() {
        let kinds = sort(&ground(|x, _| gentle(x)), (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 2000.0), Kind::Flat);
    }

    #[test]
    fn a_steep_bank_is_steep() {
        // A bank at 45° between x 1,800 and 2,200 ft.
        let g = ground(|x, _| gentle(x) + (x - 1800.0).clamp(0.0, 400.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 2000.0), Kind::Steep);
        assert_eq!(kind(&kinds, 1500.0, 2000.0), Kind::Flat);
    }

    #[test]
    fn a_hollow_and_still_waters_banks_are_wet() {
        // A hollow 20 ft deep, 300 ft across.
        let g = ground(|x, z| gentle(x) - (20.0 - (x - 2000.0).hypot(z - 1000.0) / 7.5).max(0.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 2000.0, 1000.0), Kind::Wet);
        assert_eq!(kind(&kinds, 2000.0, 3000.0), Kind::Flat);
        let mut g = ground(|x, _| gentle(x));
        g.set_water(
            31,
            46,
            Water {
                kind: 3,
                level: 400,
                wet: 1,
            },
        );
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kinds[46 * 64 + 32], Kind::Wet);
        assert_eq!(kinds[46 * 64 + 34], Kind::Flat);
    }

    #[test]
    fn ground_low_by_the_sea_is_a_shore() {
        // Sea over the westmost squares, the ground rising 1 ft in 20 from it.
        let mut g = ground(|x, _| (x - 256.0) / 20.0);
        for sz in 0..64 {
            for sx in 0..4 {
                g.set_water(
                    sx,
                    sz,
                    Water {
                        kind: 1,
                        level: 0,
                        wet: u64::MAX,
                    },
                );
            }
        }
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 300.0, 2000.0), Kind::Shore);
        assert_eq!(kind(&kinds, 700.0, 2000.0), Kind::Flat, "too far from the sea");
    }

    #[test]
    fn ground_far_over_the_floor_round_it_is_high() {
        // A plateau 1,000 ft up over the east half, reached by a gentle ramp.
        let g = ground(|x, _| gentle(x) + ((x - 1000.0) * 0.5).clamp(0.0, 1000.0));
        let kinds = sort(&g, (0, 0), (64, 64));
        assert_eq!(kind(&kinds, 3500.0, 2000.0), Kind::High);
        assert_eq!(kind(&kinds, 500.0, 2000.0), Kind::Flat);
    }
}

mod bake {
    use std::collections::{HashMap, HashSet};

    use wanderdelve_source::land::{Chunk, Ground};

    use crate::biomes::bake::{AUTOMATIC, Automatic};
    use crate::biomes::climate::{Area, Climate, climates};
    use crate::biomes::kinds::Kind;

    /// One chunk nobody painted, falling gently west, with a bank at 45° from x 1,800 to 2,200 ft.
    fn ground() -> Ground {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(0));
        assert_eq!(g.seed(0, 0), Some(AUTOMATIC));
        for gz in 0..=512 {
            for gx in 0..=512 {
                let x = gx as f64 * 8.0;
                let h = 50.0 + x * 0.025 + (x - 1800.0).clamp(0.0, 400.0);
                g.set_height(gx, gz, (h * 4.0).round() as i32);
            }
        }
        g
    }

    fn automatic() -> Automatic {
        Automatic {
            climate: Some(Climate::Temperate),
            codes: HashMap::from([
                ((Climate::Temperate, Kind::Flat), 16),
                ((Climate::Temperate, Kind::Steep), 32),
                ((Climate::Cold, Kind::Flat), 48),
            ]),
            ..Automatic::default()
        }
    }

    /// Bakes tiles from `from` to before `to`, giving the tiles that changed.
    fn bake(g: &mut Ground, auto: &Automatic, from: (i64, i64), to: (i64, i64)) -> Vec<(i64, i64)> {
        let mut tiles = Vec::new();
        for ((gx, gz), t) in crate::biomes::bake::bake(g, auto, from, to) {
            g.set_terrain(gx, gz, t);
            let tile = (gx / 64, gz / 64);
            if !tiles.contains(&tile) {
                tiles.push(tile);
            }
        }
        tiles
    }

    fn at(g: &Ground, x: f64, z: f64) -> u16 {
        g.terrain((x / 8.0) as i64, (z / 8.0) as i64).unwrap()
    }

    #[test]
    fn unpainted_ground_takes_its_climates_biome_for_its_kind() {
        let mut g = ground();
        let changed = bake(&mut g, &automatic(), (0, 0), (8, 8));
        assert_eq!(changed.len(), 64);
        assert_eq!(at(&g, 2000.0, 2000.0), 32, "the bank");
        assert_eq!(at(&g, 1000.0, 2000.0), 16);
        assert!(
            bake(&mut g, &automatic(), (0, 0), (8, 8)).is_empty(),
            "the same again"
        );
    }

    #[test]
    fn a_climates_area_gives_its_own_biomes() {
        let mut g = ground();
        let mut auto = automatic();
        let east = vec![
            (2600.0, -100.0),
            (5000.0, -100.0),
            (5000.0, 5000.0),
            (2600.0, 5000.0),
        ];
        auto.areas.push(Area {
            climate: Climate::Cold,
            points: east,
        });
        bake(&mut g, &auto, (0, 0), (8, 8));
        assert_eq!(at(&g, 3800.0, 2000.0), 48);
        assert_eq!(at(&g, 400.0, 2000.0), 16);
        assert_eq!(at(&g, 2000.0, 2000.0), 32, "the bank, still temperate there");
    }

    #[test]
    fn painted_squares_win_and_tools_sub_biomes_stay() {
        let mut g = ground();
        for sz in 0..20 {
            for sx in 0..12 {
                g.set_seed(sx, sz, 64);
            }
        }
        g.set_terrain(50, 50, 65);
        g.set_terrain(51, 50, 66);
        let auto = Automatic {
            sparse: HashSet::from([66]),
            ..automatic()
        };
        bake(&mut g, &auto, (0, 0), (8, 8));
        assert_eq!(at(&g, 300.0, 300.0), 64);
        assert_eq!(g.terrain(50, 50), Some(65), "a tool's sub-biome");
        assert_eq!(g.terrain(51, 50), Some(64), "sparse comes from the seeds");
        assert_eq!(at(&g, 1000.0, 3500.0), 16);
    }

    #[test]
    fn the_last_area_holding_a_square_gives_its_climate() {
        let square = |x0: f64, x1: f64, c| Area {
            climate: c,
            points: vec![(x0, 0.0), (x1, 0.0), (x1, 640.0), (x0, 640.0)],
        };
        let areas = [
            square(0.0, 640.0, Climate::Hot),
            square(320.0, 640.0, Climate::Dry),
        ];
        let got = climates(&areas, Climate::Cold, (0, 0), (12, 1));
        assert_eq!(got[0], Climate::Hot);
        assert_eq!(got[7], Climate::Dry);
        assert_eq!(got[11], Climate::Cold);
        assert_eq!(Climate::named("dry"), Some(Climate::Dry));
        assert_eq!(Climate::named("wet"), None);
    }
}

mod land {
    use serde_json::{Map, Value, json};
    use wanderdelve_ground::biome_assets::BiomeAsset;
    use wanderdelve_source::records::Records;

    use crate::biomes::climate::{Area, Climate};
    use crate::biomes::kinds::Kind;
    use crate::biomes::land::*;

    fn asset(name: &str, tags: &[&str], more: Value) -> BiomeAsset {
        let mut definition = json!({"name": name, "tags": tags});
        definition
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        BiomeAsset {
            name: format!("stock-objects:{name}"),
            definition,
        }
    }

    fn assets() -> Vec<BiomeAsset> {
        vec![
            asset("plains", &["plains", "flat", "temperate"], json!({})),
            asset("meadow", &["flat", "temperate"], json!({})),
            asset("rocky", &["steep", "temperate", "cold"], json!({})),
            asset("snowfield", &["flat", "cold"], json!({})),
            asset("sandy-beach", &["shore", "hot"], json!({"border": 40})),
            asset(
                "forest",
                &["forest"],
                json!({"subBiomes": [{"id": 1, "name": "sparse"}]}),
            ),
        ]
    }

    #[test]
    fn picks_once_among_the_biomes_tagged_for_each_climate_and_kind() {
        let mut settings = Map::new();
        assert!(pick_missing(&mut settings, "main", &assets()));
        let flat = pick(&settings, Climate::Temperate, Kind::Flat).unwrap();
        assert!(["stock-objects:plains", "stock-objects:meadow"].contains(&flat));
        assert_eq!(
            pick(&settings, Climate::Cold, Kind::Steep),
            Some("stock-objects:rocky")
        );
        assert_eq!(pick(&settings, Climate::Hot, Kind::Flat), None, "nothing fits");
        let kept = settings.clone();
        assert!(
            !pick_missing(&mut settings, "main", &assets()),
            "nothing more to pick"
        );
        assert_eq!(settings, kept);
        set_pick(
            &mut settings,
            Climate::Temperate,
            Kind::Flat,
            "stock-objects:meadow",
        );
        assert_eq!(
            pick(&settings, Climate::Temperate, Kind::Flat),
            Some("stock-objects:meadow")
        );
    }

    #[test]
    fn works_out_codes_widths_and_sparse_terrains_from_the_list() {
        let mut settings = Map::new();
        settings.insert("climate".into(), json!("cold"));
        set_pick(
            &mut settings,
            Climate::Cold,
            Kind::Flat,
            "stock-objects:snowfield",
        );
        set_pick(
            &mut settings,
            Climate::Hot,
            Kind::Shore,
            "stock-objects:sandy-beach",
        );
        let mut records = Records::default();
        let area = Area {
            climate: Climate::Hot,
            points: vec![(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)],
        };
        records.insert(AREAS, "climate1", area_record(&area)).unwrap();
        records
            .insert(
                AREAS,
                "climate2",
                Map::from_iter([("climate".into(), json!("wet"))]),
            )
            .unwrap();
        let mut list = vec![
            Some("stock-objects:forest".to_string()),
            None,
            Some("stock-objects:snowfield".to_string()),
        ];
        let auto = automatic(&settings, &records, &mut list, &assets());
        assert_eq!(auto.climate, Some(Climate::Cold));
        assert_eq!(auto.areas, [area], "a record that isn't an area is passed over");
        assert_eq!(auto.codes[&(Climate::Cold, Kind::Flat)], 32);
        assert_eq!(
            auto.codes[&(Climate::Hot, Kind::Shore)],
            48,
            "put at the list's end"
        );
        assert_eq!(list.len(), 4);
        assert_eq!(auto.widths.get(&48), Some(&40.0));
        assert!(auto.sparse.contains(&1));
        assert_eq!(climate(&Map::new()), Climate::Temperate);
    }
}

mod paint {
    use wanderdelve_source::grid::Water;
    use wanderdelve_source::land::{Chunk, Ground};

    use crate::biomes::paint::{Only, Shape};

    /// One flat chunk at 100 ft, with a bank at 45° from x 2,000 ft up to 200 ft.
    fn ground() -> Ground {
        let mut g = Ground::default();
        g.insert(0, 0, Chunk::flat(400));
        for gz in 0..=512 {
            for gx in 250..=512 {
                let h = 100.0 + ((gx as f64 * 8.0) - 2000.0).clamp(0.0, 100.0);
                g.set_height(gx, gz, (h * 4.0) as i32);
            }
        }
        g
    }

    #[test]
    fn a_circle_covers_the_squares_with_their_middles_in_it() {
        let g = ground();
        let all = Only::default();
        let got = Shape::Circle {
            at: [64.0, 64.0],
            radius: 50.0,
        }
        .squares(&g, &all)
        .unwrap();
        assert_eq!(got, [(0, 0), (1, 0), (0, 1), (1, 1)]);
        let off = Shape::Circle {
            at: [0.0, 0.0],
            radius: 50.0,
        }
        .squares(&g, &all)
        .unwrap();
        assert_eq!(off, [(0, 0)], "off the ground isn't covered");
        assert!(
            Shape::Circle {
                at: [0.0, 0.0],
                radius: 0.0
            }
            .squares(&g, &all)
            .is_err()
        );
    }

    #[test]
    fn an_outline_covers_the_squares_inside_it() {
        let g = ground();
        let tri = Shape::Area(vec![[0.0, 0.0], [640.0, 0.0], [0.0, 640.0]]);
        let got = tri.squares(&g, &Only::default()).unwrap();
        assert!(got.contains(&(0, 0)) && got.contains(&(8, 0)) && !got.contains(&(9, 9)));
        assert!(
            Shape::Area(vec![[0.0, 0.0], [1.0, 1.0]])
                .squares(&g, &Only::default())
                .is_err()
        );
    }

    #[test]
    fn a_fill_covers_what_is_painted_as_its_square_is_jumping_narrow_gaps() {
        let mut g = ground();
        for sx in 0..64 {
            g.set_seed(sx, 10, 16);
            g.set_seed(sx, 12, 16);
        }
        g.set_seed(5, 12, 32);
        g.set_seed(6, 12, 32);
        g.set_seed(5, 30, 16);
        let got = Shape::Fill {
            at: [100.0, 10.5 * 64.0],
        }
        .squares(&g, &Only::default())
        .unwrap();
        assert_eq!(got.len(), 64 * 2 - 2, "both rows, across the gaps between them");
        assert!(!got.contains(&(5, 30)), "too far");
        assert!(
            Shape::Fill { at: [-10.0, 0.0] }
                .squares(&g, &Only::default())
                .is_err()
        );
    }

    #[test]
    fn painting_keeps_to_the_ground_asked_for() {
        let mut g = ground();
        g.set_water(
            3,
            3,
            Water {
                kind: 3,
                level: 500,
                wet: 1,
            },
        );
        let row = Shape::Area(vec![[0.0, 192.0], [4096.0, 192.0], [4096.0, 256.0], [0.0, 256.0]]);
        let steep = Only {
            slope: Some([35.0, 90.0]),
            ..Only::default()
        };
        let got = row.squares(&g, &steep).unwrap();
        assert!(!got.is_empty() && got.iter().all(|&(sx, _)| (31..=33).contains(&sx)));
        let high = Only {
            height: Some([150.0, 1000.0]),
            ..Only::default()
        };
        assert!(row.squares(&g, &high).unwrap().iter().all(|&(sx, _)| sx >= 32));
        let near = Only {
            water: Some(100.0),
            ..Only::default()
        };
        assert_eq!(row.squares(&g, &near).unwrap(), [(2, 3), (3, 3), (4, 3)]);
        let far = Only {
            water: Some(-100.0),
            ..Only::default()
        };
        assert_eq!(row.squares(&g, &far).unwrap().len(), 61);
    }
}
