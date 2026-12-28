//! A dungeon's structure plans drafted from its masses, the floor-plan stage's start: a plan for each
//! structure the masses name, a floor for each height they stand at, and a room for each mass or
//! run of overlapping masses of one space.
//!
//! Each mass's floor reaches half a wall-width out past it, so masses a wall-width apart meet, and
//! a wall runs down the middle of where they meet. A bare edge gets a wall on its outline, half a
//! wall out, and each wall stands as tall as the tallest mass beside it. Door and gap markings
//! become openings in the wall between their masses, stairs markings stairs climbing at 40° along
//! them, and hole markings walkable holes in the floor above. What it can't settle it leaves out and
//! says, never guessing.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wanderdelve_world::masses::{Cut, Mark, MarkKind, Mass, MassType, Shape};

/// How steeply drafted stairs climb, degrees.
pub const STAIRS_DEG: f64 = 40.0;
/// A drafted doorway's and gap's width, and the most of their height, ft.
pub const DOOR_FT: f64 = 12.0;
pub const GAP_FT: f64 = 16.0;
/// The longest door or gap marking drafted as a floor across, where its masses share no wall, ft.
const BRIDGE_FT: f64 = 10.0;
pub const OPENING_HIGH_FT: f64 = 14.0;
/// A drafted stair's width, and a hole's sides, ft.
pub const STAIRS_FT: f64 = 8.0;
pub const HOLE_FT: f64 = 6.0;
/// How near a level counts as the same, ft.
const NEAR: f64 = 0.01;

/// One structure's draft plan, under the name the masses give it, and where it's placed: its
/// anchor, the middle of its ground floor's south wall, as a structure's main entrance is.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub structure: String,
    pub plan: Value,
    pub at: [f64; 3],
}

/// Something the draft couldn't settle: what it's about, and why, in a word and in a sentence, and
/// the structure it was drafting.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsettled {
    pub structure: String,
    pub kind: &'static str,
    pub id: String,
    pub why: &'static str,
    pub say: String,
}

