//! Carving a cave network into a Land: its air, as voxels, and the records that go with it, as part
//! of a stroke that can be undone. What's carved is laid where the ground's heights, `Heights`, let
//! it: never out of the ground but at an entrance's mouth, and clear of other networks and joins.
//! The editor's cave operations and the game server's drafting both carve with it.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use wanderdelve_ground::joins::{Join, KIND as JOINS, Piece as JoinPiece};
use wanderdelve_source::{
    caves::{Cave, Voxels},
    edit::Stroke,
    land::Land,
};

use crate::cave_air::{Air, Cuts, fill, insert, open, pack, slivers, strays, unpack};
use crate::cave_rough::{Description, Planned, Rough, SQUEEZE_MOST_FT};
use crate::cave_route::Style;
use crate::cave_shapes::{Piece, Shape};
use crate::caves::{ENTRY, NET, POINT, Point};

/// The ground's height at (x, z), continent feet, or None where there's none.
pub type Heights<'a> = &'a dyn Fn(f64, f64) -> Option<f64>;

pub const LENGTHS: [u32; 4] = [16, 32, 48, 64];

/// An entrance: a tube in from its mouth.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Entrance {
    /// The middle of its mouth's floor.
    pub mouth: [f64; 3],
    /// The way it goes in, degrees, 0 toward +z and 90 toward +x.
    pub yaw: f64,
    /// How wide it is, 16 to 24 ft, and as tall.
    pub width: f64,
    /// How far in it goes, 16, 32, 48 or 64 ft.
    pub length: u32,
    /// `natural`, an arch, or `mine`, square.
    pub style: String,
    /// `level`, or `down` a foot in five.
    pub slope: String,
}

pub fn round(p: Point) -> Point {
    p.map(|v| (v * 4. + 0.5).floor() / 4.)
}

pub fn advance([x, y, z]: Point, yaw: f64, down: bool, d: f64) -> Point {
    let (s, c) = yaw.to_radians().sin_cos();
    round([x + s * d, if down { y - d * 0.2 } else { y }, z + c * d])
}

impl Entrance {
    /// The middle of its floor at its far end.
    pub fn end(&self) -> [f64; 3] {
        self.along(f64::from(self.length))
    }
    /// The middle of its floor `ft` in from its mouth, or out from it where that's negative.
    pub fn along(&self, ft: f64) -> [f64; 3] {
        advance(self.mouth, self.yaw, self.slope == "down", ft)
    }
    /// Points round its mouth, from the bottom, as wide and tall as its tube.
    pub fn ring(&self) -> Vec<[f64; 3]> {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let r = self.width / 2.;
        let [x, y, z] = self.mouth;
        let point = |i: u32| {
            let (a, b) = (std::f64::consts::TAU * f64::from(i) / 32.).sin_cos();
            let q = match self.style == "mine" {
                true => r / a.abs().max(b.abs()),
                false => r,
            };
            [x + a * q * c, y + r - b * q, z - a * q * s]
        };
        (0..32).map(point).collect()
    }
    /// Why it can't go in ground `t`, or None where it can.
    pub fn problem(&self, t: Heights<'_>) -> Option<String> {
        self.fits(t).err()
    }
    pub fn fits(&self, t: Heights<'_>) -> Result<(), String> {
        if !(16. ..=24.).contains(&self.width)
            || !LENGTHS.contains(&self.length)
            || !matches!(self.slope.as_str(), "level" | "down")
            || !matches!(self.style.as_str(), "mine" | "natural")
        {
            return Err(
                "give width 16–24, length 16, 32, 48 or 64, slope level or down and style natural or mine"
                    .into(),
            );
        }
        let (s, c) = self.yaw.to_radians().sin_cos();
        let r = self.width / 2.;
        let mine = self.style == "mine";
        let [x, y, z] = self.mouth;
        // Sample the ring except the bottom quarter which rests in the ground.
        for i in 5..28 {
            let (a, b) = (std::f64::consts::TAU * i as f64 / 32.).sin_cos();
            let q = if mine { r / a.abs().max(b.abs()) } else { r };
            if t(x + a * q * c, z - a * q * s).is_none_or(|h| h >= y + r - b * q) {
                return Err("the mouth needs open air".into());
            }
        }
        let [mut x, y, mut z] = self.end();
        let mut rx = r;
        let mut rz = r;
        if mine {
            let reach = self.width * 0.2 + 0.5;
            x += s * (r - reach) / 2.;
            z += c * (r - reach) / 2.;
            rx = c.abs() * r + s.abs() * (r + reach) / 2.;
            rz = s.abs() * r + c.abs() * (r + reach) / 2.;
        }
        for (dx, dz) in [(0., 0.), (-rx, -rz), (-rx, rz), (rx, -rz), (rx, rz)] {
            let ground = t(x + dx, z + dz).ok_or("no ground over the end")?;
            if ground < y + self.width + 4. {
                return Err(format!(
                    "needs {} ft more ground over the end",
                    (y + self.width + 4. - ground).ceil()
                ));
            }
        }
        Ok(())
    }
}

