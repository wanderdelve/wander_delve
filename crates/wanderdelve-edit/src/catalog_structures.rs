//! Building plans and furnished templates. As in model/structureVersions.js,
//! a plan in use gets a frozen revision before its geometry changes.
use crate::plan_shapes::{FEW_CORNERS, has_corners};
use crate::{
    catalog::Catalog,
    catalog_definitions::{Definition, Fields},
    json::text,
    templates::Template,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use wanderdelve_ground::{PlanEdge, Slab, Structure, StructureLooks, outline_points, prepare, slope_parts};
use wanderdelve_render::objects::recipe::Recipe;

/// The entrance is centred on the anchor. A floor's areas and walls are the
/// actual surfaces the game walks on, independent of an author's drawing guides.
pub fn starter_plan() -> Value {
    json!({"version":1,"ground":"ground","floors":[{"id":"ground","y":0,"height":12,
        "areas":[[[-10,-20],[10,-20],[10,0],[-10,0]]],
        "walls":[{"from":[-10,0],"to":[10,0],"openings":[{"kind":"doorway","along":7,"width":6,"height":9}]},
                 {"from":[10,0],"to":[10,-20]},{"from":[10,-20],"to":[-10,-20]},{"from":[-10,-20],"to":[-10,0]}]}],
        "connections":[],"roofs":[]})
}

impl Catalog {
    pub fn check_template(&mut self, r: &Fields) -> Result<(), String> {
        let t: Template = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
        if let Some(e) = t.problem() {
            return Err(e);
        }
        for s in t.slabs {
            Slab::read(json!(s)).map_err(|e| e.to_string())?;
        }
        if t.objects
            .iter()
            .any(|o| o.kind.is_empty() || !(0.25..=5.).contains(&o.scale))
            || t.structures.iter().any(|s| s.structure.is_empty())
        {
            return Err(
                "a template needs named objects and structures, with object scale from 0.25 to 5".into(),
            );
        }
        for placement in &t.structures {
            let name = &placement.structure;
            if (!name.contains(':') || self.set().is_some()) && self.named("structures", name).is_none() {
                return Err(format!("no structure {name}"));
            }
        }
        for o in &t.objects {
            if !o.kind.contains(':') || self.set().is_some() {
                self.built_object(&o.kind)?;
            }
        }
        Ok(())
    }
}

fn ring(points: &[Vec<f64>]) -> Result<(), String> {
    if !has_corners(points) || points.iter().flatten().any(|n| n.abs() > 1e5) {
        return Err(FEW_CORNERS.into());
    }
    if crate::slab_shapes::area(&outline_points(points)).abs() < 1e-6 {
        return Err("outline has no area".into());
    }
    Ok(())
}

pub fn read_plan(r: &Fields) -> Result<Structure, String> {
    let s: Structure = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
    if r.get("version") != Some(&json!(1)) {
        return Err("expected a version 1 plan".into());
    }
    let mut floors = BTreeSet::new();
    for f in &s.floors {
        if f.id.is_empty() || !floors.insert(f.id.as_str()) {
            return Err("give each floor a distinct id".into());
        }
        if f.height <= 0. || f.y.abs() > 1e4 || f.height > 1e4 {
            return Err(format!("invalid floor height for {}", f.id));
        }
        for a in f.areas.iter().chain(&f.holes) {
            ring(a)?;
        }
        for room in &f.rooms {
            ring(&room.outline)?;
        }
        for w in &f.walls {
            let length = PlanEdge::new(w.from, w.to, w.arc).length;
            if length < 1e-6 || w.thickness.is_some_and(|t| t <= 0.) {
                return Err(format!("invalid wall on {}", f.id));
            }
            for o in &w.openings {
                if !["doorway", "archway", "window", "slit", "gap"].contains(&o.kind.as_str())
                    || o.width <= 0.
                    || o.height <= 0.
                    || o.along < 0.
                    || o.along + o.width > length + 0.01
                {
                    return Err(format!("invalid opening or opening beyond the wall on {}", f.id));
                }
            }
        }
    }
    if !floors.contains(text(r, "ground")) {
        return Err("ground must name a floor".into());
    }
    for roof in &s.roofs {
        ring(&roof.outline)?;
        if !["gable", "hip", "shed", "cone", "dome", "flat", "balcony"].contains(&roof.style.as_str()) {
            return Err("unknown roof style".into());
        }
    }
    for c in &s.connections {
        match c.kind.as_str() {
            "stairs" | "ramp" => {
                let floor = |id: &str| {
                    s.floors
                        .iter()
                        .find(|f| f.id == id)
                        .ok_or_else(|| format!("no floor {id}"))
                };
                let (lo, hi) = (floor(&c.lower)?, floor(&c.upper)?);
                let valid = match c.shape.as_str() {
                    "spiral" => {
                        c.outer > c.inner && c.inner >= 0. && c.sweep.abs() > 0. && c.sweep.abs() <= 3600.
                    }
                    "switchback" => {
                        c.width > 0.
                            && c.foot != c.head
                            && (c.landing[0] - (c.foot[0] + c.head[0]) / 2.)
                                .hypot(c.landing[1] - (c.foot[1] + c.head[1]) / 2.)
                                > c.width
                    }
                    "" | "straight" => c.width > 0. && c.foot != c.head,
                    _ => false,
                };
                if !valid || hi.y <= lo.y || !(0..=128).contains(&c.steps) {
                    return Err(format!("invalid {} between {} and {}", c.kind, lo.id, hi.id));
                }
            }
            "drop" => {
                if !floors.contains(c.floor.as_str()) {
                    return Err(format!("no floor {}", c.floor));
                }
                ring(&c.outline)?;
            }
            "passage" => {}
            _ => return Err(format!("unknown connection {}", c.kind)),
        }
    }
    Ok(s)
}

fn plan_changed(old: &Fields, new: &Fields) -> bool {
    old.keys().chain(new.keys()).any(|k| {
        !["name", "tags", "collection", "variantSet", "dismissed", "draft"].contains(&k.as_str())
            && old.get(k) != new.get(k)
    })
}

impl Catalog {
    /// Dimensions and walk checks use play's theme thicknesses and slopes.
    pub fn plan_details(&self, r: &Fields, [x, z]: [f64; 2]) -> Result<Value, String> {
        let mut s = read_plan(r)?;
        s.wear(self.set().map(|set| StructureLooks::of(set, self.slug())));
        let limit = 50f64.to_radians().tan();
        let mut problems = vec![];
        for c in &s.connections {
            if !matches!(c.kind.as_str(), "stairs" | "ramp") {
                continue;
            }
            let floor = |id: &str| s.floors.iter().find(|f| f.id == id).expect("checked floor");
            for flight in slope_parts(c, floor(&c.lower), floor(&c.upper)).flights {
                let run = (flight.head[0] - flight.foot[0]).hypot(flight.head[1] - flight.foot[1]);
                if flight.rise > run * limit {
                    problems.push(format!(
                        "{} from {} to {} exceeds 50 degrees",
                        c.kind, c.lower, c.upper
                    ));
                }
            }
        }
        let trouble: Vec<Value> = self.plan_trouble(r)?.iter().map(|p| p.value()).collect();
        let p = prepare(&s);
        Ok(
            json!({"bounds":p.bounds(),"footholds":p.footholds(x,z,limit),"inside":p.in_footprint(x,z),"problems":problems,"trouble":trouble}),
        )
    }

    /// What's wrong with plan `r`, as the window that draws it lists it.
    pub fn plan_trouble(&self, r: &Fields) -> Result<Vec<crate::plan_problems::Problem>, String> {
        let mut s = read_plan(r)?;
        s.wear(self.set().map(|set| StructureLooks::of(set, self.slug())));
        Ok(crate::plan_problems::problems(
            &json!(r),
            s.looks,
            &self.recipes(),
        ))
    }

    /// Keeps the older versions of plan `id` in step once its floors have all moved by `by` to put its
    /// anchor somewhere new, so a copy of one stays where it stands when it's brought up to date.
    pub fn anchor_moved(&mut self, id: &str, by: [f64; 3]) -> Result<(), String> {
        let older: Vec<(String, Fields)> = self
            .of("structures")
            .filter(|(_, p)| text(p, "revisionOf") == id)
            .map(|(key, p)| (key.to_string(), p.clone()))
            .collect();
        for (key, mut p) in older {
            let was: [f64; 3] = p
                .get("shift")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let shift: [f64; 3] = std::array::from_fn(|k| was[k] - by[k]);
            p.insert("shift".into(), json!(shift.map(crate::plan_walls::number)));
            self.set_record("structures", &key, Some(p))?;
        }
        Ok(())
    }

    pub(crate) fn prepare_plan(
        &mut self,
        id: &str,
        r: &mut Fields,
        old: Option<&Fields>,
    ) -> Result<(), String> {
        if r.contains_key("revisionOf") || r.contains_key("revision") {
            return Err("saved revisions are read-only".into());
        }
        if old.is_none_or(|previous| plan_changed(previous, r)) {
            self.build_floors(r, old)?;
        }
        read_plan(r)?;
        let Some(old) = old else { return Ok(()) };
        if old.contains_key("revisionOf") {
            return Err("saved revisions are read-only".into());
        }
        if !plan_changed(old, r) {
            return Ok(());
        }
        let qualified = format!("{}:{id}", self.slug());
        let refers = |v: &Value| v == id || v == &qualified;
        let placed: Vec<_> = self
            .land_records("placed-structures")?
            .into_iter()
            .filter(|(_, _, p)| p.get("structure").is_some_and(refers))
            .collect();
        let mut templates = Vec::new();
        for row in self.definitions(Definition::Template)? {
            let t = self.definition(Definition::Template, &row.id)?;
            if t.get("structures")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|p| refers(&p["structure"])))
            {
                templates.push((row.id, t));
            }
        }
        if placed.is_empty() && templates.is_empty() {
            return Ok(());
        }
        let next = self
            .of("structures")
            .filter(|(_, p)| text(p, "revisionOf") == id)
            .filter_map(|(_, p)| p.get("revision")?.as_u64())
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("too many revisions")?;
        let revision = self.fresh_definition_id(Definition::Structure, text(old, "name"))?;
        let mut copy = old.clone();
        copy.remove("variantSet");
        copy.insert("revisionOf".into(), json!(id));
        copy.insert("revision".into(), json!(next));
        copy.insert("shift".into(), json!([0, 0, 0]));
        self.set_record("structures", &revision, Some(copy))?;
        for (land, key, mut p) in placed {
            p.insert("structure".into(), json!(revision));
            self.set_land_record(&land, "placed-structures", &key, Some(p))?;
        }
        for (key, t) in templates {
            let mut updated = t.clone();
            if let Some(list) = updated.get_mut("structures").and_then(Value::as_array_mut) {
                for p in list {
                    if refers(&p["structure"]) {
                        p["structure"] = json!(revision);
                    }
                }
            }
            self.edit_asset("templates", &key, Some(t), Some(updated));
        }
        Ok(())
    }
}

