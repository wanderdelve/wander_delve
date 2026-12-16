//! What's put on a plan's floors: the objects built in, stood on the floor or with their backs to a
//! wall, and light fixtures, hung from walls and ceilings or stood up. Rules as the old browser
//! editor's `decor.js` has them, worked from above.

use crate::plan_shapes::list;
use crate::plan_stories::wall_thickness;
use crate::plan_tools::walls_seen;
use crate::plan_walls::{Point, Wall, number, wall_point};
use serde_json::{Value, json};
use wanderdelve_ground::StructureLooks;

/// The kinds of light, what each is called, and how high one goes over its floor at first, feet. A
/// chandelier hangs a foot under the walls' top.
pub const LIGHTS: [(&str, &str, f64); 5] = [
    ("sconce", "Sconce", 6.),
    ("chandelier", "Chandelier", 0.),
    ("brazier", "Brazier", 0.),
    ("candle", "Candle", 3.),
    ("lamp", "Lamp", 8.),
];
/// How near a wall's face a place has to be for an object to back onto it, feet.
const BACK_FT: f64 = 1.5;
/// And for a sconce to hang there.
const SCONCE_FT: f64 = 3.;

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}
fn at_of(v: &Value) -> Option<Point> {
    Some([v["at"][0].as_f64()?, v["at"][1].as_f64()?])
}
fn half(v: f64) -> f64 {
    (v * 2.).round() / 2.
}
fn placed(at: Point) -> Value {
    json!(at.map(|v| number(v + 0.)))
}

/// An object's turn as it's kept, radians.
pub fn yaw(radians: f64) -> Value {
    number((radians * 1e3).round() / 1e3 + 0.)
}

/// A place on a wall's face, and the way out from it, a unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Face {
    pub at: Point,
    pub out: Point,
}

/// The face of a wall seen from floor `n` nearest `p`, on the side `p` is, within `reach` ft of it.
/// Rails don't count. Along the wall it's where `p` is on the half foot.
pub fn face_near(
    plan: &Value,
    n: usize,
    p: Point,
    reach: f64,
    looks: Option<&'static StructureLooks>,
) -> Option<Face> {
    let near = walls_seen(plan, n).into_iter().filter_map(|w| {
        let w = w.of(plan).filter(|w| w["rail"] != true)?;
        let wall = Wall::read(w).ok()?;
        let thick = wall_thickness(plan, w, looks) / 2.;
        let (gap, _) = wall.near(p);
        let off = (gap - thick).max(0.);
        if off > reach {
            return None;
        }
        let (_, t) = wall.near(p.map(half));
        let at = wall_point(w, t);
        let [a, b] = [t - 0.01, t + 0.01].map(|t| wall_point(w, t.clamp(0., 1.)));
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        let out = [(b[1] - a[1]) / l, (a[0] - b[0]) / l];
        let side = if (p[0] - at[0]) * out[0] + (p[1] - at[1]) * out[1] < 0. {
            -1.
        } else {
            1.
        };
        let out = out.map(|v| v * side);
        let at = [at[0] + out[0] * thick, at[1] + out[1] * thick];
        Some((off, gap, Face { at, out }))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, face)| face)
}

/// Object `o` stood at `p` on floor `n`: on the half foot as it's turned, or, with `against`, its
/// back to a wall near there and facing out from it.
pub fn stood(
    plan: &Value,
    n: usize,
    o: &Value,
    p: Point,
    against: bool,
    looks: Option<&'static StructureLooks>,
) -> Value {
    let mut out = o.clone();
    let scale = o["scale"].as_f64().unwrap_or(1.);
    let f = &o["footprint"];
    let back = f["rect"][1]
        .as_f64()
        .map_or_else(|| num(f, "circle"), |deep| deep / 2.)
        * scale;
    let face = against
        .then(|| face_near(plan, n, p, BACK_FT.max(back), looks))
        .flatten();
    match face {
        Some(Face { at, out: way }) => {
            out["at"] = placed([at[0] + way[0] * back, at[1] + way[1] * back]);
            out["yaw"] = yaw(way[0].atan2(way[1]));
        }
        None => out["at"] = placed(p.map(half)),
    }
    out
}