/// A Land's caves and their records, changed as part of a stroke.
pub struct Dig<'a> {
    pub land: &'a mut Land,
    pub stroke: &'a mut Stroke,
}

impl Dig<'_> {
    pub fn row(&mut self, kind: &str, id: &str, now: Option<Map<String, Value>>) -> Result<(), String> {
        self.stroke
            .set_row(&mut self.land.records, kind, id, now)
            .map_err(|e| e.to_string())
    }
    pub fn cave(&mut self, net: &str, now: Option<Cave>) -> Result<(), String> {
        self.stroke
            .set_cave(&mut self.land.caves, net, now)
            .map_err(|e| e.to_string())
    }
    /// The entrances, points and pools of network `net`, by kind and id.
    pub fn ends(&self, net: &str) -> Vec<(&'static str, String, Map<String, Value>)> {
        [ENTRY, POINT, wanderdelve_ground::cave_pools::KIND]
            .into_iter()
            .flat_map(|kind| {
                self.land
                    .records
                    .of(kind)
                    .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net))
                    .map(move |(id, r)| (kind, id.to_string(), r.clone()))
            })
            .collect()
    }
    /// Puts network `net`'s air as `cols`, and its box in its record.
    pub fn air(&mut self, net: &str, cols: Cuts) -> Result<(), String> {
        let old = self.land.caves.get(net);
        let voxels = pack(cols, old.map_or([0; 3], |c| c.voxels.origin))?;
        self.voxels(net, voxels)
    }

    /// Puts network `net`'s voxels, and their box in its record.
    pub fn voxels(&mut self, net: &str, voxels: Voxels) -> Result<(), String> {
        let old = self.land.caves.get(net);
        let objects = old.map(|c| c.objects.clone()).unwrap_or_default();
        let decals = old.map(|c| c.decals.clone()).unwrap_or_default();
        let regions = old.map(|c| c.regions.clone()).unwrap_or_default();
        let mut record = self.land.records.get(NET, net).cloned().unwrap_or_default();
        record.insert("slug".into(), json!(net));
        let origin = voxels.origin;
        let bounds: Vec<_> = voxels
            .low
            .iter()
            .chain(&voxels.high)
            .enumerate()
            .map(|(i, v)| v + origin[i % 3])
            .collect();
        record.insert("box".into(), json!(bounds));
        self.row(NET, net, Some(record))?;
        self.cave(
            net,
            Some(Cave {
                voxels,
                objects,
                decals,
                regions,
            }),
        )
    }
}

/// Refuses air at `cuts` within 12 ft of another network's than `net`'s, or of a join that isn't one
/// of its own.
pub fn apart(land: &Land, net: &str, cuts: &Cuts) -> Result<(), String> {
    for piece in pieces(land) {
        if !piece.join.nets().any(|n| n == net) && near_by(&block(&piece), cuts) {
            return Err(format!("too close to join {}", piece.join.id));
        }
    }
    clear_of(land, &[net], cuts)
}

