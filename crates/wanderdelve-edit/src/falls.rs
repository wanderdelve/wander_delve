//! Waterfalls where a stretch of river drops to the water at its foot: which of the packages'
//! falls fits the drop, and placing it there (`river.rs` finds the spot). A fall is an object tagged
//! `waterfall` and its shape, such as `plunge` or `curtain`.

use std::collections::BTreeSet;

use serde::Serialize;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::growing::Objects;
use crate::river::{LEAST_FALL_FT, River};

const FALL: &str = "waterfall";
/// What else a fall or a piece of one is tagged that's no shape.
const NOT_SHAPES: [&str; 5] = ["water", FALL, "mist", "lip", "splash"];
/// The tags of the pieces that dress a fall.
const PIECES: [&str; 3] = ["mist", "lip", "splash"];

/// How far another repeating fall's height may be from the chosen one's to share its row, as a
/// log ratio.
const ALIKE: f64 = 0.25;
/// How often a row takes a wider piece where one fits.
const WIDE_SHARE: f64 = 0.7;
/// How far each piece of a row sits forward or back, feet before scaling, and turns either way,
/// degrees, so its lips never line up.
const NUDGE_FT: f64 = 0.8;
const TWIST_DEG: f64 = 4.0;

/// Where in its variants a row at `at` starts.
fn seed_of(at: [f64; 2]) -> usize {
    (at[0].abs() + at[1].abs()) as usize
}

/// A fall for a drop.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fall {
    pub kind: String,
    pub scale: f64,
}

impl Objects {
    /// Whether `kind` is a whole fall.
    pub fn is_fall(&self, kind: &str) -> bool {
        let tags = self.tags(kind);
        self.height(kind) > 0.0
            && tags.iter().any(|t| t == FALL)
            && !tags.iter().any(|t| PIECES.contains(&t.as_str()))
    }

    /// The whole falls the packages have, in order.
    fn falls(&self) -> impl Iterator<Item = &str> {
        self.tagged(FALL).into_iter().filter(|k| self.is_fall(k))
    }

    /// The shapes of fall the packages have, in order.
    pub fn fall_shapes(&self) -> Vec<String> {
        let shapes: BTreeSet<&String> = self
            .falls()
            .flat_map(|k| self.tags(k))
            .filter(|t| !NOT_SHAPES.contains(&t.as_str()))
            .collect();
        shapes.into_iter().cloned().collect()
    }

    /// The fall of `shape` whose water falls nearest `drop` feet, scaled to it.
    pub fn fall_for(&self, shape: &str, drop: f64) -> Option<Fall> {
        let off = |k: &str| (drop / self.water_drop(k)).ln().abs();
        self.falls()
            .filter(|k| self.tags(k).iter().any(|t| t == shape))
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .map(|k| Fall {
                kind: k.to_string(),
                scale: (drop / self.water_drop(k) * 100.0).round() / 100.0,
            })
    }
}

impl Editing {
    /// The fall of `shape` that would stand at the foot of `river`, or why none can. Changes
    /// nothing. A fall that repeats, as a step cascade does, stands as a row across the stretch's
    /// water: wider pieces of its shape and height where they fit, its sections between, each only
    /// where there's water below it too, their variants taking turns, and each nudged and turned a
    /// little so their lips don't line up.
    pub fn fall_at(&mut self, river: &River, shape: &str) -> Result<Vec<Placement>, String> {
        let spot = self.measure_river(river)?.fall.ok_or_else(|| {
            format!("the river doesn't drop {LEAST_FALL_FT} ft or more to water at its foot")
        })?;
        let objects = self.objects()?;
        let fall = objects
            .fall_for(shape, spot.drop)
            .ok_or_else(|| match objects.fall_shapes() {
                shapes if shapes.is_empty() => "the packages have no waterfalls".to_string(),
                shapes => format!("there's no {shape} fall: there's {}", shapes.join(", ")),
            })?;
        let placed = |kind: &str, at: [f64; 2]| Placement {
            at: vec![at[0], spot.level, at[1]],
            turn: spot.turn,
            scale: fall.scale,
            ..Placement::new(kind, at[0], at[1])
        };
        let Some(step) = objects.entry(&fall.kind).and_then(|e| e.step) else {
            return Ok(vec![placed(&fall.kind, spot.at)]);
        };
        // Its row mixes it with the other repeating falls of its shape and height, each width's
        // variants taking turns: the narrowest in sections, the wider over several at once.
        let alike = objects.water_drop(&fall.kind);
        let mut widths: Vec<(usize, Vec<String>)> = vec![];
        for kind in objects
            .falls()
            .filter(|k| objects.tags(k).iter().any(|t| t == shape))
        {
            let Some(across) = objects.entry(kind).and_then(|e| e.step).map(|s| s[0]) else {
                continue;
            };
            if (objects.water_drop(kind) / alike).ln().abs() > ALIKE || across < step[0] - 0.01 {
                continue;
            }
            let slots = (across / step[0]).round() as usize;
            match widths.iter_mut().find(|(n, _)| *n == slots) {
                Some((_, kinds)) => kinds.push(kind.to_string()),
                None => widths.push((slots, vec![kind.to_string()])),
            }
        }
        widths.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        let section = step[0] * fall.scale;
        let [left, right] = spot.across;
        let (s, c) = spot.turn.to_radians().sin_cos();
        let side = [c, -s];
        let ahead = [s, c];
        let n = ((left + right) / section).round().max(1.0) as usize;
        let middle = (right - left) / 2.0;
        let mut seed = (spot.at[0].abs() * 7.0 + spot.at[1].abs() * 13.0) as u64;
        let mut roll = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as f64) / f64::from(u32::MAX >> 1)
        };
        let rows: Vec<Placement> = self.terrain.read(|ground| {
            let draft = crate::draft::Draft::new(ground);
            let centre = |k: f64| middle + (k - (n - 1) as f64 / 2.0) * section;
            let wet: Vec<bool> = (0..n)
                .map(|k| {
                    let o = centre(k as f64);
                    let at = [spot.at[0] + side[0] * o, spot.at[1] + side[1] * o];
                    draft.wet(crate::draft::cell_at(at)).is_some()
                })
                .collect();
            let mut turns = vec![0usize; widths.len()];
            let mut row = vec![];
            let mut k = 0;
            while k < n {
                let fits = |w: usize| k + w <= n && wet[k..k + w].iter().all(|&d| d);
                let pick = widths
                    .iter()
                    .position(|&(w, _)| fits(w) && (w == 1 || roll() < WIDE_SHARE));
                let Some(i) = pick else {
                    k += 1;
                    continue;
                };
                let (w, kinds) = &widths[i];
                let kind = &kinds[(turns[i] + seed_of(spot.at)) % kinds.len()];
                turns[i] += 1;
                let o = centre(k as f64 + (*w - 1) as f64 / 2.0);
                let nudge = (roll() - 0.5) * 2.0 * NUDGE_FT * fall.scale;
                let at = [
                    spot.at[0] + side[0] * o + ahead[0] * nudge,
                    spot.at[1] + side[1] * o + ahead[1] * nudge,
                ];
                let mut p = placed(kind, at);
                p.turn = spot.turn + (roll() - 0.5) * 2.0 * TWIST_DEG;
                row.push(p);
                k += w;
            }
            row
        });
        if rows.is_empty() {
            return Err("there's no water under where the fall would stand".to_string());
        }
        Ok(rows)
    }
}