/// `masses` and `marks` drafted as structure plans, each mass a wall-width `wall` from the next,
/// those that name no structure going in one called `usual`; and what it couldn't settle. Only
/// structure masses are drafted: a surface mass stays an outline built to by hand, and a cave mass
/// is a cave's.
pub fn draft(masses: &[Mass], marks: &[Mark], wall: f64, usual: &str) -> (Vec<Draft>, Vec<Unsettled>) {
    let mut out = Vec::new();
    let mut unsettled = Vec::new();
    let usable: Vec<&Mass> = masses
        .iter()
        .filter(|m| m.kind == MassType::Structure && m.refusal().is_none())
        .collect();
    let structure_of = |m: &Mass| m.structure.clone().unwrap_or_else(|| usual.to_string());
    let prints: BTreeMap<String, String> = usable.iter().map(|m| (m.id.clone(), fingerprint(m))).collect();
    let mut by_structure: BTreeMap<String, Vec<&Mass>> = BTreeMap::new();
    for m in &usable {
        by_structure.entry(structure_of(m)).or_default().push(m);
    }
    for (structure, here) in &by_structure {
        // Drafted in feet from its anchor.
        let at = anchor(here, wall / 2.0);
        let moved: Vec<Mass> = here.iter().map(|m| shifted(m, at)).collect();
        let marks: Vec<Mark> = marks.iter().map(|k| shifted_mark(k, at)).collect();
        let marks = &marks[..];
        let here: Vec<&Mass> = moved.iter().collect();
        let here = &here;
        let before = unsettled.len();
        let floors = floors_of(here);
        let floor_of = |id: &str| floors.iter().position(|f| f.masses.iter().any(|m| m.id == id));
        let mut plan_floors: Vec<Value> = Vec::new();
        let mut holes: Vec<Vec<Value>> = vec![Vec::new(); floors.len()];
        let mut connections = Vec::new();
        for k in marks {
            let (Some(a), Some(b)) = (
                here.iter().find(|m| m.id == k.from.mass),
                here.iter().find(|m| m.id == k.to.mass),
            ) else {
                continue;
            };
            let (Some(fa), Some(fb)) = (floor_of(&a.id), floor_of(&b.id)) else {
                continue;
            };
            let (low, high) = match k.from.at[1] <= k.to.at[1] {
                true => ((fa, &k.from.at), (fb, &k.to.at)),
                false => ((fb, &k.to.at), (fa, &k.from.at)),
            };
            match k.kind {
                MarkKind::Stairs => {
                    // At STAIRS_DEG always, along the marking's line: a straight flight up to its upper
                    // end, or up from its lower end, or else a switchback from either, whichever
                    // stands wholly on the mass below and under the mass above, whose floor it opens.
                    let (dx, dz) = (high.1[0] - low.1[0], high.1[2] - low.1[2]);
                    let run = dx.hypot(dz);
                    if run < NEAR {
                        unsettled.push(Unsettled {
                            structure: String::new(),
                            kind: "mark",
                            id: k.id.clone(),
                            why: "stairs-way",
                            say:
                                "its ends are one over the other, so it doesn't say which way its stairs run"
                                    .into(),
                        });
                        continue;
                    }
                    let (below, above) = match k.from.at[1] <= k.to.at[1] {
                        true => (a, b),
                        false => (b, a),
                    };
                    let climb = floors[high.0].y - floors[low.0].y;
                    let stairs = Stairs {
                        way: [dx / run, dz / run],
                        long: climb / STAIRS_DEG.to_radians().tan(),
                        width: STAIRS_FT,
                    };
                    let fits = |l: &Laid| {
                        let on = |m: &Mass, p: &[f64; 2]| off_mass(m, *p) <= wall / 2.0;
                        l.corners.iter().all(|p| on(below, p) && on(above, p))
                    };
                    let (top, bottom) = ([high.1[0], high.1[2]], [low.1[0], low.1[2]]);
                    let laid = [
                        stairs.straight_to(top),
                        stairs.straight_from(bottom),
                        stairs.switchback(bottom, 1.0),
                        stairs.switchback(top, -1.0),
                    ];
                    let Some(l) = laid.iter().find(|l| fits(l)) else {
                        unsettled.push(Unsettled {
                            structure: String::new(),
                            kind: "mark",
                            id: k.id.clone(),
                            why: "stairs-room",
                            say: format!(
                                "its stairs climb {climb:.0} ft, so at {STAIRS_DEG}° they run {:.0} ft, or {:.0} ft as a switchback, and neither fits in {} under {}",
                                stairs.long,
                                stairs.long / 2.0 + stairs.width,
                                below.name,
                                above.name
                            ),
                        });
                        continue;
                    };
                    let point = |p: [f64; 2]| json!([round(p[0]), round(p[1])]);
                    let mut c = json!({
                        "kind": "stairs",
                        "lower": floors[low.0].id,
                        "upper": floors[high.0].id,
                        "foot": point(l.foot),
                        "head": point(l.head),
                        "width": STAIRS_FT,
                        "rail": true,
                    });
                    if let Some(landing) = l.landing {
                        c["shape"] = json!("switchback");
                        c["landing"] = point(landing);
                    }
                    connections.push(c);
                }
                MarkKind::Hole => {
                    let [x, _, z] = *high.1;
                    let h = HOLE_FT / 2.0;
                    holes[high.0].push(json!({"op": "hole", "walkable": true,
                        "rect": [round(x - h), round(z - h), round(x + h), round(z + h)]}));
                }
                MarkKind::Ladder => {
                    // A ladder climbs through a hole in the floor above, and is put up by hand.
                    let [x, _, z] = *high.1;
                    let h = HOLE_FT / 2.0;
                    holes[high.0].push(json!({"op": "hole", "walkable": true,
                        "rect": [round(x - h), round(z - h), round(x + h), round(z + h)]}));
                    unsettled.push(Unsettled {
                        structure: String::new(),
                        kind: "mark",
                        id: k.id.clone(),
                        why: "ladder",
                        say: "its hole is cut, and its ladder is to be put up through it by hand".into(),
                    });
                }
                MarkKind::Door | MarkKind::Gap => {}
            }
        }
        let ours: Vec<String> = here.iter().map(|m| m.id.clone()).collect();
        for (n, f) in floors.iter().enumerate() {
            match floor_plan(f, &holes[n], marks, &ours, wall, &prints, &mut unsettled) {
                Ok(floor) => plan_floors.push(floor),
                Err(why) => unsettled.push(Unsettled {
                    structure: String::new(),
                    kind: "structure",
                    id: structure.clone(),
                    why: "unshaped",
                    say: format!("its floor {} couldn't be shaped: {why}", f.id),
                }),
            }
        }
        let ground = floors
            .iter()
            .min_by(|a, b| a.y.abs().total_cmp(&b.y.abs()))
            .map(|f| f.id.clone())
            .unwrap_or_default();
        for u in &mut unsettled[before..] {
            u.structure = structure.clone();
        }
        out.push(Draft {
            at,
            structure: structure.clone(),
            plan: json!({
                "version": 1,
                "ground": ground,
                "floors": plan_floors,
                "connections": connections,
                "roofs": [],
            }),
        });
    }
    (out, unsettled)
}

