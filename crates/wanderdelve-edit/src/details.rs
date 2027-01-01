//! What's on a Land within a radius of a point, as JSON, for debugging and placing: read as the
//! game reads it (`wanderdelve_world::World` and its ground), each thing with its kind, id, where
//! it is and how far it is from the point, nearest first.

use serde_json::{Value, json};
use wanderdelve_ground::{Ground, PLATE_FT, TILE_FT};
use wanderdelve_world::World;

/// The farthest a radius reaches: a mile.
pub const MOST_FT: f64 = 5280.0;

/// Where to look: a point, x and z in feet, and a radius in feet.
#[derive(Clone, Copy, Debug)]
pub struct Circle {
    pub at: [f64; 2],
    pub radius: f64,
}

impl Circle {
    /// Why it can't be looked in, if it can't.
    pub fn check(&self) -> Result<(), String> {
        if self.radius.is_nan() || self.radius <= 0.0 || self.radius > MOST_FT {
            return Err(format!("give a radius over 0 and at most {MOST_FT} ft, a mile"));
        }
        Ok(())
    }

    /// How far (x, z) is from its middle.
    fn from(&self, x: f64, z: f64) -> f64 {
        (x - self.at[0]).hypot(z - self.at[1])
    }

    /// Whether (x, z) is within it.
    fn holds(&self, x: f64, z: f64) -> bool {
        self.from(x, z) <= self.radius
    }

    /// The cells of size `size` ft it reaches, as (i, j).
    pub fn cells(&self, size: f64) -> impl Iterator<Item = (i64, i64)> {
        let span =
            |v: f64| ((v - self.radius) / size).floor() as i64..=((v + self.radius) / size).floor() as i64;
        let (xs, zs) = (span(self.at[0]), span(self.at[1]));
        zs.flat_map(move |j| xs.clone().map(move |i| (i, j)))
    }
}

