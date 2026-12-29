//! Marks put on a plan's walls, worked from above: frescoes, blood, cracks and so on, each on one
//! side of its wall, so many feet along it and up from its floor. Kinds and places as the old
//! browser editor's `decor.js` has them.

use crate::json::list;
use crate::plan_stories::wall_thickness;
use crate::plan_tools::WallAt;
use crate::plan_walls::{Point, along, number, wall_length, wall_point};
use serde_json::{Value, json};
use wanderdelve_ground::StructureLooks;

/// Where up its wall a kind of mark goes at first.
#[derive(Clone, Copy)]
enum Sits {
    Foot,
    Eye,
    Top,
}

/// A kind of mark: its id, what it's called, how big one is at first, across and up, feet, and
/// where it goes.
pub struct MarkKind {
    pub id: &'static str,
    pub name: &'static str,
    size: [f64; 2],
    sits: Sits,
}

const fn kind(id: &'static str, name: &'static str, size: [f64; 2], sits: Sits) -> MarkKind {
    MarkKind { id, name, size, sits }
}

pub const MARKS: [MarkKind; 11] = [
    kind("fresco", "Fresco", [6., 4.], Sits::Eye),
    kind("blood", "Blood", [3., 3.], Sits::Eye),
    kind("scrawl", "Scrawl", [4., 2.], Sits::Eye),
    kind("cracks", "Cracks", [3., 3.], Sits::Eye),
    kind("soot", "Soot", [4., 6.], Sits::Foot),
    kind("damp", "Damp", [6., 2.5], Sits::Foot),
    kind("moss", "Moss", [4., 2.], Sits::Foot),
    kind("cobwebs", "Cobwebs", [2.5, 2.5], Sits::Top),
    kind("seams", "Lava seams", [4., 3.], Sits::Eye),
    kind("runes", "Runes", [3., 1.], Sits::Eye),
    kind("fungus", "Glowing fungus", [3., 2.5], Sits::Foot),
];
/// How high the middle of a mark at eye height is, feet.
const EYE_FT: f64 = 5.;
/// The smallest a mark can be, feet.
const LEAST_FT: f64 = 0.5;
/// How near a wall's face a place has to be to be on it, feet.
const REACH_FT: f64 = 3.;
/// How far off its wall's face a mark's drawn on the floor plan, feet.
const OFF_FT: f64 = 0.4;

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}
fn half(v: f64) -> f64 {
    (v * 2.).round() / 2.
}

/// A place on a wall's side: how far along it, feet, and whether it's the left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub at: WallAt,
    pub left: bool,
    pub along: f64,
}

fn side(left: bool) -> &'static str {
    if left { "left" } else { "right" }
}

/// The way out from a wall's left side, so many feet along it, a unit.
fn left_of(w: &Value, along: f64) -> Point {
    let length = wall_length(w).max(1e-9);
    let [a, b] = [-0.01, 0.01].map(|d| wall_point(w, (along / length + d).clamp(0., 1.)));
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
    [(b[1] - a[1]) / l, (a[0] - b[0]) / l]
}

/// The side of one of floor `n`'s own walls that's nearest `p`, if one's near. Rails have none.
pub fn spot_near(plan: &Value, n: usize, p: Point, looks: Option<&'static StructureLooks>) -> Option<Spot> {
    let walls = list(plan["floors"].get(n)?, "walls");
    let near = walls.iter().enumerate().filter(|(_, w)| w["rail"] != true);
    let near = near.filter_map(|(wall, w)| {
        let s = along(w, p);
        let on = wall_point(w, s / wall_length(w).max(1e-9));
        let off = [p[0] - on[0], p[1] - on[1]];
        let gap = (off[0].hypot(off[1]) - wall_thickness(plan, w, looks) / 2.).max(0.);
        let out = left_of(w, s);
        let spot = Spot {
            at: WallAt { floor: n, wall },
            left: off[0] * out[0] + off[1] * out[1] >= 0.,
            along: s,
        };
        (gap <= REACH_FT).then_some((gap, spot))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, spot)| spot)
}