/// Where `masses`' structure is anchored: the middle of the south side of the southmost mass on
/// the floor nearest 0 ft, `half` a wall out from it.
fn anchor(masses: &[&Mass], half: f64) -> [f64; 3] {
    let Some(y) = masses
        .iter()
        .map(|m| m.at[1])
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    else {
        return [0.0, 0.0, 0.0];
    };
    let south = |m: &Mass| m.outline().iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let Some(m) = masses
        .iter()
        .filter(|m| (m.at[1] - y).abs() < NEAR)
        .max_by(|a, b| south(a).total_cmp(&south(b)))
    else {
        return [0.0, y, 0.0];
    };
    let x = match square(m) || m.shape == Shape::Round {
        true => m.at[0],
        // A turned box's southmost corner.
        false => m
            .outline()
            .into_iter()
            .max_by(|a, b| a[1].total_cmp(&b[1]))
            .map_or(m.at[0], |p| p[0]),
    };
    [round(x), y, round(south(m) + half)]
}

/// `m` moved so `at` is the origin.
fn shifted(m: &Mass, at: [f64; 3]) -> Mass {
    Mass {
        at: [m.at[0] - at[0], m.at[1] - at[1], m.at[2] - at[2]],
        ..m.clone()
    }
}

/// `k` moved so `at` is the origin.
fn shifted_mark(k: &Mark, at: [f64; 3]) -> Mark {
    let mut k = k.clone();
    for end in [&mut k.from, &mut k.to] {
        end.at = [end.at[0] - at[0], end.at[1] - at[1], end.at[2] - at[2]];
    }
    k
}

/// Stairs to be laid: the way they climb, how far a straight flight runs, and how wide a flight is.
struct Stairs {
    way: [f64; 2],
    long: f64,
    width: f64,
}

/// Stairs laid: their foot, head and a switchback's landing, and the corners of all they cover.
struct Laid {
    foot: [f64; 2],
    head: [f64; 2],
    landing: Option<[f64; 2]>,
    corners: Vec<[f64; 2]>,
}

impl Stairs {
    fn at(&self, from: [f64; 2], along: f64, across: f64) -> [f64; 2] {
        let [ux, uz] = self.way;
        [
            from[0] + ux * along - uz * across,
            from[1] + uz * along + ux * across,
        ]
    }

    fn straight(&self, foot: [f64; 2]) -> Laid {
        let head = self.at(foot, self.long, 0.0);
        let half = self.width / 2.0;
        Laid {
            foot,
            head,
            landing: None,
            corners: vec![
                self.at(foot, 0.0, -half),
                self.at(foot, 0.0, half),
                self.at(head, 0.0, half),
                self.at(head, 0.0, -half),
            ],
        }
    }

    /// A straight flight whose head is at `head`.
    fn straight_to(&self, head: [f64; 2]) -> Laid {
        self.straight(self.at(head, -self.long, 0.0))
    }

    /// A straight flight whose foot is at `foot`.
    fn straight_from(&self, foot: [f64; 2]) -> Laid {
        self.straight(foot)
    }

    /// A switchback whose foot and head are either side of `end`, its flights running from there the
    /// way it climbs, or back the other way for `ahead` -1, to a landing as deep as a flight's wide.
    fn switchback(&self, end: [f64; 2], ahead: f64) -> Laid {
        let w = self.width;
        let reach = ahead * (self.long / 2.0 + w);
        Laid {
            foot: self.at(end, 0.0, -w / 2.0),
            head: self.at(end, 0.0, w / 2.0),
            landing: Some(self.at(end, reach, 0.0)),
            corners: vec![
                self.at(end, 0.0, -w),
                self.at(end, 0.0, w),
                self.at(end, reach, w),
                self.at(end, reach, -w),
            ],
        }
    }
}

/// A floor of the draft: the masses at one floor height, and how tall its walls stand, the
/// lowest of its masses' ceilings. A wall beside a taller mass stands as tall as it.
struct DraftFloor<'m> {
    id: String,
    y: f64,
    height: f64,
    masses: Vec<&'m Mass>,
}

/// `masses` grouped into floors by the height of their floors, lowest first.
fn floors_of<'m>(masses: &[&'m Mass]) -> Vec<DraftFloor<'m>> {
    let mut floors: Vec<DraftFloor> = Vec::new();
    let mut sorted = masses.to_vec();
    sorted.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]).then(a.height.total_cmp(&b.height)));
    for m in sorted {
        match floors.iter_mut().find(|f| (f.y - m.at[1]).abs() < NEAR) {
            Some(f) => f.masses.push(m),
            None => floors.push(DraftFloor {
                id: String::new(),
                y: m.at[1],
                height: m.height,
                masses: vec![m],
            }),
        }
    }
    for (n, f) in floors.iter_mut().enumerate() {
        f.id = format!("f{}", n + 1);
    }
    floors
}

