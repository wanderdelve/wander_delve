//! A structure's ambient light indoors, as the old client's `world/structures/ambient.js` has it:
//! how much of the sky's light a spot the day doesn't reach keeps. A floor's `ambient` sets it, and
//! a room's overrides it, by name (AMBIENTS), dim when neither says. A room or a floor open to
//! outside gets more whatever it says: one with a window, a door or a stretch with no wall to
//! outside is dim at its darkest, and one missing a whole side (OPEN_SIDE_FT with no wall) is
//! outdoors, no darker than outside. A floor under the ground meets the earth at its edges, so
//! isn't open.
//!
//! Where spaces of different light meet, the brighter's light spills into the darker (`spills`).

use std::collections::HashMap;

use wanderdelve_ground::{PlanEdge, Structure, StructureFloor, outline_points, slope_parts};

use super::walls::in_polygon;

/// The sky's share each ambient level keeps.
pub const AMBIENTS: [(&str, f64); 4] = [("pitch-dark", 0.0), ("dark", 0.05), ("dim", 0.15), ("lit", 0.45)];
pub const AMBIENT_DEFAULT: f64 = 0.15;
/// A stretch of a room's outer edge this long with no wall makes it outdoors.
pub const OPEN_SIDE_FT: f64 = 8.0;
/// How near the edge a wall stands to close it.
const NEAR_WALL_FT: f64 = 0.6;
/// How finely the outer edge is looked along.
const STEP_FT: f64 = 1.0;
/// The openings that let outside in.
const OUTSIDE_KINDS: [&str; 5] = ["doorway", "archway", "gap", "window", "slit"];
/// How far into the space a face faces it's looked from.
const NUDGE_FT: f64 = 0.3;

fn share_of(level: &str) -> f64 {
    AMBIENTS
        .iter()
        .find(|(name, _)| *name == level)
        .map_or(AMBIENT_DEFAULT, |(_, s)| *s)
}

/// How a space is open to outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// Missing a whole side.
    Outdoors,
    /// With a window, a door or a short stretch with no wall.
    Aperture,
}

/// A space whose ambient light is its own: a floor's room, or the floor's space round its rooms.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    pub floor: String,
    /// The room's place among the floor's, or None for the floor's own space.
    pub room: Option<usize>,
    pub level: String,
    /// The sky's share it keeps.
    pub share: f64,
    pub open: Option<Open>,
}

/// Which of a floor's rooms holds a point: the latest drawn, where they overlap.
fn room_at(floor: &StructureFloor, rings: &[Option<Vec<[f64; 2]>>], p: [f64; 2]) -> Option<usize> {
    (0..floor.rooms.len())
        .rev()
        .find(|&k| rings[k].as_ref().is_some_and(|r| in_polygon(r, p)))
}

fn room_rings(floor: &StructureFloor) -> Vec<Option<Vec<[f64; 2]>>> {
    floor
        .rooms
        .iter()
        .map(|r| (!r.outline.is_empty()).then(|| outline_points(&r.outline)))
        .collect()
}

