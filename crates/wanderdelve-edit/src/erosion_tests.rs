//! The erosion port, held to numbers the old browser editor's code gives for the same input, and
//! erosion over an area of a Land.

use wanderdelve_source::land::{Chunk, Ground};

use crate::erosion::droplets::wear;
use crate::erosion::eroder::{Eroder, Grid, Style, hold_of};
use crate::erosion::hydrology::{drain, edges};
use crate::erosion::noise::{fbm, hash2};
use crate::erosion::rock::{body_at, hardness};
use crate::erosion::{self, in_ring, to_edge};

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
    assert_eq!(d.receiver[15 * 40 + 5], Some(644));
    assert_eq!(d.receiver[10 * 40 + 30], Some(431));
}

#[test]
fn erosion_cuts_as_the_old_editor_cut() {
    let g = hill();
    let n = g.nx * g.nz;
    let mut eroder = Eroder::new(g.clone(), Style::Mountains, vec![1.0; n], edges(g.nx, g.nz));
    for _ in 0..10 {
        eroder.step();
    }
    let h = eroder.finish();
    near(h[15 * 40 + 20], 198.91212589112465);
    near(h[15 * 40 + 10], 143.38107491580018);
    near(h[20 * 40 + 25], 157.7391657397593);
    near(h.iter().sum(), 144699.2202611917);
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
    assert!(in_ring(&square, 50.0, 50.0));
    assert!(!in_ring(&square, 150.0, 50.0));
    assert_eq!(to_edge(&square, 50.0, 20.0), 20.0);
    assert_eq!(to_edge(&square, 130.0, 50.0), 30.0);
}

/// One chunk with a ridge of a hill across it, 300 ft high, and sea off its west edge.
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
    ground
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
    let changed = erosion::heights(&ground, Some(&area), Style::Mountains, 20, &mut |_| true)
        .unwrap()
        .unwrap();
    assert!(changed.len() > 1000, "{} changed", changed.len());
    for &((gx, gz), _) in &changed {
        let (x, z) = (gx as f64 * 8.0, gz as f64 * 8.0);
        assert!(in_ring(&area, x, z), "{gx},{gz} outside");
    }
    let near_edge = changed
        .iter()
        .filter(|&&((gx, gz), h)| {
            let (x, z) = (gx as f64 * 8.0, gz as f64 * 8.0);
            to_edge(&area, x, z) < 16.0 && (h - ground.height(gx, gz).unwrap()).abs() > 4
        })
        .count();
    assert_eq!(near_edge, 0, "the change eases in from the edge");

    let whole = erosion::heights(&ground, None, Style::Hills, 5, &mut |_| true)
        .unwrap()
        .unwrap();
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
    let done = erosion::heights(&ground, Some(&area), Style::Mountains, 4, &mut |p| {
        heard.push(p);
        true
    })
    .unwrap();
    assert!(done.is_some());
    assert_eq!(heard.first(), Some(&0.0));
    assert_eq!(heard.last(), Some(&1.0));
    assert!(heard.windows(2).all(|w| w[0] <= w[1]));
    let stopped = erosion::heights(&ground, Some(&area), Style::Mountains, 4, &mut |p| p < 0.5).unwrap();
    assert!(stopped.is_none());
    assert!(erosion::check(Some(&area[..2]), 4).is_err());
    assert!(erosion::check(None, 0).is_err());
}
