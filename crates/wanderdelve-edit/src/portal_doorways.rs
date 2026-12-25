//! The doorways a portal's end can stand in: each doorway of each structure placed where it's
//! edited, inside or out, on the middle line of its wall. An end dropped near one is fitted into
//! it, and an end standing near one but not in it, or across a wall, is pointed out.

use std::f64::consts::TAU;

use crate::Editing;
use crate::portals::Portal;
use crate::ready::Found;

/// How near a doorway an end has to be dropped to be fitted into it, across and up, ft.
pub const FIT_FT: f64 = 4.0;

/// How far off a doorway's middle an end can stand and still be in it, ft.
const IN_FT: f64 = 0.25;

/// How far apart two yaws can be and still face the same way, either way through, radians.
const SAME_WAY: f64 = 0.02;

/// A doorway: the middle of its floor on its wall's middle line, its yaw (one of the two ways
/// through it), and how wide and high it is, ft.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalDoorway {
    pub at: [f64; 3],
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
}

impl PortalDoorway {
    /// How far `p`'s foot is from its middle, across and up.
    fn off(&self, at: [f64; 3]) -> (f64, f64) {
        (
            (at[0] - self.at[0]).hypot(at[2] - self.at[2]),
            (at[1] - self.at[1]).abs(),
        )
    }

    /// Whether `p` stands in it, its foot at its middle, facing through it, and no bigger.
    pub fn holds(&self, p: &Portal) -> bool {
        let (across, up) = self.off(p.at);
        let turned = (p.yaw - self.yaw).rem_euclid(TAU / 2.0);
        across <= IN_FT
            && up <= IN_FT
            && (turned < SAME_WAY || turned > TAU / 2.0 - SAME_WAY)
            && p.width <= self.width + 1e-6
            && p.height <= self.height + 1e-6
    }

    /// `p` fitted into it: its foot at its middle, facing whichever way through it is nearer its
    /// own, and its size the doorway's.
    pub fn fit(&self, p: &mut Portal) {
        p.at = self.at;
        let back = (self.yaw + TAU / 2.0).rem_euclid(TAU);
        let apart = |a: f64| {
            let d = (a - p.yaw).rem_euclid(TAU);
            d.min(TAU - d)
        };
        p.yaw = if apart(self.yaw) <= apart(back) {
            self.yaw
        } else {
            back
        };
        (p.width, p.height) = (self.width, self.height);
    }
}

/// A straight wall placed here: its ends on its middle line, its floor's height, and the stretches
/// along it its doorways and other openings leave open, ft from its first end.
struct WallLine {
    from: [f64; 2],
    to: [f64; 2],
    floor: f64,
    height: f64,
    open: Vec<[f64; 2]>,
}

