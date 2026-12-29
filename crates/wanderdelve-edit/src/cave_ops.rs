//! Cave operations, for the window and `delvedit run`, after the old editor's `caveOps.js`. The
//! Land stores the carved air, not a graph. Named endpoints are editor records. Passage width is
//! 16-64 ft and height 16-48 ft. Each operation is checked whole before it changes anything, and
//! undoes with the stroke it's made in.
use crate::{
    Editing,
    cave_air::{Air, Cuts, SIDES, fill, insert, open, pack, slivers, snap, strays, unpack},
    cave_brush::{Brush, less, voxels},
    cave_ground, cave_joins,
    cave_rough::{Description, Planned, Rough, SQUEEZE_MOST_FT},
    cave_route::Style,
    cave_shapes::{Piece, Shape},
    cave_stamps,
    terrain::Terrain,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, ops::Deref};
use wanderdelve_source::{
    caves::{Cave, Voxels},
    edit::Stroke,
    land::Land,
    records::is_word,
};
use wanderdelve_world::atmospheres::Atmosphere;
pub(crate) type Point = [f64; 3];
pub(crate) const NET: &str = "cave-networks";
pub(crate) const ENTRY: &str = "cave-entrances";
pub(crate) const POINT: &str = "cave-points";
const LENGTHS: [u32; 4] = [16, 32, 48, 64];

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
fn round(p: Point) -> Point {
    p.map(|v| (v * 4. + 0.5).floor() / 4.)
}
fn advance([x, y, z]: Point, yaw: f64, down: bool, d: f64) -> Point {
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
    pub fn problem(&self, t: &Terrain) -> Option<String> {
        self.fits(t).err()
    }
    fn fits(&self, t: &Terrain) -> Result<(), String> {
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
            if t.height_at(x + a * q * c, z - a * q * s)
                .is_none_or(|h| h >= y + r - b * q)
            {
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
            let ground = t.height_at(x + dx, z + dz).ok_or("no ground over the end")?;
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

pub fn entrances(t: &Terrain, [x, z]: [f64; 2], width: f64, style: &str) -> Result<Value, String> {
    if !(16. ..=24.).contains(&width) {
        return Err("an entrance is 16–24 ft wide".into());
    }
    let y = t.height_at(x, z).ok_or("no ground at this point")?;
    let mut choices = vec![];
    for yaw in (0..360).step_by(15) {
        for slope in ["level", "down"] {
            let mouth = advance([x, y, z], yaw as f64, slope == "down", -10.);
            for length in LENGTHS {
                let e = Entrance {
                    mouth,
                    yaw: yaw as f64,
                    width,
                    length,
                    slope: slope.into(),
                    style: style.into(),
                };
                if e.fits(t).is_ok() {
                    choices.push(json!(e));
                }
            }
        }
    }
    Ok(json!({"at":[x,z],"fits":choices}))
}

fn tube(
    t: &Terrain,
    from: Point,
    to: Point,
    width: f64,
    height: f64,
    entrance: Option<&Entrance>,
) -> Result<Cuts, String> {
    if !(16. ..=64.).contains(&width) || !(16. ..=48.).contains(&height) {
        return Err("a point needs width 16–64 ft and height 16–48 ft".into());
    }
    if from.iter().chain(&to).any(|v| v.abs() > 1e7) {
        return Err("cave point outside Land".into());
    }
    let [dx, dy, dz] = [0, 1, 2].map(|d| to[d] - from[d]);
    let length = dx.hypot(dz);
    if length < 1. || length > 8192. || dy.abs() > length * 50f64.to_radians().tan() {
        return Err("passage is too steep, too short or too long".into());
    }
    let (s, c) = (dx / length, dz / length);
    let r = width / 2.;
    let step = width / 3.;
    let n = (length / step).ceil().max(2.) as usize;
    let mine = entrance.is_some_and(|e| e.style == "mine");
    let mut cuts = Cuts::new();
    for k in 0..=n {
        let [mut x, y, mut z] = [0, 1, 2].map(|d| from[d] + (to[d] - from[d]) * k as f64 / n as f64);
        let reach = step * 0.6 + 0.5;
        let depth = match (mine, k == n) {
            (true, true) => {
                x += s * (r - reach) / 2.;
                z += c * (r - reach) / 2.;
                (r + reach) / 2.
            }
            (true, false) => reach,
            (false, true) => r,
            (false, false) => step,
        };
        if entrance.is_none() && t.height_at(x, z).is_none_or(|ground| y + height + 4. > ground) {
            return Err(format!("need more ground over the passage at {x:.1},{z:.1}"));
        }
        let range = |v: f64| (((v - width) / 4.).floor() as i32)..=((v + width) / 4.).ceil() as i32;
        for i in range(x) {
            for j in range(z) {
                let (a, b) = ((i * 4 + 2) as f64, (j * 4 + 2) as f64);
                let (u, v) = (
                    ((a - x) * c - (b - z) * s) / r,
                    ((a - x) * s + (b - z) * c) / depth,
                );
                let f = if mine {
                    if u.abs() > 1. || v.abs() > 1. {
                        continue;
                    }
                    1.
                } else {
                    let d = u * u + v * v;
                    if d >= 1. {
                        continue;
                    }
                    (1. - d).sqrt()
                };
                let Some(ground) = t.height_at(a, b) else { continue };
                if y >= ground {
                    continue;
                }
                let top = y + height * f;
                let open = entrance.is_some() && k < n && top > ground - 1.;
                let lo = snap(y);
                let hi = if open {
                    snap(ground) + 4
                } else {
                    snap(top.min(ground - 4.))
                };
                if hi > lo {
                    insert(cuts.entry((i * 4, j * 4)).or_default(), Air { lo, hi, open });
                }
            }
        }
    }
    if cuts.is_empty() {
        return Err("nothing to carve".into());
    }
    if let Some(e) = entrance {
        open_foot(&mut cuts, t, e);
    }
    Ok(cuts)
}

/// Opens the ground at the foot of a cliff entrance `e` goes into, a column of it, where the
/// entrance's floor meets it. A mouth's edge is as high as the ground of the open columns along it,
/// so without this it'd be up the cliff, too steep to walk over, with rock between it and the floor.
/// A cliff so steep its first columns have rock over them is opened there too.
fn open_foot(cuts: &mut Cuts, t: &Terrain, e: &Entrance) {
    let (s, c) = e.yaw.to_radians().sin_cos();
    let ground = |(x, z): (i32, i32)| t.height_at(f64::from(x + 2), f64::from(z + 2));
    let mut foot = Cuts::new();
    let mut through = vec![];
    for (&(x, z), col) in cuts.iter() {
        for (n, a) in col.iter().enumerate() {
            // an open one's edge is at the floor already
            if a.open && a.hi - a.lo <= 4 {
                continue;
            }
            // those at its corners too, as the edge there goes by the columns all round it
            for (dx, dz) in SIDES.into_iter().chain([(4, 4), (4, -4), (-4, 4), (-4, -4)]) {
                let key = (x + dx, z + dz);
                let Some(lo) = ground(key).map(snap) else { continue };
                let outward = f64::from(dx) * s + f64::from(dz) * c < -2.;
                if cuts.contains_key(&key) || !(a.lo - 4..=a.lo).contains(&lo) || !(a.open || outward) {
                    continue;
                }
                foot.insert(
                    key,
                    vec![Air {
                        lo,
                        hi: lo + 4,
                        open: true,
                    }],
                );
                if !a.open {
                    through.push(((x, z), n));
                }
            }
        }
    }
    for (key, n) in through {
        if let (Some(air), Some(over)) = (cuts.get_mut(&key).map(|col| &mut col[n]), ground(key)) {
            (air.hi, air.open) = (snap(over) + 4, true);
        }
    }
    cuts.extend(foot);
}

/// The network operation `op` names.
fn network(land: &Land, op: &Value) -> Result<String, String> {
    let net = op["net"].as_str().ok_or("give a network")?;
    if land.caves.get(net).is_none() && land.records.get(NET, net).is_none() {
        return Err(format!("no cave {net}"));
    }
    Ok(net.to_string())
}

/// A Land's caves and their records, changed as part of a stroke.
pub(crate) struct Dig<'a> {
    pub(crate) land: &'a mut Land,
    stroke: &'a mut Stroke,
}
impl Dig<'_> {
    pub(crate) fn row(
        &mut self,
        kind: &str,
        id: &str,
        now: Option<Map<String, Value>>,
    ) -> Result<(), String> {
        self.stroke
            .set_row(&mut self.land.records, kind, id, now)
            .map_err(|e| e.to_string())
    }
    pub(crate) fn cave(&mut self, net: &str, now: Option<Cave>) -> Result<(), String> {
        self.stroke
            .set_cave(&mut self.land.caves, net, now)
            .map_err(|e| e.to_string())
    }
    /// The entrances, points and pools of network `net`, by kind and id.
    fn ends(&self, net: &str) -> Vec<(&'static str, String, Map<String, Value>)> {
        [ENTRY, POINT, crate::cave_pools::POOL]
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
    pub(crate) fn network(&self, op: &Value) -> Result<String, String> {
        network(self.land, op)
    }
    /// Puts network `net`'s air as `cols`, and its box in its record.
    pub(crate) fn air(&mut self, net: &str, cols: Cuts) -> Result<(), String> {
        let old = self.land.caves.get(net);
        let voxels = pack(cols, old.map_or([0; 3], |c| c.voxels.origin))?;
        self.voxels(net, voxels)
    }

    /// Puts network `net`'s voxels, and their box in its record.
    fn voxels(&mut self, net: &str, voxels: Voxels) -> Result<(), String> {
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
pub(crate) fn apart(land: &Land, net: &str, cuts: &Cuts) -> Result<(), String> {
    for piece in cave_joins::pieces(land) {
        if !piece.join.nets().any(|n| n == net) && near_by(&cave_joins::block(&piece), cuts) {
            return Err(format!("too close to join {}", piece.join.id));
        }
    }
    clear_of(land, &[net], cuts)
}

/// Refuses air or a block at `cuts` within 12 ft of the air of a network not among `nets`.
pub(crate) fn clear_of(land: &Land, nets: &[&str], cuts: &Cuts) -> Result<(), String> {
    for other in land.caves.nets().filter(|n| !nets.contains(n)) {
        let other_air = unpack(&land.caves.get(other).unwrap().voxels);
        if near_by(&other_air, cuts) {
            return Err(format!("too close to cave {other}"));
        }
    }
    Ok(())
}

/// Whether any of `cuts` is within 12 ft of any of `air`.
pub(crate) fn near_by(air: &Cuts, cuts: &Cuts) -> bool {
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
pub(crate) fn cuts(t: &Terrain, pieces: &[Piece], filled: bool) -> Cuts {
    let mut out = Cuts::new();
    for piece in pieces {
        for (key, a) in piece.cuts(|x, z| t.height_at(x, z), filled) {
            insert(out.entry(key).or_default(), a);
        }
    }
    out
}

/// Network `net`'s air; none where it has none yet.
pub(crate) fn air_of(land: &Land, net: &str) -> Cuts {
    land.caves.get(net).map(|c| unpack(&c.voxels)).unwrap_or_default()
}

/// Network `net`'s air with `cuts` opened in it, or filled; refused too near another network's.
fn cut(land: &Land, net: &str, cuts: Cuts, filled: bool) -> Result<Cuts, String> {
    let mut cols = air_of(land, net);
    if filled {
        fill(&mut cols, &cuts);
    } else {
        apart(land, net, &cuts)?;
        open(&mut cols, cuts);
    }
    Ok(cols)
}
pub(crate) fn slug(net: &str) -> Result<(), String> {
    let part = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if net.split('-').all(part) {
        Ok(())
    } else {
        Err("a network's name is lowercase words and digits joined by hyphens".into())
    }
}
pub(crate) fn coord(v: &Value) -> Result<Point, String> {
    serde_json::from_value(v.clone()).map_err(|_| "give a point id or [x,y,z]".into())
}
fn endpoint(land: &Land, id: &str) -> Result<(String, Point), String> {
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
fn fresh(land: &Land, prefix: &str) -> String {
    (1..)
        .map(|i| format!("{prefix}{i}"))
        .find(|id| land.records.get(ENTRY, id).is_none() && land.records.get(POINT, id).is_none())
        .unwrap()
}
pub(crate) fn number(op: &Value, key: &str, default: f64) -> Result<f64, String> {
    op.get(key).map_or(Ok(default), |v| {
        v.as_f64().ok_or_else(|| format!("give a number for {key}"))
    })
}
pub(crate) fn named(op: &Value, key: &str, default: &str) -> Result<String, String> {
    let v = op
        .get(key)
        .map_or(Some(default), Value::as_str)
        .ok_or_else(|| format!("give text for {key}"))?;
    Ok(v.to_owned())
}
/// What carves entrance `e`.
fn tube_of(t: &Terrain, e: &Entrance) -> Result<Cuts, String> {
    tube(t, e.mouth, e.end(), e.width, e.width, Some(e))
}
pub(crate) fn entrance_of(r: &Map<String, Value>) -> Result<Entrance, String> {
    serde_json::from_value(json!(r)).map_err(|e| e.to_string())
}
/// An entrance as it was last carved.
fn carved(r: &Map<String, Value>) -> Result<Entrance, String> {
    match r.get("carved").and_then(Value::as_object) {
        Some(c) => entrance_of(c),
        None => entrance_of(r),
    }
}

/// The air of entrance `id`'s network with the tube it last carved filled, but where the network's
/// other entrances' tubes run; None where the network's been roughed out, as its air may run
/// through the tube.
fn without_tube(land: &Land, t: &Terrain, id: &str, net: &str) -> Result<Option<Cuts>, String> {
    let roughed = land.records.get(NET, net).and_then(|r| r.get("roughed"));
    if roughed == Some(&Value::Bool(true)) {
        return Ok(None);
    }
    let r = land.records.get(ENTRY, id).ok_or("expected an entrance")?;
    let mut cuts = tube_of(t, &carved(r)?)?;
    for (other, o) in land.records.of(ENTRY) {
        if other != id && o.get("net").and_then(Value::as_str) == Some(net) {
            for key in tube_of(t, &carved(o)?)?.keys() {
                cuts.remove(key);
            }
        }
    }
    cut(land, net, cuts, true).map(Some)
}

/// The cave operations, by the names `delvedit run` gives them.
pub const OPS: [&str; 24] = [
    "caveEntrance",
    "caveSet",
    "caveRemove",
    "cavePassage",
    "caveRename",
    "caveScore",
    "caveTheme",
    "caveAtmosphere",
    "caveHewn",
    "caveStamp",
    "caveMove",
    "caveRoughOut",
    "caveBrush",
    "caveLock",
    "caveDress",
    "caveScatter",
    "caveSink",
    "caveDraft",
    "caveNetworks",
    "caveJoin",
    "caveJoinSet",
    "cavePool",
    "caveDecal",
    "caveRegion",
];

impl Editing {
    /// The Land's cave networks, each with its record, entrances, points and pools.
    pub fn cave_networks(&self) -> Vec<Value> {
        let land = &self.package.lands[&self.land];
        let of = |kind: &str, net: &str| -> Vec<Value> {
            land.records
                .of(kind)
                .filter(|(_, r)| r.get("net").and_then(Value::as_str) == Some(net))
                .map(|(id, r)| {
                    let mut r = r.clone();
                    r.remove("carved");
                    r.insert("id".into(), json!(id));
                    json!(r)
                })
                .collect()
        };
        land.caves
            .nets()
            .map(|net| {
                let mut r = land.records.get(NET, net).cloned().unwrap_or_default();
                r.insert("slug".into(), json!(net));
                r.insert("entrances".into(), json!(of(ENTRY, net)));
                r.insert("points".into(), json!(of(POINT, net)));
                r.insert("pools".into(), json!(of(crate::cave_pools::POOL, net)));
                r.insert("joins".into(), json!(cave_joins::of_net(land, net)));
                r.insert(
                    "objects".into(),
                    json!(land.caves.get(net).map_or(0, |c| c.objects.len())),
                );
                json!(r)
            })
            .collect()
    }

    /// What brush or stamp operation `op` would change, for a tool to outline, changing nothing.
    pub fn cave_preview(&self, op: &Value) -> Result<Preview, String> {
        let land = &self.package.lands[&self.land];
        let net = network(land, op)?;
        let cols = match op["op"].as_str() {
            Some("caveBrush") => Brush::read(op)?.work(land, &self.terrain, &net)?,
            Some("caveStamp") => stamped(land, &self.terrain, &net, op)?.1,
            _ => return Err("only a brush or a stamp has a preview".into()),
        };
        let before = air_of(land, &net);
        Ok(Preview {
            opened: voxels(&less(&cols, &before)),
            filled: voxels(&less(&before, &cols)),
        })
    }

    /// Works out what `asked` carves, as `caveRoughOut` would, once it's called, for a thread of its
    /// own; an error where `asked` is wrong. `carve_rough` carves it.
    pub fn plan_rough(
        &self,
        asked: &Description,
    ) -> Result<impl FnOnce() -> Result<Rough, String> + Send + use<>, String> {
        plan(&self.package.lands[&self.land], self.terrain.clone(), asked)
    }

    /// Carves what `plan_rough` worked out for network `net`, as part of the stroke being made; what
    /// it did, as `caveRoughOut` says it. The ground and caves have to be as they were then.
    pub fn carve_rough(&mut self, net: &str, made: Rough) -> Result<Value, String> {
        self.dig(|dig, t| dig.lay_rough(t, net, made))
    }

    /// Does cave operation `op`, an object with `op` one of `OPS`, as part of the stroke being made;
    /// what it did. One that's refused changes nothing.
    pub fn cave_op(&mut self, op: &Value) -> Result<Value, String> {
        if op["op"] == "caveNetworks" {
            return Ok(json!(self.cave_networks()));
        }
        if op["op"] == "caveDress" {
            return self.dress_mouth(op);
        }
        if op["op"] == "caveScatter" {
            return self.scatter_cave(op);
        }
        if op["op"] == "caveSink" {
            return self.sink_structure(op);
        }
        if op["op"] == "caveDraft" {
            return self.draft_caves(op);
        }
        self.dig(|dig, t| dig.run(t, op))
    }

    /// Changes the Land's caves with `work`, as part of the stroke being made.
    pub(crate) fn dig(
        &mut self,
        work: impl FnOnce(&mut Dig, &Terrain) -> Result<Value, String>,
    ) -> Result<Value, String> {
        let t = self.terrain.clone();
        let land = self.package.lands.get_mut(&self.land).expect("open Land");
        let mut dig = Dig {
            land,
            stroke: self.stroke.get_or_insert_with(Stroke::default),
        };
        let done = work(&mut dig, &t)?;
        self.rows_edited();
        self.show_caves();
        Ok(done)
    }
}

/// Works out what `asked` carves in `t`, once it's called, on whatever thread; an error where `asked`
/// is wrong.
pub(crate) fn plan<T: Deref<Target = Terrain>>(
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
    Ok(move || asked.carve(|id| ends.get(id).copied(), |x, z| t.height_at(x, z), &others))
}

/// Stamp operation `op`'s stamp, network `net`'s air with it put in, and how many slivers that
/// filled.
fn stamped(
    land: &Land,
    t: &Terrain,
    net: &str,
    op: &Value,
) -> Result<(cave_stamps::Stamp, Cuts, usize), String> {
    only(op, &["net", "kind", "at", "size", "yaw", "mirror"])?;
    let stamp = cave_stamps::Stamp::read(op)?;
    let (fills, opens) = stamp.carve();
    let mut cols = air_of(land, net);
    let rock = cuts(t, &fills, true);
    fill(&mut cols, &rock);
    crate::cave_air::close_pockets(&mut cols, &rock, |x, z| t.height_at(x, z));
    let air = cuts(t, &opens, false);
    apart(land, net, &air)?;
    open(&mut cols, air);
    let filled = slivers(&mut cols, |x, z| t.height_at(x, z));
    Ok((stamp, cols, filled))
}

/// The voxels an operation would change, each by its low corner, [x, y, z] ft.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Preview {
    pub opened: Vec<[i32; 3]>,
    pub filled: Vec<[i32; 3]>,
}

/// Refuses a field operation `op` doesn't read.
pub(crate) fn only(op: &Value, fields: &[&str]) -> Result<(), String> {
    let unknown = op
        .as_object()
        .and_then(|m| m.keys().find(|k| *k != "op" && !fields.contains(&k.as_str())));
    match unknown {
        Some(k) => Err(format!("{} has no {k}", op["op"].as_str().unwrap_or_default())),
        None => Ok(()),
    }
}

impl Dig<'_> {
    fn run(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        match op["op"].as_str().ok_or("give a cave op")? {
            "caveEntrance" => self.entrance(t, op),
            "caveSet" => self.set(t, op),
            "caveRemove" if op.get("net").is_some() => self.remove_network(op),
            "caveRemove" if cave_joins::named(self.land, op).is_some() => self.remove_join(op),
            "caveRemove" => self.remove_entrance(t, op),
            "caveJoin" => self.join(t, op),
            "caveJoinSet" => self.set_join(t, op),
            "cavePassage" => self.passage(t, op),
            "caveRename" => self.rename(op),
            "caveScore" => self.look(op, "score"),
            "caveTheme" => self.look(op, "theme"),
            "caveAtmosphere" => {
                only(op, &["net", "atmosphere"])?;
                let net = self.network(op)?;
                let v = match op.get("atmosphere") {
                    Some(Value::Null) => None,
                    Some(v) => {
                        let a = Atmosphere::of(Some(v))
                            .ok_or("an atmosphere is light, strength, shade, fog, fogFt and share")?;
                        if let Some(why) = a.problem() {
                            return Err(format!("that atmosphere's wrong: {why}"));
                        }
                        Some(serde_json::to_value(a).map_err(|e| e.to_string())?)
                    }
                    None => return Err("give atmosphere, or null to take it away".into()),
                };
                self.field(&net, "atmosphere", v)
            }
            "caveHewn" => {
                only(op, &["net", "hewn"])?;
                let net = self.network(op)?;
                let hewn = op["hewn"].as_bool().ok_or("give hewn, true or false")?;
                self.field(&net, "hewn", Some(json!(hewn)))
            }
            "caveStamp" => self.stamp(t, op),
            "caveMove" => self.shift(t, op),
            "caveRoughOut" => self.rough_out(t, op),
            "caveBrush" => self.brush(t, op),
            "caveLock" => self.lock(op),
            "cavePool" => self.pool(op),
            "caveDecal" => self.decal(op),
            "caveRegion" => self.region(op),
            other => Err(format!("no cave operation {other}")),
        }
    }

    fn field(&mut self, net: &str, key: &str, v: Option<Value>) -> Result<Value, String> {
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

    /// Sets the network's `key`, a name, or takes it away with null.
    fn look(&mut self, op: &Value, key: &str) -> Result<Value, String> {
        only(op, &["net", key])?;
        let net = self.network(op)?;
        let v = match op.get(key) {
            Some(Value::Null) => None,
            Some(Value::String(s)) if !s.trim().is_empty() => Some(json!(s)),
            _ => return Err(format!("give {key}, a name, or null to take it away")),
        };
        self.field(&net, key, v)
    }

    fn rename(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "to"])?;
        let net = self.network(op)?;
        let to = op["to"].as_str().ok_or("give to, the network's new name")?;
        slug(to)?;
        if self.land.caves.get(to).is_some() || self.land.records.get(NET, to).is_some() {
            return Err(format!("there's a network named {to} already"));
        }
        let mut r = self.land.records.get(NET, &net).cloned().unwrap_or_default();
        r.insert("slug".into(), json!(to));
        self.row(NET, &net, None)?;
        self.row(NET, to, Some(r))?;
        if let Some(cave) = self.land.caves.get(&net).cloned() {
            self.cave(&net, None)?;
            self.cave(to, Some(cave))?;
        }
        for (kind, id, mut r) in self.ends(&net) {
            r.insert("net".into(), json!(to));
            if let Some(c) = r.get_mut("carved").and_then(Value::as_object_mut) {
                c.insert("net".into(), json!(to));
            }
            self.row(kind, &id, Some(r))?;
        }
        let joins = self.rename_in_joins(&net, to)?;
        Ok(json!({"renamed": net, "net": to, "joins": joins}))
    }

    fn remove_network(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net"])?;
        let net = self.network(op)?;
        let objects = self.land.caves.get(&net).map_or(0, |c| c.objects.len());
        let ends = self.ends(&net);
        for (kind, id, _) in &ends {
            self.row(kind, id, None)?;
        }
        let joins = self.remove_joins_to(&net)?;
        self.cave(&net, None)?;
        self.row(NET, &net, None)?;
        let gone: Vec<_> = ends.iter().map(|(_, id, _)| id).collect();
        Ok(json!({"removed": net, "ends": gone, "joins": joins, "objects": objects}))
    }

    fn remove_entrance(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(op, &["id"])?;
        let id = op["id"].as_str().ok_or("give an entrance id or a network")?;
        let (net, end) = endpoint(self.land, id)?;
        if self.land.records.get(ENTRY, id).is_none() {
            return Err("expected an entrance".into());
        }
        let air = without_tube(self.land, t, id, &net)?;
        let keep = air.is_none();
        if let Some(cols) = air {
            self.air(&net, cols)?;
        }
        self.row(ENTRY, id, None)?;
        Ok(
            json!({"removed":id,"net":net,"innerEnd":end,"tubeRetained":keep,"warning":"Any passages past the inner end and their named points remain. Check for a dead end."}),
        )
    }

    /// Changes an entrance's details, filling its old tube and carving the new one.
    fn set(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(op, &["id", "fields"])?;
        let id = op["id"].as_str().ok_or("give an entrance id")?;
        let old = self
            .land
            .records
            .get(ENTRY, id)
            .cloned()
            .ok_or_else(|| format!("no cave entrance {id}"))?;
        let net = old
            .get("net")
            .and_then(Value::as_str)
            .ok_or("missing cave network")?
            .to_string();
        if cave_ground::is_locked(&old) {
            return Err(format!("entrance {id}'s mouth is locked: unlock it first"));
        }
        let mut r = old;
        for (k, v) in op["fields"].as_object().ok_or("give fields to change")? {
            if !["style", "width", "length", "slope", "yaw", "mouth"].contains(&k.as_str()) {
                return Err(format!("an entrance has no {k}"));
            }
            r.insert(k.clone(), v.clone());
        }
        let mut e = entrance_of(&r)?;
        e.yaw = e.yaw.rem_euclid(360.);
        e.fits(t)?;
        let base = without_tube(self.land, t, id, &net)?;
        let tube = tube_of(t, &e)?;
        // checked against the other networks as it's opened, then laid over what was filled
        let opened = cut(self.land, &net, tube.clone(), false)?;
        let cols = match base {
            Some(mut cols) => {
                for (key, spans) in tube {
                    let col = cols.entry(key).or_default();
                    spans.into_iter().for_each(|s| insert(col, s));
                }
                cols
            }
            None => opened,
        };
        self.air(&net, cols)?;
        self.entrance_row(id, &net, &e)?;
        Ok(json!({"changed":id,"net":net,"end":e.end()}))
    }

    /// Keeps entrance `e` as `id`, as it's now carved.
    fn entrance_row(&mut self, id: &str, net: &str, e: &Entrance) -> Result<(), String> {
        let Value::Object(mut r) = json!(e) else {
            unreachable!("an entrance is an object")
        };
        r.insert("net".into(), json!(net));
        r.insert("id".into(), json!(id));
        r.insert("carved".into(), json!(r.clone()));
        self.row(ENTRY, id, Some(r))
    }

    fn entrance(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(
            op,
            &[
                "net", "at", "mouth", "yaw", "slope", "width", "length", "style", "id",
            ],
        )?;
        let net = op["net"].as_str().ok_or("give a network")?;
        slug(net)?;
        let yaw = op["yaw"].as_f64().ok_or("give yaw in degrees")?.rem_euclid(360.);
        let slope = named(op, "slope", "level")?;
        let mouth = if op.get("mouth").is_some() {
            coord(&op["mouth"])?
        } else {
            let [x, z]: [f64; 2] =
                serde_json::from_value(op["at"].clone()).map_err(|_| "give at [x,z] or mouth [x,y,z]")?;
            advance(
                [x, t.height_at(x, z).ok_or("no ground here")?, z],
                yaw,
                slope == "down",
                -10.,
            )
        };
        let e = Entrance {
            mouth,
            yaw,
            width: number(op, "width", 18.)?,
            length: serde_json::from_value(op.get("length").cloned().unwrap_or(json!(48)))
                .map_err(|_| "invalid length")?,
            style: named(op, "style", "natural")?,
            slope,
        };
        e.fits(t)?;
        let id = named(op, "id", &fresh(self.land, "e"))?;
        if !id
            .strip_prefix('e')
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            || self.land.records.get(ENTRY, &id).is_some()
            || self.land.records.get(POINT, &id).is_some()
        {
            return Err("give an unused entrance id like e1".into());
        }
        let cols = cut(self.land, net, tube_of(t, &e)?, false)?;
        self.air(net, cols)?;
        self.entrance_row(&id, net, &e)?;
        Ok(json!({"added":id,"net":net,"end":e.end()}))
    }

    fn passage(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(op, &["net", "from", "to", "width", "height", "id"])?;
        let land = &*self.land;
        let mut net = op["net"].as_str().map(String::from);
        let mut resolve = |v: &Value| -> Result<Point, String> {
            if let Some(id) = v.as_str() {
                let (n, p) = endpoint(land, id)?;
                if net.as_ref().is_some_and(|old| old != &n) {
                    return Err("passage endpoints must belong to one network".into());
                }
                net = Some(n);
                Ok(p)
            } else {
                coord(v)
            }
        };
        let from = resolve(&op["from"])?;
        let to = resolve(&op["to"])?;
        let net = net.ok_or("give net when both endpoints are coordinates")?;
        if land.caves.get(&net).is_none() {
            return Err(format!("no cave {net}"));
        }
        let width = number(op, "width", 16.)?;
        let height = number(op, "height", 16.)?;
        let cols = cut(land, &net, tube(t, from, to, width, height, None)?, false)?;
        let joined = op["to"].as_str().map(String::from);
        let id = match &joined {
            Some(id) => id.clone(),
            None => {
                let id = named(op, "id", &fresh(land, "p"))?;
                if !is_word(&id)
                    || land.records.get(POINT, &id).is_some()
                    || land.records.get(ENTRY, &id).is_some()
                {
                    return Err("give an unused point id".into());
                }
                id
            }
        };
        self.air(&net, cols)?;
        if joined.is_none()
            && let Value::Object(r) = json!({"id":id,"net":net,"at":to,"width":width,"height":height})
        {
            self.row(POINT, &id, Some(r))?;
        }
        Ok(json!({"net":net,"from":from,"to":id,"end":to,"joined":joined.is_some()}))
    }

    /// Puts a stamp into a network: fills its air with rock, opens rock as its air, or both.
    fn stamp(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        let net = self.network(op)?;
        let (stamp, cols, filled) = stamped(self.land, t, &net, op)?;
        if cols == air_of(self.land, &net) {
            return Err(format!("that {} changes nothing in {net} there", stamp.kind()));
        }
        self.air(&net, cols)?;
        Ok(json!({"net":net,"stamp":stamp.kind(),"size":stamp.size(),"sliversFilled":filled}))
    }

    /// Touches a network with a brush, which may change nothing, as in a drag.
    fn brush(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        let net = self.network(op)?;
        let cols = Brush::read(op)?.work(self.land, t, &net)?;
        let before = air_of(self.land, &net);
        let count = |cols: Cuts| voxels(&cols).len();
        let (opened, filled) = (count(less(&cols, &before)), count(less(&before, &cols)));
        if opened + filled > 0 {
            self.air(&net, cols)?;
        }
        Ok(json!({"net":net,"opened":opened,"filled":filled}))
    }

    /// Locks the ground at an entrance's mouth where it is, or unlocks it.
    fn lock(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["id", "locked"])?;
        let id = op["id"].as_str().ok_or("give an entrance id")?;
        let locked = op["locked"].as_bool().ok_or("give locked, true or false")?;
        let mut r = self
            .land
            .records
            .get(ENTRY, id)
            .cloned()
            .ok_or_else(|| format!("no cave entrance {id}"))?;
        if locked {
            let net = r.get("net").and_then(Value::as_str).unwrap_or_default();
            let mouths = self
                .land
                .caves
                .get(net)
                .map(|c| cave_ground::mouths(self.land, net, &c.voxels));
            if !mouths.into_iter().flatten().any(|m| m.entrance == id) {
                return Err(format!("entrance {id} opens no mouth in the ground"));
            }
            r.insert("locked".into(), json!(true));
        } else {
            r.remove("locked");
        }
        self.row(ENTRY, id, Some(r))?;
        Ok(json!({"id":id,"locked":locked}))
    }

    /// Moves a network whole: its air, the objects in it, its entrances and its points. The ground's
    /// brought to its mouths and over its air, and its mouths are unlocked.
    fn shift(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(op, &["net", "by"])?;
        let net = self.network(op)?;
        let by: [i32; 3] = serde_json::from_value(op["by"].clone())
            .ok()
            .filter(|by: &[i32; 3]| by[0] % 8 == 0 && by[1] % 4 == 0 && by[2] % 8 == 0)
            .filter(|by| by.iter().all(|v| v.abs() <= 1_000_000))
            .ok_or("give by, [dx, dy, dz] in feet, a multiple of 8 across and 4 up or down")?;
        let was = match self.land.caves.get(&net) {
            Some(cave) => cave.voxels.clone(),
            None => return Err(format!("{net} has no air to move")),
        };
        if by == [0; 3] {
            return Ok(
                json!({"moved":net,"by":by,"groundMoved":0,"unlocked":[],"warnings":[],"joins":[],"unjoined":[]}),
            );
        }
        // its mouths go with it as they are
        let mut mouths = cave_ground::mouths(self.land, &net, &was);
        for mouth in &mut mouths {
            for [si, sj] in &mut mouth.points {
                *si += i64::from(by[0] / 4);
                *sj += i64::from(by[2] / 4);
            }
            mouth.heights.iter_mut().for_each(|h| *h += f64::from(by[1]));
        }
        let mut voxels = was;
        for (o, d) in voxels.origin.iter_mut().zip(by) {
            *o += d;
        }
        let cols = unpack(&voxels);
        apart(self.land, &net, &cols)?;
        let met = t.read(|ground| {
            let met = cave_ground::meet(ground, &net, &cols, &mouths);
            cave_ground::guard(self.land, ground, &met.heights, Some(&net)).map(|()| met)
        });
        let met = met.map_err(|why| format!("can't bring the ground to {net}: {why}"))?;
        self.voxels(&net, voxels)?;
        let add = |v: &mut Value| -> Result<(), String> {
            let p = coord(v)?;
            *v = json!([0, 1, 2].map(|i| p[i] + f64::from(by[i])));
            Ok(())
        };
        let mut unlocked = vec![];
        for (kind, id, mut r) in self.ends(&net) {
            for key in ["mouth", "at"] {
                if let Some(p) = r.get_mut(key) {
                    add(p)?;
                }
            }
            if let Some(level) = r
                .get("level")
                .and_then(Value::as_f64)
                .filter(|_| kind == crate::cave_pools::POOL)
            {
                r.insert("level".into(), json!(level + f64::from(by[1])));
            }
            if let Some(p) = r.get_mut("carved").and_then(|c| c.get_mut("mouth")) {
                add(p)?;
            }
            if cave_ground::is_locked(&r) {
                r.remove("locked");
                unlocked.push(id.clone());
            }
            self.row(kind, &id, Some(r))?;
        }
        let (joins, unjoined) = self.move_joins(t, &net, by.map(f64::from))?;
        let stroke = &mut *self.stroke;
        t.edit(|ground| {
            let heights = met.heights.iter();
            heights
                .filter(|&&(at, h)| stroke.set(ground, at, h))
                .map(|&(at, _)| at)
                .collect()
        });
        Ok(json!({
            "moved":net,"by":by,"groundMoved":met.heights.len(),"unlocked":unlocked,"warnings":met.warnings,
            "joins":joins,"unjoined":unjoined
        }))
    }

    /// Carves a network's caverns and the passages between them, adding to its air, and making it
    /// where there's none.
    fn rough_out(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        let mut fields = op.as_object().cloned().unwrap_or_default();
        fields.remove("op");
        let asked: Description = serde_json::from_value(Value::Object(fields)).map_err(|e| e.to_string())?;
        let made = plan(self.land, t, &asked)?()?;
        self.lay_rough(t, &asked.net, made)
    }

    /// Carves what's `made` of a description for network `net`.
    pub(crate) fn lay_rough(&mut self, t: &Terrain, net: &str, made: Rough) -> Result<Value, String> {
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
            crate::cave_air::close_pockets(&mut cols, &rock, |x, z| t.height_at(x, z));
            open(&mut cols, passages);
        }
        let filled = slivers(&mut cols, |x, z| t.height_at(x, z));
        let cut_off = strays(&cols, |x, z| t.height_at(x, z));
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