/// Refuses air or a block at `cuts` within 12 ft of the air of a network not among `nets`.
pub fn clear_of(land: &Land, nets: &[&str], cuts: &Cuts) -> Result<(), String> {
    for other in land.caves.nets().filter(|n| !nets.contains(n)) {
        let other_air = unpack(&land.caves.get(other).unwrap().voxels);
        if near_by(&other_air, cuts) {
            return Err(format!("too close to cave {other}"));
        }
    }
    Ok(())
}

/// Whether any of `cuts` is within 12 ft of any of `air`.
pub fn near_by(air: &Cuts, cuts: &Cuts) -> bool {
    cuts.iter().any(|(&(x, z), col)| {
        (-3..=3).any(|dx| {
            (-3..=3).any(|dz| {
                air.get(&(x + dx * 4, z + dz * 4)).is_some_and(|near| {
                    near.iter()
                        .any(|a| col.iter().any(|b| a.lo < b.hi + 12 && b.lo < a.hi + 12))
                })
            })
        })
    })
}

/// What `pieces` fill or open.
pub fn cuts(t: Heights<'_>, pieces: &[Piece], filled: bool) -> Cuts {
    let mut out = Cuts::new();
    for piece in pieces {
        for (key, a) in piece.cuts(t, filled) {
            insert(out.entry(key).or_default(), a);
        }
    }
    out
}

/// Network `net`'s air; none where it has none yet.
pub fn air_of(land: &Land, net: &str) -> Cuts {
    land.caves.get(net).map(|c| unpack(&c.voxels)).unwrap_or_default()
}

pub fn slug(net: &str) -> Result<(), String> {
    let part = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if net.split('-').all(part) {
        Ok(())
    } else {
        Err("a network's name is lowercase words and digits joined by hyphens".into())
    }
}

pub fn coord(v: &Value) -> Result<Point, String> {
    serde_json::from_value(v.clone()).map_err(|_| "give a point id or [x,y,z]".into())
}

pub fn endpoint(land: &Land, id: &str) -> Result<(String, Point), String> {
    let r = land
        .records
        .get(ENTRY, id)
        .or_else(|| land.records.get(POINT, id))
        .ok_or_else(|| format!("no cave endpoint {id}"))?;
    let net = r
        .get("net")
        .and_then(Value::as_str)
        .ok_or("missing cave network")?;
    let p = if let Some(at) = r.get("at") {
        coord(at)?
    } else {
        serde_json::from_value::<Entrance>(json!(r))
            .map_err(|e| e.to_string())?
            .end()
    };
    Ok((net.to_owned(), p))
}

/// Works out what `asked` carves in `t`, once it's called, on whatever thread; an error where `asked`
/// is wrong.
pub fn plan<T: Fn(f64, f64) -> Option<f64>>(
    land: &Land,
    t: T,
    asked: &Description,
) -> Result<impl FnOnce() -> Result<Rough, String> + use<T>, String> {
    let net = asked.net.as_str();
    slug(net)?;
    let ids = asked.connections.iter().flat_map(|c| [&c.from, &c.to]);
    let caverns = asked.caverns.iter().map(|c| &c.id);
    let ends: HashMap<String, Point> = ids
        .chain(caverns)
        .filter_map(|id| Some((id.clone(), endpoint(land, id).ok().filter(|(of, _)| of == net)?.1)))
        .collect();
    asked.check(|id| ends.contains_key(id))?;
    let others: Vec<[f64; 6]> = land
        .caves
        .nets()
        .filter(|n| *n != net)
        .filter_map(|n| land.caves.get(n))
        .map(|c| {
            let v = &c.voxels;
            std::array::from_fn(|i| f64::from(v.origin[i % 3] + if i < 3 { v.low[i] } else { v.high[i - 3] }))
        })
        .collect();
    let asked = asked.clone();
    Ok(move || asked.carve(|id| ends.get(id).copied(), &t, &others))
}

/// The Land's joins, in its records' order.
pub fn joins(land: &Land) -> Vec<Join> {
    let read = |(_, r): (&str, &serde_json::Map<String, Value>)| serde_json::from_value(json!(r)).ok();
    land.records.of(JOINS).filter_map(read).collect()
}

