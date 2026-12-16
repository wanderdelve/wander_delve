//! A floor's walls written out from the lines its author draws, a port of the old browser editor's
//! `shaping.js`. Lines land on the 1 ft grid and split where another meets or crosses them, so the
//! rooms they close are found. What the walls written before had, their openings, marks and paint,
//! goes to whichever wall now runs where each was.

use crate::catalog_definitions::Fields;
use serde_json::{Value, json};
use wanderdelve_ground::PlanEdge;

const EPS: f64 = 1e-6;
/// How near a wall has to run to where something was to take it, feet.
const CARRY_FT: f64 = 0.75;
/// A wall any shorter is dropped, feet.
const SHORTEST_FT: f64 = 0.5;
/// How near a wall a point has to be to split it, feet.
const SPLIT_FT: f64 = 0.5;
/// How high a low wall stands, feet.
pub(crate) const LOW_WALL_FT: f64 = 3.5;

pub type Point = [f64; 2];

#[derive(Clone, Debug)]
pub(crate) struct Wall {
    pub from: Point,
    pub to: Point,
    pub arc: f64,
    pub fields: Fields,
}

impl Wall {
    pub fn read(v: &Value) -> Result<Wall, String> {
        let fields = v.as_object().ok_or("a wall line needs endpoints")?;
        let end = |k: &str| -> Result<Point, String> {
            serde_json::from_value(v[k].clone()).map_err(|_| "a wall line needs endpoints".to_string())
        };
        Ok(Wall {
            from: end("from")?,
            to: end("to")?,
            arc: v["arc"].as_f64().unwrap_or(0.0),
            fields: fields.clone(),
        })
    }

    /// One with nothing to it but where it runs.
    pub fn along(from: Point, to: Point, arc: f64) -> Wall {
        Wall {
            from,
            to,
            arc,
            fields: Fields::new(),
        }
    }

    /// It as a plan has it.
    pub fn value(&self) -> Value {
        let mut out = self.fields.clone();
        out.insert("from".into(), json!(self.from.map(number)));
        out.insert("to".into(), json!(self.to.map(number)));
        out.remove("arc");
        if self.arc != 0.0 {
            out.insert("arc".into(), number(self.arc));
        }
        Value::Object(out)
    }

    pub fn edge(&self) -> PlanEdge {
        PlanEdge::new(self.from, self.to, self.arc)
    }

    /// How far `p` is from it, and the share of the way along it the nearest point is.
    pub fn near(&self, p: Point) -> (f64, f64) {
        let gap = |q: Point| (q[0] - p[0]).hypot(q[1] - p[1]);
        let e = self.edge();
        if self.arc == 0.0 {
            let (dx, dz) = (self.to[0] - self.from[0], self.to[1] - self.from[1]);
            let l2 = (dx * dx + dz * dz).max(EPS);
            let t = (((p[0] - self.from[0]) * dx + (p[1] - self.from[1]) * dz) / l2).clamp(0.0, 1.0);
            return (gap([self.from[0] + dx * t, self.from[1] + dz * t]), t);
        }
        let steps = (e.length / 0.25).ceil().max(8.0) as usize;
        (0..=steps)
            .map(|k| k as f64 / steps as f64)
            .map(|t| (gap(e.point_at(t)), t))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("an arc has steps")
    }

    /// Its parts between the `points` that lie part way along it.
    fn split(&self, points: &[Point]) -> Vec<Wall> {
        let mut stops: Vec<(f64, Point)> = points
            .iter()
            .filter(|p| !same(**p, self.from) && !same(**p, self.to))
            .filter_map(|p| {
                let (gap, t) = self.near(*p);
                (gap < SPLIT_FT && t > EPS && t < 1.0 - EPS).then_some((t, *p))
            })
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        stops.dedup_by(|a, b| a.0 - b.0 <= EPS);
        stops.insert(0, (0.0, self.from));
        stops.push((1.0, self.to));
        stops
            .windows(2)
            .filter(|w| !same(w[0].1, w[1].1))
            .map(|w| Wall {
                from: w[0].1,
                to: w[1].1,
                arc: ((self.arc * (w[1].0 - w[0].0)) * 1000.0).round() / 1000.0,
                fields: self.fields.clone(),
            })
            .filter(|w| w.edge().length >= SHORTEST_FT)
            .collect()
    }

