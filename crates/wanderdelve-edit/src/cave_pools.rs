//! Pools of water or lava in a Land's caves, as `cave-pools` records (`wanderdelve_ground::
//! cave_pools`): `cavePool` puts one in or changes it, from a spot in a network's air, a level and
//! a liquid, with a flow if it moves, and takes it away with `remove`. A pool that would flood
//! nothing is refused with why. Renaming, moving or removing a network takes its pools with it.

use serde_json::{Map, Value, json};
use wanderdelve_ground::baking::Network;
use wanderdelve_ground::cave_pools::{self, Flow, Liquid, Pool, PoolLight};

use crate::building::new_id;
use crate::cave_ops::{Dig, coord, only};

/// The Land records pools are.
pub const POOL: &str = cave_pools::KIND;

impl Dig<'_> {
    /// `cavePool`: puts pool `id` in, or changes it, from what `op` gives: `net`, `at`, `level`,
    /// `liquid` and `flow` (null for still); or with `remove`, takes it away.
    pub(crate) fn pool(&mut self, op: &Value) -> Result<Value, String> {
        only(
            op,
            &["id", "net", "at", "level", "liquid", "flow", "light", "remove"],
        )?;
        let id = op.get("id").and_then(Value::as_str);
        let was = id.and_then(|id| self.land.records.get(POOL, id)).cloned();
        if op.get("remove").and_then(Value::as_bool) == Some(true) {
            let id = id.ok_or("give the id of the pool to take away")?;
            if was.is_none() {
                return Err(format!("no cave pool {id}"));
            }
            self.row(POOL, id, None)?;
            return Ok(json!({"removed": id}));
        }
        let mut r: Map<String, Value> = was.clone().unwrap_or_default();
        for key in ["net", "at", "level", "liquid", "flow", "light"] {
            match op.get(key) {
                Some(Value::Null) => {
                    r.remove(key);
                }
                Some(v) => {
                    r.insert(key.into(), v.clone());
                }
                None => {}
            }
        }
        let net = r
            .get("net")
            .and_then(Value::as_str)
            .ok_or("give the pool's network, net")?
            .to_string();
        let cave = self
            .land
            .caves
            .get(&net)
            .ok_or_else(|| format!("no cave {net}"))?;
        let at = coord(
            r.get("at")
                .ok_or("give at, a spot in the cave's air, [x, y, z]")?,
        )?;
        let level = r
            .get("level")
            .and_then(Value::as_f64)
            .ok_or("give level, the height it floods to")?;
        let liquid = match r.get("liquid").and_then(Value::as_str) {
            None | Some("water") => Liquid::Water,
            Some("lava") => Liquid::Lava,
            Some(other) => return Err(format!("a pool holds water or lava, not {other}")),
        };
        let flow = match r.get("flow") {
            None => None,
            Some(v) => {
                let f: Flow = serde_json::from_value(v.clone())
                    .map_err(|_| "a flow is {\"way\": degrees, \"speed\": ft/s}")?;
                if !(f.speed > 0.0 && f.speed.is_finite() && f.way.is_finite()) {
                    return Err("a flow needs a way and a speed over 0".into());
                }
                Some(f)
            }
        };
        let light = match r.get("light") {
            None => PoolLight::default(),
            Some(v) => {
                let l: PoolLight = serde_json::from_value(v.clone()).map_err(|_| {
                    "a pool's light is {\"on\": true or false, \"reach\": and \"strength\": scales, \"steady\": true or false}"
                })?;
                if !(l.reach > 0.0 && l.reach.is_finite() && l.strength >= 0.0 && l.strength.is_finite()) {
                    return Err("a pool's light needs a reach over 0 and a strength of 0 or more".into());
                }
                l
            }
        };
        let id = match id {
            Some(id) => id.to_string(),
            None => {
                let mut taken = self.land.records.of(POOL).map(|(id, _)| id.to_string()).collect();
                new_id("pool", at, &mut taken)
            }
        };
        let pool = Pool {
            id: id.clone(),
            net: net.clone(),
            at,
            level,
            liquid,
            flow,
            light,
        };
        let network = Network::of(&cave.voxels);
        if let Some(why) = cave_pools::refusal(&network, &pool) {
            return Err(why);
        }
        let flooded = cave_pools::flood(&network, std::slice::from_ref(&pool));
        let columns = flooded.columns().count();
        let sump = flooded.columns().any(|(_, w)| w.iter().any(|w| w.sump()));
        r.insert("net".into(), json!(net));
        self.row(POOL, &id, Some(r))?;
        Ok(json!({"id": id, "net": net, "liquid": liquid.name(), "floodsFt2": columns * 16, "sump": sump}))
    }
}
