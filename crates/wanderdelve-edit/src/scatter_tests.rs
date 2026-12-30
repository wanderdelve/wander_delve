use std::collections::HashMap;

use crate::scatter::{Area, Biome, Cell, Fill, Grid, Land, Planned, Scatter, Where, band_share, plan};

const FOREST: usize = 1;
const PLAINS: usize = 0;

/// Flat at 10 ft, all forest, dry, unless the functions say.
struct Made {
    height: fn(f64, f64) -> f64,
    slope: fn(f64, f64) -> f64,
    biome: fn(f64, f64) -> (usize, u8),
    water: fn(f64, f64) -> Option<f64>,
}

impl Default for Made {
    fn default() -> Made {
        Made {
            height: |_, _| 10.0,
            slope: |_, _| 0.0,
            biome: |_, _| (FOREST, 0),
            water: |_, _| None,
        }
    }
}

impl Land for Made {
    fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        Some((self.height)(x, z))
    }
    fn slope_at(&self, x: f64, z: f64) -> f64 {
        (self.slope)(x, z)
    }
    fn biome_at(&self, x: f64, z: f64) -> (usize, u8) {
        (self.biome)(x, z)
    }
    fn water_at(&self, x: f64, z: f64) -> Option<f64> {
        (self.water)(x, z)
    }
}

fn kinds(name: &str) -> Vec<String> {
    match name {
        "spruce" => vec!["spruce-a".into(), "spruce-b".into(), "spruce-c".into()],
        "bush" => vec!["bush".into()],
        "boulder" => vec!["boulder".into()],
        "birch" => vec!["birch".into()],
        _ => Vec::new(),
    }
}

fn reach(kind: &str, scale: f64) -> f64 {
    (if kind.starts_with("spruce") { 3.0 } else { 1.5 }) * scale
}

fn scatter(objects: &[&str], spacing: f64) -> Scatter {
    Scatter {
        objects: objects.iter().map(|s| s.to_string()).collect(),
        spacing,
        ..Scatter::default()
    }
}

struct Options {
    land: Made,
    seed: i32,
    standing: Vec<([f64; 2], f64)>,
    allowed: fn(&str, f64, f64, f64) -> bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            land: Made::default(),
            seed: 1,
            standing: Vec::new(),
            allowed: |_, _, _, _| true,
        }
    }
}

/// A 1024 ft square filled with forest's `scatters`.
fn fill(scatters: Vec<Scatter>, o: Options) -> Vec<Planned> {
    let side = 1024.0;
    let bounds = [0.0, 0.0, side, side];
    let grid = Grid::new(&o.land, bounds);
    let inside = |x: f64, z: f64| x >= 0.0 && z >= 0.0 && x <= side && z <= side;
    let biomes = [
        Biome { id: FOREST, scatters },
        Biome {
            id: PLAINS,
            scatters: Vec::new(),
        },
    ];
    let fill = Fill {
        area: Area {
            bounds,
            inside: &inside,
            biomes: None,
        },
        grid: &grid,
        biomes: &biomes,
        kinds: &kinds,
        reach: &|kind, _, _, scale| reach(kind, scale),
        standing: o.standing,
        allowed: &o.allowed,
        seed: o.seed,
    };
    plan(&fill, &mut |_| {})
}

#[test]
fn bands_give_full_density_inside_their_share_and_none_outside() {
    let bands = vec![vec![0.0, 30.0], vec![30.0, 40.0, 0.5], vec![40.0, 50.0, 0.25]];
    let shares = [5.0, 30.0, 35.0, 45.0, 60.0].map(|v| band_share(Some(&bands), v));
    assert_eq!(shares, [1.0, 1.0, 0.5, 0.25, 0.0]);
    assert_eq!(band_share(None, 99.0), 1.0);
}

#[test]
fn bands_multiply_with_the_sub_biomes_share() {
    let s = Scatter {
        conditions: Where {
            slope: Some(vec![vec![0.0, 30.0], vec![30.0, 50.0, 0.5]]),
            ..Where::default()
        },
        sub_biomes: HashMap::from([("1".to_string(), 0.4)]),
        ..scatter(&["spruce"], 60.0)
    };
    let far = f64::INFINITY;
    let cell = Cell {
        biome: FOREST,
        sub: 1,
        slope: 35.0,
        height: 10.0,
        above_floor: 0.0,
        water: far,
        edge: far,
        cliff: far,
    };
    assert!((s.share(&cell) - 0.2).abs() < 1e-9);
    assert!((s.share(&Cell { sub: 2, ..cell }) - 0.5).abs() < 1e-9);
}