/// How far `p` is from the floor of `m`: none inside it.
fn off_mass(m: &Mass, p: [f64; 2]) -> f64 {
    if m.shape == Shape::Round && m.cut.is_none() {
        let r = m.radius.unwrap_or(0.0);
        return ((p[0] - m.at[0]).hypot(p[1] - m.at[2]) - r).max(0.0);
    }
    let ring = m.outline();
    let n = ring.len();
    let mut inside = false;
    let mut nearest = f64::MAX;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz).max(1e-9)).clamp(0.0, 1.0);
        nearest = nearest.min((p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dz * t));
    }
    if inside { 0.0 } else { nearest }
}

/// Each of `walls` beside a mass taller than `floor` ft, within `wall` ft of its middle, made as
/// tall as the tallest such, and its openings no taller than it allows.
fn wall_heights(walls: &mut [Value], masses: &[&Mass], floor: f64, wall: f64) {
    for w in walls {
        let middle = crate::plan_walls::wall_point(w, 0.5);
        let tallest = masses
            .iter()
            .filter(|m| off_mass(m, middle) <= wall)
            .map(|m| m.height)
            .fold(floor, f64::max);
        if tallest > floor + NEAR {
            w["height"] = json!(tallest);
        }
    }
}

/// Floor `f` drafted: its pieces, walls round them and between its masses, openings for the door
/// and gap markings on it, `holes` cut for the hole markings over it, and its rooms. `ours` are the
/// ids of its structure's masses: a door to any other mass opens the outer wall.
fn floor_plan(
    f: &DraftFloor,
    holes: &[Value],
    marks: &[Mark],
    ours: &[String],
    wall: f64,
    prints: &BTreeMap<String, String>,
    unsettled: &mut Vec<Unsettled>,
) -> Result<Value, String> {
    let half = wall / 2.0;
    let mut pieces: Vec<Value> = f.masses.iter().map(|m| piece(m, half)).collect();
    // A door or gap between masses that share no wall, as a round beside a box, is a short floor
    // across from one to the other, with no wall to open.
    let mass = |id: &str| f.masses.iter().find(|m| m.id == id);
    let mut bridged = Vec::new();
    for k in marks {
        let width = match k.kind {
            MarkKind::Door => DOOR_FT,
            MarkKind::Gap => GAP_FT,
            _ => continue,
        };
        let (Some(a), Some(b)) = (mass(&k.from.mass), mass(&k.to.mass)) else {
            continue;
        };
        let span = (k.to.at[0] - k.from.at[0]).hypot(k.to.at[2] - k.from.at[2]);
        if span > BRIDGE_FT || !matches!(seam(a, b, wall), Seam::Apart) || overlap(a, b) {
            continue;
        }
        pieces.push(bridge(k, width, wall));
        bridged.push(k.id.clone());
    }
    pieces.extend(holes.iter().cloned());
    let mut floor = json!({
        "id": f.id,
        "name": format!("Floor at {} ft", f.y),
        "y": f.y,
        "height": f.height,
        "lines": [],
    });
    crate::plan_shapes::reshape(&mut floor, |fl| fl["pieces"] = json!(pieces))?;
    // Walls between masses: none inside one space's overlapping masses, and one down the middle of
    // where the others meet.
    let groups = rooms_of(&f.masses, unsettled);
    let mut seams = Vec::new();
    for (i, a) in f.masses.iter().enumerate() {
        for b in &f.masses[i + 1..] {
            if groups.iter().any(|g| g.contains(&a.id) && g.contains(&b.id)) {
                continue;
            }
            match seam(a, b, wall) {
                Seam::Apart => {}
                Seam::Line(from, to) => seams.push(json!({"from": from, "to": to})),
                Seam::Unknown => unsettled.push(Unsettled {
                    structure: String::new(),
                    kind: "mass",
                    id: a.id.clone(),
                    why: "unwalled",
                    say: format!(
                        "it meets {}, but not square, so no wall is drafted between them",
                        b.name
                    ),
                }),
            }
        }
    }
    if !seams.is_empty() {
        crate::plan_shapes::reshape(&mut floor, |fl| {
            let mut lines = fl["lines"].as_array().cloned().unwrap_or_default();
            lines.extend(seams);
            fl["lines"] = json!(lines);
        })?;
    }
    // Openings, each in the wall nearest the middle of its marking.
    let here = |id: &str| f.masses.iter().any(|m| m.id == id);
    for k in marks {
        let width = match k.kind {
            MarkKind::Door => DOOR_FT,
            MarkKind::Gap => GAP_FT,
            _ => continue,
        };
        // Out of the structure, as to a surface mass, it opens the outer wall.
        let ours = |id: &str| ours.iter().any(|o| o == id);
        let (from, to) = (here(&k.from.mass), here(&k.to.mass));
        let outward = (from && !ours(&k.to.mass)) || (to && !ours(&k.from.mass));
        if !(from && to || outward) || bridged.contains(&k.id) {
            continue;
        }
        let middle = [
            (k.from.at[0] + k.to.at[0]) / 2.0,
            (k.from.at[2] + k.to.at[2]) / 2.0,
        ];
        // A door out may reach far out of the structure: its end inside is by the wall too.
        let mut near = vec![middle];
        if outward {
            let inside = if from { k.from.at } else { k.to.at };
            near.push([inside[0], inside[2]]);
        }
        let walls = floor["walls"].as_array_mut().ok_or("no walls")?;
        let nearest = walls
            .iter_mut()
            .flat_map(|w| {
                let wall = crate::plan_walls::Wall::read(w).ok();
                let d = near.iter().filter_map(|p| Some(wall.as_ref()?.near(*p)));
                let d = d.min_by(|a, b| a.0.total_cmp(&b.0));
                d.map(|d| (d, w))
            })
            .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        match nearest {
            Some(((off, share), w)) if off <= wall => {
                let length = crate::plan_walls::wall_length(w);
                let along = share * length;
                let width = width.min(length - 2.0);
                if width < 3.0 {
                    unsettled.push(Unsettled {
                        structure: String::new(),
                        kind: "mark",
                        id: k.id.clone(),
                        why: "no-room",
                        say: "the wall it's in is too short for an opening".into(),
                    });
                    continue;
                }
                let start = (along - width / 2.0).clamp(1.0, length - width - 1.0);
                let opening = json!({
                    "kind": if k.kind == MarkKind::Door { "doorway" } else { "gap" },
                    "along": round(start),
                    "width": width,
                    "height": OPENING_HIGH_FT.min(f.height - 2.0),
                });
                let list = w.as_object_mut().ok_or("a wall")?;
                let openings = list.entry("openings").or_insert(json!([]));
                if let Some(o) = openings.as_array_mut() {
                    o.push(opening);
                }
            }
            _ => unsettled.push(Unsettled {
                structure: String::new(),
                kind: "mark",
                id: k.id.clone(),
                why: "no-wall",
                say: format!(
                    "no wall runs within {wall} ft of its middle, so its {} isn't drafted",
                    k.kind.name()
                ),
            }),
        }
    }
    if let Some(walls) = floor["walls"].as_array_mut() {
        wall_heights(walls, &f.masses, f.height, wall);
    }
    floor["rooms"] = json!(
        groups
            .iter()
            .filter_map(|g| room(&f.masses, g, prints))
            .collect::<Vec<_>>()
    );
    Ok(floor)
}

