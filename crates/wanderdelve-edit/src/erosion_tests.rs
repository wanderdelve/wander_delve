//! The erosion port, held to numbers the old browser editor's code gives for the same input, and
//! erosion over an area of a Land.

use wanderdelve_source::grid::Water;
use wanderdelve_source::land::{Chunk, Ground};

use crate::erosion::droplets::wear;
use crate::erosion::eroder::{Eroder, Grid, Style, Tuning, hold_of, rock_hold, wetted};
use crate::erosion::hydrology::{Basins, basins, drain, drain_basin, edges};
use crate::erosion::job::{Job, Stage, show};
use crate::erosion::rock::{LAYER_CONTRAST, body_at, hardness, wavy_hardness};
use crate::erosion::weather;
use crate::erosion::{self, Pass};
use crate::noise::{fbm, hash2};
use crate::outlines::{inside, to_edge};
use crate::terrain::Terrain;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} vs {b}");
}

#[test]
fn noise_and_rock_come_out_as_the_old_editor_made_them() {
    near(hash2(3, -7, 12345), 0.6940000518225133);
    near(hash2(-100000, 99999, -5), 0.5989207192324102);
    near(fbm(1234.5, -678.25, 77, 512.0, 2), 0.19944598497056523);
    near(fbm(-9000.0, 4000.0, 0x0051_ed27, 3000.0, 3), -0.6070176575216258);
    let b = body_at(5000.0, -12000.0);
    near(b.hardness, 1.5671022663782372);
    near(b.layer_ft, 25.575325223617256);
    near(b.dip[0], -0.05900398720396542);
    near(b.dip[1], 0.05630516269002217);
    near(b.phase, 0.37577250390313566);
    near(hardness(5000.0, 300.0, -12000.0, &b), 2.477806244083568);
}

/// A cone of a hill 200 ft high, 40 by 30 cells of 16 ft, with ripples over it.
fn hill() -> Grid {
    let (nx, nz) = (40, 30);
    let mut heights = vec![0.0; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let (fi, fj) = (i as f64, j as f64);
            heights[j * nx + i] = (200.0 - 6.0 * (fi - 20.0).hypot(fj - 15.0)).max(0.0)
                + 3.0 * (fi * 1.3).sin() * (fj * 0.7).cos();
        }
    }
    Grid {
        heights,
        nx,
        nz,
        cell: 16.0,
        x0: 1000.0,
        z0: 2000.0,
    }
}

#[test]
fn water_drains_as_the_old_editor_drained_it() {
    let g = hill();
    let d = drain(&g.heights, g.nx, g.nz, g.cell, &edges(g.nx, g.nz), None);
    near(d.area[15 * 40 + 5], 1280.0);
    near(d.area[3 * 40 + 20], 2816.0);
    assert_eq!(d.receiver[15 * 40 + 5], 644);
    assert_eq!(d.receiver[10 * 40 + 30], 431);
}

#[test]
fn erosion_cuts_as_the_old_editor_cut() {
    let g = hill();
    let n = g.nx * g.nz;
    let mut eroder = Eroder::new(
        g.clone(),
        Tuning {
            varied: false,
            ..Style::Mountains.into()
        },
        vec![1.0; n],
        edges(g.nx, g.nz),
    );
    for _ in 0..10 {
        eroder.step();
    }
    let h = eroder.finish();
    near(h[15 * 40 + 20], 198.91212589112465);
    near(h[15 * 40 + 10], 143.38107491580018);
    near(h[20 * 40 + 25], 157.7391657397593);
    near(h.iter().sum(), 144699.2202611917);
}

/// Two hills in a sea, 60 by 40 cells of 16 ft, so water leaves by many outlets.
fn islands() -> (Grid, Vec<u8>) {
    let (nx, nz) = (60, 40);
    let mut heights = vec![0.0; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let (fi, fj) = (i as f64, j as f64);
            let a = 160.0 - 9.0 * (fi - 18.0).hypot(fj - 20.0);
            let b = 220.0 - 8.0 * (fi - 42.0).hypot(fj - 18.0);
            heights[j * nx + i] = a.max(b).max(-20.0) + 2.0 * (fi * 0.9).sin() * (fj * 1.7).cos();
        }
    }
    let outlets = heights
        .iter()
        .enumerate()
        .map(|(k, &h)| {
            u8::from(h < 0.0 || k % nx == 0 || k / nx == 0 || k % nx == nx - 1 || k / nx == nz - 1)
        })
        .collect();
    let grid = Grid {
        heights,
        nx,
        nz,
        cell: 16.0,
        x0: 0.0,
        z0: 0.0,
    };
    (grid, outlets)
}