    /// Whether it runs just where `other` does, the same way.
    fn matches(&self, other: &Wall) -> bool {
        same(self.from, other.from) && same(self.to, other.to) && (self.arc - other.arc).abs() < 1e-3
    }
}

pub(crate) fn same(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

pub(crate) fn on_grid(p: Point) -> Point {
    // Adding nothing keeps -0 out.
    [p[0].round() + 0.0, p[1].round() + 0.0]
}

/// Where two straight walls cross part way along both, on the grid.
fn crossing(a: &Wall, b: &Wall) -> Option<Point> {
    if a.arc != 0.0 || b.arc != 0.0 {
        return None;
    }
    let d = |w: &Wall| [w.to[0] - w.from[0], w.to[1] - w.from[1]];
    let (d1, d2) = (d(a), d(b));
    let den = d1[0] * d2[1] - d1[1] * d2[0];
    if den.abs() < EPS {
        return None;
    }
    let (ex, ez) = (b.from[0] - a.from[0], b.from[1] - a.from[1]);
    let t = (ex * d2[1] - ez * d2[0]) / den;
    let u = (ex * d1[1] - ez * d1[0]) / den;
    let within = |x: f64| x > EPS && x < 1.0 - EPS;
    (within(t) && within(u)).then(|| on_grid([a.from[0] + d1[0] * t, a.from[1] + d1[1] * t]))
}

/// A number as JSON, a whole one without its point.
pub fn number(x: f64) -> Value {
    if x.fract() == 0.0 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// How long a plan's wall is, feet.
pub fn wall_length(w: &Value) -> f64 {
    Wall::read(w).map_or(0.0, |w| w.edge().length)
}

/// The point a share of the way along a plan's wall.
pub fn wall_point(w: &Value, share: f64) -> Point {
    Wall::read(w).map_or([0.0; 2], |w| w.edge().point_at(share))
}

/// A plan's wall from one share of the way along it to another, as points to draw it by.
pub fn wall_points(w: &Value, from: f64, to: f64) -> Vec<Point> {
    let Ok(wall) = Wall::read(w) else { return vec![] };
    let e = wall.edge();
    let runs = if wall.arc == 0.0 {
        1
    } else {
        (wall.arc.abs() * (to - from) / 6.0).ceil().max(1.0) as usize
    };
    (0..=runs)
        .map(|k| e.point_at(from + (to - from) * k as f64 / runs as f64))
        .collect()
}

/// How far along a plan's wall the nearest point to `p` is, feet.
pub fn along(w: &Value, p: Point) -> f64 {
    Wall::read(w).map_or(0.0, |w| w.near(p).1 * w.edge().length)
}

/// What a wall has along it: the list's key, and whether two of them can't share a stretch.
const ALONG: [(&str, bool); 2] = [("openings", true), ("marks", false)];

/// The walls `lines` draw, with what the walls written `before` had.
pub fn walls_of(lines: &[Value], before: &[Value]) -> Result<Vec<Value>, String> {
    let mut drawn = Vec::new();
    for line in lines {
        let mut w = Wall::read(line)?;
        (w.from, w.to) = (on_grid(w.from), on_grid(w.to));
        if !same(w.from, w.to) {
            drawn.push(w);
        }
    }
    let before: Vec<Wall> = before.iter().map(Wall::read).collect::<Result<_, _>>()?;
    let mut points: Vec<Point> = drawn.iter().flat_map(|w| [w.from, w.to]).collect();
    for (n, a) in drawn.iter().enumerate() {
        points.extend(drawn[n + 1..].iter().filter_map(|b| crossing(a, b)));
    }
    let walls: Vec<Wall> = drawn.iter().flat_map(|w| w.split(&points)).collect();

    // One running just where one did keeps all it had; a line says the rest.
    let mut kept = vec![false; before.len()];
    let mut out: Vec<Fields> = Vec::new();
    for w in &walls {
        let was = before.iter().position(|b| b.matches(w));
        let mut fields = was.map(|n| before[n].fields.clone()).unwrap_or_default();
        if let Some(n) = was {
            kept[n] = true;
        }
        if fields.get("height").and_then(Value::as_f64) == Some(LOW_WALL_FT) {
            fields.remove("height");
        }
        for k in ["arc", "thickness", "rail"] {
            fields.remove(k);
        }
        fields.insert("from".into(), json!(w.from.map(number)));
        fields.insert("to".into(), json!(w.to.map(number)));
        if w.arc != 0.0 {
            fields.insert("arc".into(), number(w.arc));
        }
        if let Some(t) = w.fields.get("thickness") {
            fields.insert("thickness".into(), t.clone());
        }
        let says = |k: &str| w.fields.get(k) == Some(&json!(true));
        if says("rail") {
            fields.insert("rail".into(), json!(true));
        } else if says("low") {
            fields.insert("height".into(), json!(LOW_WALL_FT));
        }
        out.push(fields);
    }

    let nearest = |p: Point| {
        walls
            .iter()
            .enumerate()
            .map(|(n, w)| (n, w.near(p)))
            .filter(|(_, (gap, _))| *gap < CARRY_FT)
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
            .map(|(n, (_, t))| (n, t))
    };
    let num = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
    for w in before
        .iter()
        .zip(&kept)
        .filter(|(_, kept)| !**kept)
        .map(|(w, _)| w)
    {
        let e = w.edge();
        for (key, apart) in ALONG {
            for thing in w.fields.get(key).and_then(Value::as_array).into_iter().flatten() {
                let width = num(thing, "width");
                let middle = (num(thing, "along") + width / 2.0) / e.length.max(EPS);
                let Some((n, t)) = nearest(e.point_at(middle.clamp(0.0, 1.0))) else {
                    continue;
                };
                let length = walls[n].edge().length;
                if width > length {
                    continue;
                }
                // On the half foot, as the builder places them.
                let along = ((length * t - width / 2.0).clamp(0.0, length - width) * 2.0).round() / 2.0;
                let along = along.min(length - width);
                let list = out[n].entry(key).or_insert_with(|| json!([]));
                let list = list.as_array_mut().ok_or("a wall's openings are a list")?;
                let over =
                    |o: &Value| along < num(o, "along") + num(o, "width") && num(o, "along") < along + width;
                if apart && list.iter().any(over) {
                    continue;
                }
                let mut thing = thing.clone();
                thing["along"] = number(along);
                list.push(thing);
                list.sort_by(|a, b| num(a, "along").total_cmp(&num(b, "along")));
            }
        }
    }
    // Paint goes by a wall's middle, so each part of one that's split keeps it, and so does a wall
    // one floor keeps for another, whose height is the floors' it joins.
    for (n, w) in walls.iter().enumerate() {
        if before.iter().any(|b| b.matches(w)) {
            continue;
        }
        let middle = w.edge().point_at(0.5);
        let was = before
            .iter()
            .map(|b| (b, b.near(middle).0))
            .filter(|(_, gap)| *gap < CARRY_FT)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((was, _)) = was else { continue };
        let keys: &[&str] = if was.fields.contains_key("shared") {
            &["paint", "shared", "height"]
        } else {
            &["paint"]
        };
        for k in keys {
            if let Some(v) = was.fields.get(*k) {
                out[n].entry(*k).or_insert_with(|| v.clone());
            }
        }
    }
    Ok(out.into_iter().map(Value::Object).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: [i32; 2], b: [i32; 2]) -> Value {
        json!({"from": a, "to": b})
    }

    #[test]
    fn a_wall_drawn_across_one_splits_it_and_its_doors_and_paint_stay_where_they_were() {
        let before = [
            json!({"from": [0, 0], "to": [20, 0], "paint": {"left": "plaster"}, "openings": [
            {"kind": "doorway", "along": 2, "width": 4, "height": 9},
            {"kind": "window", "along": 14, "width": 3, "height": 4}]}),
        ];
        let walls = walls_of(&[line([0, 0], [20, 0]), line([10, -5], [10, 5])], &before).unwrap();
        assert_eq!(walls.len(), 4);
        assert_eq!(walls[0]["to"], json!([10, 0]));
        assert_eq!(walls[0]["openings"][0]["along"], 2);
        assert_eq!(walls[1]["from"], json!([10, 0]));
        assert_eq!(walls[1]["openings"][0]["kind"], "window");
        assert_eq!(walls[1]["openings"][0]["along"], 4);
        assert_eq!(walls[0]["paint"], json!({"left": "plaster"}));
        assert_eq!(walls[1]["paint"], json!({"left": "plaster"}));
        assert!(walls[2].get("paint").is_none(), "{}", walls[2]);
    }

    #[test]
    fn walls_split_before_keep_their_doors_when_a_line_is_added_elsewhere() {
        let door = json!([{"kind": "doorway", "along": 3.25, "width": 4, "height": 9}]);
        let before = [
            json!({"from": [0, 0], "to": [10, 0], "openings": door}),
            json!({"from": [10, 0], "to": [20, 0], "openings": door, "marks": [{"along": 1, "width": 1}]}),
            line([10, 0], [10, 8]),
        ];
        let lines = [
            line([0, 0], [20, 0]),
            line([10, 0], [10, 8]),
            line([0, 30], [9, 30]),
        ];
        let walls = walls_of(&lines, &before).unwrap();
        assert_eq!(walls[..3], before, "as they were, to the quarter foot");
        assert_eq!(walls.len(), 4);
    }

    #[test]
    fn a_wall_run_back_together_or_turned_round_takes_the_doors_of_its_parts() {
        let door = json!([{"kind": "doorway", "along": 1, "width": 4, "height": 9}]);
        let before = [
            json!({"from": [0, 0], "to": [10, 0], "openings": door}),
            json!({"from": [10, 0], "to": [20, 0], "openings": door}),
        ];
        let walls = walls_of(&[line([20, 0], [0, 0])], &before).unwrap();
        assert_eq!(walls.len(), 1);
        let at: Vec<_> = walls[0]["openings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["along"].as_f64().unwrap())
            .collect();
        assert_eq!(at, [5.0, 15.0]);
    }

    #[test]
    fn lines_say_which_walls_are_rails_or_low_and_a_shared_wall_stays_shared() {
        let mut low = line([0, 0], [20, 0]);
        low["low"] = json!(true);
        let mut rail = line([0, 5], [20, 5]);
        rail["rail"] = json!(true);
        let walls = walls_of(&[low, rail], &[]).unwrap();
        assert_eq!(walls[0]["height"], 3.5);
        assert!(walls[0].get("low").is_none());
        assert_eq!(walls[1]["rail"], true);
        let plain = walls_of(&[line([0, 0], [20, 0])], &walls).unwrap();
        assert!(plain[0].get("height").is_none(), "low no more");

        let shared = [json!({"from": [0, 0], "to": [20, 0], "height": 24, "shared": true})];
        let walls = walls_of(&[line([0, 0], [20, 0]), line([10, 0], [10, 9])], &shared).unwrap();
        assert_eq!(walls[1]["height"], 24);
        assert_eq!(walls[1]["shared"], true);
        assert!(walls[2].get("shared").is_none());
    }

    #[test]
    fn a_curved_wall_splits_with_its_share_of_the_turn() {
        let mut curve = line([0, 0], [20, 0]);
        curve["arc"] = json!(180);
        let top = PlanEdge::new([0.0, 0.0], [20.0, 0.0], 180.0).point_at(0.5);
        let spoke = json!({"from": [10, 0], "to": top});
        let walls = walls_of(&[curve, spoke], &[]).unwrap();
        assert_eq!(walls.len(), 3);
        assert_eq!(walls[0]["arc"], 90);
        assert_eq!(walls[1]["arc"], 90);
    }
}