/// The floor across marking `k` between two masses that share no wall: `width` wide, reaching a
/// `wall` into each.
fn bridge(k: &Mark, width: f64, wall: f64) -> Value {
    let (a, b) = ([k.from.at[0], k.from.at[2]], [k.to.at[0], k.to.at[2]]);
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dz);
    let (ux, uz) = if long > NEAR {
        (dx / long, dz / long)
    } else {
        (0.0, 1.0)
    };
    let (px, pz) = (-uz * width / 2.0, ux * width / 2.0);
    let (sx, sz) = (a[0] - ux * wall, a[1] - uz * wall);
    let (ex, ez) = (b[0] + ux * wall, b[1] + uz * wall);
    let outline = [
        [sx + px, sz + pz],
        [ex + px, ez + pz],
        [ex - px, ez - pz],
        [sx - px, sz - pz],
    ];
    let outline: Vec<[f64; 2]> = outline.iter().map(|&[x, z]| [round(x), round(z)]).collect();
    json!({"op": "add", "outline": outline})
}

/// Mass `m`'s floor piece, reaching `half` out past it.
fn piece(m: &Mass, half: f64) -> Value {
    if let Some(cut) = m.cut {
        let grown = Mass {
            radius: m.radius.map(|r| r + half),
            size: m.size.map(|[w, d]| [w + 2.0 * half, d + 2.0 * half]),
            cut: Some(Cut {
                at: cut.at + half,
                ..cut
            }),
            ..m.clone()
        };
        let outline: Vec<[f64; 2]> = grown
            .outline()
            .into_iter()
            .map(|[x, z]| [round(x), round(z)])
            .collect();
        return json!({"op": "add", "outline": outline});
    }
    match m.shape {
        Shape::Round => json!({"op": "add",
            "circle": [round(m.at[0]), round(m.at[2]), round(m.radius.unwrap_or(0.0) + half)]}),
        Shape::Box if square(m) => {
            let [x0, z0, x1, z1] = rect(m, half);
            json!({"op": "add", "rect": [x0, z0, x1, z1]})
        }
        Shape::Box => {
            let grown = Mass {
                size: m.size.map(|[w, d]| [w + 2.0 * half, d + 2.0 * half]),
                ..m.clone()
            };
            let outline: Vec<[f64; 2]> = grown
                .outline()
                .into_iter()
                .map(|[x, z]| [round(x), round(z)])
                .collect();
            json!({"op": "add", "outline": outline})
        }
    }
}