#[test]
fn basins_part_the_land_by_where_its_water_leaves() {
    let (g, outlets) = islands();
    let d = drain(&g.heights, g.nx, g.nz, g.cell, &outlets, None);
    let b = basins(&d);
    assert!(b.cells.len() > 10, "{} basins", b.cells.len());
    let mut counted = 0;
    for (id, cells) in b.cells.iter().enumerate() {
        assert_eq!(outlets[cells[0]], 1, "a basin starts at its outlet");
        assert!(cells[1..].iter().all(|&c| outlets[c] == 0));
        for (n, &c) in cells.iter().enumerate() {
            assert_eq!((b.label[c], b.slot[c]), (id as u32, n as u32));
        }
        let heights: Vec<f64> = cells.iter().map(|&c| g.heights[c]).collect();
        let alone = drain_basin(&heights, &b, id as u32, g.nx, g.nz, g.cell, 1, false);
        assert_eq!(alone.order[0], 0);
        assert_eq!(
            alone.area[0],
            cells.len() as f64 * 256.0,
            "all its water leaves by its outlet"
        );
        counted += cells.len();
    }
    let land = (0..g.nx * g.nz).filter(|&k| outlets[k] == 0).count();
    assert_eq!(counted, land + b.cells.len(), "every land cell's in a basin");
}

#[test]
fn erosion_comes_out_the_same_however_many_threads_share_it() {
    let (g, outlets) = islands();
    let n = g.nx * g.nz;
    let weight: Vec<f64> = g
        .heights
        .iter()
        .map(|&h| if h < 0.0 { 0.0 } else { 1.0 })
        .collect();
    let run = |workers| {
        let mut eroder = Eroder::new(g.clone(), Style::Hills, weight.clone(), outlets.clone());
        eroder.set_workers(workers);
        for _ in 0..25 {
            eroder.step();
        }
        eroder.finish()
    };
    let one = run(1);
    assert_eq!(one, run(5));
    assert!(one.iter().zip(&g.heights).any(|(a, b)| a < &(b - 1.0)), "it cuts");
    assert!(
        (0..n)
            .filter(|&k| weight[k] == 0.0)
            .all(|k| one[k] == g.heights[k]),
        "the sea floor stays"
    );
}

#[test]
fn drops_wear_as_the_old_editors_wore() {
    let g = hill();
    let n = g.nx * g.nz;
    let worn = wear(
        &g,
        &vec![1.0; n],
        &hold_of(&g.heights, None, Style::Mountains.top()),
    );
    near(worn[15 * 40 + 12], 142.46502978542858);
    near(worn.iter().sum(), 140424.04314923918);
}

#[test]
fn rings_say_whats_inside_them_and_how_far_their_edge_is() {
    let square = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
    assert!(inside(&square, [50.0, 50.0]));
    assert!(!inside(&square, [150.0, 50.0]));
    assert_eq!(to_edge(&square, [50.0, 20.0]), 20.0);
    assert_eq!(to_edge(&square, [130.0, 50.0]), 30.0);
}

/// One chunk with a ridge of a hill across it, 300 ft high, and sea over its west edge.
fn land() -> Ground {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..=512i64 {
        for gx in 0..=512i64 {
            let ridge = (300.0 - 1.2 * ((gz - 256) as f64 * 8.0).abs()).max(0.0);
            let sea = if gx < 20 { -60.0 } else { 0.0 };
            ground.set_height(gx, gz, ((10.0 + ridge + sea) * 4.0) as i32);
        }
    }
    // The sea's water over the cells west of x = 160 ft.
    for sz in 0..64 {
        for sx in 0..3i64 {
            let wet = (0..64u64)
                .filter(|bit| sx * 8 + ((*bit % 8) as i64) < 20)
                .fold(0u64, |w, bit| w | 1 << bit);
            ground.set_water(
                sx,
                sz,
                Water {
                    kind: 1,
                    level: 0,
                    wet,
                },
            );
        }
    }
    ground
}