pub fn pieces(land: &Land) -> Vec<Arc<JoinPiece>> {
    joins(land)
        .into_iter()
        .filter_map(JoinPiece::of)
        .map(Arc::new)
        .collect()
}

/// The columns `piece`'s block is in, as rock.
pub fn block(piece: &JoinPiece) -> Cuts {
    let mut out = Cuts::new();
    let b = piece.bounds().map(|v| (v / 4.0).floor() as i32);
    for j in b[2]..=b[5] {
        for i in b[0]..=b[3] {
            if let Some([low, high]) = piece.block_at(f64::from(i * 4 + 2), f64::from(j * 4 + 2)) {
                let air = Air {
                    lo: low.floor() as i32,
                    hi: high.ceil() as i32,
                    open: false,
                };
                out.insert((i * 4, j * 4), vec![air]);
            }
        }
    }
    out
}

impl Dig<'_> {
    pub fn field(&mut self, net: &str, key: &str, v: Option<Value>) -> Result<Value, String> {
        let mut r = self.land.records.get(NET, net).cloned().unwrap_or_default();
        r.insert("slug".into(), json!(net));
        let said = json!({"net": net, key: v});
        match v {
            Some(v) => r.insert(key.into(), v),
            None => r.remove(key),
        };
        self.row(NET, net, Some(r))?;
        Ok(said)
    }

    /// Carves what's `made` of a description for network `net`.
    pub fn lay_rough(&mut self, t: Heights<'_>, net: &str, made: Rough) -> Result<Value, String> {
        let mut warnings = vec![];
        for Planned { passage: p, .. } in &made.passages {
            let (from, to) = (&p.from, &p.to);
            if !p.found {
                warnings.push(format!(
                    "there's no way from {from} to {to} under the ground and clear of other caves, so it's left out"
                ));
            } else if p.style == Style::Squeeze && p.length > SQUEEZE_MOST_FT {
                warnings.push(format!(
                    "the squeeze from {from} to {to} runs {} ft; keep one to {SQUEEZE_MOST_FT} ft, or give it another style",
                    p.length
                ));
            }
        }
        if made.air.is_empty() {
            return Err(warnings.join("; "));
        }
        let air = cuts(t, &made.air, false);
        apart(self.land, net, &air)?;
        let mut cols = air_of(self.land, net);
        open(&mut cols, air);
        let passages = cuts(t, &made.air[made.passages_from..], false);
        // a pillar a passage runs through isn't left standing, as its top would hang from the roof
        let standing: Vec<Piece> = made
            .rock
            .into_iter()
            .filter(|p| {
                let rock = cuts(t, std::slice::from_ref(p), true);
                !matches!(p.shape, Shape::Cylinder { .. })
                    || !rock.iter().any(|(key, col)| {
                        let air = passages.get(key).into_iter().flatten();
                        air.into_iter()
                            .any(|a| col.iter().any(|r| a.lo < r.hi && r.lo < a.hi))
                    })
            })
            .collect();
        if !standing.is_empty() {
            let rock = cuts(t, &standing, true);
            fill(&mut cols, &rock);
            crate::cave_air::close_pockets(&mut cols, &rock, t);
            open(&mut cols, passages);
        }
        let filled = slivers(&mut cols, t);
        let cut_off = strays(&cols, t);
        if let Some((x, z, y)) = cut_off.first().and_then(|piece| piece.first()) {
            let spots: usize = cut_off.iter().map(Vec::len).sum();
            warnings.push(format!(
                "a character can't get to {spots} spots from outside, or can't get out of them, such as at [{}, {y}, {}]",
                x + 2,
                z + 2
            ));
        }
        self.air(net, cols)?;
        // its air may run through its entrances' tubes now, so they're never filled
        self.field(net, "roughed", Some(json!(true)))?;
        let passages: Vec<_> = made.passages.iter().map(|p| &p.passage).collect();
        Ok(json!({"net":net,"passages":passages,"sliversFilled":filled,"warnings":warnings}))
    }
}