/// Whether a point's in a room's ring or on its edge.
fn in_ring(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let (mut x0, mut z0, mut x1, mut z1) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &[x, z] in ring {
        (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
    }
    let inside_box = p[0] >= x0 - NEAR_WALL_FT
        && p[0] <= x1 + NEAR_WALL_FT
        && p[1] >= z0 - NEAR_WALL_FT
        && p[1] <= z1 + NEAR_WALL_FT;
    inside_box && (in_polygon(ring, p) || near_ring(ring, p))
}

fn near_ring(ring: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    (0..ring.len()).any(|n| {
        let (a, b) = (ring[n], ring[(n + 1) % ring.len()]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        let l2 = if l2 == 0.0 { 1.0 } else { l2 };
        let t = (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0);
        (x - a[0] - dx * t).hypot(z - a[1] - dz * t) < NEAR_WALL_FT
    })
}

fn gap_to(e: &PlanEdge, [x, z]: [f64; 2]) -> f64 {
    let steps = ((e.length / 0.5).ceil() as usize).max(1);
    (0..=steps)
        .map(|k| {
            let q = e.point_at(k as f64 / steps as f64);
            (q[0] - x).hypot(q[1] - z)
        })
        .fold(f64::INFINITY, f64::min)
}

/// A spot along a floor's outer edge: how long a stretch it stands for, whether what's past it is
/// outside, and whether a wall closes it there, and if so whether that wall has an opening to
/// outside.
struct EdgeSpot {
    p: [f64; 2],
    length: f64,
    outside: bool,
    wall: Option<bool>,
}

/// A floor's outer edge looked along STEP_FT apart, for each of its areas.
fn outer_edge(structure: &Structure, floor: &StructureFloor, outer: &[Vec<[f64; 2]>]) -> Vec<Vec<EdgeSpot>> {
    let walls: Vec<(&wanderdelve_ground::StructureWall, PlanEdge, [f64; 4])> = floor
        .walls
        .iter()
        .filter(|w| !w.rail)
        .map(|w| {
            let e = PlanEdge::new(w.from, w.to, w.arc);
            let pts: Vec<[f64; 2]> = (0..9).map(|k| e.point_at(k as f64 / 8.0)).collect();
            let lo = |k: usize| pts.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min) - NEAR_WALL_FT;
            let hi = |k: usize| pts.iter().map(|q| q[k]).fold(f64::NEG_INFINITY, f64::max) + NEAR_WALL_FT;
            (w, e, [lo(0), lo(1), hi(0), hi(1)])
        })
        .collect();
    let wall_at = |p: [f64; 2]| {
        walls.iter().find(|(_, e, [x0, z0, x1, z1])| {
            p[0] >= *x0 && p[0] <= *x1 && p[1] >= *z0 && p[1] <= *z1 && gap_to(e, p) < NEAR_WALL_FT
        })
    };
    // Past the edge is outside unless it's another floor's space at this storey's height, as a
    // loft's open edge looks down into the room under it.
    let own = |p: [f64; 2]| outer.iter().any(|r| in_polygon(r, p));
    let others: Vec<Vec<Vec<[f64; 2]>>> = structure
        .floors
        .iter()
        .filter(|g| {
            !std::ptr::eq(*g, floor) && g.y < floor.y + floor.height && g.y + g.height > floor.y - 0.5
        })
        .map(|g| g.areas.iter().map(|a| outline_points(a)).collect())
        .collect();
    let outside = |p: [f64; 2], [dx, dz]: [f64; 2]| {
        let l = dx.hypot(dz);
        let l = if l == 0.0 { 1.0 } else { l };
        let (ox, oz) = (-dz / l, dx / l);
        let past = [p[0] + ox, p[1] + oz];
        let beyond = if own(past) { [p[0] - ox, p[1] - oz] } else { past };
        !others.iter().any(|rs| rs.iter().any(|r| in_polygon(r, beyond)))
    };
    outer
        .iter()
        .map(|points| {
            let mut spots = Vec::new();
            for n in 0..points.len() {
                let (a, b) = (points[n], points[(n + 1) % points.len()]);
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                let steps = ((length / STEP_FT).round() as usize).max(1);
                for k in 0..steps {
                    let t = (k as f64 + 0.5) / steps as f64;
                    let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    let out = outside(p, [b[0] - a[0], b[1] - a[1]]);
                    let wall = if out { wall_at(p) } else { None };
                    spots.push(EdgeSpot {
                        p,
                        length: length / steps as f64,
                        outside: out,
                        wall: wall.map(|(w, _, _)| {
                            w.openings
                                .iter()
                                .any(|o| OUTSIDE_KINDS.contains(&o.kind.as_str()))
                        }),
                    });
                }
            }
            spots
        })
        .collect()
}

/// Whether the space (the spots `mine` says are in it) is open to outside along its floor's outer
/// edge: outdoors with OPEN_SIDE_FT or more with no wall, an aperture with less, or with a window
/// or door in a wall along it.
fn openness(edges: &[Vec<EdgeSpot>], mine: &dyn Fn([f64; 2]) -> bool) -> Option<Open> {
    let mut open = None;
    for spots in edges {
        let mut run = 0.0;
        for s in spots {
            if !s.outside || !mine(s.p) {
                run = 0.0;
                continue;
            }
            match s.wall {
                None => {
                    run += s.length;
                    if run >= OPEN_SIDE_FT {
                        return Some(Open::Outdoors);
                    }
                    open = open.or(Some(Open::Aperture));
                }
                Some(opened) => {
                    run = 0.0;
                    if opened {
                        open = open.or(Some(Open::Aperture));
                    }
                }
            }
        }
    }
    open
}

/// The spaces whose ambient light is their own: each floor's own space, then its rooms.
pub fn spaces(structure: &Structure) -> Vec<Space> {
    let mut out = Vec::new();
    for floor in &structure.floors {
        let outer: Vec<Vec<[f64; 2]>> = floor.areas.iter().map(|a| outline_points(a)).collect();
        let rings = room_rings(floor);
        // Under the ground, its edges meet the earth.
        let edges = (floor.y + floor.height > 0.0).then(|| outer_edge(structure, floor, &outer));
        let space = |room: Option<usize>| {
            let level = room
                .and_then(|k| floor.rooms[k].ambient.clone())
                .or_else(|| floor.ambient.clone())
                .unwrap_or_else(|| "dim".into());
            let open = edges.as_ref().and_then(|edges| match room {
                Some(k) => {
                    let ring = rings[k].as_ref().expect("only rooms with rings");
                    openness(edges, &|p| in_ring(ring, p))
                }
                None => openness(edges, &|p| room_at(floor, &rings, p).is_none()),
            });
            let base = share_of(&level);
            let share = match open {
                Some(Open::Outdoors) => 1.0,
                Some(Open::Aperture) => base.max(share_of("dim")),
                None => base,
            };
            Space {
                floor: floor.id.clone(),
                room,
                level,
                share,
                open,
            }
        };
        out.push(space(None));
        for (k, ring) in rings.iter().enumerate() {
            if ring.is_some() {
                out.push(space(Some(k)));
            }
        }
    }
    out
}

/// A floor's spaces, to find a point's in.
struct FloorSpaces<'a> {
    floor: &'a StructureFloor,
    areas: Vec<Vec<[f64; 2]>>,
    rings: Vec<Option<Vec<[f64; 2]>>>,
    /// Each room's share, where it has one,
    own: Vec<Option<f64>>,
    /// and the floor's own space's.
    rest: Option<f64>,
}