/// How high a wall stands over its floor, feet.
fn height_of(plan: &Value, at: WallAt) -> f64 {
    let f = &plan["floors"][at.floor];
    let own = at.of(plan).and_then(|w| w["height"].as_f64());
    own.unwrap_or_else(|| num(f, "height"))
}

/// Mark `m` made to fit its wall: no bigger than it, and all on it.
pub fn fitted(plan: &Value, at: WallAt, m: &Value) -> Value {
    let length = at.of(plan).map_or(0., wall_length);
    let mut out = m.clone();
    for (size, place, most) in [("width", "along", length), ("height", "up", height_of(plan, at))] {
        // To the hundredth, as it's kept, and never past the end.
        let down = |v: f64| (v * 100. + 1e-6).floor() / 100.;
        let wide = down(num(m, size).max(LEAST_FT).min(most));
        out[size] = number(wide);
        out[place] = number(down((most - wide).min(num(m, place)).max(0.)));
    }
    out
}

/// A new mark of `kind`, its middle at `spot`, on the half foot.
pub fn new_mark(plan: &Value, spot: Spot, kind: &str) -> Option<Value> {
    let k = MARKS.iter().find(|m| m.id == kind)?;
    let [width, height] = k.size;
    let up = match k.sits {
        Sits::Foot => 0.,
        Sits::Eye => EYE_FT - height / 2.,
        Sits::Top => height_of(plan, spot.at) - height,
    };
    let m = json!({"kind": kind, "side": side(spot.left), "along": half(spot.along - width / 2.),
        "up": up, "width": width, "height": height});
    Some(fitted(plan, spot.at, &m))
}

/// Mark `m` dragged from `from` to `to`: as far along its wall as it was held by, on the half foot,
/// or on another wall's side.
pub fn dragged(plan: &Value, m: &Value, from: Spot, to: Spot) -> Value {
    let mut out = m.clone();
    let held = if from.at == to.at && from.left == to.left {
        from.along - num(m, "along")
    } else {
        num(m, "width") / 2.
    };
    out["along"] = number(half(to.along - held));
    out["side"] = json!(side(to.left));
    fitted(plan, to.at, &out)
}

/// Puts mark `m` on a wall, over those there. Gives its place among them.
pub fn put(plan: &mut Value, at: WallAt, m: Value) -> Result<usize, String> {
    let w = at.of_mut(plan).ok_or("no wall there")?;
    if !w["marks"].is_array() {
        w["marks"] = json!([]);
    }
    let all = w["marks"].as_array_mut().ok_or("no marks")?;
    all.push(m);
    Ok(all.len() - 1)
}

/// Where a mark's drawn on the floor plan: a line just off its wall's side.
pub fn line_of(
    plan: &Value,
    at: WallAt,
    m: &Value,
    looks: Option<&'static StructureLooks>,
) -> Option<Vec<Point>> {
    let w = at.of(plan)?;
    let length = wall_length(w).max(1e-9);
    let off = (wall_thickness(plan, w, looks) / 2. + OFF_FT) * if m["side"] == "left" { 1. } else { -1. };
    let (from, wide) = (num(m, "along"), num(m, "width"));
    let runs = if num(w, "arc") == 0. { 1 } else { 8 };
    let line = (0..=runs).map(|k| {
        let s = from + wide * f64::from(k) / f64::from(runs);
        let (p, out) = (wall_point(w, s / length), left_of(w, s));
        [p[0] + out[0] * off, p[1] + out[1] * off]
    });
    Some(line.collect())
}

/// The marks on floor `n`'s own walls within `reach` ft of `p` as they're drawn, the latest first.
pub fn marks_at(
    plan: &Value,
    n: usize,
    p: Point,
    reach: f64,
    looks: Option<&'static StructureLooks>,
) -> Vec<(WallAt, usize)> {
    let mut out = vec![];
    for (at, k, m) in marks_on(plan, n) {
        let line = line_of(plan, at, m, looks).unwrap_or_default();
        let near = line
            .windows(2)
            .any(|e| crate::outlines::nearest_on(p, e[0], e[1]).1 <= reach);
        if near {
            out.push((at, k));
        }
    }
    out.reverse();
    out
}