#[test]
fn a_fill_places_about_one_to_each_spacing_square_uniformly_never_overlapping() {
    let s = Scatter {
        scale: Some([1.0, 1.0]),
        ..scatter(&["spruce"], 60.0)
    };
    let placed = fill(vec![s], Options::default());
    let expected = 1024.0 * 1024.0 / (60.0 * 60.0);
    let n = placed.len() as f64;
    assert!(n > expected * 0.85 && n < expected * 1.1, "{n} of {expected}");
    let d = |p: &Planned, q: &Planned| (p.at[0] - q.at[0]).hypot(p.at[1] - q.at[1]);
    for (a, p) in placed.iter().enumerate() {
        for q in &placed[a + 1..] {
            assert!(d(p, q) >= reach(&p.kind, p.scale) + reach(&q.kind, q.scale));
        }
    }
    // Random, not spaced: some stand much nearer each other than the spacing.
    let near = placed
        .iter()
        .filter(|p| placed.iter().any(|q| !std::ptr::eq(*p, q) && d(p, q) < 20.0))
        .count();
    assert!(near as f64 > n * 0.1, "{near}");
}

#[test]
fn the_same_seed_gives_the_same_layout_and_another_another() {
    let s = || vec![scatter(&["spruce"], 80.0)];
    let seeded = |seed| {
        fill(
            s(),
            Options {
                seed,
                ..Options::default()
            },
        )
    };
    assert_eq!(seeded(3), seeded(3));
    assert_ne!(seeded(4), seeded(3));
}

#[test]
fn a_fill_keeps_to_its_bands_none_steeper_than_they_allow() {
    let land = Made {
        slope: |x, _| if x < 512.0 { 0.0 } else { 45.0 },
        ..Made::default()
    };
    let s = Scatter {
        conditions: Where {
            slope: Some(vec![vec![0.0, 30.0]]),
            ..Where::default()
        },
        ..scatter(&["spruce"], 60.0)
    };
    let placed = fill(
        vec![s],
        Options {
            land,
            ..Options::default()
        },
    );
    assert!(placed.len() > 50);
    assert!(placed.iter().all(|p| p.at[0] < 520.0));
}

#[test]
fn a_fill_thins_near_its_biomes_edge_and_grows_only_in_its_own_biome() {
    let land = Made {
        biome: |x, _| if x < 512.0 { (FOREST, 0) } else { (PLAINS, 0) },
        ..Made::default()
    };
    let s = Scatter {
        conditions: Where {
            edge: Some(vec![vec![0.0, 100.0, 0.2], vec![100.0, 9999.0]]),
            ..Where::default()
        },
        ..scatter(&["spruce"], 40.0)
    };
    let placed = fill(
        vec![s],
        Options {
            land,
            ..Options::default()
        },
    );
    assert!(placed.iter().all(|p| p.at[0] < 512.0));
    let near = placed.iter().filter(|p| p.at[0] > 412.0).count();
    let far = placed
        .iter()
        .filter(|p| p.at[0] > 212.0 && p.at[0] <= 312.0)
        .count();
    assert!((near as f64) < far as f64 * 0.5, "{near} near, {far} far");
}

