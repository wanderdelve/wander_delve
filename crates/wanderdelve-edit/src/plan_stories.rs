//! A plan's floors and roofs as a whole: adding, copying and taking away floors, which is the ground
//! floor, and roofs drawn or fitted over the top one. Rules as the old browser editor's
//! `structureEditor.js` has them.

use crate::json::list;
use crate::plan_moves::{anchor_at, floor, is_ship, south_middle};
use crate::plan_shapes::set;
use crate::plan_tools::new_floor_id;
use crate::plan_walls::number;
use serde_json::{Value, json};
use wanderdelve_ground::{Structure, StructureLooks, StructureWall};

/// How high a floor's walls stand where there's no other floor to take it from, feet.
const WALLS_FT: f64 = 12.;
/// A new sloped roof's pitch, degrees.
const PITCH_DEG: f64 = 35.;
/// How far a new roof reaches past its outline, feet.
const OVERHANG_FT: f64 = 1.;
/// How a roof can be made, and what each is called.
pub const ROOFS: [(&str, &str); 7] = [
    ("gable", "Gable"),
    ("hip", "Hip"),
    ("shed", "Shed"),
    ("cone", "Cone"),
    ("dome", "Dome"),
    ("flat", "Flat"),
    ("balcony", "Balcony"),
];

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.)
}

/// Whether roofs of `style` slope, and so have a pitch.
pub fn slopes(style: &str) -> bool {
    matches!(style, "gable" | "hip" | "shed" | "cone")
}
/// Whether roofs of `style` run along a ridge.
pub fn has_ridge(style: &str) -> bool {
    matches!(style, "gable" | "shed")
}
/// Whether roofs of `style` can sag and kick out at their eaves.
pub fn bends(style: &str) -> bool {
    matches!(style, "gable" | "hip")
}

/// How thick floor `f` of a plan is, its own or its theme's.
pub fn thickness(plan: &Value, f: &Value, looks: Option<&'static StructureLooks>) -> f64 {
    let alone = json!({"id": "", "name": "", "version": 1, "ground": f["id"], "floors": [f], "theme": plan["theme"].as_str().unwrap_or_default()});
    serde_json::from_value::<Structure>(alone).map_or(1., |mut s| {
        s.wear(looks);
        s.floor_thickness(&s.floors[0])
    })
}

/// How thick wall `w` of a plan is, its own or its theme's.
pub fn wall_thickness(plan: &Value, w: &Value, looks: Option<&'static StructureLooks>) -> f64 {
    let alone = json!({"id": "", "name": "", "version": 1, "ground": "", "floors": [], "theme": plan["theme"].as_str().unwrap_or_default()});
    let read = serde_json::from_value::<Structure>(alone)
        .and_then(|s| Ok((s, serde_json::from_value::<StructureWall>(w.clone())?)));
    read.map_or(1., |(mut s, w)| {
        s.wear(looks);
        s.wall_thickness(&w)
    })
}

/// A plan's highest floor, passages left out.
pub fn top_floor(plan: &Value) -> Option<&Value> {
    list(plan, "floors")
        .iter()
        .filter(|f| f.get("passage").is_none())
        .max_by(|a, b| num(a, "y").total_cmp(&num(b, "y")))
}

/// Adds a floor on top of the rest, `thick` ft thick: one like floor `like`, or an empty one. Gives
/// its id.
pub fn add_floor(plan: &mut Value, like: Option<&str>, thick: f64) -> String {
    let id = new_floor_id(plan);
    let (y, height) = top_floor(plan).map_or((0., WALLS_FT), |top| {
        let height = num(top, "height");
        (num(top, "y") + height + thick, height)
    });
    let mut new = match like.and_then(|like| floor(plan, like)) {
        Some(f) => {
            let mut f = f.clone();
            f["name"] = json!(format!("{} copy", crate::plan_moves::floor_name(&f)));
            // Only its own ways through its walls are its own.
            let was = std::mem::replace(&mut f["id"], json!(id));
            for w in f["walls"].as_array_mut().into_iter().flatten() {
                let kept: Vec<Value> = list(w, "openings")
                    .iter()
                    .filter(|o| o.get("floor").is_none_or(|onto| *onto == was))
                    .cloned()
                    .map(|mut o| {
                        o.as_object_mut().map(|o| o.remove("floor"));
                        o
                    })
                    .collect();
                set(w, "openings", kept);
                w.as_object_mut().map(|w| w.remove("shared"));
            }
            f
        }
        None => json!({"id": id, "height": number(height), "areas": [], "walls": []}),
    };
    new["y"] = number(y);
    if let Some(floors) = plan["floors"].as_array_mut() {
        floors.push(new);
    }
    id
}

