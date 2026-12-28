//! A dungeon's floor plan view: every structure placed in it, each floor's plan at its height, its
//! walls low with gaps where their openings are, its rooms labelled and coloured by their masses'
//! spaces, and simple stepped ribbons for the stairs and ramps between floors.

use serde_json::Value;
use wanderdelve_render::plans::{PlanFloor, PlanRoom, PlanStair, Plans};
use wanderdelve_world::masses::Mass;

use crate::plan_walls::{wall_length, wall_points};
use crate::scene_page::{Face, Label, Line, Scene, hue, thousands};

/// How high a wall stands in the view, ft.
pub const WALL_FT: f64 = 4.0;

/// Plan `plan`, named `name`, placed with its anchor at `at` turned `turn` degrees, as the view
/// draws it, in the dungeon's feet.
pub fn plans_of(plan: &Value, name: &str, at: [f64; 3], turn: f64) -> Plans {
    let (s, c) = turn.to_radians().sin_cos();
    let world = |[x, z]: [f64; 2]| [at[0] + x * c - z * s, at[2] + x * s + z * c];
    let ring = |v: &Value| -> Vec<[f64; 2]> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some(world([p[0].as_f64()?, p[1].as_f64()?])))
            .collect()
    };
    let list = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
    let mut out = Plans::default();
    for f in list(plan, "floors") {
        let y = at[1] + f["y"].as_f64().unwrap_or(0.0);
        let mut walls = Vec::new();
        for w in list(&f, "walls") {
            let length = wall_length(&w);
            if length <= 0.0 {
                continue;
            }
            // The stretches between its openings, each as shares of the way along it.
            let mut gaps: Vec<[f64; 2]> = list(&w, "openings")
                .iter()
                .filter_map(|o| {
                    let from = o["along"].as_f64()?;
                    Some([from, from + o["width"].as_f64()?])
                })
                .collect();
            gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut from = 0.0;
            for [a, b] in gaps.into_iter().chain([[length, length]]) {
                if a > from {
                    let points: Vec<[f64; 2]> = wall_points(&w, from / length, a.min(length) / length)
                        .into_iter()
                        .map(world)
                        .collect();
                    walls.extend(points.windows(2).map(|p| [p[0], p[1]]));
                }
                from = from.max(b);
            }
        }
        let rooms = list(&f, "rooms")
            .iter()
            .map(|r| PlanRoom {
                name: r["name"].as_str().unwrap_or("Room").to_string(),
                outline: ring(&r["outline"]),
                mass: r["mass"].as_str().map(str::to_string),
                hue: None,
            })
            .collect();
        out.floors.push(PlanFloor {
            structure: name.to_string(),
            name: f["name"]
                .as_str()
                .or(f["id"].as_str())
                .unwrap_or("Floor")
                .to_string(),
            y,
            areas: list(&f, "areas").iter().map(ring).collect(),
            walls,
            rooms,
        });
    }
    let floor_y = |id: &Value| {
        list(plan, "floors")
            .iter()
            .find(|f| &f["id"] == id)
            .and_then(|f| f["y"].as_f64())
            .map(|y| at[1] + y)
    };
    for k in list(plan, "connections") {
        if !matches!(k["kind"].as_str(), Some("stairs" | "ramp")) {
            continue;
        }
        let (Some(low), Some(high)) = (floor_y(&k["lower"]), floor_y(&k["upper"])) else {
            continue;
        };
        let point = |v: &Value| Some(world([v[0].as_f64()?, v[1].as_f64()?]));
        let (Some(foot), Some(head)) = (point(&k["foot"]), point(&k["head"])) else {
            continue;
        };
        out.stairs.push(PlanStair {
            foot: [foot[0], low, foot[1]],
            head: [head[0], high, head[1]],
            width: k["width"].as_f64().unwrap_or(6.0),
        });
    }
    out
}