impl Catalog {
    /// An object built into a floor stands in the way even when no Land is open.
    pub fn built_object(&self, name: &str) -> Result<Fields, String> {
        let (package, id) = wanderdelve_source::names::split(self.slug(), name);
        if package == self.slug() {
            return self.definition(Definition::Object, id);
        }
        let member = self
            .set()
            .and_then(|set| set.get(package))
            .ok_or_else(|| format!("give --packages to read {name}"))?;
        let a = wanderdelve_source::assets::read_one(&member.folder, "objects", id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("no object {name}"))?;
        serde_json::from_slice(&a.bytes).map_err(|e| e.to_string())
    }

    /// Finds objects' definitions as `built_object` does, reading each kind once however many of it
    /// there are.
    pub fn recipes(&self) -> impl Fn(&str) -> Option<Arc<Recipe>> {
        let read = RefCell::new(HashMap::new());
        move |kind| {
            let mut read = read.borrow_mut();
            let found = read.entry(kind.to_owned()).or_insert_with(|| {
                let fields = self.built_object(kind).ok()?;
                serde_json::from_value(json!(fields)).ok().map(Arc::new)
            });
            found.clone()
        }
    }

    pub fn build_floors(&self, r: &mut Fields, old: Option<&Fields>) -> Result<(), String> {
        let shape = |r: &Fields| -> Option<Vec<[Value; 5]>> {
            let floors = r.get("floors")?.as_array()?;
            let keys = ["id", "pieces", "lines", "y", "height"];
            let mut all: Vec<_> = floors.iter().map(|f| keys.map(|k| f[k].clone())).collect();
            // A ship's decks are cut to its hull.
            all.push(["kind", "hull", "", "", ""].map(|k| r.get(k).cloned().unwrap_or_default()));
            Some(all)
        };
        // Floors given whole with pieces but none of what they make are made again too.
        let unmade = r.get("floors").and_then(Value::as_array).is_some_and(|floors| {
            floors
                .iter()
                .any(|f| f["pieces"].as_array().is_some_and(|p| !p.is_empty()) && f.get("areas").is_none())
        });
        let reshaped = unmade || old.and_then(shape) != shape(r);
        let mut plan = Value::Object(std::mem::take(r));
        let settled = if reshaped {
            let looks = self.set().map(|set| StructureLooks::of(set, self.slug()));
            crate::plan_shapes::settle(&mut plan, looks)
        } else {
            Ok(())
        };
        // Passages follow the doorways they join, which any change may have moved.
        crate::plan_moves::write_passages(&mut plan);
        if let Value::Object(plan) = plan {
            *r = plan;
        }
        settled?;
        let floors = r
            .get_mut("floors")
            .and_then(Value::as_array_mut)
            .ok_or("give a list of floors")?;
        for f in floors.iter_mut() {
            if let Some(objects) = f.get_mut("objects").and_then(Value::as_array_mut) {
                for o in objects {
                    let name = o["type"]
                        .as_str()
                        .ok_or("give the built-in object's type")?
                        .to_string();
                    if o["scale"].is_null() {
                        o["scale"] = json!(1);
                    }
                    if !o["scale"].as_f64().is_some_and(|s| (0.25..=5.).contains(&s)) {
                        return Err(format!("invalid scale for {name}"));
                    }
                    if o.get("height").is_none()
                        || o.get("footprint").is_none()
                        || !name.contains(':')
                        || self.set().is_some()
                    {
                        let asset = self.built_object(&name)?;
                        for k in ["height", "footprint"] {
                            o[k] = asset
                                .get(k)
                                .cloned()
                                .ok_or_else(|| format!("{name} has no {k}"))?;
                        }
                    }
                }
            }
        }
        let mut plan = read_plan(r)?;
        plan.wear(self.set().map(|set| StructureLooks::of(set, self.slug())));
        for (i, floor) in plan.floors.iter().enumerate() {
            let f = &mut r.get_mut("floors").expect("checked floors")[i];
            if plan.looks.is_none()
                && (!plan.theme.is_empty()
                    || !floor.theme.is_empty()
                    || floor
                        .walls
                        .iter()
                        .flat_map(|w| &w.openings)
                        .any(|o| !o.style.is_empty()))
            {
                if !floor.doors.is_empty()
                    || floor
                        .walls
                        .iter()
                        .flat_map(|w| &w.openings)
                        .any(|o| o.door.is_some() || !o.style.is_empty())
                {
                    return Err("give --packages to build doors with the plan's styles".into());
                }
                continue;
            }
            let leaves = door_leaves(&plan, floor);
            if leaves.is_empty() {
                f.as_object_mut().expect("checked floor").remove("doors");
            } else {
                f["doors"] = json!(leaves);
            }
        }
        Ok(())
    }
}

