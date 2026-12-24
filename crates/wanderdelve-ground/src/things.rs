//! The trees and objects that stand in the way (placements.rs): their footprints, and a grid to
//! find those near a place. A tree's footprint is its trunk. Built objects' sizes come from kinds.rs,
//! and their solids from solids.rs.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Deserializer};

use wanderdelve_source::placements::Present;

use crate::solids::ObjectSolid;

/// A null reads as the field's empty value, as a missing one does.
pub(crate) fn null_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> std::result::Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// An object's blocking shape on the ground, in feet (client/src/world/objects.js): a circle's
/// radius, a rect's width (along its x) and depth, or outlines, rings of [x, z] corners in its own
/// axes, for one whose pieces leave gaps to walk through. Open footprints don't block.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Footprint {
    pub circle: f64,
    #[serde(deserialize_with = "null_default")]
    pub rect: Vec<f64>,
    #[serde(deserialize_with = "null_default")]
    pub outlines: Vec<Vec<[f64; 2]>>,
    pub open: f64,
}

impl Footprint {
    pub fn scaled(&self, s: f64) -> Footprint {
        Footprint {
            circle: self.circle * s,
            rect: self.rect.iter().map(|v| v * s).collect(),
            outlines: self
                .outlines
                .iter()
                .map(|ring| ring.iter().map(|p| [p[0] * s, p[1] * s]).collect())
                .collect(),
            open: self.open,
        }
    }

    /// It for `segments` segments `step` apart, in its own axes: a copy of it each step, as
    /// outlines, or an open one reaching as far as its last copy does.
    pub fn repeated(&self, step: [f64; 3], segments: u16) -> Footprint {
        let n = segments.max(1);
        let far = step[0].hypot(step[2]) * f64::from(n - 1);
        if self.open > 0.0 {
            return Footprint {
                open: self.open + far,
                ..Footprint::default()
            };
        }
        let rings: Vec<Vec<[f64; 2]>> = if self.circle > 0.0 {
            let r = self.circle;
            vec![
                (0..12)
                    .map(|k| {
                        let a = std::f64::consts::TAU * f64::from(k) / 12.0;
                        [r * a.cos(), r * a.sin()]
                    })
                    .collect(),
            ]
        } else if self.rect.len() == 2 {
            let (w, d) = (self.rect[0] / 2.0, self.rect[1] / 2.0);
            vec![vec![[-w, -d], [w, -d], [w, d], [-w, d]]]
        } else {
            self.outlines.clone()
        };
        let outlines = (0..n)
            .flat_map(|k| {
                let by = [step[0] * f64::from(k), step[2] * f64::from(k)];
                rings
                    .iter()
                    .map(move |ring| ring.iter().map(|p| [p[0] + by[0], p[1] + by[1]]).collect())
            })
            .collect();
        Footprint {
            outlines,
            ..Footprint::default()
        }
    }

    /// How far the footprint's edge is from the object's middle, the farther way for one longer
    /// than it is wide, for how near you have to be to use it.
    pub fn edge(&self) -> f64 {
        if self.open > 0.0 {
            self.open
        } else if self.circle > 0.0 {
            self.circle
        } else if self.rect.len() == 2 {
            self.rect[0].max(self.rect[1]) / 2.0
        } else if !self.outlines.is_empty() {
            self.reach()
        } else {
            0.0
        }
    }

    /// How far the footprint reaches from the object's middle.
    pub fn reach(&self) -> f64 {
        if self.open > 0.0 {
            return self.open;
        }
        if self.circle > 0.0 {
            return self.circle;
        }
        if self.rect.len() == 2 {
            return self.rect[0].hypot(self.rect[1]) / 2.0;
        }
        self.outlines
            .iter()
            .flatten()
            .fold(0.0, |far: f64, p| far.max(p[0].hypot(p[1])))
    }

    /// How far out to look round it for the ground it stands on: its circle, half its narrower
    /// side, or its reach.
    pub fn seat_reach(&self) -> f64 {
        if self.circle != 0.0 {
            self.circle
        } else if self.rect.len() == 2 {
            self.rect[0].min(self.rect[1]) / 2.0
        } else if !self.outlines.is_empty() {
            self.reach()
        } else {
            0.0
        }
    }
}

/// Whether (u, v), in an object's own axes, is inside one of its outlines by more than `by` feet.
/// Whether a convex ring is too thin for looking every half foot with leeway to find a walker
/// in it, as a rect thing's `crosses` has it: under four leeways across, its narrowest way.
fn thin(ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    n >= 2
        && (0..n).any(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dz);
            l > 0.0
                && ring
                    .iter()
                    .all(|p| ((p[0] - a[0]) * dz - (p[1] - a[1]) * dx).abs() / l < 4.0 * LEEWAY)
        })
}