/// Every mark on floor `n`'s own walls, with its wall and its place there.
pub fn marks_on(plan: &Value, n: usize) -> impl Iterator<Item = (WallAt, usize, &Value)> {
    let walls = list(&plan["floors"][n], "walls").iter().enumerate();
    walls.flat_map(move |(wall, w)| {
        let all = list(w, "marks").iter().enumerate();
        all.map(move |(k, m)| (WallAt { floor: n, wall }, k, m))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hall 20 ft by 10, its walls a foot thick and 12 high, the last a rail.
    fn hall() -> Value {
        let c = [[0, 0], [20, 0], [20, 10], [0, 10]];
        let mut walls: Vec<Value> = (0..4)
            .map(|n| json!({"from": c[n], "to": c[(n + 1) % 4], "thickness": 1}))
            .collect();
        walls[3]["rail"] = json!(true);
        json!({"floors": [{"id": "hall", "y": 0, "height": 12, "walls": walls}]})
    }

    fn spot(p: &Value, at: Point) -> Spot {
        spot_near(p, 0, at, None).expect("a wall's near")
    }

    #[test]
    fn a_mark_goes_on_the_side_its_put_by_at_its_kinds_height() {
        let p = hall();
        let inside = spot(&p, [10.2, 1.]);
        assert_eq!((inside.at.wall, inside.left), (0, false));
        assert!(spot(&p, [10.2, -1.]).left);
        assert_eq!(spot_near(&p, 0, [10., 5.], None), None, "it's far from them all");
        assert_eq!(spot_near(&p, 0, [0.2, 5.], None), None, "a rail has no sides");
        let mark = |kind| new_mark(&p, inside, kind).unwrap();
        assert_eq!(
            mark("fresco"),
            json!({"kind": "fresco", "side": "right", "along": 7, "up": 3, "width": 6, "height": 4})
        );
        assert_eq!(mark("soot")["up"], 0);
        assert_eq!(mark("cobwebs")["up"], 9.5);
        assert_eq!(new_mark(&p, inside, "graffito"), None);
    }

    #[test]
    fn a_mark_is_kept_on_its_wall() {
        let mut p = hall();
        let end = spot(&p, [19., 1.]);
        assert_eq!(new_mark(&p, end, "damp").unwrap()["along"], 14);
        p["floors"][0]["walls"][0]["height"] = json!(3);
        let low = new_mark(&p, end, "fresco").unwrap();
        assert_eq!((&low["up"], &low["height"]), (&json!(0), &json!(3)));
        let thin = fitted(
            &p,
            end.at,
            &json!({"along": -4, "up": 2, "width": 0, "height": 50}),
        );
        assert_eq!(thin, json!({"along": 0, "up": 0, "width": 0.5, "height": 3}));
    }

    #[test]
    fn a_mark_drags_along_its_wall_and_onto_another() {
        let p = hall();
        let m = new_mark(&p, spot(&p, [10., 1.]), "blood").unwrap();
        let by = |to: Point| dragged(&p, &m, spot(&p, [9., 1.]), spot(&p, to));
        assert_eq!(
            (&by([12., 1.])["along"], &by([12., 1.])["side"]),
            (&json!(11.5), &json!("right"))
        );
        assert_eq!(by([12., -1.])["side"], "left");
        assert_eq!(by([19., 6.])["along"], 4.5, "its middle's where it's put");
    }

    #[test]
    fn marks_are_found_where_theyre_drawn() {
        let mut p = hall();
        let at = spot(&p, [10., 1.]);
        for kind in ["damp", "fresco"] {
            let m = new_mark(&p, at, kind).unwrap();
            put(&mut p, at.at, m).unwrap();
        }
        assert_eq!(marks_at(&p, 0, [10., 1.], 0.3, None), [(at.at, 1), (at.at, 0)]);
        assert_eq!(
            marks_at(&p, 0, [10., -1.], 0.3, None),
            [],
            "they're on the other side"
        );
        let line = line_of(&p, at.at, &p["floors"][0]["walls"][0]["marks"][1], None).unwrap();
        assert_eq!(line, [[7., 0.9], [13., 0.9]]);
    }
}