/// Takes floor `id` away, with the stairs, ramps, drops and passages that join it.
pub fn remove_floor(plan: &mut Value, id: &str) -> Result<(), String> {
    if plan["ground"] == id {
        return Err("Make another floor the ground floor first.".into());
    }
    let joins = |c: &Value| {
        ["lower", "upper", "floor"].iter().any(|k| c[*k] == id)
            || ["from", "to"].iter().any(|k| c[*k]["floor"] == id)
    };
    let kept = list(plan, "connections")
        .iter()
        .filter(|c| !joins(c))
        .cloned()
        .collect();
    set(plan, "connections", kept);
    if let Some(floors) = plan["floors"].as_array_mut() {
        floors.retain(|f| f["id"] != id);
        for w in floors
            .iter_mut()
            .flat_map(|f| f["walls"].as_array_mut())
            .flatten()
        {
            let kept = list(w, "openings").iter().filter(|o| o["floor"] != id);
            let kept = kept.cloned().collect();
            set(w, "openings", kept);
        }
    }
    Ok(())
}

/// Makes floor `id` the ground floor, its entrance at the middle of its south edge. A ship's is only
/// the deck it's boarded at. Gives how far everything moved.
pub fn make_ground(plan: &mut Value, id: &str) -> Result<[f64; 3], String> {
    if is_ship(plan) {
        plan["ground"] = json!(id);
        return Ok([0.; 3]);
    }
    let at = floor(plan, id).and_then(south_middle);
    let at = at.ok_or("Draw some floor there first, for the entrance to be at its edge.")?;
    Ok(anchor_at(plan, at, id))
}

/// Where a plan's roofs go at first: the top of its top floor's walls.
pub fn eaves(plan: &Value) -> f64 {
    top_floor(plan).map_or(0., |f| num(f, "y") + num(f, "height"))
}

/// A new roof over `outline`.
pub fn new_roof(plan: &Value, outline: Value, style: &str) -> Value {
    let roof = json!({"outline": outline, "y": number(eaves(plan)), "overhang": number(OVERHANG_FT)});
    restyled(&roof, style)
}

/// A roof made another style, with what that needs and without what only others have.
pub fn restyled(roof: &Value, style: &str) -> Value {
    let mut out = roof.clone();
    let Some(r) = out.as_object_mut() else { return out };
    r.insert("style".into(), json!(style));
    if slopes(style) {
        r.entry("pitch").or_insert_with(|| number(PITCH_DEG));
    }
    if has_ridge(style) {
        r.entry("ridge").or_insert(json!(0));
    }
    if style == "balcony" {
        r.entry("edge").or_insert(json!("rail"));
    } else {
        r.remove("edge");
    }
    if style != "gable" {
        r.remove("clip");
    }
    if !bends(style) {
        for key in [
            "sag",
            "kick",
            "kickPitch",
            "upsweep",
            "upsweepReach",
            "horns",
            "top",
        ] {
            r.remove(key);
        }
    }
    out
}

/// Adds a roof to a plan. Gives where it is in the list.
pub fn add_roof(plan: &mut Value, roof: Value) -> usize {
    let mut roofs = list(plan, "roofs").to_vec();
    roofs.push(roof);
    let at = roofs.len() - 1;
    set(plan, "roofs", roofs);
    at
}

/// Adds roofs over the top floor, one over each of its areas.
pub fn fit_roofs(plan: &mut Value, style: &str) -> Result<(), String> {
    let areas = top_floor(plan).map_or(vec![], |f| list(f, "areas").to_vec());
    if areas.is_empty() {
        return Err("The top floor has nothing drawn for a roof to fit.".into());
    }
    for area in areas {
        let roof = new_roof(plan, area, style);
        add_roof(plan, roof);
    }
    Ok(())
}