/// Whether the line from a to b meets any of the ring's edges.
fn meets_ring(ring: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> bool {
    let side =
        |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    (0..ring.len()).any(|i| {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        side(a, b, p) * side(a, b, q) <= 0.0 && side(p, q, a) * side(p, q, b) <= 0.0
    })
}

pub fn in_outlines(rings: &[Vec<[f64; 2]>], u: f64, v: f64, by: f64) -> bool {
    if !rings.iter().any(|ring| in_ring(ring, u, v)) {
        return false;
    }
    for ring in rings {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = dx * dx + dz * dz;
            let t = if l > 0.0 {
                (((u - a[0]) * dx + (v - a[1]) * dz) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if (u - a[0] - dx * t).hypot(v - a[1] - dz * t) <= by {
                return false;
            }
        }
    }
    true
}

/// Whether (x, z) is inside a ring, by the crossings of a ray along +x.
pub fn in_ring(ring: &[[f64; 2]], x: f64, z: f64) -> bool {
    let mut inside = false;
    let n = ring.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// How a thing stands in the way: through, up to a low ceiling, or all of it (placement_blocking).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Blocking {
    None,
    Low,
    #[default]
    Full,
}

/// A tree or object standing in the way: its footprint, turned by yaw, at (x, z), from y up
/// `height` feet.
#[derive(Debug, Clone, Default)]
pub struct Thing {
    pub kind: String,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    /// Radians it leans forward about its own x, after its spin, before its yaw.
    pub tilt: f64,
    /// Radians about its own up, as built.
    pub spin: f64,
    pub footprint: Footprint,
    pub height: f64,
    pub scale: f64,
    /// Its own height, for one placed by hand, NaN where it stands on what's under it; one placed
    /// in a tile at an absolute height has it here too.
    pub y: f64,
    /// Placed in a tile rather than brought by a structure.
    pub in_tile: bool,
    /// One placed in a tile has had its bottom worked out (Ground::placed_bottom), in `bottom`.
    pub seated: bool,
    pub bottom: f64,
    /// Its kind's solid, None for one that has none: it stands in the way by its footprint.
    pub solid: Option<Arc<ObjectSolid>>,
    pub blocking: Blocking,
    /// A low-blocking one placed in a tile, seated: the height it's in the way up to (low_ceiling).
    pub ceiling: f64,
    /// How far over the ground under it one placed in a tile stands.
    pub lift: f64,
    /// One placed in a tile stands at y, not on the ground.
    pub absolute: bool,
    /// How its placement says it looks beyond its kind, or None for as its kind does.
    pub looks: Option<Arc<crate::placements::Looks>>,
    /// Whether its placement says its light shines only at night, or None for as its kind says.
    pub night: Option<bool>,
    /// Its id and the characters it's there for, or None for one that's there for everyone.
    pub only_for: Option<Arc<OnlyFor>>,
}

/// A placed object that's there only for some characters: its id, and which, by the flags they have.
#[derive(Debug, Clone, PartialEq)]
pub struct OnlyFor {
    pub id: String,
    pub present: Present,
}

/// Who's asking what stands somewhere.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Who<'a> {
    /// No one in particular, as paths and creatures ask: what's there only for some isn't.
    NoOne,
    /// A character with these flags.
    With(&'a BTreeSet<String>),
    /// Whoever it's there for, so everything.
    Anyone,
}

impl Who<'_> {
    pub(crate) fn finds(self, t: &Thing) -> bool {
        match (&t.only_for, self) {
            (None, _) | (_, Who::Anyone) => true,
            (Some(_), Who::NoOne) => false,
            (Some(only), Who::With(flags)) => only.present.for_one_with(flags),
        }
    }
}

/// How far into something a move can go before it's in the way.
pub const LEEWAY: f64 = 0.25;

impl Thing {
    /// Whether (x, z) is inside the thing's footprint by more than LEEWAY.
    pub fn inside(&self, x: f64, z: f64) -> bool {
        let f = &self.footprint;
        let (c, s) = (self.yaw.cos(), -self.yaw.sin());
        let local = || {
            (
                (x - self.x) * c + (z - self.z) * s,
                -(x - self.x) * s + (z - self.z) * c,
            )
        };
        if f.open > 0.0 {
            false
        } else if f.circle > 0.0 {
            (x - self.x).hypot(z - self.z) < f.circle - LEEWAY
        } else if f.rect.len() == 2 {
            let (u, v) = local();
            u.abs() < f.rect[0] / 2.0 - LEEWAY && v.abs() < f.rect[1] / 2.0 - LEEWAY
        } else if !f.outlines.is_empty() {
            let (u, v) = local();
            in_outlines(&f.outlines, u, v, LEEWAY)
        } else {
            false
        }
    }

    /// Whether the move from (ax, az) to (bx, bz) goes across a thin rect thing, a fence or a door's
    /// leaf, which looking every half foot step over and leeway would let through: its middle,
    /// leeway in from its ends but only a quarter of its thickness in from its faces, counts.
    pub fn crosses(&self, ax: f64, az: f64, bx: f64, bz: f64) -> bool {
        let f = &self.footprint;
        let (c, s) = (self.yaw.cos(), -self.yaw.sin());
        let local = |x: f64, z: f64| {
            (
                (x - self.x) * c + (z - self.z) * s,
                -(x - self.x) * s + (z - self.z) * c,
            )
        };
        let (u0, v0) = local(ax, az);
        let (u1, v1) = local(bx, bz);
        if f.open > 0.0 {
            return false;
        }
        // A repeating fence's panels are thin outlines: the move crosses one by meeting its edge.
        if f.rect.len() != 2 {
            return f
                .outlines
                .iter()
                .any(|ring| thin(ring) && !in_ring(ring, u0, v0) && meets_ring(ring, [u0, v0], [u1, v1]));
        }
        if f.rect[0].min(f.rect[1]) >= 4.0 * LEEWAY {
            return false;
        }
        let within = |w: f64| (w / 4.0).max(w / 2.0 - LEEWAY);
        // One standing in it already, put there, can walk out.
        if u0.abs() < within(f.rect[0]) && v0.abs() < within(f.rect[1]) {
            return false;
        }
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (p0, p1, half) in [(u0, u1, within(f.rect[0])), (v0, v1, within(f.rect[1]))] {
            let d = p1 - p0;
            if d == 0.0 {
                if p0.abs() >= half {
                    return false;
                }
            } else {
                let (mut e0, mut e1) = ((-half - p0) / d, (half - p0) / d);
                if e0 > e1 {
                    std::mem::swap(&mut e0, &mut e1);
                }
                lo = lo.max(e0);
                hi = hi.min(e1);
                if lo >= hi {
                    return false;
                }
            }
        }
        true
    }

    pub fn scale_or_one(&self) -> f64 {
        if self.scale == 0.0 { 1.0 } else { self.scale }
    }

    /// How far from its middle, across the ground, any of it can be: its footprint's reach.
    pub fn reach(&self) -> f64 {
        self.leaning(self.footprint.reach())
    }

    /// A reach `flat` worked out as it would stand upright, or for one tilted, as far as its
    /// footprint, its solid and its height could put any of it, whichever way it leans.
    pub fn leaning(&self, flat: f64) -> f64 {
        if self.tilt == 0.0 {
            return flat;
        }
        let solid = self.solid.as_ref().map_or(0.0, |s| s.reach * self.scale_or_one());
        flat.max(solid).max(self.footprint.reach()).hypot(self.height)
    }

    /// Itself with a spin that turns it only about the world's up, as it stands upright, put in its
    /// yaw, so a footprint turned by yaw alone stands as it does.
    pub fn upright_spin_in_yaw(mut self) -> Thing {
        if self.tilt == 0.0 && self.spin != 0.0 {
            self.yaw += self.spin;
            self.spin = 0.0;
        }
        self
    }
}

/// How wide the squares are that ThingBins sorts things into.
const THING_BIN_FT: f64 = 16.0;

/// A tile's or a plate's things, sorted into squares of a grid over them, each thing in every square
/// its footprint reaches, so finding those near a place looks only at the squares round it.
#[derive(Debug, Default)]
pub struct ThingBins {
    pub things: Vec<Thing>,
    x0: i64,
    z0: i64,
    wide: i64,
    deep: i64,
    bins: Vec<Vec<u32>>,
}

fn bin_of(v: f64) -> i64 {
    (v / THING_BIN_FT).floor() as i64
}

impl ThingBins {
    pub fn new(things: Vec<Thing>) -> ThingBins {
        if things.is_empty() {
            return ThingBins::default();
        }
        let (mut x0, mut z0, mut x1, mut z1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for t in &things {
            let r = t.reach();
            x0 = x0.min(bin_of(t.x - r));
            z0 = z0.min(bin_of(t.z - r));
            x1 = x1.max(bin_of(t.x + r));
            z1 = z1.max(bin_of(t.z + r));
        }
        let (wide, deep) = (x1 - x0 + 1, z1 - z0 + 1);
        let mut bins = vec![Vec::new(); (wide * deep) as usize];
        for (i, t) in things.iter().enumerate() {
            let r = t.reach();
            for bz in bin_of(t.z - r) - z0..=bin_of(t.z + r) - z0 {
                for bx in bin_of(t.x - r) - x0..=bin_of(t.x + r) - x0 {
                    bins[(bz * wide + bx) as usize].push(i as u32);
                }
            }
        }
        ThingBins {
            things,
            x0,
            z0,
            wide,
            deep,
            bins,
        }
    }

    /// The indices of the things that might reach within `by` of (x, z), each once, in the order
    /// they were given: every one that does, and some that don't.
    pub fn near(&self, x: f64, z: f64, by: f64) -> Vec<u32> {
        if self.things.is_empty() {
            return Vec::new();
        }
        let (fx, tx) = (
            (bin_of(x - by) - self.x0).max(0),
            (bin_of(x + by) - self.x0).min(self.wide - 1),
        );
        let (fz, tz) = (
            (bin_of(z - by) - self.z0).max(0),
            (bin_of(z + by) - self.z0).min(self.deep - 1),
        );
        let mut out = Vec::new();
        for bz in fz..=tz {
            for bx in fx..=tx {
                out.extend(&self.bins[(bz * self.wide + bx) as usize]);
            }
        }
        if fx < tx || fz < tz {
            out.sort_unstable();
            out.dedup();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(x: f64, z: f64, r: f64) -> Thing {
        Thing {
            x,
            z,
            footprint: Footprint {
                circle: r,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn bins_find_each_thing_near_a_place_once() {
        let b = ThingBins::new(vec![
            circle(0.0, 0.0, 1.0),
            circle(40.0, 40.0, 30.0),
            circle(200.0, 200.0, 1.0),
        ]);
        assert_eq!(b.near(5.0, 5.0, 2.0), vec![0, 1]);
        assert!(b.near(-500.0, -500.0, 2.0).is_empty());
        assert_eq!(b.near(100.0, 100.0, 200.0), vec![0, 1, 2]);
        assert!(ThingBins::default().near(0.0, 0.0, 10.0).is_empty());
    }

    #[test]
    fn outlines_leave_gaps_to_walk_through() {
        // An arch's two posts, 1 ft square, 4 ft apart, turned a quarter: its own x runs along -z.
        let arch = Thing {
            x: 100.0,
            z: 100.0,
            yaw: std::f64::consts::FRAC_PI_2,
            footprint: Footprint {
                outlines: vec![
                    vec![[-3.0, -0.5], [-2.0, -0.5], [-2.0, 0.5], [-3.0, 0.5]],
                    vec![[2.0, -0.5], [3.0, -0.5], [3.0, 0.5], [2.0, 0.5]],
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        for (x, z, inside) in [
            (100.0, 100.0, false),
            (100.0, 102.5, true),
            (100.0, 97.5, true),
            (102.5, 100.0, false),
            (100.0, 102.1, false),
        ] {
            assert_eq!(arch.inside(x, z), inside, "({x}, {z})");
        }
        assert!((arch.footprint.reach() - 3f64.hypot(0.5)).abs() < 1e-9);
        assert_eq!(arch.footprint.scaled(2.0).outlines[1][2], [6.0, 1.0]);
    }

    #[test]
    fn a_thin_thing_is_crossed_not_stepped_over() {
        // A leaf 4 ft long and 0.2 thick, along z at x = 10.
        let leaf = Thing {
            kind: "door".into(),
            x: 10.0,
            z: 10.0,
            yaw: std::f64::consts::FRAC_PI_2,
            footprint: Footprint {
                rect: vec![4.0, 0.2],
                ..Default::default()
            },
            height: 8.0,
            ..Default::default()
        };
        for (name, ax, az, bx, bz, want) in [
            (
                "across its middle, between half-foot looks",
                9.8,
                10.0,
                10.3,
                10.0,
                true,
            ),
            ("across it near an end", 8.0, 11.6, 12.0, 11.6, true),
            ("past its end", 8.0, 12.4, 12.0, 12.4, false),
            ("along it, off its face", 10.2, 8.0, 10.2, 12.0, false),
            ("out of it, standing in it", 10.0, 10.0, 12.0, 10.0, false),
        ] {
            assert_eq!(leaf.crosses(ax, az, bx, bz), want, "{name}");
        }
        let boulder = Thing {
            x: 10.0,
            z: 10.0,
            footprint: Footprint {
                rect: vec![4.0, 4.0],
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(
            !boulder.crosses(8.0, 10.0, 12.0, 10.0),
            "a thick thing is left to the half-foot looks"
        );
    }
}
