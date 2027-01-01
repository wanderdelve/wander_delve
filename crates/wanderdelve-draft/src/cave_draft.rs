//! Drafting a flow's cave masses into a cave network: each mass becomes a cavern filling it, in the
//! shape it names or one picked for its size, and each marking between two becomes a way between
//! them by its kind. A marking from a cave mass to a structure's becomes a join from the drafted
//! structure's doorway, and one to a surface mass a join opening onto it. Each cavern is kept as a
//! cave point named for its mass, with the mass's graph space.

use serde_json::{Value, json};

use crate::cave_air::open;
use crate::cave_caverns::{Cavern, KINDS, SIZE_FT};
use crate::cave_dig::{Dig, Heights, air_of, apart, cuts, plan, slug};
use crate::cave_rough::{Connection, Description};
use crate::cave_route::Style;
use crate::cave_shapes::{Piece, Shape};
use crate::caves::{ENTRY, POINT};
use wanderdelve_world::masses::{Mark, MarkKind, Mass, MassType};

/// How wide a shaft drafted from a hole or a ladder is, feet, and how far past its ends it's cut,
/// into the air over and under it.
pub const SHAFT_FT: f64 = 16.0;
const SHAFT_PAST_FT: f64 = 8.0;
/// How far apart a ladder's ends can be across and still be a shaft, feet; farther, it's a ramp.
const STACKED_FT: f64 = 8.0;

/// What a marking between two cave masses becomes.
enum Between {
    Passage(Style),
    Shaft,
}

/// The way a marking of `kind` from `a` to `b` between cave masses is drafted.
fn way_of(kind: MarkKind, a: [f64; 3], b: [f64; 3]) -> Between {
    match kind {
        MarkKind::Door => Between::Passage(Style::Winding),
        MarkKind::Stairs => Between::Passage(Style::Ramped),
        MarkKind::Gap => Between::Passage(Style::Squeeze),
        MarkKind::Hole => Between::Shaft,
        MarkKind::Ladder if (a[0] - b[0]).hypot(a[2] - b[2]) <= STACKED_FT => Between::Shaft,
        MarkKind::Ladder => Between::Passage(Style::Ramped),
    }
}

/// A cave mass's width, height and depth, feet, as a cavern's.
fn size_of(m: &Mass) -> [f64; 3] {
    let [w, d] = match (m.size, m.radius) {
        (Some(size), _) => size,
        (None, Some(r)) => [r * 2.0, r * 2.0],
        (None, None) => [0.0, 0.0],
    };
    [w, m.height, d].map(|v| v.clamp(SIZE_FT[0], SIZE_FT[1]))
}

/// The kit's shape whose own size is nearest `size` in its proportions and scale.
pub fn shape_for(size: [f64; 3]) -> &'static str {
    let off =
        |k: &crate::cave_stamps::Kind| -> f64 { (0..3).map(|i| (size[i] / k.size[i]).ln().abs()).sum() };
    KINDS
        .iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map_or("dome", |k| k.name)
}

/// The cavern cave mass `m` drafts as.
fn cavern_of(m: &Mass) -> Cavern {
    let size = size_of(m);
    let shape = m.cavern.clone().unwrap_or_else(|| shape_for(size).to_string());
    Cavern {
        id: m.id.clone(),
        shape,
        at: m.at,
        size,
        // A mass turns its width from +x toward +z; a cavern faces from +z toward +x.
        yaw: -m.turn,
        mirror: false,
        seed: None,
    }
}

/// What drafting cave masses carved: what it says of it, and the markings from a cave mass to
/// another kind, which are laid as joins by whoever drafts, once what they join to stands.
pub struct Drafted<'m> {
    pub said: Value,
    pub joins: Vec<&'m Mark>,
}

/// Drafts the cave masses among `masses` into new network `net` of `dig`'s Land, over ground `t`:
/// a cavern for each, a passage or a shaft for each marking between two, and a cave point for each
/// cavern, named for its mass. `seed` and `density` are as a rough description's.
pub fn carve<'m>(
    dig: &mut Dig,
    t: Heights<'_>,
    net: &str,
    seed: i64,
    density: f64,
    masses: &[Mass],
    marks: &'m [Mark],
) -> Result<Drafted<'m>, String> {
    slug(net)?;
    if dig.land.caves.get(net).is_some() {
        return Err(format!(
            "there's a cave {net} already: draft into a new one, or take {net} away first"
        ));
    }
    let caves: Vec<&Mass> = masses.iter().filter(|m| m.kind == MassType::Cave).collect();
    if caves.is_empty() {
        return Err("there are no cave masses to draft".into());
    }
    if let Some(m) = caves.iter().find(|m| {
        dig.land.records.get(POINT, &m.id).is_some() || dig.land.records.get(ENTRY, &m.id).is_some()
    }) {
        return Err(format!("there's a cave point or entrance {} already", m.id));
    }
    let kind_of = |id: &str| masses.iter().find(|m| m.id == id).map(|m| m.kind);
    let caverns: Vec<Cavern> = caves.iter().map(|m| cavern_of(m)).collect();
    let (mut connections, mut shafts, mut joins) = (vec![], vec![], vec![]);
    for k in marks {
        match (kind_of(&k.from.mass), kind_of(&k.to.mass)) {
            (Some(MassType::Cave), Some(MassType::Cave)) => match way_of(k.kind, k.from.at, k.to.at) {
                Between::Passage(style) => connections.push(Connection {
                    from: k.from.mass.clone(),
                    to: k.to.mass.clone(),
                    style,
                }),
                Between::Shaft => shafts.push(k),
            },
            (Some(MassType::Cave), Some(_)) | (Some(_), Some(MassType::Cave)) => joins.push(k),
            _ => {}
        }
    }
    let asked = Description {
        net: net.to_string(),
        seed,
        density,
        caverns: caverns.clone(),
        connections,
    };
    let made = plan(dig.land, t, &asked)?()?;
    let made = dig.lay_rough(t, net, made)?;
    for k in &shafts {
        let [a, b] = [k.from.at, k.to.at];
        let (low, high) = (a[1].min(b[1]) - SHAFT_PAST_FT, a[1].max(b[1]) + SHAFT_PAST_FT);
        let at = [(a[0] + b[0]) / 2.0, (low + high) / 2.0, (a[2] + b[2]) / 2.0];
        let shape = Shape::Cylinder {
            radius: SHAFT_FT / 2.0,
            half: (high - low) / 2.0,
        };
        let air = cuts(t, &[Piece::new(shape, at)], false);
        apart(dig.land, net, &air)?;
        let mut cols = air_of(dig.land, net);
        open(&mut cols, air);
        dig.air(net, cols)?;
    }
    for (c, m) in caverns.iter().zip(&caves) {
        let mut point = json!({"id": c.id, "net": net, "at": c.at, "mass": m.id});
        if let Some(space) = &m.space {
            point["space"] = json!(space);
        }
        if let Value::Object(r) = point {
            dig.row(POINT, &c.id, Some(r))?;
        }
    }
    let shapes: Vec<Value> = caverns
        .iter()
        .map(|c| json!({"mass": c.id, "shape": c.shape}))
        .collect();
    let said = json!({
        "net": net,
        "caverns": shapes,
        "passages": made["passages"],
        "shafts": shafts.iter().map(|k| &k.id).collect::<Vec<_>>(),
        "warnings": made["warnings"],
    });
    Ok(Drafted { said, joins })
}
