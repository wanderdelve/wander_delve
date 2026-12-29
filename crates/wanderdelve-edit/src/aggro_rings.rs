//! Where each placed mob notices players: a disc as wide as its aggro radius, light red, or blue for
//! one that sees through stealth, and inside a plain one, the faint ring where it spots a
//! stealthed player of its own level, DETECT_FT in front of it and a share of that behind. The
//! editor draws them over its view, and `delvedit map --aggro` over a map.

use image::{Rgba, RgbaImage};
use wanderdelve_combat::{DETECT_BEHIND, DETECT_FT};

use crate::Editing;
use crate::map::Area;

/// The red of a mob's aggro disc, and the blue of a stealth seer's.
pub const AGGRO_RED: [u8; 3] = [255, 120, 110];
pub const SEER_BLUE: [u8; 3] = [90, 160, 255];
/// How many sides a drawn ring has.
const SIDES: usize = 48;

/// One placed mob's rings.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub id: String,
    /// [x, z] ft.
    pub at: [f64; 2],
    /// Its height, ft, or None where it stands on the ground.
    pub y: Option<f64>,
    /// The way it faces, radians.
    pub yaw: f64,
    /// Its aggro radius at its own level, ft.
    pub aggro: f64,
    pub seer: bool,
}

impl Ring {
    /// Whether (x, z) is inside its aggro disc.
    pub fn in_aggro(&self, p: [f64; 2]) -> bool {
        (p[0] - self.at[0]).hypot(p[1] - self.at[1]) <= self.aggro
    }

    /// Whether (x, z) is where it spots a stealthed player of its own level: within DETECT_FT in
    /// front of it, and DETECT_BEHIND of that behind.
    pub fn in_spotting(&self, p: [f64; 2]) -> bool {
        let (dx, dz) = (p[0] - self.at[0], p[1] - self.at[1]);
        let ahead = self.yaw.sin() * dx + self.yaw.cos() * dz >= 0.0;
        let reach = if ahead {
            DETECT_FT
        } else {
            DETECT_FT * DETECT_BEHIND
        };
        dx.hypot(dz) <= reach
    }

    /// Its aggro disc's edge, [x, z] ft round it.
    pub fn aggro_edge(&self) -> Vec<[f64; 2]> {
        (0..=SIDES)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / SIDES as f64;
                [
                    self.at[0] + self.aggro * a.cos(),
                    self.at[1] + self.aggro * a.sin(),
                ]
            })
            .collect()
    }

    /// Its spotting ring's edge, [x, z] ft round it: a half circle DETECT_FT across in front, and
    /// a smaller one behind, joined at its sides. None for a seer, which spots stealth out to its
    /// whole aggro radius.
    pub fn spotting_edge(&self) -> Option<Vec<[f64; 2]>> {
        if self.seer {
            return None;
        }
        let half = SIDES / 2;
        let mut out = Vec::new();
        for (from, reach) in [
            (0.0, DETECT_FT),
            (std::f64::consts::PI, DETECT_FT * DETECT_BEHIND),
        ] {
            for i in 0..=half {
                // Round from its right side, through its front (or back), to its left.
                let a = self.yaw - std::f64::consts::FRAC_PI_2
                    + from
                    + std::f64::consts::PI * i as f64 / half as f64;
                out.push([self.at[0] + reach * a.sin(), self.at[1] + reach * a.cos()]);
            }
        }
        out.push(out[0]);
        Some(out)
    }
}

impl Editing {
    /// The rings of every mob placed on the Land that comes for players.
    pub fn aggro_rings(&mut self) -> Vec<Ring> {
        let mut out = Vec::new();
        for u in self.units() {
            if u.is_npc() {
                continue;
            }
            let Some(kind) = self.unit_kind(false, &u.creature) else {
                continue;
            };
            if kind.aggro <= 0.0 {
                continue;
            }
            out.push(Ring {
                id: u.id.clone(),
                at: [u.at.0, u.at.2],
                y: u.at.1,
                yaw: u.yaw.to_radians(),
                aggro: kind.aggro,
                seer: u.sees_stealth(&kind),
            });
        }
        out
    }
}

/// Paints `rings` over a map of `area`: each aggro disc a wash of its colour with a firm edge, and
/// each spotting ring a faint edge. Gives how many it painted, and how many of them see stealth.
pub fn paint(picture: &mut RgbaImage, area: Area, rings: &[Ring]) -> (usize, usize) {
    let px = area.ft_per_px;
    let mut painted = (0, 0);
    for r in rings {
        let colour = if r.seer { SEER_BLUE } else { AGGRO_RED };
        let lo = [
            (r.at[0] - r.aggro - area.from[0]) / px,
            (r.at[1] - r.aggro - area.from[1]) / px,
        ];
        let hi = [
            (r.at[0] + r.aggro - area.from[0]) / px,
            (r.at[1] + r.aggro - area.from[1]) / px,
        ];
        if hi[0] < 0.0 || hi[1] < 0.0 || lo[0] > picture.width() as f64 || lo[1] > picture.height() as f64 {
            continue;
        }
        painted.0 += 1;
        painted.1 += usize::from(r.seer);
        let ft = |i: i64, j: i64| {
            [
                area.from[0] + (i as f64 + 0.5) * px,
                area.from[1] + (j as f64 + 0.5) * px,
            ]
        };
        let edge = |i: i64, j: i64, inside: &dyn Fn([f64; 2]) -> bool| {
            inside(ft(i, j))
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(di, dj)| !inside(ft(i + di, j + dj)))
        };
        for j in lo[1].floor().max(0.0) as i64..=(hi[1].ceil() as i64).min(picture.height() as i64 - 1) {
            for i in lo[0].floor().max(0.0) as i64..=(hi[0].ceil() as i64).min(picture.width() as i64 - 1) {
                let p = ft(i, j);
                if !r.in_aggro(p) {
                    continue;
                }
                let share = if edge(i, j, &|q| r.in_aggro(q)) {
                    0.9
                } else if !r.seer && edge(i, j, &|q| r.in_spotting(q)) {
                    0.6
                } else {
                    0.18
                };
                blend(picture, i as u32, j as u32, colour, share);
            }
        }
    }
    painted
}

/// Mixes `share` of `colour` into a pixel.
fn blend(picture: &mut RgbaImage, i: u32, j: u32, colour: [u8; 3], share: f64) {
    let pixel = picture.get_pixel_mut(i, j);
    let Rgba([r, g, b, a]) = *pixel;
    let mix = |was: u8, c: u8| (f64::from(was) * (1.0 - share) + f64::from(c) * share).round() as u8;
    *pixel = Rgba([
        mix(r, colour[0]),
        mix(g, colour[1]),
        mix(b, colour[2]),
        a.max((255.0 * share) as u8),
    ]);
}
