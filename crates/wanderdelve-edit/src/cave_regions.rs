//! Regions of a cave network drawn in a cave theme of their own (`wanderdelve_source::caves::Region`):
//! `caveRegion` adds one, a sphere, a prism or a whole cavern, changes one given its id, or takes it
//! away with `remove`. A new one goes last, so it's drawn over those it overlaps. Places are where
//! they are on the Land.

use serde_json::{Value, json};
use wanderdelve_source::caves::{Prism, Region, Sphere};
use wanderdelve_world::masses::{MASSES, Mass};

use crate::cave_ops::{Dig, POINT, only};

/// How far a cavern's region reaches past its mass, feet: over its walls' rock, floor and roof.
pub const CAVERN_REACH_FT: f64 = 8.0;
/// How far over its mass's height a cavern's roof may rise, feet, as a draft's shapes reach.
pub const CAVERN_ROOF_FT: f64 = 24.0;

/// Numbers from `v`, `n` of them, or why not.
fn numbers<const N: usize>(v: &Value, what: &str) -> Result<[f64; N], String> {
    let n: Vec<f64> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect();
    n.try_into().map_err(|_| format!("{what} is {N} numbers"))
}

/// Outline `points` pushed out `by` feet from its middle, each corner along the way from it.
fn grown(points: &[[f64; 2]], by: f64) -> Vec<[f64; 2]> {
    let n = points.len().max(1) as f64;
    let mid = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
    points
        .iter()
        .map(|p| {
            let (dx, dz) = (p[0] - mid[0], p[1] - mid[1]);
            let l = dx.hypot(dz).max(1e-9);
            [p[0] + dx / l * by, p[1] + dz / l * by]
        })
        .collect()
}

impl Dig<'_> {
    /// Adds, changes or takes away a region of network `op.net`, as `caveRegion` says.
    pub(crate) fn region(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "id", "theme", "sphere", "prism", "cavern", "remove"])?;
        let net = self.network(op)?;
        let mut cave = self
            .land
            .caves
            .get(&net)
            .cloned()
            .ok_or(format!("cave {net} has no air"))?;
        let origin = cave.voxels.origin.map(f64::from);
        let id = op.get("id").and_then(Value::as_str);
        let at = id.and_then(|id| cave.regions.iter().position(|r| r.id == id));
        if op.get("remove").and_then(Value::as_bool) == Some(true) {
            let id = id.ok_or("give the id of the region to take away")?;
            let n = at.ok_or(format!("no region {id} in {net}"))?;
            cave.regions.remove(n);
            self.cave(&net, Some(cave))?;
            return Ok(json!({"net": net, "removed": id}));
        }
        if let (Some(id), None) = (id, at)
            && !wanderdelve_source::records::is_word(id)
        {
            return Err(format!("region id {id:?} isn't a word"));
        }
        let shapes = ["sphere", "prism", "cavern"]
            .iter()
            .filter(|k| op.get(**k).is_some())
            .count();
        if shapes > 1 {
            return Err("give one of sphere, prism or cavern".into());
        }
        let mut r = match at {
            Some(n) => cave.regions[n].clone(),
            None => {
                let theme = op["theme"]
                    .as_str()
                    .ok_or("give theme, the cave theme it's drawn in")?;
                if shapes == 0 {
                    return Err("give its sphere, prism or cavern".into());
                }
                Region {
                    id: id.map(str::to_string).unwrap_or_else(|| {
                        (1..)
                            .map(|n| format!("r{n}"))
                            .find(|id| !cave.regions.iter().any(|r| &r.id == id))
                            .expect("ids run on")
                    }),
                    theme: theme.into(),
                    sphere: None,
                    prism: None,
                }
            }
        };
        if let Some(theme) = op.get("theme") {
            r.theme = theme.as_str().ok_or("theme is a cave theme's name")?.into();
        }
        let from = |p: [f64; 3]| std::array::from_fn::<f64, 3, _>(|i| p[i] - origin[i]);
        if let Some(s) = op.get("sphere") {
            let at = numbers::<3>(&s["at"], "a sphere's at")?;
            let radius = s["radius"].as_f64().ok_or("give a sphere's radius, feet")?;
            (r.sphere, r.prism) = (Some(Sphere { at: from(at), radius }), None);
        }
        if let Some(p) = op.get("prism") {
            let points = p["points"]
                .as_array()
                .ok_or("give a prism's points, [[x, z], ...]")?
                .iter()
                .map(|q| numbers::<2>(q, "a prism's point"))
                .collect::<Result<Vec<_>, _>>()?;
            let (low, high) = (p["low"].as_f64(), p["high"].as_f64());
            let (Some(low), Some(high)) = (low, high) else {
                return Err("give a prism's low and high, feet".into());
            };
            r.prism = Some(Prism {
                points: points
                    .iter()
                    .map(|q| [q[0] - origin[0], q[1] - origin[2]])
                    .collect(),
                low: low - origin[1],
                high: high - origin[1],
            });
            r.sphere = None;
        }
        if let Some(c) = op.get("cavern") {
            let name = c.as_str().ok_or("cavern is a mass's id, or a cave point's")?;
            let mass = self.cavern_mass(name)?;
            let points = grown(&mass.outline(), CAVERN_REACH_FT);
            let floor = mass.at[1];
            let top = floor + mass.height + CAVERN_ROOF_FT;
            r.prism = Some(Prism {
                points: points
                    .iter()
                    .map(|q| [q[0] - origin[0], q[1] - origin[2]])
                    .collect(),
                low: floor - CAVERN_REACH_FT - origin[1],
                high: top - origin[1],
            });
            r.sphere = None;
        }
        r.check()?;
        let said = json!({
            "net": net,
            "id": r.id,
            "theme": r.theme,
            "sphere": r.sphere.as_ref().map(|s| json!({
                "at": std::array::from_fn::<f64, 3, _>(|i| s.at[i] + origin[i]),
                "radius": s.radius,
            })),
            "prism": r.prism.as_ref().map(|p| json!({
                "points": p.points.iter().map(|q| [q[0] + origin[0], q[1] + origin[2]]).collect::<Vec<_>>(),
                "low": p.low + origin[1],
                "high": p.high + origin[1],
            })),
        });
        match at {
            Some(n) => cave.regions[n] = r,
            None => cave.regions.push(r),
        }
        self.cave(&net, Some(cave))?;
        Ok(said)
    }

    /// The mass a cavern's named by: a mass's id, or a cave point's, as a draft keeps one for each
    /// cavern it made.
    fn cavern_mass(&self, name: &str) -> Result<Mass, String> {
        let records = &self.land.records;
        let id = match records
            .get(POINT, name)
            .and_then(|p| p.get("mass"))
            .and_then(Value::as_str)
        {
            Some(mass) => mass.to_string(),
            None => name.to_string(),
        };
        let row = records
            .get(MASSES, &id)
            .ok_or(format!("there's no mass or drafted cave point {name}"))?;
        let mut row = row.clone();
        row.insert("id".into(), json!(id));
        serde_json::from_value(Value::Object(row)).map_err(|e| format!("mass {id}: {e}"))
    }
}
