//! Rails and parapets (the old client's `edgeFaces` and `railRuns`): a balcony's open sides, a
//! railed flight's sides and a floor's rail walls, each a parapet, a low wall in the outside walls,
//! or a rail, a bar on posts in the theme's trim.

use serde_json::Value;
use wanderdelve_ground::{BalconyEdge, PlanEdge, Structure, StructureFloor, StructureWall, wall_height};

use crate::structures::faces::Faces;
use crate::structures::shapes::prism;
use crate::structures::themes::Theme;
use crate::structures::walls::left_of;

/// How deep a rail's top bar is.
const RAIL_BAR_FT: f64 = 0.25;
/// How thick its posts are.
const RAIL_POST_FT: f64 = 0.3;
/// How far apart its posts are, at most.
const RAIL_GAP_FT: f64 = 4.0;
/// What a rail, and trim where its theme gives none, wear.
const WOOD: &str = "woodgrain";

/// A box along edge `e`, as far either side of it as it's thick and as far past each end, from
/// `bottom` up to `top`.
fn bar(faces: &mut Faces, surface: &Value, e: &BalconyEdge, bottom: f64, top: f64) {
    let (from, to, half, past) = (e.from, e.to, e.half, e.half);
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    if length < 1e-9 {
        return;
    }
    let way = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
    let (a, b) = (
        [from[0] - way[0] * past, from[1] - way[1] * past],
        [to[0] + way[0] * past, to[1] + way[1] * past],
    );
    let l = left_of(way);
    let ring = vec![
        [a[0] - l[0] * half, a[1] - l[1] * half],
        [b[0] - l[0] * half, b[1] - l[1] * half],
        [b[0] + l[0] * half, b[1] + l[1] * half],
        [a[0] + l[0] * half, a[1] + l[1] * half],
    ];
    prism(faces, surface, &[vec![ring]], top, top - bottom);
}

/// What a theme's rails wear: their own surface, wood where it gives none, whatever its trim's.
pub fn rail_surface(theme: &Theme) -> Value {
    theme.rail.clone().unwrap_or_else(|| Value::from(WOOD))
}

/// What a theme's trim and stilts wear: its trim's surface, wood where it gives none.
pub fn trim_surface(theme: &Theme) -> Value {
    theme.trim.surface.clone().unwrap_or_else(|| Value::from(WOOD))
}

/// A balcony's edge in the structure's outside theme.
pub fn edge_faces(faces: &mut Faces, e: &BalconyEdge, theme: &Theme) {
    if !e.rail {
        bar(faces, &theme.walls.outside, e, e.bottom, e.top);
        return;
    }
    let rail = rail_surface(theme);
    bar(faces, &rail, e, e.top - RAIL_BAR_FT, e.top);
    let length = (e.to[0] - e.from[0]).hypot(e.to[1] - e.from[1]);
    let posts = (length / RAIL_GAP_FT).ceil().max(1.0) as usize;
    let h = RAIL_POST_FT / 2.0;
    for k in 0..=posts {
        let t = k as f64 / posts as f64;
        let (x, z) = (
            e.from[0] + (e.to[0] - e.from[0]) * t,
            e.from[1] + (e.to[1] - e.from[1]) * t,
        );
        let ring = vec![[x - h, z - h], [x + h, z - h], [x + h, z + h], [x - h, z + h]];
        prism(
            faces,
            &rail,
            &[vec![ring]],
            e.top - RAIL_BAR_FT,
            e.top - RAIL_BAR_FT - e.bottom,
        );
    }
}

/// A rail wall as a balcony's rail, in straight runs round an arc.
pub fn rail_runs(structure: &Structure, floor: &StructureFloor, wall: &StructureWall) -> Vec<BalconyEdge> {
    let e = PlanEdge::new(wall.from, wall.to, wall.arc);
    let steps = if wall.arc != 0.0 {
        (e.length / RAIL_GAP_FT).ceil().max(2.0) as usize
    } else {
        1
    };
    let half = structure.wall_thickness(wall) / 2.0;
    let top = floor.y + wall_height(floor, wall);
    (0..steps)
        .map(|k| BalconyEdge {
            rail: true,
            from: e.point_at(k as f64 / steps as f64),
            to: e.point_at((k + 1) as f64 / steps as f64),
            half,
            bottom: floor.y,
            top,
        })
        .collect()
}