#[test]
fn low_ground_the_sea_doesnt_cover_erodes_and_drains_on() {
    // A dry hollow 30 ft under sea level, 800 ft long, between the ridge and the sea's shore.
    let mut ground = land();
    for gz in 60..160i64 {
        for gx in 20..512i64 {
            let hollow = -30.0 + 0.08 * ((gx - 120) as f64 * 8.0).abs();
            let h = ground.height(gx, gz).unwrap();
            ground.set_height(gx, gz, h.min((hollow * 4.0) as i32).max(h - 400));
        }
    }
    let dry_low = |g: &Ground| (100..140).all(|gx| g.height(gx, 100).unwrap() < 0);
    assert!(dry_low(&ground));
    let changed = erosion::changes(&ground, None, Pass::Erode(Style::Hills), 10, &mut |_| true)
        .unwrap()
        .unwrap()
        .heights;
    assert!(
        changed
            .iter()
            .any(|&((gx, gz), _)| ground.height(gx, gz).unwrap() < 0 && gx >= 20),
        "dry ground under sea level erodes"
    );
    assert!(changed.iter().all(|&((gx, _), _)| gx >= 20), "the sea's left");
    let flow = crate::erosion::flow::Flow::of(&ground).unwrap();
    assert!(
        flow.pits.iter().any(|([x, _], _)| (800.0..1120.0).contains(x)),
        "the hollow pools and spills on: {:?}",
        flow.pits
    );
}

#[test]
fn erosion_changes_only_the_area_and_leaves_the_sea_floor() {
    let ground = land();
    let area = [
        [1200.0, 1200.0],
        [2800.0, 1200.0],
        [2800.0, 2800.0],
        [1200.0, 2800.0],
    ];
    let changed = erosion::changes(
        &ground,
        Some(&area),
        Pass::Erode(Style::Mountains),
        20,
        &mut |_| true,
    )
    .unwrap()
    .unwrap()
    .heights;
    assert!(changed.len() > 1000, "{} changed", changed.len());
    for &((gx, gz), _) in &changed {
        let (x, z) = (gx as f64 * 8.0, gz as f64 * 8.0);
        assert!(inside(&area, [x, z]), "{gx},{gz} outside");
    }
    let near_edge = changed
        .iter()
        .filter(|&&((gx, gz), h)| {
            let (x, z) = (gx as f64 * 8.0, gz as f64 * 8.0);
            to_edge(&area, [x, z]) < 16.0 && (h - ground.height(gx, gz).unwrap()).abs() > 4
        })
        .count();
    assert_eq!(near_edge, 0, "the change eases in from the edge");

    let whole = erosion::changes(&ground, None, Pass::Erode(Style::Hills), 5, &mut |_| true)
        .unwrap()
        .unwrap()
        .heights;
    assert!(whole.len() > 1000);
    assert!(
        whole
            .iter()
            .all(|&((gx, gz), _)| ground.height(gx, gz).unwrap() >= 0),
        "the sea floor's left"
    );
}

#[test]
fn erosion_says_how_far_along_it_is_and_stops_when_asked() {
    let ground = land();
    let area = [[1200.0, 1200.0], [2000.0, 1200.0], [2000.0, 2000.0]];
    let mut heard = Vec::new();
    let done = erosion::changes(&ground, Some(&area), Pass::Erode(Style::Mountains), 4, &mut |p| {
        heard.push(p);
        true
    })
    .unwrap();
    assert!(done.is_some());
    assert_eq!(heard.first(), Some(&0.0));
    assert_eq!(heard.last(), Some(&1.0));
    assert!(heard.windows(2).all(|w| w[0] <= w[1]));
    let stopped = erosion::changes(&ground, Some(&area), Pass::Erode(Style::Mountains), 4, &mut |p| {
        p < 0.5
    })
    .unwrap();
    assert!(stopped.is_none());
    assert!(erosion::check(Some(&area[..2]), 4).is_err());
    assert!(erosion::check(None, 0).is_err());
}

