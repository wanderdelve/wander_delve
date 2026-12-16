//! The forces at work in a zone, after the old editor's (`v2/forces.js`, `create/forceTool.js`):
//! each a name, a colour, notes, its loci, the places its activity comes from, and strokes, each
//! from where it acts to where it pushes. The game never reads them. One's record is
//! `<zone>/<id>`, as it's kept with its zone.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::new_id;

/// The Land records forces are.
const KIND: &str = "forces";
/// The colours a new force takes in turn.
pub const FORCE_COLORS: [&str; 8] = [
    "#3cc8b4", "#b07ae8", "#e8743c", "#e8c23c", "#e85a8a", "#5a9ae8", "#8ad04a", "#c8c8c8",
];
/// The most places a force's activity can come from.
pub const MAX_LOCI: usize = 16;

/// A force, with the zone it's in.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Force {
    /// Its own id, which no other force on the Land has.
    pub id: String,
    #[serde(default)]
    pub zone: String,
    pub name: String,
    /// Like #3cc8b4.
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// [x, z] ft.
    #[serde(default)]
    pub loci: Vec<[f64; 2]>,
    /// Each two points or more, [x, z] ft, its last where its arrowhead is.
    #[serde(default)]
    pub strokes: Vec<Vec<[f64; 2]>>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Force {
    fn key(&self) -> String {
        format!("{}/{}", self.zone, self.id)
    }

    /// Why it can't be kept as it is.
    fn refusal(&self) -> Option<String> {
        let hex = |c: &str| {
            c.strip_prefix('#')
                .is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        if !hex(&self.color) {
            return Some("its color is like #3cc8b4".into());
        }
        if self.loci.len() > MAX_LOCI {
            return Some(format!("it has {MAX_LOCI} loci at most"));
        }
        if self.strokes.iter().any(|s| s.len() < 2) {
            return Some("a stroke has two points or more".into());
        }
        None
    }
}

/// A point to a tenth of a foot, as they're kept.
fn kept(p: [f64; 2]) -> [f64; 2] {
    p.map(|v| (v * 10.0).round() / 10.0)
}

/// What's left of the line `points` outside the circle `radius` ft round `at`, in pieces.
fn cut(points: &[[f64; 2]], [x, z]: [f64; 2], radius: f64) -> Vec<Vec<[f64; 2]>> {
    let (mut pieces, mut piece) = (Vec::new(), Vec::new());
    if points
        .first()
        .is_some_and(|p| (p[0] - x).hypot(p[1] - z) > radius)
    {
        piece.push(points[0]);
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        // Where from a to b is in the circle: a + t (b - a), t from t0 to t1.
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let (fx, fz) = (a[0] - x, a[1] - z);
        let qa = dx * dx + dz * dz;
        if qa == 0.0 {
            continue;
        }
        let qb = 2.0 * (fx * dx + fz * dz);
        let root = qb * qb - 4.0 * qa * (fx * fx + fz * fz - radius * radius);
        let (t0, t1) = if root > 0.0 {
            let half = root.sqrt();
            ((-qb - half) / (2.0 * qa), (-qb + half) / (2.0 * qa))
        } else {
            (f64::INFINITY, f64::NEG_INFINITY)
        };
        if t1 <= 0.0 || t0 >= 1.0 {
            // a is on the circle, as where an earlier touch cut it.
            if piece.is_empty() {
                piece.push(a);
            }
            piece.push(b);
            continue;
        }
        let along = |t: f64| [a[0] + dx * t, a[1] + dz * t];
        if t0 > 0.0 {
            piece.push(along(t0));
        }
        pieces.push(std::mem::take(&mut piece));
        if t1 < 1.0 {
            piece = vec![along(t1), b];
        }
    }
    pieces.push(piece);
    pieces.retain(|p| p.len() >= 2);
    pieces
}

impl Editing {
    /// Zone `zone`'s forces, or every zone's, in id order.
    pub fn forces(&self, zone: Option<&str>) -> Vec<Force> {
        self.land_rows(KIND)
            .filter_map(|(key, r)| {
                let (of, id) = key.split_once('/')?;
                let mut force: Force = serde_json::from_value(Value::Object(r.clone())).ok()?;
                (force.zone, force.id) = (of.to_string(), id.to_string());
                zone.is_none_or(|z| z == of).then_some(force)
            })
            .collect()
    }

    /// The force with its own id `id`.
    pub fn force(&self, id: &str) -> Result<Force, String> {
        let mut all = self.forces(None).into_iter();
        all.find(|f| f.id == id)
            .ok_or_else(|| format!("there's no force {id}"))
    }

    /// Adds a force to zone `zone` in the first colour none of its others has, with no loci or
    /// strokes yet. Gives it as added.
    pub fn add_force(&mut self, zone: &str, name: &str) -> Result<Force, String> {
        self.zone(zone)?;
        let here = self.forces(Some(zone));
        let free = |c: &&&str| !here.iter().any(|f| f.color == **c);
        let color = FORCE_COLORS.iter().find(free);
        let mut taken: BTreeSet<String> = self.forces(None).into_iter().map(|f| f.id).collect();
        self.put_force(&Force {
            id: new_id(name, [taken.len() as f64, 0.0, 0.0], &mut taken),
            zone: zone.to_string(),
            name: name.to_string(),
            color: color
                .unwrap_or(&FORCE_COLORS[here.len() % FORCE_COLORS.len()])
                .to_string(),
            notes: None,
            loci: Vec::new(),
            strokes: Vec::new(),
            rest: Map::new(),
        })
    }

    /// Keeps `force` as it is now, in place of the one with its id, its points to a tenth of a
    /// foot. Gives it as kept.
    pub fn put_force(&mut self, force: &Force) -> Result<Force, String> {
        let old = self.force(&force.id).ok().filter(|old| old.zone != force.zone);
        // One whose zone has gone can still be changed where it is.
        if old.is_some() || self.force(&force.id).is_err() {
            self.zone(&force.zone)?;
        }
        if let Some(why) = force.refusal() {
            return Err(why);
        }
        let mut force = force.clone();
        force.name = force.name.trim().to_string();
        force.notes = force.notes.filter(|n| !n.trim().is_empty());
        force.loci.iter_mut().for_each(|p| *p = kept(*p));
        force.strokes.iter_mut().flatten().for_each(|p| *p = kept(*p));
        let Ok(Value::Object(mut row)) = serde_json::to_value(&force) else {
            unreachable!("a record is an object")
        };
        row.remove("zone");
        if let Some(old) = old {
            self.put_row(KIND, &old.key(), None)?;
        }
        self.put_row(KIND, &force.key(), Some(row))?;
        Ok(force)
    }

    /// Takes away the force with its own id `id`.
    pub fn remove_force(&mut self, id: &str) -> Result<(), String> {
        let key = self.force(id)?.key();
        self.put_row(KIND, &key, None)
    }

    /// Rubs out what's within `radius` ft of `at` of the strokes of every force that's `among` those
    /// to, cutting those that run through it in two. Gives the ids of the forces it changed.
    pub fn erase_strokes(
        &mut self,
        at: [f64; 2],
        radius: f64,
        among: impl Fn(&Force) -> bool,
    ) -> Result<Vec<String>, String> {
        if !(radius > 0.0 && radius.is_finite()) {
            return Err("give a radius over 0 ft".into());
        }
        let mut changed = Vec::new();
        for mut force in self.forces(None).into_iter().filter(among) {
            let strokes: Vec<_> = force.strokes.iter().flat_map(|s| cut(s, at, radius)).collect();
            if strokes != force.strokes {
                force.strokes = strokes;
                changed.push(self.put_force(&force)?.id);
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
#[path = "forces_tests.rs"]
mod tests;