#[test]
fn a_fill_thins_by_sub_biome_and_grows_by_height_over_the_floor_and_water() {
    let s = || Scatter {
        sub_biomes: HashMap::from([("1".to_string(), 0.25)]),
        ..scatter(&["spruce"], 40.0)
    };
    let sparse_land = Made {
        biome: |_, _| (FOREST, 1),
        ..Made::default()
    };
    let sparse = fill(
        vec![s()],
        Options {
            land: sparse_land,
            ..Options::default()
        },
    );
    let full = fill(vec![s()], Options::default());
    assert!((sparse.len() as f64) < full.len() as f64 * 0.35);
    // A slope up from x = 0, 1 ft each foot: the floor is the bottom, so only the low part grows.
    let hill = Made {
        height: |x, _| x.max(0.0),
        ..Made::default()
    };
    let low = Scatter {
        conditions: Where {
            above_floor: Some(vec![vec![0.0, 300.0]]),
            ..Where::default()
        },
        ..scatter(&["spruce"], 40.0)
    };
    let low = fill(
        vec![low],
        Options {
            land: hill,
            ..Options::default()
        },
    );
    assert!(low.len() > 20);
    assert!(low.iter().all(|p| p.at[0] < 310.0));
    let lake = Made {
        water: |x, _| (x < 300.0).then_some(20.0),
        ..Made::default()
    };
    let shore = Scatter {
        conditions: Where {
            water: Some(vec![vec![0.0, 50.0]]),
            ..Where::default()
        },
        ..scatter(&["spruce"], 40.0)
    };
    let shore = fill(
        vec![shore],
        Options {
            land: lake,
            ..Options::default()
        },
    );
    assert!(shore.len() > 5);
    assert!(shore.iter().all(|p| p.at[0] >= 296.0 && p.at[0] < 360.0));
}

#[test]
fn a_fill_thickens_where_a_bands_share_is_over_1() {
    let land = Made {
        biome: |x, _| if x < 512.0 { (FOREST, 0) } else { (PLAINS, 0) },
        ..Made::default()
    };
    let s = Scatter {
        conditions: Where {
            edge: Some(vec![vec![0.0, 100.0, 3.0], vec![100.0, 9999.0]]),
            ..Where::default()
        },
        ..scatter(&["bush"], 60.0)
    };
    let placed = fill(
        vec![s],
        Options {
            land,
            ..Options::default()
        },
    );
    let near = placed.iter().filter(|p| p.at[0] > 412.0).count();
    let far = placed
        .iter()
        .filter(|p| p.at[0] > 212.0 && p.at[0] <= 312.0)
        .count();
    assert!(near > far * 2, "{near} near, {far} far");
}

#[test]
fn a_fill_keeps_clear_of_what_stands_and_isnt_allowed_and_runs_scatters_in_order() {
    let o = Options {
        standing: vec![([500.0, 500.0], 200.0)],
        allowed: |_, x, _, _| x > 100.0,
        ..Options::default()
    };
    let placed = fill(vec![scatter(&["spruce"], 60.0)], o);
    assert!(
        placed
            .iter()
            .all(|p| (p.at[0] - 500.0).hypot(p.at[1] - 500.0) > 200.0 && p.at[0] > 100.0)
    );
    let both = fill(
        vec![scatter(&["spruce"], 60.0), scatter(&["boulder"], 120.0)],
        Options::default(),
    );
    let first = both.iter().position(|p| p.kind == "boulder").expect("boulders");
    assert!(first > 0);
    assert!(both[first..].iter().all(|p| p.kind == "boulder"));
}

#[test]
fn a_scatter_with_stands_groups_each_set_with_its_own_kind() {
    // How often a thing's nearest neighbour is of its own set: about half when the two are mixed
    // evenly, most of the time in stands.
    let alike = |stands: Option<f64>| {
        let s = Scatter {
            scale: Some([1.0, 1.0]),
            stands,
            ..scatter(&["bush", "birch"], 40.0)
        };
        let placed = fill(vec![s], Options::default());
        let d = |p: &Planned, q: &Planned| (p.at[0] - q.at[0]).hypot(p.at[1] - q.at[1]);
        let same = placed
            .iter()
            .filter(|p| {
                let near = placed
                    .iter()
                    .filter(|q| !std::ptr::eq(*p, *q))
                    .min_by(|a, b| d(p, a).total_cmp(&d(p, b)))
                    .unwrap();
                near.kind == p.kind
            })
            .count();
        let birches = placed.iter().filter(|p| p.kind == "birch").count();
        (
            same as f64 / placed.len() as f64,
            birches as f64 / placed.len() as f64,
        )
    };
    let (mixed, _) = alike(None);
    let (stood, birches) = alike(Some(300.0));
    assert!(mixed < 0.6, "mixed evenly, {mixed} beside their own kind");
    assert!(stood > 0.8, "in stands, {stood} beside their own kind");
    assert!(birches > 0.25 && birches < 0.75, "both grow: {birches} birches");
}