#[test]
fn a_run_steps_shows_the_ground_as_it_stands_and_finishes() {
    let ground = land();
    let area = [
        [1200.0, 1200.0],
        [2800.0, 1200.0],
        [2800.0, 2800.0],
        [1200.0, 2800.0],
    ];
    let mut run = erosion::Run::start(&ground, Some(&area), Style::Mountains, 6)
        .unwrap()
        .unwrap();
    assert_eq!(run.progress(), 0.0);
    let worn = run.preview(&ground);
    assert!(!worn.is_empty(), "the rain's worn it before a step");
    let mut steps = 0;
    while run.step() {
        steps += 1;
    }
    assert_eq!(steps, 6);
    assert!(run.progress() < 1.0, "finishing is still to come");
    let preview = run.preview(&ground);
    assert!(preview.len() > 1000, "{} previewed", preview.len());
    assert_ne!(preview, worn, "each step shows");
    let done = run.finish(&ground);
    let whole = erosion::changes(
        &ground,
        Some(&area),
        Pass::Erode(Style::Mountains),
        6,
        &mut |_| true,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        done, whole,
        "a run stepped by hand comes out as one run straight through"
    );
    assert!(
        erosion::Run::start(&Ground::default(), None, Style::Hills, 6)
            .unwrap()
            .is_none()
    );
}

#[test]
fn valleys_carve_the_ground_smooth_and_leave_the_sea_floor() {
    let mut ground = land();
    // A sharp block 40 ft high and 48 ft across, far smaller than the broad pass's cells.
    for gz in 200..206 {
        for gx in 300..306 {
            let h = ground.height(gx, gz).unwrap();
            ground.set_height(gx, gz, h + 160);
        }
    }
    let changed = erosion::changes(&ground, None, Pass::Valleys, 30, &mut |_| true)
        .unwrap()
        .unwrap()
        .heights;
    let mut after = ground.clone();
    for &((gx, gz), h) in &changed {
        after.set_height(gx, gz, h);
    }
    let step = |g: &Ground| (g.height(303, 203).unwrap() - g.height(303, 210).unwrap()).abs();
    assert!(step(&ground) >= 160);
    assert!(
        step(&after) < 80,
        "most of the block is softened away: {} quarter feet",
        step(&after)
    );
    assert!(
        changed
            .iter()
            .all(|&((gx, gz), _)| ground.height(gx, gz).unwrap() >= 0),
        "the sea floor's left"
    );
    let ridge_top = |g: &Ground| (0..512).map(|gx| g.height(gx, 256).unwrap()).max().unwrap();
    assert!(ridge_top(&after) < ridge_top(&ground), "the ridge is worn");
}

#[test]
fn flow_finds_basins_and_pits_and_draws_them_over_a_map() {
    use crate::erosion::flow::Flow;
    use crate::map::Area;
    // A valley down the middle, falling north to the Land's edge, so its water gathers.
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    for gz in 0..512i64 {
        for gx in 0..512i64 {
            let h = 40.0 + 0.4 * ((gx - 256) as f64).abs() + 0.2 * gz as f64;
            ground.set_height(gx, gz, (h * 4.0) as i32);
        }
    }
    // A hollow 20 ft deep and 160 ft across in its floor.
    for gz in 300..320 {
        for gx in 240..260 {
            let h = ground.height(gx, gz).unwrap();
            ground.set_height(gx, gz, h - 80);
        }
    }
    let flow = Flow::of(&ground).unwrap();
    assert!(flow.basins >= 1, "{} basins: the valley's", flow.basins);
    let hollow = flow
        .pits
        .iter()
        .find(|([x, z], _)| (1920.0..2080.0).contains(x) && (2400.0..2560.0).contains(z));
    assert!(hollow.is_some_and(|&(_, depth)| depth > 10.0), "{:?}", flow.pits);
    let area = Area {
        from: [0.0, 0.0],
        to: [4096.0, 4096.0],
        ft_per_px: 16.0,
    };
    let mut picture = image::RgbaImage::from_pixel(256, 256, image::Rgba([100, 100, 100, 255]));
    flow.draw(&mut picture, area);
    let has = |c: [u8; 3]| picture.pixels().any(|p| p.0[..3] == c);
    assert!(has([40, 90, 230]), "streams drawn");
    assert!(has([220, 30, 30]), "the hollow's marked");
    assert!(Flow::of(&Ground::default()).is_none());

    let near = flow.near(2048.0, 2048.0, 300.0, 2);
    assert!(
        near.basins
            .iter()
            .all(|&([x, z], _)| (x - 2048.0).abs() <= 340.0 && (z - 2048.0).abs() <= 340.0)
    );
    let cells = (600.0 / flow.cell_ft() / 2.0) as usize;
    assert!(
        near.basins.len() > cells * cells / 2,
        "{} basin cells",
        near.basins.len()
    );
    assert!(!near.streams.is_empty(), "the valley's stream runs through");
    assert!(near.streams.iter().all(|s| (1.0..=10.0).contains(&s.2)));
    assert!(near.pits.is_empty(), "the hollow's further off");
    assert_eq!(flow.near(2000.0, 2480.0, 200.0, 1).pits.len(), 1);
    assert!(
        flow.near(-50_000.0, 0.0, 100.0, 1) == Default::default(),
        "nothing off the Land"
    );
}