/// Everything on Land `land` of `world` within `circle`.
pub fn details(world: &World, land: &str, circle: Circle) -> Result<Value, String> {
    circle.check()?;
    let ground = Ground::of(world.source.clone(), land);
    let height = |x: f64, z: f64| ground.height_at(x, z).ok().flatten();
    let [x, z] = circle.at;
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let spot = |x: f64, y: Option<f64>, z: f64| json!([round(x), y.map(round), round(z)]);
    let far = |x: f64, z: f64| round(circle.from(x, z));
    let nearest = |mut list: Vec<Value>| {
        list.sort_by(|a, b| {
            a["distance"]
                .as_f64()
                .unwrap_or(0.0)
                .total_cmp(&b["distance"].as_f64().unwrap_or(0.0))
        });
        Value::Array(list)
    };

    let mut things = Vec::new();
    for (tx, tz) in circle.cells(TILE_FT) {
        for t in ground.things_in_tile(tx, tz).map_err(|e| e.to_string())? {
            if !circle.holds(t.x, t.z) {
                continue;
            }
            // Each is seated on the ground under it, or at its own height.
            let y = if t.seated {
                Some(t.bottom)
            } else {
                height(t.x, t.z)
            };
            things.push(json!({
                "kind": t.kind,
                "at": spot(t.x, y, t.z),
                "yaw": round(t.yaw),
                "scale": round(t.scale),
                "height": round(t.height),
                "distance": far(t.x, t.z),
            }));
        }
    }

    let (mut structures, mut slabs) = (Vec::new(), Vec::new());
    for (px, pz) in circle.cells(PLATE_FT) {
        for (p, _) in ground.plate_structures(px, pz).map_err(|e| e.to_string())? {
            if circle.holds(p.at[0], p.at[2]) {
                structures.push(json!({
                    "id": p.id,
                    "structure": p.structure,
                    "at": spot(p.at[0], Some(p.at[1]), p.at[2]),
                    "turn": round(p.turn),
                    "distance": far(p.at[0], p.at[2]),
                }));
            }
        }
        for s in ground.plate_slabs(px, pz).map_err(|e| e.to_string())? {
            let (sx, sz) = (s.at[0], s.at[2]);
            let reach = s
                .outline
                .iter()
                .map(|p| far(sx + p[0], sz + p[1]))
                .fold(f64::INFINITY, f64::min);
            if circle.holds(sx, sz) || reach <= circle.radius {
                slabs.push(json!({
                    "at": spot(sx, Some(s.at[1]), sz),
                    "thickness": round(s.thickness),
                    "distance": far(sx, sz),
                }));
            }
        }
    }

    let creatures: Vec<Value> = world
        .placed
        .iter()
        .filter(|p| p.continent == land && circle.holds(p.at.0[0], p.at.0[2]))
        .map(|p| {
            let [px, py, pz] = p.at.0;
            json!({
                "id": p.id,
                "creature": Some(&p.creature).filter(|c| !c.is_empty()),
                "npc": Some(&p.npc).filter(|n| !n.is_empty()),
                "name": Some(&p.name).filter(|n| !n.is_empty()),
                "at": spot(px, if py.is_nan() { height(px, pz) } else { Some(py) }, pz),
                "yaw": round(p.yaw),
                "distance": far(px, pz),
            })
        })
        .collect();

    let gathering: Vec<Value> = world
        .gathering
        .get(land)
        .map(|g| g.points.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|g| circle.holds(g.at[0], g.at[1]))
        .map(|g| {
            json!({
                "id": g.id,
                "profession": g.profession,
                "nodes": g.nodes,
                "at": spot(g.at[0], g.y.or_else(|| height(g.at[0], g.at[1])), g.at[1]),
                "distance": far(g.at[0], g.at[1]),
            })
        })
        .collect();

    let mut places = Vec::new();
    for g in world.graveyards.iter().filter(|g| g.continent == land) {
        places.push(("graveyard", g.id.clone(), g.name.clone(), g.at));
    }
    for d in world.dummies.iter().filter(|d| d.continent == land) {
        places.push(("training dummy", d.id.clone(), String::new(), d.at));
    }
    for o in &world.origins {
        for s in o.starts.iter().filter(|s| s.continent == land) {
            places.push(("origin's arrival", o.origin.clone(), String::new(), s.at));
        }
    }
    let places: Vec<Value> = places
        .into_iter()
        .filter(|(_, _, _, at)| circle.holds(at[0], at[1]))
        .map(|(kind, id, name, at)| {
            json!({
                "kind": kind,
                "id": id,
                "name": Some(name).filter(|n| !n.is_empty()),
                "at": spot(at[0], height(at[0], at[1]), at[1]),
                "distance": far(at[0], at[1]),
            })
        })
        .collect();

    let entrances: Vec<Value> = ground
        .cave_entrances()
        .map_err(|e| e.to_string())?
        .iter()
        .filter(|e| circle.holds(e.mouth[0], e.mouth[2]))
        .map(|e| {
            json!({
                "id": e.id,
                "net": e.net,
                "at": spot(e.mouth[0], Some(e.mouth[1]), e.mouth[2]),
                "yaw": round(e.yaw),
                "width": round(e.width),
                "distance": far(e.mouth[0], e.mouth[2]),
            })
        })
        .collect();

    let areas = world.areas.get(land).map(Vec::as_slice).unwrap_or_default();
    let records = other_records(world, land, &circle, areas);

    let within = |points: &[[f64; 2]]| inside(points, x, z);
    let zones: Vec<Value> = world
        .zones
        .get(land)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|z| within(&z.points))
        .map(|z| json!({"id": z.id, "name": z.name, "levels": z.levels}))
        .collect();
    let locations: Vec<Value> = world
        .locations
        .get(land)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|l| within(&l.points) || within(&l.region))
        .map(|l| json!({"id": l.id, "name": l.name}))
        .collect();

    let heights: Vec<f64> = (0..=16)
        .flat_map(|j| (0..=16).map(move |i| (i, j)))
        .map(|(i, j)| {
            let step = circle.radius / 8.0;
            (
                x - circle.radius + f64::from(i) * step,
                z - circle.radius + f64::from(j) * step,
            )
        })
        .filter(|&(hx, hz)| circle.holds(hx, hz))
        .filter_map(|(hx, hz)| height(hx, hz))
        .collect();

    Ok(json!({
        "land": land,
        "at": [x, z],
        "radius": circle.radius,
        "ground": {
            "height": height(x, z).map(round),
            "water": ground.water_at(x, z).ok().flatten().map(|(level, _)| round(level)),
            "lowest": heights.iter().copied().reduce(f64::min).map(round),
            "highest": heights.iter().copied().reduce(f64::max).map(round),
            "cave_floors": cave_floors(&ground, x, z),
        },
        "in": {"zones": zones, "locations": locations},
        "things": nearest(things),
        "structures": nearest(structures),
        "slabs": nearest(slabs),
        "creatures": nearest(creatures),
        "gathering": nearest(gathering),
        "places": nearest(places),
        "cave_entrances": nearest(entrances),
        "records": nearest(records),
    }))
}