/// Whether `m` is a box square to the axes.
fn square(m: &Mass) -> bool {
    m.shape == Shape::Box && (m.turn.rem_euclid(90.0)).abs() < NEAR
}

/// A square box's floor, [x0, z0, x1, z1], reaching `half` out past it.
fn rect(m: &Mass, half: f64) -> [f64; 4] {
    let [w, d] = m.size.unwrap_or([0.0, 0.0]);
    let [w, d] = match (m.turn.rem_euclid(180.0) - 90.0).abs() < NEAR {
        true => [d, w],
        false => [w, d],
    };
    [
        round(m.at[0] - w / 2.0 - half),
        round(m.at[2] - d / 2.0 - half),
        round(m.at[0] + w / 2.0 + half),
        round(m.at[2] + d / 2.0 + half),
    ]
}

/// How two masses on one floor meet.
enum Seam {
    Apart,
    Line([f64; 2], [f64; 2]),
    Unknown,
}

/// Where a wall goes between `a` and `b`, a wall-width `wall` apart or less.
fn seam(a: &Mass, b: &Mass, wall: f64) -> Seam {
    let half = wall / 2.0;
    if square(a) && square(b) {
        let ([ax0, az0, ax1, az1], [bx0, bz0, bx1, bz1]) = (rect(a, half), rect(b, half));
        let (x0, x1, z0, z1) = (ax0.max(bx0), ax1.min(bx1), az0.max(bz0), az1.min(bz1));
        let (across, deep) = (x1 - x0, z1 - z0);
        // Apart, or touching only at a corner.
        if across < -NEAR || deep < -NEAR || across.max(deep) <= NEAR {
            return Seam::Apart;
        }
        // The thin way across where they meet is where the wall runs.
        return match across <= deep {
            true => Seam::Line([round((x0 + x1) / 2.0), z0], [round((x0 + x1) / 2.0), z1]),
            false => Seam::Line([x0, round((z0 + z1) / 2.0)], [x1, round((z0 + z1) / 2.0)]),
        };
    }
    if let Some(line) = cut_seam(a, b, half).or_else(|| cut_seam(b, a, half)) {
        return line;
    }
    let reach = |m: &Mass| {
        let o = m.outline();
        let xs = o.iter().map(|p| p[0]);
        let zs = o.iter().map(|p| p[1]);
        [
            xs.clone().fold(f64::MAX, f64::min) - half,
            zs.clone().fold(f64::MAX, f64::min) - half,
            xs.fold(f64::MIN, f64::max) + half,
            zs.fold(f64::MIN, f64::max) + half,
        ]
    };
    let (ra, rb) = (reach(a), reach(b));
    match ra[0] < rb[2] && rb[0] < ra[2] && ra[1] < rb[3] && rb[1] < ra[3] {
        true => Seam::Unknown,
        false => Seam::Apart,
    }
}

/// Where the wall between round `a`, cut, and `b` beyond its cut runs: across the round halfway
/// over the gap between them, reaching `half` a wall past its edge. None unless `b` is wholly past
/// the cut and no more than a wall from it.
fn cut_seam(a: &Mass, b: &Mass, half: f64) -> Option<Seam> {
    let cut = a.cut?;
    if a.shape != Shape::Round {
        return None;
    }
    let middle = [a.at[0], a.at[2]];
    let gap = b
        .outline()
        .iter()
        .map(|&p| cut.past(middle, p))
        .fold(f64::MAX, f64::min);
    if !(-NEAR..=2.0 * half + NEAR).contains(&gap) {
        return None;
    }
    // Where the line crosses the round's outer wall, as the wall's drawn.
    let line = Cut {
        at: cut.at + gap / 2.0,
        ..cut
    };
    let grown = Mass {
        radius: a.radius.map(|r| r + half),
        cut: None,
        ..a.clone()
    };
    let ring = grown.outline();
    let mut ends = Vec::new();
    for (i, &p) in ring.iter().enumerate() {
        let q = ring[(i + 1) % ring.len()];
        let (dp, dq) = (line.past(middle, p), line.past(middle, q));
        if (dp <= 0.0) != (dq <= 0.0) {
            let t = dp / (dp - dq);
            ends.push([round(p[0] + (q[0] - p[0]) * t), round(p[1] + (q[1] - p[1]) * t)]);
        }
    }
    match ends.as_slice() {
        [from, to] => Some(Seam::Line(*from, *to)),
        _ => None,
    }
}