#[test]
fn the_sea_spreads_over_ground_cut_under_its_level_that_it_reaches() {
    // A dry hollow 10 ft under sea level behind a bank 2 ft over it, beside the sea.
    let mut ground = land();
    for gz in 100..200i64 {
        for gx in 20..60i64 {
            let h = if gx < 24 { 2.0 } else { -10.0 };
            ground.set_height(gx, gz, (h * 4.0) as i32);
        }
    }
    let b = [0.0, 0.0, 4096.0, 4096.0];
    assert_eq!(erosion::sea_level(&ground, b), Some(0));
    assert!(
        erosion::sea_spread(&ground, 0, &[]).is_empty(),
        "the bank holds the sea out"
    );
    // Cut a gap through the bank, row by row as erosion gives its changes.
    let gap: Vec<_> = (140..=150i64)
        .flat_map(|gz| (20..=24i64).map(move |gx| ((gx, gz), -8)))
        .collect();
    let water = erosion::sea_spread(&ground, 0, &gap);
    let wet = |gx: i64, gz: i64| {
        water.iter().any(|&((sx, sz), w)| {
            sx == gx / 8 && sz == gz / 8 && w.kind == 1 && w.wet >> ((gz % 8) * 8 + gx % 8) & 1 == 1
        })
    };
    assert!(wet(22, 145), "the gap floods");
    assert!(
        !wet(40, 120),
        "the hollow behind it was dry ground under the sea's level, and stays"
    );
    assert!(!wet(22, 120), "the bank stays dry");
    assert!(!wet(100, 300), "and the ground over sea level");
}

#[test]
fn ground_eroded_under_the_sea_becomes_sea_and_stops_changing() {
    let (g, outlets) = islands();
    let n = g.nx * g.nz;
    let weight: Vec<f64> = g
        .heights
        .iter()
        .map(|&h| if h < 0.0 { 0.0 } else { 1.0 })
        .collect();
    let mut sea: Vec<u8> = g.heights.iter().map(|&h| u8::from(h < 0.0)).collect();
    let mut eroder = Eroder::new(g.clone(), Style::Hills, weight, outlets);
    for _ in 0..30 {
        eroder.step();
    }
    // The sea's level a foot over the lowest ground cut under where it started.
    let now = eroder.heights().to_vec();
    let level = (0..n)
        .filter(|&k| sea[k] == 0 && now[k] < g.heights[k] - 1.0)
        .map(|k| now[k] + 1.0)
        .fold(f64::INFINITY, f64::min);
    let low_ground: Vec<usize> = (0..n).filter(|&k| sea[k] == 0 && g.heights[k] < level).collect();
    eroder.flood_below(level, &mut sea);
    let flooded: Vec<usize> = (0..n).filter(|&k| sea[k] == 1 && g.heights[k] >= 0.0).collect();
    assert!(!flooded.is_empty(), "under {level} ft");
    assert!(
        flooded.iter().all(|&k| g.heights[k] >= level),
        "ground that started under the level stays"
    );
    assert!(low_ground.iter().all(|&k| sea[k] == 0));
    for _ in 0..5 {
        eroder.step();
    }
    let h = eroder.finish();
    assert!(
        flooded.iter().all(|&k| h[k] == now[k]),
        "flooded ground stays as it was"
    );
}