/// A new light of `kind` at `p` on floor `n`, or None where it can't hang.
pub fn new_light(
    plan: &Value,
    n: usize,
    kind: &str,
    p: Point,
    looks: Option<&'static StructureLooks>,
) -> Option<Value> {
    let (_, _, up) = LIGHTS.into_iter().find(|l| l.0 == kind)?;
    let up = match kind {
        "chandelier" => (num(&plan["floors"][n], "height") - 1.).max(0.),
        _ => up,
    };
    hung(plan, n, &json!({"kind": kind, "up": number(up)}), p, looks)
}

/// Light `l` moved to `p` on floor `n`: a sconce to the nearest wall's face, facing out, the rest to
/// the half foot. None where a sconce has no wall.
pub fn hung(
    plan: &Value,
    n: usize,
    l: &Value,
    p: Point,
    looks: Option<&'static StructureLooks>,
) -> Option<Value> {
    let mut out = l.clone();
    if l["kind"] == "sconce" {
        let face = face_near(plan, n, p, SCONCE_FT, looks)?;
        out["at"] = placed(face.at);
        let yaw = face.out[0].atan2(face.out[1]).to_degrees();
        out["yaw"] = number(yaw.round().rem_euclid(360.));
    } else {
        out["at"] = placed(p.map(half));
    }
    Some(out)
}

/// Light `l` made another kind where it is, at that kind's height. None where it can't hang there.
pub fn relit(
    plan: &Value,
    n: usize,
    l: &Value,
    kind: &str,
    looks: Option<&'static StructureLooks>,
) -> Option<Value> {
    let new = new_light(plan, n, kind, at_of(l)?, looks)?;
    let mut out = l.clone();
    if let Some(fields) = out.as_object_mut() {
        fields.remove("yaw");
        fields.extend(new.as_object()?.clone());
    }
    Some(out)
}

/// An object's outline from above, and the middle of its front.
pub fn outline_of(o: &Value) -> Option<(Vec<Point>, Point)> {
    let at = at_of(o)?;
    let scale = o["scale"].as_f64().unwrap_or(1.);
    let (s, c) = num(o, "yaw").sin_cos();
    let turned = |[x, z]: Point| {
        let [x, z] = [x * scale, z * scale];
        [at[0] + x * c + z * s, at[1] - x * s + z * c]
    };
    let f = &o["footprint"];
    if let (Some(w), Some(d)) = (f["rect"][0].as_f64(), f["rect"][1].as_f64()) {
        let [w, d] = [w / 2., d / 2.];
        let ring = [[-w, -d], [w, -d], [w, d], [-w, d]].map(turned);
        return Some((ring.to_vec(), turned([0., d])));
    }
    let r = f["circle"].as_f64().unwrap_or(0.5);
    let ring = (0..16).map(|k| {
        let (s, c) = (std::f64::consts::TAU * f64::from(k) / 16.).sin_cos();
        turned([r * c, r * s])
    });
    Some((ring.collect(), turned([0., r])))
}

/// The object at `p` on a floor, or within `reach` ft of its middle, the latest where they overlap.
pub fn object_at(f: &Value, p: Point, reach: f64) -> Option<usize> {
    let all = list(f, "objects");
    (0..all.len()).rev().find(|&k| {
        let near = at_of(&all[k]).is_some_and(|at| (at[0] - p[0]).hypot(at[1] - p[1]) <= reach);
        near || outline_of(&all[k])
            .is_some_and(|(ring, _)| wanderdelve_render::structures::walls::in_polygon(&ring, p))
    })
}

