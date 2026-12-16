//! Cave operations for delvedit run. The Land stores the carved air, not a graph.
//! Named endpoints are editor records. Passage width is 16–64 ft and height 16–48 ft.
use crate::{Editing, terrain::Terrain};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wanderdelve_source::{
    caves::{Cave, MOST_COLUMNS, Span, Voxels},
    land::Land,
    records::is_word,
};
type Point = [f64; 3];
const NET: &str = "cave-networks";
const ENTRY: &str = "cave-entrances";
const POINT: &str = "cave-points";
const LENGTHS: [u32; 4] = [16, 32, 48, 64];

#[derive(Serialize, Deserialize, Clone)]
struct Entrance {
    mouth: Point,
    yaw: f64,
    width: f64,
    length: u32,
    style: String,
    slope: String,
}
fn round(p: Point) -> Point {
    p.map(|v| (v * 4. + 0.5).floor() / 4.)
}
fn advance([x, y, z]: Point, yaw: f64, down: bool, d: f64) -> Point {
    let (s, c) = yaw.to_radians().sin_cos();
    round([x + s * d, if down { y - d * 0.2 } else { y }, z + c * d])
}
impl Entrance {
    fn end(&self) -> Point {
        advance(self.mouth, self.yaw, self.slope == "down", self.length as f64)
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

// Sparse columns in absolute feet, so a passage can grow the box in any direction
// without moving a network's origin or the objects relative to it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Air {
    lo: i32,
    hi: i32,
    open: bool,
}
type Cuts = BTreeMap<(i32, i32), Vec<Air>>;
fn insert(column: &mut Vec<Air>, mut air: Air) {
    column.retain(|s| {
        if s.hi < air.lo || s.lo > air.hi {
            return true;
        }
        air.lo = air.lo.min(s.lo);
        air.hi = air.hi.max(s.hi);
        air.open |= s.open;
        false
    });
    column.push(air);
    column.sort_by_key(|s| s.lo);
}
fn unpack(v: &Voxels) -> Cuts {
    let mut cols = Cuts::new();
    let (w, _) = v.size();
    let [x, y, z] = [0, 1, 2].map(|i| v.origin[i] + v.low[i]);
    for (i, col) in v.columns.iter().enumerate().filter(|(_, c)| !c.is_empty()) {
        cols.insert(
            (x + (i % w) as i32 * 4, z + (i / w) as i32 * 4),
            col.iter()
                .map(|s| {
                    let lo = y + 4 * i32::from(s.floor);
                    Air {
                        lo,
                        hi: lo + 4 * i32::from(s.height),
                        open: s.open,
                    }
                })
                .collect(),
        );
    }
    cols
}
fn pack(cols: Cuts, origin: [i32; 3]) -> Result<Voxels, String> {
    if cols.is_empty() {
        return Ok(Voxels::empty(origin, [0; 3], [4; 3]));
    }
    let mut low = [i32::MAX; 3];
    let mut high = [i32::MIN; 3];
    for (&(x, z), col) in &cols {
        for s in col {
            for (i, (a, b)) in [(x, x + 4), (s.lo, s.hi), (z, z + 4)].into_iter().enumerate() {
                low[i] = low[i].min(a - origin[i]);
                high[i] = high[i].max(b - origin[i]);
            }
        }
    }
    if i64::from(high[0] - low[0]) * i64::from(high[2] - low[2]) > MOST_COLUMNS as i64 * 16
        || high[1] - low[1] > i32::from(u16::MAX) * 4
    {
        return Err("the cave box is too large".into());
    }
    let mut v = Voxels::empty(origin, low, high);
    let (w, _) = v.size();
    for ((x, z), col) in cols {
        let index = ((z - origin[2] - low[2]) / 4) as usize * w + ((x - origin[0] - low[0]) / 4) as usize;
        v.columns[index] = col
            .iter()
            .map(|s| Span {
                floor: ((s.lo - origin[1] - low[1]) / 4) as u16,
                height: ((s.hi - s.lo) / 4) as u16,
                open: s.open,
            })
            .collect();
    }
    v.check()?;
    Ok(v)
}

fn snap(v: f64) -> i32 {
    ((v / 4. + 0.5).floor() as i32) * 4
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
    Ok(cuts)
}

fn save_air(land: &mut Land, net: &str, cuts: Cuts, fill: bool) -> Result<(), String> {
    let old = land.caves.get(net);
    let mut cols = old.map(|c| unpack(&c.voxels)).unwrap_or_default();
    if !fill {
        for other in land.caves.nets().filter(|&n| n != net) {
            let other_air = unpack(&land.caves.get(other).unwrap().voxels);
            for (&(x, z), col) in &cuts {
                for dx in -3..=3 {
                    for dz in -3..=3 {
                        if let Some(near) = other_air.get(&(x + dx * 4, z + dz * 4))
                            && near
                                .iter()
                                .any(|a| col.iter().any(|b| a.lo < b.hi + 12 && b.lo < a.hi + 12))
                        {
                            return Err(format!("too close to cave {other}"));
                        }
                    }
                }
            }
        }
    }
    for (key, spans) in cuts {
        let col = cols.entry(key).or_default();
        for cut in spans {
            if fill {
                let before = std::mem::take(col);
                for s in before {
                    if s.hi <= cut.lo || s.lo >= cut.hi {
                        col.push(s);
                        continue;
                    }
                    if s.lo < cut.lo {
                        col.push(Air {
                            hi: cut.lo,
                            open: false,
                            ..s
                        });
                    }
                    if cut.hi < s.hi {
                        col.push(Air { lo: cut.hi, ..s });
                    }
                }
            } else {
                insert(col, cut);
            }
        }
    }
    cols.retain(|_, c| !c.is_empty());
    let origin = old.map_or([0; 3], |c| c.voxels.origin);
    let voxels = pack(cols, origin)?;
    let mut record = land.records.get(NET, net).cloned().unwrap_or_default();
    record.insert("slug".into(), json!(net));
    let bounds: Vec<_> = voxels
        .low
        .iter()
        .chain(&voxels.high)
        .enumerate()
        .map(|(i, v)| v + origin[i % 3])
        .collect();
    record.insert("box".into(), json!(bounds));
    land.records.insert(NET, net, record).map_err(|e| e.to_string())?;
    if let Some(c) = land.caves.get_mut(net) {
        c.voxels = voxels;
    } else {
        land.caves
            .insert(
                net,
                Cave {
                    voxels,
                    objects: vec![],
                },
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn coord(v: &Value) -> Result<Point, String> {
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
fn number(op: &Value, key: &str, default: f64) -> Result<f64, String> {
    op.get(key).map_or(Ok(default), |v| {
        v.as_f64().ok_or_else(|| format!("give a number for {key}"))
    })
}
fn named(op: &Value, key: &str, default: &str) -> Result<String, String> {
    let v = op
        .get(key)
        .map_or(Some(default), Value::as_str)
        .ok_or_else(|| format!("give text for {key}"))?;
    Ok(v.to_owned())
}
impl Editing {
    /// Only used on the disposable working Land of a CLI run.
    pub(crate) fn cave_op(&mut self, op: &Value) -> Result<Value, String> {
        let land = self.package.lands.get_mut(&self.land).expect("open Land");
        let t = &self.terrain;
        let action = op["op"].as_str().ok_or("give a cave op")?;
        if action == "caveRemove" {
            let id = op["id"].as_str().ok_or("give an entrance id")?;
            let (net, end) = endpoint(land, id)?;
            let r = land.records.get(ENTRY, id).ok_or("expected an entrance")?;
            let e: Entrance = serde_json::from_value(r.get("carved").cloned().unwrap_or_else(|| json!(r)))
                .map_err(|e| e.to_string())?;
            let keep = land.records.get(NET, &net).and_then(|r| r.get("roughed")) == Some(&Value::Bool(true));
            if !keep {
                let mut cuts = tube(t, e.mouth, e.end(), e.width, e.width, Some(&e))?;
                // Where entrances overlap, the other entrance still needs its air.
                for (key, other) in land.records.of(ENTRY) {
                    if key == id || other.get("net") != Some(&json!(net)) {
                        continue;
                    }
                    let other: Entrance = serde_json::from_value(json!(other)).map_err(|e| e.to_string())?;
                    for key in tube(
                        t,
                        other.mouth,
                        other.end(),
                        other.width,
                        other.width,
                        Some(&other),
                    )?
                    .keys()
                    {
                        cuts.remove(key);
                    }
                }
                save_air(land, &net, cuts, true)?;
            }
            land.records.remove(ENTRY, id);
            return Ok(
                json!({"removed":id,"net":net,"innerEnd":end,"tubeRetained":keep,"warning":"Any passages past the inner end and their named points remain. Check for a dead end."}),
            );
        }
        if action == "caveEntrance" {
            let net = op["net"].as_str().ok_or("give a network")?;
            if !net
                .split('-')
                .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
            {
                return Err("invalid network slug".into());
            }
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
            let id = named(op, "id", &fresh(land, "e"))?;
            if !id
                .strip_prefix('e')
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
                || land.records.get(ENTRY, &id).is_some()
                || land.records.get(POINT, &id).is_some()
            {
                return Err("give an unused entrance id like e1".into());
            }
            let cuts = tube(t, e.mouth, e.end(), e.width, e.width, Some(&e))?;
            save_air(land, net, cuts, false)?;
            let mut r = json!(e);
            r["net"] = json!(net);
            r["id"] = json!(id);
            r["carved"] = r.clone();
            land.records
                .insert(ENTRY, &id, r.as_object().unwrap().clone())
                .map_err(|e| e.to_string())?;
            return Ok(json!({"added":id,"net":net,"end":e.end()}));
        }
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
        let cuts = tube(t, from, to, width, height, None)?;
        let id = if let Some(id) = op["to"].as_str() {
            id.to_string()
        } else {
            let id = named(op, "id", &fresh(land, "p"))?;
            if !is_word(&id)
                || land.records.get(POINT, &id).is_some()
                || land.records.get(ENTRY, &id).is_some()
            {
                return Err("give an unused point id".into());
            }
            let r = json!({"id":id,"net":net,"at":to,"width":width,"height":height});
            land.records
                .insert(POINT, &id, r.as_object().unwrap().clone())
                .map_err(|e| e.to_string())?;
            id
        };
        save_air(land, &net, cuts, false)?;
        Ok(json!({"net":net,"from":from,"to":id,"end":to,"joined":op["to"].is_string()}))
    }
}