#[test]
fn storms_are_mostly_weak_now_and_then_strong_and_rain_in_patches() {
    let strengths: Vec<f64> = (0..2000).map(weather::strength).collect();
    let mean = strengths.iter().sum::<f64>() / strengths.len() as f64;
    assert!((0.9..1.1).contains(&mean), "{mean}");
    assert!(strengths.iter().filter(|&&s| s < 1.0).count() > 1100);
    assert!(strengths.iter().any(|&s| s > 3.0));
    assert!(strengths.iter().all(|&s| (0.0..=6.0).contains(&s)));
    assert_eq!(weather::strength(17), weather::strength(17));

    let storm = weather::Storm::of(5, 0.0, 0.0, 30_000.0, 30_000.0);
    let rain: Vec<f64> = (0..30)
        .map(|k| storm.rain(1000.0 * k as f64, 15_000.0) / storm.strength)
        .collect();
    let (least, most) = rain
        .iter()
        .fold((f64::MAX, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
    assert!(most > 1.4 * least, "{least} {most}");
    assert_ne!(
        storm.rain(9000.0, 9000.0),
        weather::Storm::of(6, 0.0, 0.0, 30_000.0, 30_000.0).rain(9000.0, 9000.0)
    );
    assert_eq!(weather::Storm::even().rain(1234.0, -99.0), 1.0);
}

#[test]
fn hard_rock_stands_steeper_than_soft_and_wet_ground_slides_lower() {
    let deg = |t: f64| t.atan().to_degrees();
    let hold = 45f64.to_radians().tan();
    assert!((deg(rock_hold(hold, 1.0, 0.0)) - 45.0).abs() < 1e-9);
    assert!(deg(rock_hold(hold, 6.0, 0.0)) > 69.0);
    assert!(deg(rock_hold(hold, 0.25, 0.0)) < 35.0);
    assert!(deg(rock_hold(hold, 2.0, 0.0)) > 50.0);
    assert!(deg(rock_hold(hold, 1.0, 3.0)) > 47.9);
    assert_eq!(wetted(hold, 1.0), hold);
    assert!(deg(wetted(hold, 4.0)) < 40.0);
}

#[test]
fn folded_rock_layers_tilt_so_hardness_changes_along_a_level() {
    let changes = |x0: f64, z0: f64| {
        let mut flips = 0;
        let mut last = None;
        for k in 0..400 {
            let (x, z) = (x0 + 10.0 * k as f64, z0);
            let h = wavy_hardness(x, 300.0, z, &body_at(x, z));
            if last.is_some_and(|l| l != h) {
                flips += 1;
            }
            last = Some(h);
        }
        flips
    };
    let total: usize = (0..20).map(|k| changes(0.0, 5000.0 * k as f64)).sum();
    assert!(total > 40, "{total}");
    let b = body_at(5000.0, -12000.0);
    let h = wavy_hardness(5000.0, 300.0, -12000.0, &b);
    let contrast = LAYER_CONTRAST.sqrt();
    assert!((h - b.hardness * contrast).abs() < 1e-9 || (h - b.hardness / contrast).abs() < 1e-9);
}

#[test]
fn wandering_water_follows_a_slope_off_the_grids_eight_ways() {
    // A plane falling 25° round from +x, one basin leaving by its lowest corner.
    let (nx, nz, cell) = (60usize, 60usize, 16.0);
    let toward = 25f64.to_radians();
    let heights: Vec<f64> = (0..nx * nz)
        .map(|k| -(((k % nx) as f64) * toward.cos() + ((k / nx) as f64) * toward.sin()) * cell * 0.2)
        .collect();
    let mut cells: Vec<usize> = (0..nx * nz).rev().collect();
    cells.sort_by(|&a, &c| heights[a].total_cmp(&heights[c]));
    let mut slot = vec![0u32; nx * nz];
    for (n, &c) in cells.iter().enumerate() {
        slot[c] = n as u32;
    }
    let b = Basins {
        label: vec![0; nx * nz],
        slot,
        cells: vec![cells],
    };
    let mean_angle = |wander: bool| {
        let (mut sx, mut sz, mut ways) = (0.0, 0.0, std::collections::HashSet::new());
        for (id, cells) in b.cells.iter().enumerate() {
            let h: Vec<f64> = cells.iter().map(|&c| heights[c]).collect();
            let d = drain_basin(&h, &b, id as u32, nx, nz, cell, 3, wander);
            for (i, &r) in d.receiver.iter().enumerate() {
                if r == u32::MAX {
                    continue;
                }
                let (c, m) = (cells[i], cells[r as usize]);
                let (dx, dz) = (
                    (m % nx) as f64 - (c % nx) as f64,
                    (m / nx) as f64 - (c / nx) as f64,
                );
                ways.insert((dx as i64, dz as i64));
                let len = dx.hypot(dz);
                sx += dx / len;
                sz += dz / len;
            }
        }
        (sz.atan2(sx).to_degrees(), ways.len())
    };
    let (straight, _) = mean_angle(false);
    let (wandering, ways) = mean_angle(true);
    assert!((wandering - 25.0).abs() < 4.0, "wandering {wandering}°");
    assert!(
        (straight - 25.0).abs() > (wandering - 25.0).abs(),
        "straight {straight}°"
    );
    assert!(ways >= 3, "{ways} ways");
}

#[test]
fn a_job_erodes_as_a_run_does_and_ends_as_one_stroke() {
    let terrain = std::sync::Arc::new(Terrain::new(land()));
    let job = Job::start(
        terrain.clone(),
        None,
        Pass::Erode(Style::Hills),
        20,
        Box::new(|| {}),
    );
    let stroke = job.finish().unwrap();
    assert!(!stroke.is_empty());

    let mut expected = land();
    let changes = erosion::changes(&expected, None, Pass::Erode(Style::Hills), 20, &mut |_| true)
        .unwrap()
        .unwrap();
    for &((gx, gz), h) in &changes.heights {
        expected.set_height(gx, gz, h);
    }
    for &((sx, sz), w) in &changes.water {
        expected.set_water(sx, sz, w);
    }
    let heights = |g: &Ground| -> Vec<Option<i32>> {
        (0..=512)
            .flat_map(|gz| (0..=512).map(move |gx| (gx, gz)))
            .map(|(gx, gz)| g.height(gx, gz))
            .collect()
    };
    assert_eq!(terrain.read(heights), heights(&expected));
    terrain.edit(|ground| stroke.undo(ground));
    assert_eq!(
        terrain.read(heights),
        heights(&land()),
        "its stroke undoes it all"
    );
}

#[test]
fn a_stopped_job_puts_the_ground_back_and_leaves_nothing_to_undo() {
    let terrain = std::sync::Arc::new(Terrain::new(land()));
    let job = Job::start(
        terrain.clone(),
        None,
        Pass::Erode(Style::Hills),
        1000,
        Box::new(|| {}),
    );
    while job.status().stage == Stage::Reading {
        std::thread::yield_now();
    }
    job.stop();
    let stroke = job.finish().unwrap();
    assert!(stroke.is_empty());
    let start = land();
    let same =
        terrain.read(|g| (0..=512).all(|gz| (0..=512).all(|gx| g.height(gx, gz) == start.height(gx, gz))));
    assert!(same, "the ground's as it was");
}

#[test]
fn showing_the_ground_again_puts_back_corners_no_longer_changed() {
    let start = land();
    let terrain = Terrain::new(land());
    let mut stroke = wanderdelve_source::edit::Stroke::default();
    let first = vec![((30, 5), 400), ((31, 5), 401), ((30, 6), 402)];
    show(&terrain, &mut stroke, &start, &[], &first);
    let second = vec![((31, 5), 500)];
    show(&terrain, &mut stroke, &start, &first, &second);
    let at = |gx, gz| terrain.read(|g| g.height(gx, gz));
    assert_eq!(at(31, 5), Some(500));
    assert_eq!(at(30, 5), start.height(30, 5));
    assert_eq!(at(30, 6), start.height(30, 6));
    terrain.edit(|ground| stroke.undo(ground));
    assert_eq!(at(31, 5), start.height(31, 5));
}