/// Where segments a-b and c-d cross, as how far along each, 0 to 1, or None if they don't or run
/// side by side.
fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<(f64, f64)> {
    let (r, q) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let across = r[0] * q[1] - r[1] * q[0];
    if across.abs() < 1e-9 {
        return None;
    }
    let w = [c[0] - a[0], c[1] - a[1]];
    let t = (w[0] * q[1] - w[1] * q[0]) / across;
    let u = (w[0] * r[1] - w[1] * r[0]) / across;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

impl Editing {
    /// Every straight wall of the structures placed here, Land or dungeon, with its doorways.
    fn wall_lines(&mut self) -> Vec<(WallLine, Vec<PortalDoorway>)> {
        let mut out = Vec::new();
        for placed in self.structures() {
            let Ok(plan) = self.plan(&placed.structure) else {
                continue;
            };
            let (c, s) = (placed.turn.to_radians().cos(), placed.turn.to_radians().sin());
            let world = |x: f64, z: f64| [placed.at[0] + x * c - z * s, placed.at[2] + x * s + z * c];
            for floor in &plan.floors {
                for wall in &floor.walls {
                    let [dx, dz] = [wall.to[0] - wall.from[0], wall.to[1] - wall.from[1]];
                    let long = dx.hypot(dz);
                    // A curved wall's doorways are left to be fitted by hand.
                    if long < 1e-6 || wall.arc != 0.0 {
                        continue;
                    }
                    let mut doors = Vec::new();
                    for o in wall.openings.iter().filter(|o| o.kind == "doorway") {
                        let k = (o.along + o.width / 2.0) / long;
                        let [x, z] = world(wall.from[0] + dx * k, wall.from[1] + dz * k);
                        // Square to the wall, turned with the structure.
                        let (nx, nz) = (-dz / long, dx / long);
                        let (wx, wz) = (nx * c - nz * s, nx * s + nz * c);
                        doors.push(PortalDoorway {
                            at: [x, placed.at[1] + floor.y + o.sill, z],
                            yaw: wx.atan2(wz).rem_euclid(TAU),
                            width: o.width,
                            height: o.height,
                        });
                    }
                    let line = WallLine {
                        from: world(wall.from[0], wall.from[1]),
                        to: world(wall.to[0], wall.to[1]),
                        floor: placed.at[1] + floor.y,
                        height: wall.height.unwrap_or(floor.height),
                        open: wall
                            .openings
                            .iter()
                            .map(|o| [o.along, o.along + o.width])
                            .collect(),
                    };
                    out.push((line, doors));
                }
            }
        }
        out
    }

    /// Every doorway of the structures placed here, Land or dungeon.
    pub fn portal_doorways(&mut self) -> Vec<PortalDoorway> {
        self.wall_lines().into_iter().flat_map(|(_, d)| d).collect()
    }

    /// Whether end `p` cuts through a wall where it has no opening.
    pub fn portal_in_wall(&mut self, p: &Portal) -> bool {
        let (c, s) = (p.yaw.cos(), p.yaw.sin());
        // Its sheet runs square to the way it faces, from one side of its foot to the other.
        let half = [c * p.width / 2.0, -s * p.width / 2.0];
        let (a, b) = (
            [p.at[0] - half[0], p.at[2] - half[1]],
            [p.at[0] + half[0], p.at[2] + half[1]],
        );
        self.wall_lines().into_iter().any(|(w, _)| {
            let over = p.at[1] < w.floor + w.height && p.at[1] + p.height > w.floor;
            let long = (w.to[0] - w.from[0]).hypot(w.to[1] - w.from[1]);
            over && crossing(a, b, w.from, w.to).is_some_and(|(_, u)| {
                let along = u * long;
                !w.open.iter().any(|[lo, hi]| along > *lo && along < *hi)
            })
        })
    }
    /// The doorway nearest `at`, within FIT_FT across and up.
    pub fn doorway_near(&mut self, at: [f64; 3]) -> Option<PortalDoorway> {
        self.portal_doorways()
            .into_iter()
            .map(|d| (d.off(at), d))
            .filter(|((across, up), _)| *across <= FIT_FT && *up <= FIT_FT)
            .min_by(|(a, _), (b, _)| a.0.total_cmp(&b.0))
            .map(|(_, d)| d)
    }
}

impl Editing {
    /// The ends here that cut through a wall, or stand near a doorway but not in it.
    pub(crate) fn portal_places_not_ready(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        for p in self.portals() {
            let (why, say, fix) = if self.portal_in_wall(&p) {
                (
                    "inwall",
                    "it cuts through a wall",
                    "move it into a doorway, or out of the wall",
                )
            } else if self.doorway_near(p.at).is_some_and(|d| !d.holds(&p)) {
                (
                    "offdoor",
                    "it stands near a doorway but not in it",
                    "move it to the doorway and it's fitted in",
                )
            } else {
                continue;
            };
            let [x, y, z] = p.at;
            out.push(Found {
                kind: "portal",
                id: p.id.clone(),
                name: format!("portal {}", p.name),
                why: why.into(),
                say: say.into(),
                fixes: vec![fix.into()],
                at: Some([x, z]),
                spots: vec![[x, y, z]],
                ..Found::default()
            });
        }
        out
    }
}