/// The caves' floors under (x, z), lowest first: each one's height, how steep its face is in
/// degrees, and whether a character walks it. Empty where there's no cave. Two networks' floors
/// meeting where they join come once.
fn cave_floors(ground: &Ground, x: f64, z: f64) -> Vec<Value> {
    let Ok(s) = ground.at(x, z) else {
        return Vec::new();
    };
    let mut floors: Vec<(f64, f64)> = Vec::new();
    for (&h, &slope) in s.floors.iter().zip(&s.floor_slopes) {
        if floors.last().is_none_or(|&(last, _)| h - last > 0.5) {
            floors.push((h, slope));
        }
    }
    floors
        .iter()
        .map(|(h, slope)| {
            json!({
                "height": (h * 100.0).round() / 100.0,
                "steep": slope.atan().to_degrees().round(),
                "walkable": *slope <= wanderdelve_ground::max_climb() + 1e-9,
            })
        })
        .collect()
}

/// The Land's other records that are somewhere: those with `at` ([x, z] or [x, y, z]) within the
/// circle, such as hubs and camps, and those with an `area` it reaches, such as spawn areas.
/// Kinds listed on their own above are left out.
fn other_records(
    world: &World,
    land: &str,
    circle: &Circle,
    areas: &[wanderdelve_world::areas::Area],
) -> Vec<Value> {
    const LISTED: [&str; 4] = ["placed-structures", "slabs", "cave-entrances", "gathering-points"];
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let mut out = Vec::new();
    let kinds: Vec<String> = world
        .source
        .land(land)
        .map(|l| l.records.kinds().map(String::from).collect())
        .unwrap_or_default();
    for kind in kinds {
        if LISTED.contains(&kind.as_str()) {
            continue;
        }
        for (id, record) in world.source.land_records(land, &kind) {
            let name = record.get("name").and_then(Value::as_str);
            let at = record.get("at").and_then(Value::as_array).and_then(|a| {
                let n: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
                match n[..] {
                    [x, z] => Some((x, None, z)),
                    [x, y, z] => Some((x, Some(y), z)),
                    _ => None,
                }
            });
            if let Some((x, y, z)) = at {
                if circle.holds(x, z) {
                    out.push(json!({
                        "kind": kind, "id": id, "name": name,
                        "at": [round(x), y.map(round), round(z)],
                        "distance": round(circle.from(x, z)),
                    }));
                }
                continue;
            }
            let area = record
                .get("area")
                .and_then(Value::as_str)
                .and_then(|a| areas.iter().find(|area| area.id == a));
            if let Some(area) = area {
                let distance = distance_to(&area.points, circle.at);
                if distance <= circle.radius {
                    out.push(json!({
                        "kind": kind, "id": id, "name": name, "area": area.id,
                        "distance": round(distance),
                    }));
                }
            }
        }
    }
    out
}

/// Whether (x, z) is inside the polygon `points`.
pub(crate) fn inside(points: &[[f64; 2]], x: f64, z: f64) -> bool {
    let mut odd = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a[1] > z) != (b[1] > z) && x < a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

/// How far `p` is from the polygon `points`: 0 inside it.
pub(crate) fn distance_to(points: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if inside(points, p[0], p[1]) {
        return 0.0;
    }
    crate::outlines::to_edge(points, p)
}