/// As in world/structures/doors.js, swing a leaf from the wall face and write
/// its position and footprint for the game. Double doors hinge at both ends.
fn door_leaves(plan: &Structure, f: &wanderdelve_ground::StructureFloor) -> Vec<Value> {
    use wanderdelve_render::structures::{
        themes::{is_door, opening_style, style_in, theme_in},
        walls::{Line, WallContext, left_of, rooms_of},
    };
    let outside = theme_in(plan.looks, &plan.theme);
    let inside = if f.theme.is_empty() {
        outside
    } else {
        theme_in(plan.looks, &f.theme)
    };
    let areas = f
        .areas
        .iter()
        .map(|a| wanderdelve_ground::outline_points(a))
        .collect::<Vec<_>>();
    let rooms = rooms_of(f, plan.looks);
    let cx = WallContext {
        structure: plan,
        floor: f,
        outside,
        inside,
        areas: &areas,
        rooms: &rooms,
        holes: &[],
        day: None,
    };
    let round = |x: f64| (x * 1000.).round() / 1000.;
    let mut out = Vec::new();
    for (w, wall) in f.walls.iter().enumerate() {
        let line = Line::of(wall);
        let (left, right) = cx.sides_out(wall);
        for (n, o) in wall.openings.iter().enumerate() {
            if !is_door(&o.kind) {
                continue;
            }
            let style = if plan.looks.is_some_and(|l| l.openings.contains_key(&o.style)) {
                style_in(plan.looks, &o.style)
            } else {
                opening_style(o, cx.wall_theme(wall))
            };
            if style.door.is_empty() {
                continue;
            }
            let door = o.door.clone().unwrap_or_default();
            let sign = match door.side.as_str() {
                "left" => 1.,
                "right" => -1.,
                _ if left && !right => -1.,
                _ => 1.,
            };
            let (sin, cos) = (std::f64::consts::PI * door.open.unwrap_or(1.).clamp(1. / 3., 1.)).sin_cos();
            let count = if style.door == "double" { 2 } else { 1 };
            let width = o.width / count as f64;
            for leaf in 0..count {
                let end = if count == 2 {
                    leaf == 1
                } else {
                    door.hinge == "end"
                };
                let s = o.along + if end { o.width } else { 0. };
                let hinge = line.point_at(s);
                let along = line.way_at(s);
                let swing = left_of(along).map(|x| x * sign);
                let into = along.map(|x| if end { -x } else { x });
                let way: [f64; 2] = std::array::from_fn(|i| into[i] * cos + swing[i] * sin);
                let at: [f64; 2] = std::array::from_fn(|i| {
                    round(
                        hinge[i]
                            + swing[i] * plan.wall_thickness(wall) / 2.
                            + way[i] * width / 2.
                            + (-swing[i] * cos + into[i] * sin) * 0.1,
                    )
                });
                out.push(json!({"type":"door","at":at,"up":round(o.sill),"yaw":round((-way[1]).atan2(way[0])),"scale":1,"height":round(o.height),"footprint":{"rect":[round(width),0.2]},"opening":[w,n]}));
            }
        }
    }
    out
}