/// A room's middle, the middle of the box round its outline.
fn middle(outline: &[[f64; 2]]) -> [f64; 2] {
    let xs = outline.iter().map(|p| p[0]);
    let zs = outline.iter().map(|p| p[1]);
    [
        (xs.clone().fold(f64::MAX, f64::min) + xs.fold(f64::MIN, f64::max)) / 2.0,
        (zs.clone().fold(f64::MAX, f64::min) + zs.fold(f64::MIN, f64::max)) / 2.0,
    ]
}

/// The area inside `outline`, sq ft.
fn area(outline: &[[f64; 2]]) -> f64 {
    let n = outline.len();
    (0..n)
        .map(|i| {
            let ([ax, az], [bx, bz]) = (outline[i], outline[(i + 1) % n]);
            ax * bz - bx * az
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Each room's name and where its label goes, just over its floor's middle.
pub fn label_spots(plans: &Plans) -> Vec<(String, [f64; 3])> {
    plans
        .floors
        .iter()
        .flat_map(|f| {
            f.rooms.iter().filter(|r| !r.outline.is_empty()).map(move |r| {
                let [x, z] = middle(&r.outline);
                (r.name.clone(), [x, f.y + 1.0, z])
            })
        })
        .collect()
}

/// Every point the view must fit: the floors' corners, and the walls' tops.
pub fn points(plans: &Plans) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for f in &plans.floors {
        for ring in &f.areas {
            out.extend(
                ring.iter()
                    .flat_map(|&[x, z]| [[x, f.y, z], [x, f.y + WALL_FT, z]]),
            );
        }
    }
    for s in &plans.stairs {
        out.extend([s.foot, s.head]);
    }
    out
}

/// `plans` with each room given the hue of the space of the mass it came from among `masses`, or
/// of its own name when it has no mass with a space.
pub fn colour_rooms(plans: &mut Plans, masses: &[Mass]) {
    let mut spaces: Vec<String> = Vec::new();
    for r in plans.floors.iter_mut().flat_map(|f| f.rooms.iter_mut()) {
        let space = r
            .mass
            .as_ref()
            .and_then(|id| masses.iter().find(|m| &m.id == id))
            .and_then(|m| m.space.clone())
            .unwrap_or_else(|| r.name.clone());
        if !spaces.contains(&space) {
            spaces.push(space.clone());
        }
        r.hue = spaces.iter().position(|s| *s == space).map(hue);
    }
}

/// The scene of `plans`, each room in its hue.
pub fn scene(plans: &Plans) -> Scene {
    let mut scene = Scene::default();
    for f in &plans.floors {
        for ring in &f.areas {
            scene.faces.push(Face {
                pts: ring.iter().map(|&[x, z]| [x, f.y, z]).collect(),
                fill: Some("rgba(170,176,190,0.16)".into()),
                edge: Some("rgba(200,206,220,0.5)".into()),
                ..Face::default()
            });
        }
        for [a, b] in &f.walls {
            scene.faces.push(Face {
                pts: vec![
                    [a[0], f.y, a[1]],
                    [b[0], f.y, b[1]],
                    [b[0], f.y + WALL_FT, b[1]],
                    [a[0], f.y + WALL_FT, a[1]],
                ],
                fill: Some("rgba(225,228,236,0.55)".into()),
                edge: Some("rgba(240,242,248,0.8)".into()),
                ..Face::default()
            });
        }
        for r in &f.rooms {
            if r.outline.is_empty() {
                continue;
            }
            let h = r.hue.unwrap_or(220.0);
            let n = scene.labels.len();
            let lift = f.y + 0.1;
            scene.faces.push(Face {
                pts: r.outline.iter().map(|&[x, z]| [x, lift, z]).collect(),
                fill: Some(format!("hsla({h:.0},45%,55%,0.22)")),
                fill_on: Some(format!("hsla({h:.0},45%,60%,0.55)")),
                edge: None,
                edge_on: Some(format!("hsla({h:.0},70%,85%,0.95)")),
                label: Some(n),
            });
            let [x, z] = middle(&r.outline);
            let mut info = vec![
                format!("{}, {}", f.structure, f.name),
                format!("floor at {} ft", f.y),
                format!("{} sq ft", thousands(area(&r.outline))),
            ];
            if let Some(m) = &r.mass {
                info.push(format!("from mass {m}"));
            }
            scene.labels.push(Label {
                name: r.name.clone(),
                at: [x, f.y + 1.0, z],
                color: format!("hsl({h:.0},70%,82%)"),
                swatch: format!("hsl({h:.0},45%,55%)"),
                info,
                focus: r.outline.iter().map(|&[x, z]| [x, f.y, z]).collect(),
                note: format!("{} ft", f.y),
                order: f.y,
                hover: false,
            });
        }
    }
    for s in &plans.stairs {
        for (a, b, color, width) in stair_lines(s) {
            scene.lines.push(Line {
                a,
                b,
                color: color.into(),
                width,
            });
        }
    }
    scene
}

/// A stair drawn simply: its two sides from foot to head, and a tread across every 2 ft it climbs.
pub fn stair_lines(s: &PlanStair) -> Vec<([f64; 3], [f64; 3], &'static str, f64)> {
    let (dx, dz) = (s.head[0] - s.foot[0], s.head[2] - s.foot[2]);
    let run = dx.hypot(dz).max(0.01);
    let side = [-dz / run * s.width / 2.0, dx / run * s.width / 2.0];
    let at = |t: f64, k: f64| {
        [
            s.foot[0] + dx * t + side[0] * k,
            s.foot[1] + (s.head[1] - s.foot[1]) * t,
            s.foot[2] + dz * t + side[1] * k,
        ]
    };
    let mut out = vec![
        (at(0.0, -1.0), at(1.0, -1.0), "#f5a04a", 2.5),
        (at(0.0, 1.0), at(1.0, 1.0), "#f5a04a", 2.5),
    ];
    let treads = ((s.head[1] - s.foot[1]).abs() / 2.0).ceil().max(1.0) as usize;
    for i in 0..=treads {
        let t = i as f64 / treads as f64;
        out.push((at(t, -1.0), at(t, 1.0), "#f8c890", 1.5));
    }
    out
}

impl crate::Editing {
    /// Plan `id`, by its id alone or with this package's slug, where it's this package's own.
    pub fn own_plan(&self, id: &str) -> Option<Value> {
        let own = id.strip_prefix(&format!("{}:", self.slug())).unwrap_or(id);
        let mut records = self.package.records.of("structures");
        records
            .find(|(id, _)| *id == own)
            .map(|(_, r)| Value::Object(r.clone()))
    }

    /// The structures drafted for the flow, or with none picked every placed one, as the floor plan
    /// view draws them, and the plans it couldn't read: those of other packages, or missing.
    pub fn dungeon_plans(&self) -> (Plans, Vec<String>) {
        let mut out = Plans::default();
        let mut unread = Vec::new();
        // In a flow, only what's drafted for it: the Land has other structures.
        let drafted: Option<Vec<String>> = self
            .flow()
            .map(|_| self.drafted_plans().into_iter().map(|(id, _)| id).collect());
        let slug = format!("{}:", self.slug());
        let ours = |id: &str| {
            let own = id.strip_prefix(&slug).unwrap_or(id);
            drafted.as_ref().is_none_or(|d| d.iter().any(|o| o == own))
        };
        for p in self.structures().into_iter().filter(|p| ours(&p.structure)) {
            let Some(plan) = self.own_plan(&p.structure) else {
                unread.push(p.structure.clone());
                continue;
            };
            let name = plan["name"].as_str().unwrap_or(&p.structure).to_string();
            let placed = plans_of(&plan, &name, p.at, p.turn);
            out.floors.extend(placed.floors);
            out.stairs.extend(placed.stairs);
        }
        if let Ok(masses) = self.masses() {
            colour_rooms(&mut out, &masses);
        }
        (out, unread)
    }
}

#[cfg(test)]
#[path = "plan_views_tests.rs"]
mod tests;