/// The rooms `masses` make, each the ids of a run of one space's masses that overlap, or a mass
/// alone. Masses of two spaces that overlap are said, and kept apart.
fn rooms_of(masses: &[&Mass], unsettled: &mut Vec<Unsettled>) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = masses.iter().map(|m| vec![m.id.clone()]).collect();
    for (i, a) in masses.iter().enumerate() {
        for b in &masses[i + 1..] {
            if !overlap(a, b) {
                continue;
            }
            if a.space != b.space || a.space.is_none() {
                unsettled.push(Unsettled {
                    structure: String::new(),
                    kind: "mass",
                    id: a.id.clone(),
                    why: "overlap",
                    say: format!(
                        "it overlaps {}, of another space, so they're drafted as two rooms",
                        b.name
                    ),
                });
                continue;
            }
            let ga = groups.iter().position(|g| g.contains(&a.id));
            let gb = groups.iter().position(|g| g.contains(&b.id));
            if let (Some(ga), Some(gb)) = (ga, gb)
                && ga != gb
            {
                let moved = groups.remove(gb.max(ga));
                groups[gb.min(ga)].extend(moved);
            }
        }
    }
    groups
}

/// Whether `a` and `b` overlap, by their floors.
pub(crate) fn overlap(a: &Mass, b: &Mass) -> bool {
    if square(a) && square(b) {
        let ([ax0, az0, ax1, az1], [bx0, bz0, bx1, bz1]) = (rect(a, 0.0), rect(b, 0.0));
        return ax0.max(bx0) < ax1.min(bx1) - NEAR && az0.max(bz0) < az1.min(bz1) - NEAR;
    }
    a.outline().iter().any(|&[x, z]| b.holds([x, b.at[1], z]))
        || b.outline().iter().any(|&[x, z]| a.holds([x, a.at[1], z]))
}

/// The room a run `ids` of `masses` makes: named for the largest, its outline theirs together, and
/// recording each, and what each was like, by `prints`.
fn room(masses: &[&Mass], ids: &[String], prints: &BTreeMap<String, String>) -> Option<Value> {
    let run: Vec<&&Mass> = masses.iter().filter(|m| ids.contains(&m.id)).collect();
    let largest = run
        .iter()
        .max_by(|a, b| a.floor_area().total_cmp(&b.floor_area()))?;
    let pieces: Vec<Value> = run.iter().map(|m| piece(m, 0.0)).collect();
    let (areas, _) = crate::plan_shapes::shaped(&pieces, None).ok()?;
    let outline = areas.into_iter().next()?;
    let outline: Vec<Value> = outline.into_iter().map(|c| json!(c)).collect();
    let ids: Vec<String> = run.iter().map(|m| m.id.clone()).collect();
    let drafted = drafted_from(&ids, |id| prints.get(id).cloned());
    let mut room = json!({"name": largest.name, "outline": outline, "mass": largest.id, "drafted": drafted});
    if run.len() > 1 {
        room["masses"] = json!(ids);
    }
    Some(room)
}

