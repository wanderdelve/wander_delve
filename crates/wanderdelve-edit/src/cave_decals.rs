//! Decals laid by hand on a cave network's rock (`wanderdelve_source::caves::Decal`): `caveDecal`
//! lays one from a mark and a spot, changes one given its id, or takes it away with `remove`. Each
//! is kept as laid by hand, so a theme's fill leaves it be. Spots are where they are on the Land.

use serde_json::{Value, json};
use wanderdelve_source::caves::{DECAL_MARKS, Decal};

use crate::cave_ops::{Dig, only};

/// A decal's size where none is given, feet each way.
const SIZE_FT: f64 = 6.0;

/// Three numbers from `v`, or why not.
fn three(v: &Value, what: &str) -> Result<[f64; 3], String> {
    let n: Vec<f64> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect();
    n.try_into().map_err(|_| format!("{what} is [x, y, z]"))
}

impl Dig<'_> {
    /// Lays, changes or takes away a decal in network `op.net`, as `caveDecal` says.
    pub(crate) fn decal(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "id", "mark", "at", "facing", "up", "size", "remove"])?;
        let net = self.network(op)?;
        let mut cave = self
            .land
            .caves
            .get(&net)
            .cloned()
            .ok_or(format!("cave {net} has no air"))?;
        let origin = cave.voxels.origin.map(f64::from);
        let id = op.get("id").and_then(Value::as_str);
        let at = id.and_then(|id| cave.decals.iter().position(|d| d.id == id));
        if op.get("remove").and_then(Value::as_bool) == Some(true) {
            let id = id.ok_or("give the id of the decal to take away")?;
            let n = at.ok_or(format!("no decal {id} in {net}"))?;
            cave.decals.remove(n);
            self.cave(&net, Some(cave))?;
            return Ok(json!({"net": net, "removed": id}));
        }
        if let (Some(id), None) = (id, at)
            && !wanderdelve_source::records::is_word(id)
        {
            return Err(format!("decal id {id:?} isn't a word"));
        }
        let mut d = match at {
            Some(n) => cave.decals.remove(n),
            None => {
                let mark = op["mark"]
                    .as_str()
                    .ok_or_else(|| format!("give the decal's mark, one of {}", DECAL_MARKS.join(", ")))?;
                let spot = three(op.get("at").ok_or("give the decal's spot, at")?, "at")?;
                let id = match id {
                    Some(id) => id.to_string(),
                    None => (1..)
                        .map(|n| format!("h{n}"))
                        .find(|id| !cave.decals.iter().any(|d| &d.id == id))
                        .expect("ids run on"),
                };
                Decal {
                    id,
                    mark: mark.into(),
                    at: std::array::from_fn(|i| spot[i] - origin[i]),
                    facing: [0.0, -1.0, 0.0],
                    up: [0.0, 0.0, 1.0],
                    size: [SIZE_FT; 2],
                    by_hand: true,
                }
            }
        };
        if let Some(mark) = op.get("mark") {
            d.mark = mark.as_str().ok_or("mark is a name")?.into();
        }
        if let Some(v) = op.get("at") {
            let spot = three(v, "at")?;
            d.at = std::array::from_fn(|i| spot[i] - origin[i]);
        }
        if let Some(v) = op.get("facing") {
            d.facing = three(v, "facing")?;
            if op.get("up").is_none() {
                // Upright on a wall, its top north on a floor or ceiling.
                let level = d.facing[1].abs() < 0.6;
                d.up = if level { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
            }
        }
        if let Some(v) = op.get("up") {
            d.up = three(v, "up")?;
        }
        match op.get("size") {
            Some(Value::Number(n)) => d.size = [n.as_f64().unwrap_or(SIZE_FT); 2],
            Some(v @ Value::Array(_)) => {
                let n: Vec<f64> = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_f64)
                    .collect();
                d.size = n.try_into().map_err(|_| "size is feet, or [across, up]")?;
            }
            Some(_) => return Err("size is feet, or [across, up]".into()),
            None => {}
        }
        d.by_hand = true;
        d.check()?;
        let said = json!({
            "net": net,
            "id": d.id,
            "mark": d.mark,
            "at": std::array::from_fn::<f64, 3, _>(|i| d.at[i] + origin[i]),
            "facing": d.facing,
            "up": d.up,
            "size": d.size,
        });
        cave.decals.push(d);
        self.cave(&net, Some(cave))?;
        Ok(said)
    }
}