impl FloorSpaces<'_> {
    fn in_area(&self, p: [f64; 2]) -> bool {
        self.areas.iter().any(|r| in_polygon(r, p))
    }

    /// The sky's share of the space at `p` on its areas, or None for none.
    fn share(&self, p: [f64; 2]) -> Option<f64> {
        match room_at(self.floor, &self.rings, p) {
            Some(k) => self.own[k],
            None => self.rest,
        }
    }
}

fn floor_spaces<'a>(structure: &'a Structure, spaces: &[Space]) -> Vec<FloorSpaces<'a>> {
    let shares: HashMap<(&str, Option<usize>), f64> = spaces
        .iter()
        .map(|s| ((s.floor.as_str(), s.room), s.share))
        .collect();
    structure
        .floors
        .iter()
        .map(|floor| FloorSpaces {
            floor,
            areas: floor.areas.iter().map(|a| outline_points(a)).collect(),
            rings: room_rings(floor),
            own: (0..floor.rooms.len())
                .map(|k| shares.get(&(floor.id.as_str(), Some(k))).copied())
                .collect(),
            rest: shares.get(&(floor.id.as_str(), None)).copied(),
        })
        .collect()
}

/// The sky's share a face at a point keeps where the day doesn't reach it: its space's, looked for
/// a little way in front of it, the floor whose storey it's in and the room round it there.
pub struct Ambient<'a> {
    /// Highest first, as the highest one under a point is the one it's in.
    floors: Vec<FloorSpaces<'a>>,
}

