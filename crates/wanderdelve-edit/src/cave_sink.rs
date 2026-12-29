//! Sinking a structure into a cave: its space opened as the network's air, so the rock it stands in
//! gives way round it, as the ground does round a cellar. A hall can stand in a cavern, or be sunk
//! into a cavern's wall with its open end facing the cavern.

use serde_json::{Value, json};
use wanderdelve_ground::Structure;

use crate::Editing;
use crate::cave_air::{Air, Cuts, insert, open};
use crate::cave_ops::{air_of, only};
use crate::ready::Found;

/// How far round a structure's floors and over its tops the rock gives way, in feet, so its walls
/// and roof don't sit in the rock's face.
pub const SINK_CLEAR_FT: f64 = 2.0;

impl Editing {
    /// Opens placed structure `structure`'s space in network `net`: every 4 ft column with any of
    /// its floors over it, from under its lowest floor to over its highest top. Refused where that
    /// changes nothing.
    pub(crate) fn sink_structure(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "structure"])?;
        let id = op["structure"]
            .as_str()
            .ok_or("give structure, a placed structure's id")?;
        let net = op["net"].as_str().ok_or("give a network")?.to_string();
        let land = &self.package.lands[&self.land];
        if land.caves.get(&net).is_none() {
            return Err(format!("no cave {net}"));
        }
        let placed = self
            .structure_placement(id)
            .ok_or_else(|| format!("no placed structure {id}"))?;
        let plan = self.plan(&placed.structure)?;
        let land = &self.package.lands[&self.land];
        let before = air_of(land, &net);
        let mut cols = before.clone();
        let space = space_of(&plan, placed.at, placed.turn);
        let opened = space.values().map(Vec::len).sum::<usize>();
        open(&mut cols, space);
        if cols == before {
            return Err(format!("{id}'s space is open in {net} already"));
        }
        self.dig(|dig, _| {
            dig.air(&net, cols)?;
            Ok(json!({"net": net, "structure": id, "columns": opened}))
        })
    }

    /// The structures buried in a cave that stand partly in its rock: some of their space is the
    /// network's air and some isn't opened, so the rock's drawn through them.
    pub(crate) fn sunk_not_ready(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        for placed in self.structures() {
            let Ok(plan) = self.plan(&placed.structure) else {
                continue;
            };
            let ground = self.terrain.height_at(placed.at[0], placed.at[2]);
            if !wanderdelve_ground::buried(wanderdelve_ground::ground_top(&plan), placed.at[1], ground) {
                continue;
            }
            let space = space_of(&plan, placed.at, placed.turn);
            let land = &self.package.lands[&self.land];
            for net in land.caves.nets() {
                let air = air_of(land, net);
                let (mut meets, mut short) = (false, false);
                for (key, col) in &space {
                    let here = air.get(key).map(Vec::as_slice).unwrap_or_default();
                    for s in col {
                        meets |= here.iter().any(|a| a.lo < s.hi && s.lo < a.hi);
                        short |= !here.iter().any(|a| a.lo <= s.lo && s.hi <= a.hi);
                    }
                }
                if meets && short {
                    out.push(Found {
                        kind: "structure",
                        id: placed.id.clone(),
                        name: placed.id.clone(),
                        why: "in-rock".into(),
                        say: format!("it stands partly in {net}'s rock, which is drawn through it"),
                        fixes: vec![format!(
                            "open its space in {net}: {{\"op\": \"caveSink\", \"net\": \"{net}\", \"structure\": \"{}\"}}",
                            placed.id
                        )],
                        at: Some([placed.at[0], placed.at[2]]),
                        ..Found::default()
                    });
                }
            }
        }
        out
    }
}

/// The air a structure's space takes, placed at `at` turned `turn` degrees: each 4 ft column whose
/// middle is within SINK_CLEAR_FT of one of its floors, from under its lowest floor to over its
/// highest top.
pub(crate) fn space_of(plan: &Structure, at: [f64; 3], turn: f64) -> Cuts {
    let (s, c) = turn.to_radians().sin_cos();
    let rings: Vec<Vec<[f64; 2]>> = plan
        .floors
        .iter()
        .flat_map(|f| &f.areas)
        .map(|area| {
            wanderdelve_ground::outline_points(area)
                .iter()
                .map(|&[x, z]| [at[0] + x * c - z * s, at[2] + x * s + z * c])
                .collect()
        })
        .collect();
    let mut cuts = Cuts::new();
    let (Some(low), Some(high)) = (
        plan.floors.iter().map(|f| f.y).reduce(f64::min),
        plan.floors
            .iter()
            .map(|f| f.y + f.height.max(0.0))
            .reduce(f64::max),
    ) else {
        return cuts;
    };
    let points = rings.iter().flatten();
    let (x0, x1) = points
        .clone()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (z0, z1) = points.fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    if x0 > x1 {
        return cuts;
    }
    let down = |v: f64| (v / 4.0).floor() as i32 * 4;
    let up = |v: f64| (v / 4.0).ceil() as i32 * 4;
    let air = Air {
        lo: down(at[1] + low - SINK_CLEAR_FT.min(1.0)),
        hi: up(at[1] + high + SINK_CLEAR_FT),
        open: false,
    };
    let reach = SINK_CLEAR_FT + 2.0;
    for x in (down(x0 - reach)..=up(x1 + reach)).step_by(4) {
        for z in (down(z0 - reach)..=up(z1 + reach)).step_by(4) {
            let (mx, mz) = (f64::from(x) + 2.0, f64::from(z) + 2.0);
            let near = rings
                .iter()
                .any(|r| wanderdelve_ground::in_ring(r, mx, mz) || to_ring(r, mx, mz) <= reach);
            if near {
                insert(cuts.entry((x, z)).or_default(), air);
            }
        }
    }
    cuts
}

/// How far (x, z) is from ring r's edge.
fn to_ring(r: &[[f64; 2]], x: f64, z: f64) -> f64 {
    let mut best = f64::MAX;
    for (i, a) in r.iter().enumerate() {
        let b = r[(i + 1) % r.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let long = dx * dx + dz * dz;
        let t = if long > 0.0 {
            (((x - a[0]) * dx + (z - a[1]) * dz) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min((x - a[0] - t * dx).hypot(z - a[1] - t * dz));
    }
    best
}