/// What a mass's shape and place are, in a word that changes when they do.
pub fn fingerprint(m: &Mass) -> String {
    let shape = json!([
        m.shape == Shape::Round,
        m.at,
        m.size,
        m.radius,
        m.height,
        m.turn,
        m.cut
    ])
    .to_string();
    // FNV-1a, which stays the same from build to build.
    let hash = shape.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The fingerprints of the masses `ids`, by `print`, in one word; a missing one counts as none.
pub fn drafted_from(ids: &[String], print: impl Fn(&str) -> Option<String>) -> String {
    let mut sorted = ids.to_vec();
    sorted.sort();
    sorted
        .iter()
        .map(|id| print(id).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(".")
}

/// Whether a plan's `draft` record says it's drafted for `owner`: each of the owner's fields,
/// such as its dungeon, or its Land and flow, is the draft's.
pub fn drafted_for(draft: &Value, owner: &Value) -> bool {
    let fields = owner.as_object().into_iter().flatten();
    owner.is_object() && fields.into_iter().all(|(k, v)| draft.get(k) == Some(v))
}

/// `n` to the nearest tenth of a foot.
fn round(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

impl crate::Editing {
    /// Whom plans are drafted for here, as a drafted plan's `draft` records it: the old dungeon
    /// open, or the Land and the flow picked in it. None outside both.
    pub fn draft_owner(&self) -> Option<Value> {
        match (self.dungeon(), self.flow()) {
            (Some(dungeon), _) => Some(json!({"dungeon": dungeon})),
            (None, Some(flow)) => Some(json!({"land": self.land(), "flow": flow})),
            _ => None,
        }
    }

    /// The plans drafted for here, by id, with their fields.
    pub fn drafted_plans(&self) -> Vec<(String, serde_json::Map<String, Value>)> {
        let Some(owner) = self.draft_owner() else {
            return Vec::new();
        };
        let plans = self.package.records.of("structures");
        plans
            .filter(|(_, p)| p.get("draft").is_some_and(|d| drafted_for(d, &owner)))
            .map(|(id, p)| (id.to_string(), p.clone()))
            .collect()
    }

    /// What isn't ready in the plans drafted for the flow or old dungeon: rooms whose masses have
    /// changed or gone since they were drafted, what the draft couldn't settle, and structure
    /// masses no room records. Nothing before a plan's drafted.
    pub fn floor_plans_not_ready(&self) -> Vec<crate::ready::Found> {
        use crate::ready::Found;
        let plans = self.drafted_plans();
        if plans.is_empty() {
            return Vec::new();
        }
        let masses = self.masses().unwrap_or_default();
        let print = |id: &str| masses.iter().find(|m| m.id == id).map(fingerprint);
        let mut out = Vec::new();
        let mut recorded = std::collections::BTreeSet::new();
        for (plan, p) in &plans {
            for floor in p.get("floors").and_then(Value::as_array).into_iter().flatten() {
                for r in floor["rooms"].as_array().into_iter().flatten() {
                    let Some(first) = r["mass"].as_str() else { continue };
                    let ids: Vec<String> = match r["masses"].as_array() {
                        Some(all) => all
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect(),
                        None => vec![first.to_string()],
                    };
                    recorded.extend(ids.iter().cloned());
                    let name = r["name"].as_str().unwrap_or(first);
                    let room = |why: &str, say: String, fix: &str| Found {
                        kind: "room",
                        id: format!("{plan}/{name}"),
                        name: format!("Room {name}"),
                        why: why.into(),
                        say,
                        fixes: vec![fix.into()],
                        ..Found::default()
                    };
                    if let Some(gone) = ids.iter().find(|id| print(id).is_none()) {
                        out.push(room(
                            "massless",
                            format!("its mass {gone} is gone"),
                            "take the room out of the plan, or draft again with --replace",
                        ));
                    } else if r
                        .get("drafted")
                        .is_some_and(|d| d != &json!(drafted_from(&ids, print)))
                    {
                        out.push(room(
                            "out-of-step",
                            "its mass has changed since it was drafted".into(),
                            "change the room to match, or draft again with --replace",
                        ));
                    }
                }
            }
            let unsettled = p.get("draft").and_then(|d| d["unsettled"].as_array().cloned());
            for u in unsettled.into_iter().flatten() {
                let id = u["id"].as_str().unwrap_or_default().to_string();
                out.push(Found {
                    kind: match u["kind"].as_str() {
                        Some("mark") => "mark",
                        Some("mass") => "mass",
                        _ => "structure",
                    },
                    name: format!(
                        "Draft of {}",
                        p.get("name").and_then(Value::as_str).unwrap_or(plan)
                    ),
                    why: u["why"].as_str().unwrap_or("unsettled").into(),
                    say: u["say"].as_str().unwrap_or_default().into(),
                    fixes: vec![
                        "change the masses or markings and draft again with --replace".into(),
                        format!("or see to it in the plan by hand, then: mass settled --id {id}"),
                    ],
                    id,
                    ..Found::default()
                });
            }
        }
        let drafted = |m: &&Mass| m.kind == MassType::Structure && !recorded.contains(&m.id);
        for m in masses.iter().filter(drafted) {
            out.push(Found {
                kind: "mass",
                id: m.id.clone(),
                name: format!("Mass {}", m.name),
                why: "undrafted".into(),
                say: "no room in a drafted plan records it".into(),
                fixes: vec!["draft again with --replace, or add its room by hand".into()],
                at: Some([m.at[0], m.at[2]]),
                spots: vec![m.at],
                ..Found::default()
            });
        }
        out
    }
}

#[cfg(test)]
#[path = "floor_draft_tests.rs"]
mod tests;