/// The light within `reach` ft of `p` on a floor, the nearest.
pub fn light_at(f: &Value, p: Point, reach: f64) -> Option<usize> {
    let gaps = list(f, "lights").iter().enumerate().filter_map(|(k, l)| {
        let at = at_of(l)?;
        Some((k, (at[0] - p[0]).hypot(at[1] - p[1])))
    });
    gaps.filter(|(_, gap)| *gap <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_shapes::reshape;

    /// A floor 20 ft square, its walls a foot thick.
    fn hall() -> Value {
        let mut f = json!({"id": "hall", "y": 0, "height": 12, "areas": [], "walls": []});
        reshape(&mut f, |f| {
            f["pieces"] = json!([{"op": "add", "rect": [0, 0, 20, 20]}])
        })
        .unwrap();
        for w in f["walls"].as_array_mut().unwrap() {
            w["thickness"] = json!(1);
        }
        json!({"version": 1, "ground": "hall", "floors": [f]})
    }

    #[test]
    fn an_object_backs_onto_the_wall_by_it_and_stands_free_elsewhere() {
        let p = hall();
        let bed = json!({"type": "bed", "yaw": 1, "scale": 2, "footprint": {"rect": [2, 3]}});
        let free = stood(&p, 0, &bed, [10.2, 9.9], true, None);
        assert_eq!((&free["at"], &free["yaw"]), (&json!([10, 10]), &json!(1)));
        // Its back's 3 ft behind its middle, at twice its size.
        let north = stood(&p, 0, &bed, [8.1, 1.2], true, None);
        assert_eq!((&north["at"], &north["yaw"]), (&json!([8, 3.5]), &json!(0)));
        let east = stood(&p, 0, &bed, [18.9, 7.], true, None);
        assert_eq!((&east["at"], &east["yaw"]), (&json!([16.5, 7]), &json!(-1.571)));
        let outside = stood(&p, 0, &bed, [8., -1.], true, None);
        assert_eq!(outside["at"], json!([8, -3.5]));
        let loose = stood(&p, 0, &bed, [8.1, 1.2], false, None);
        assert_eq!((&loose["at"], &loose["yaw"]), (&json!([8, 1]), &json!(1)));
    }

    #[test]
    fn sconces_need_a_wall_and_other_lights_hang_or_stand_at_their_heights() {
        let p = hall();
        let light = |kind, at| new_light(&p, 0, kind, at, None);
        assert_eq!(light("sconce", [10., 10.]), None);
        let sconce = light("sconce", [19., 10.1]).unwrap();
        assert_eq!(
            sconce,
            json!({"kind": "sconce", "at": [19.5, 10], "up": 6, "yaw": 270})
        );
        let high = light("chandelier", [10.1, 10.]).unwrap();
        assert_eq!(high, json!({"kind": "chandelier", "at": [10, 10], "up": 11}));
        let mut own = sconce.clone();
        own["light"] = json!({"radius": 9});
        let lamp = relit(&p, 0, &own, "lamp", None).unwrap();
        assert_eq!(
            lamp,
            json!({"kind": "lamp", "at": [19.5, 10], "up": 8, "light": {"radius": 9}})
        );
        assert_eq!(relit(&p, 0, &high, "sconce", None), None);
    }

    #[test]
    fn objects_are_picked_by_their_outline_and_lights_by_their_middle() {
        let f = json!({"objects": [
            {"at": [5, 5], "yaw": std::f64::consts::FRAC_PI_2, "scale": 1, "footprint": {"rect": [2, 8]}},
            {"at": [15, 5], "scale": 2, "footprint": {"circle": 1}}],
            "lights": [{"at": [8, 5]}]});
        assert_eq!(object_at(&f, [8.5, 5.5], 0.1), Some(0), "it runs east");
        assert_eq!(object_at(&f, [5., 8.], 0.1), None);
        assert_eq!(object_at(&f, [16.8, 5.], 0.1), Some(1));
        assert_eq!(light_at(&f, [8.3, 5.], 0.5), Some(0));
        assert_eq!(light_at(&f, [9., 5.], 0.5), None);
        let (_, front) = outline_of(&f["objects"][0]).unwrap();
        assert!((front[0] - 9.).abs() < 1e-9 && (front[1] - 5.).abs() < 1e-9);
    }
}