impl<'a> Ambient<'a> {
    pub fn of(structure: &'a Structure) -> Ambient<'a> {
        let mut floors = floor_spaces(structure, &spaces(structure));
        floors.sort_by(|a, b| b.floor.y.total_cmp(&a.floor.y));
        Ambient { floors }
    }

    /// The share at `p` on a face facing `way`; the default where it's in no space.
    pub fn at(&self, p: [f64; 3], way: [f64; 3]) -> f64 {
        let q = [p[0] + way[0] * NUDGE_FT, p[2] + way[2] * NUDGE_FT];
        let h = p[1] + way[1] * NUDGE_FT;
        for f in &self.floors {
            if f.floor.y <= h + 0.05 && f.in_area(q) {
                return f.share(q).unwrap_or(AMBIENT_DEFAULT);
            }
        }
        AMBIENT_DEFAULT
    }
}

/// The openings light spills through.
const SPILL_KINDS: [&str; 4] = ["doorway", "archway", "gap", "window"];
/// How far into the darker side a spill's light sits.
const SPILL_IN_FT: f64 = 1.0;
/// A spill's strength for each of the sky's share it brings,
const SPILL_STRENGTH: f64 = 2.5;
/// and how far it reaches, and its opening's width more.
pub const SPILL_REACH_FT: f64 = 14.0;
/// Spaces whose shares differ less than this spill nothing.
const SPILL_EVEN: f64 = 0.02;
/// The sky's light, coming in.
pub const SPILL_COLOR: &str = "#dde6f2";

/// Light spilling from a brighter space into a darker one, in the structure's feet: a light of the
/// sky's color, shining with the day.
#[derive(Debug, Clone, PartialEq)]
pub struct Spill {
    pub point: [f64; 3],
    pub radius: f64,
    pub strength: f64,
}

/// How bright a window shining by itself lights its rooms, and how far, past its width more.
const SHINE_STRENGTH: f64 = 1.0;
const SHINE_REACH_FT: f64 = 18.0;

/// A window's own light, in the structure's feet.
#[derive(Debug, Clone, PartialEq)]
pub struct Shine {
    pub point: [f64; 3],
    pub radius: f64,
    pub strength: f64,
    pub color: String,
}

/// The light of the translucent windows that shine by themselves, a foot in front of them on each
/// side there's a floor.
pub fn shines(structure: &Structure) -> Vec<Shine> {
    let mut out = Vec::new();
    for floor in &structure.floors {
        let beside: Vec<Vec<[f64; 2]>> = structure
            .floors
            .iter()
            .filter(|g| (g.y - floor.y).abs() <= 1.5)
            .flat_map(|g| g.areas.iter().map(|a| outline_points(a)))
            .collect();
        for wall in &floor.walls {
            let e = PlanEdge::new(wall.from, wall.to, wall.arc);
            for o in wall.openings.iter().filter(|o| o.translucent) {
                let Some(color) = &o.shines else { continue };
                let low = super::openings::opening_low(structure, floor, o);
                for p in opening_sides(&e, o) {
                    if beside.iter().any(|ring| in_polygon(ring, p)) {
                        out.push(Shine {
                            point: [p[0], low + o.height / 2.0, p[1]],
                            radius: SHINE_REACH_FT + o.width,
                            strength: SHINE_STRENGTH,
                            color: color.clone(),
                        });
                    }
                }
            }
        }
    }
    out
}

/// The spots SPILL_IN_FT either side of the middle of opening `o` in a wall along `e`.
fn opening_sides(e: &PlanEdge, o: &wanderdelve_ground::StructureOpening) -> [[f64; 2]; 2] {
    let t = (o.along + o.width / 2.0) / e.length;
    let (a, m, b) = (
        e.point_at((t - 0.01).max(0.0)),
        e.point_at(t),
        e.point_at((t + 0.01).min(1.0)),
    );
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let l = if l == 0.0 { 1.0 } else { l };
    let n = [(b[1] - a[1]) / l, -(b[0] - a[0]) / l];
    [1.0, -1.0].map(|s| [m[0] + n[0] * s * SPILL_IN_FT, m[1] + n[1] * s * SPILL_IN_FT])
}

/// The light spilling from brighter spaces into darker ones: through doorways, archways, gaps and
/// windows between rooms or floors beside each other, and down or up through holes and stairwells
/// between floors, a foot into the darker side, as strong as the shares differ.
pub fn spills(structure: &Structure) -> Vec<Spill> {
    let spaces = spaces(structure);
    let floors_by: Vec<FloorSpaces<'_>> = floor_spaces(structure, &spaces);
    // The last floor of an id is the one it finds, as a map of them keeps.
    let share = |id: &str, p: [f64; 2]| -> Option<f64> {
        let f = floors_by.iter().rev().find(|f| f.floor.id == id)?;
        if f.in_area(p) { f.share(p) } else { None }
    };
    let mut out = Vec::new();
    let mut spill = |point: [f64; 3], diff: f64, reach: f64| {
        out.push(Spill {
            point,
            radius: SPILL_REACH_FT + reach,
            strength: (diff * SPILL_STRENGTH * 100.0).round() / 100.0,
        })
    };
    let floors = &structure.floors;
    // A side's share: its own floor's space there, or a floor beside it at its height.
    let side_share = |floor: &StructureFloor, p: [f64; 2]| {
        share(&floor.id, p).or_else(|| {
            floors
                .iter()
                .filter(|g| !std::ptr::eq(*g, floor) && (g.y - floor.y).abs() <= 1.5)
                .find_map(|g| share(&g.id, p))
        })
    };
    for floor in floors {
        for wall in &floor.walls {
            let e = PlanEdge::new(wall.from, wall.to, wall.arc);
            if e.length == 0.0 {
                continue;
            }
            for o in &wall.openings {
                if !SPILL_KINDS.contains(&o.kind.as_str()) {
                    continue;
                }
                let sides = opening_sides(&e, o);
                let (Some(sa), Some(sb)) = (side_share(floor, sides[0]), side_share(floor, sides[1])) else {
                    continue;
                };
                if (sa - sb).abs() < SPILL_EVEN {
                    continue;
                }
                let dark = if sa < sb { sides[0] } else { sides[1] };
                spill(
                    [dark[0], floor.y + o.sill + o.height / 2.0, dark[1]],
                    (sa - sb).abs(),
                    o.width,
                );
            }
        }
    }
    // Holes and stairwells: the floor's holes and drops, and the footprints of what climbs to it.
    let by_space: HashMap<(&str, Option<usize>), f64> = spaces
        .iter()
        .map(|s| ((s.floor.as_str(), s.room), s.share))
        .collect();
    for upper in floors {
        let Some(lower) = floors
            .iter()
            .filter(|f| f.y < upper.y)
            .reduce(|best, f| if f.y > best.y { f } else { best })
        else {
            continue;
        };
        let mut wells: Vec<Vec<[f64; 2]>> = upper.holes.iter().map(|h| outline_points(h)).collect();
        for c in &structure.connections {
            if c.kind == "drop" && c.floor == upper.id {
                wells.push(outline_points(&c.outline));
            }
        }
        for c in &structure.connections {
            if (c.kind == "stairs" || c.kind == "ramp")
                && c.upper == upper.id
                && let Some(from) = floors.iter().find(|f| f.id == c.lower)
            {
                let footprint = slope_parts(c, from, upper).footprint;
                wells.push(footprint.iter().map(|q| [q[0], q[1]]).collect());
            }
        }
        let rings = room_rings(upper);
        for ring in wells.iter().filter(|r| !r.is_empty()) {
            let count = ring.len() as f64;
            let middle = [
                ring.iter().map(|q| q[0]).sum::<f64>() / count,
                ring.iter().map(|q| q[1]).sum::<f64>() / count,
            ];
            let reach = ring
                .iter()
                .map(|q| (q[0] - middle[0]).hypot(q[1] - middle[1]))
                .fold(f64::NEG_INFINITY, f64::max);
            // Over the hole: the room of the upper floor round it, or the floor's own space.
            let room = room_at(upper, &rings, middle);
            let (Some(above), Some(below)) = (
                by_space.get(&(upper.id.as_str(), room)).copied(),
                share(&lower.id, middle),
            ) else {
                continue;
            };
            if (above - below).abs() < SPILL_EVEN {
                continue;
            }
            let y = if above > below {
                upper.y - upper.thickness.unwrap_or(1.0) - 1.0
            } else {
                upper.y + 1.0
            };
            spill([middle[0], y, middle[1]], (above - below).abs(), reach * 2.0);
        }
    }
    out
}
