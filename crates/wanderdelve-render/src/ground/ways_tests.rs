use wanderdelve_ground::road_cells::{RoadLine, Ways, WornShape};

use crate::ground::ways::{BINS, Line, binned, colour};

/// An L of cobbles, its corner notched, over a bend of road.
fn ways() -> Ways {
    let road = |ends, kind| RoadLine {
        kind,
        ends,
        half: [7.0, 5.0],
    };
    Ways {
        roads: vec![
            road([[-20.0, 50.0], [200.0, 60.0]], 2),
            road([[200.0, 60.0], [210.0, 530.0]], 2),
            road([[300.0, 0.0], [300.0, 512.0]], 0),
        ],
        worn: vec![WornShape {
            surface: 2,
            outline: vec![
                [100.0, 100.0],
                [400.0, 130.0],
                [380.0, 260.0],
                [220.0, 240.0],
                [210.0, 480.0],
                [90.0, 470.0],
            ],
            fray: 4.0,
        }],
    }
}

/// How far (x, z) is from a line, and whether the line's crossed going east from it.
fn read(l: &Line, x: f32, z: f32) -> (f32, bool) {
    let [ax, az, bx, bz] = l.ends;
    let (dx, dz) = (bx - ax, bz - az);
    let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    let crossed = (az > z) != (bz > z) && x < ax + (z - az) * dx / dz;
    ((ax + dx * t - x).hypot(az + dz * t - z), crossed)
}

#[test]
fn a_spot_reads_the_same_from_its_bin_as_from_every_line() {
    let ways = ways();
    let out = binned(&ways);
    assert_eq!(out.bins.len(), BINS * BINS);
    let all: Vec<Line> = {
        let w = &ways.worn[0];
        (0..6)
            .map(|k| {
                let (a, b) = (w.outline[k], w.outline[(k + 1) % 6]);
                Line {
                    ends: [a[0], a[1], b[0], b[1]],
                    about: [3.0, 4.0, 0.0, 0.0],
                }
            })
            .collect()
    };
    let (mut insides, mut most) = (0, 0);
    for n in 0..103 * 103 {
        let (x, z) = ((n % 103) as f32 * 4.97, (n / 103) as f32 * 4.97);
        let [first, count] = out.bins[(z / 32.0) as usize * BINS + (x / 32.0) as usize];
        let lines = &out.lines[first as usize..(first + count) as usize];
        most = most.max(lines.len());
        let worn: Vec<&Line> = lines.iter().filter(|l| l.about[0] > 0.0).collect();
        let odd = |of: &mut dyn Iterator<Item = &Line>| of.filter(|l| read(l, x, z).1).count() % 2;
        let nearest =
            |of: &mut dyn Iterator<Item = &Line>| of.map(|l| read(l, x, z).0).fold(f32::INFINITY, f32::min);
        let side = odd(&mut all.iter());
        insides += side;
        assert_eq!(odd(&mut worn.iter().copied()), side, "inside at {x}, {z}");
        let (here, true_) = (nearest(&mut worn.iter().copied()), nearest(&mut all.iter()));
        assert!(here == true_ || true_ > 11.0, "{here} for {true_} at {x}, {z}");
    }
    assert!(insides > 1000);
    assert!(most < 8, "a bin holds only the lines near it, not {most}");
}

#[test]
fn from_afar_cells_take_the_colours_of_what_covers_them() {
    let green = [60, 120, 40];
    let mut cells = vec![green; 64 * 64];
    colour(&ways(), &mut cells);
    let at = |x: f32, z: f32| cells[(z / 8.0) as usize * 64 + (x / 8.0) as usize];
    assert_eq!(at(450.0, 400.0), green, "bare ground keeps its own");
    let road = at(205.0, 20.0);
    assert_eq!(road, green);
    let road = at(100.0, 55.0);
    assert!(road[0] > road[1] && road[1] > road[2], "earth, {road:?}");
    let [r, g, b] = at(150.0, 300.0);
    assert!(r.abs_diff(g) < 12 && g.abs_diff(b) < 20, "stone, {r} {g} {b}");
    let path = at(300.0, 400.0);
    assert!(
        path != green && path[1] > path[0],
        "a footpath barely shows, {path:?}"
    );
}
