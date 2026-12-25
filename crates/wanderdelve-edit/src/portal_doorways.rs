//! The doorways a portal's end can stand in: each doorway of each structure placed where it's
//! edited, inside or out, on the middle line of its wall. An end dropped near one is fitted into
//! it, and an end standing near one but not in it, or across a wall, is pointed out.

use std::f64::consts::TAU;

use crate::Editing;
use crate::portals::Portal;

/// How near a doorway an end has to be dropped to be fitted into it, across and up, ft.
pub const FIT_FT: f64 = 4.0;

/// How far off a doorway's middle an end can stand and still be in it, ft.
const IN_FT: f64 = 0.25;

/// How far apart two yaws can be and still face the same way, either way through, radians.
const SAME_WAY: f64 = 0.02;

/// A doorway: the middle of its floor on its wall's middle line, its yaw (one of the two ways
/// through it), how wide and high it is, and how thick its wall is, ft.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalDoorway {
    pub at: [f64; 3],
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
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

impl Editing {
    /// Every doorway of the structures placed here, Land or dungeon.
    pub fn portal_doorways(&mut self) -> Vec<PortalDoorway> {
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
                    for o in wall.openings.iter().filter(|o| o.kind == "doorway") {
                        let k = (o.along + o.width / 2.0) / long;
                        let [x, z] = world(wall.from[0] + dx * k, wall.from[1] + dz * k);
                        // Square to the wall, turned with the structure.
                        let (nx, nz) = (-dz / long, dx / long);
                        let (wx, wz) = (nx * c - nz * s, nx * s + nz * c);
                        out.push(PortalDoorway {
                            at: [x, placed.at[1] + floor.y + o.sill, z],
                            yaw: wx.atan2(wz).rem_euclid(TAU),
                            width: o.width,
                            height: o.height,
                            thickness: plan.wall_thickness(wall),
                        });
                    }
                }
            }
        }
        out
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
