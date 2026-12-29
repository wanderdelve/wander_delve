//! Drafting a flow's cave masses into a cave network: each mass becomes a cavern filling it, in the
//! shape it names or one picked for its size, and each marking between two becomes a way between
//! them by its kind. A marking from a cave mass to a structure's becomes a join from the drafted
//! structure's doorway, and one to a surface mass a join opening onto it. Each cavern is kept as a
//! cave point named for its mass, with the mass's graph space.

use serde_json::{Value, json};

use crate::Editing;
use crate::cave_air::open;
use crate::cave_caverns::{Cavern, KINDS, SIZE_FT};
use crate::cave_joins::{Make, Start, Way, lay, next_id};
use crate::cave_ops::{ENTRY, POINT, air_of, apart, cuts, only, plan, slug};
use crate::cave_rough::{Connection, Description};
use crate::cave_route::Style;
use crate::cave_shapes::{Piece, Shape};
use crate::masses::{Mark, MarkKind, Mass, MassType};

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

impl Editing {
    /// Drafts the open flow's cave masses into new network `net`, as `caveDraft` asks: what it made,
    /// and what it couldn't.
    pub(crate) fn draft_caves(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["net", "seed", "density"])?;
        let net = op["net"]
            .as_str()
            .ok_or("give net, a new network's name")?
            .to_string();
        slug(&net)?;
        let seed = op
            .get("seed")
            .map_or(Some(1), Value::as_i64)
            .ok_or("give seed, a whole number")?;
        let density = op
            .get("density")
            .map_or(Some(0.3), Value::as_f64)
            .filter(|d| (0.0..=1.0).contains(d))
            .ok_or("give density, 0 to 1")?;
        let land = &self.package.lands[&self.land];
        if land.caves.get(&net).is_some() {
            return Err(format!(
                "there's a cave {net} already: draft into a new one, or take {net} away first"
            ));
        }
        let masses = self.masses()?;
        let marks = self.marks()?;
        let caves: Vec<&Mass> = masses.iter().filter(|m| m.kind == MassType::Cave).collect();
        if caves.is_empty() {
            return Err("there are no cave masses to draft".into());
        }
        let land = &self.package.lands[&self.land];
        if let Some(m) = caves
            .iter()
            .find(|m| land.records.get(POINT, &m.id).is_some() || land.records.get(ENTRY, &m.id).is_some())
        {
            return Err(format!("there's a cave point or entrance {} already", m.id));
        }
        let kind_of = |id: &str| masses.iter().find(|m| m.id == id).map(|m| m.kind);
        let caverns: Vec<Cavern> = caves.iter().map(|m| cavern_of(m)).collect();
        let (mut connections, mut shafts, mut joins, mut unsettled) = (vec![], vec![], vec![], vec![]);
        for k in &marks {
            let kinds = (kind_of(&k.from.mass), kind_of(&k.to.mass));
            match kinds {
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
            net: net.clone(),
            seed,
            density,
            caverns: caverns.clone(),
            connections,
        };
        let made = self.dig(|dig, t| {
            let made = plan(dig.land, t, &asked)?()?;
            let said = dig.lay_rough(t, &net, made)?;
            for k in &shafts {
                let [a, b] = [k.from.at, k.to.at];
                let (low, high) = (a[1].min(b[1]) - SHAFT_PAST_FT, a[1].max(b[1]) + SHAFT_PAST_FT);
                let at = [(a[0] + b[0]) / 2.0, (low + high) / 2.0, (a[2] + b[2]) / 2.0];
                let shape = Shape::Cylinder {
                    radius: SHAFT_FT / 2.0,
                    half: (high - low) / 2.0,
                };
                let air = cuts(t, &[Piece::new(shape, at)], false);
                apart(dig.land, &net, &air)?;
                let mut cols = air_of(dig.land, &net);
                open(&mut cols, air);
                dig.air(&net, cols)?;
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
            Ok(said)
        })?;
        let mut joined = Vec::new();
        for k in joins {
            match self.draft_join(k, &kind_of) {
                Ok(id) => joined.push(json!({"mark": k.id, "join": id})),
                Err(why) => unsettled.push(json!({"mark": k.id, "why": why})),
            }
        }
        let shapes: Vec<Value> = caverns
            .iter()
            .map(|c| json!({"mass": c.id, "shape": c.shape}))
            .collect();
        Ok(json!({
            "net": net,
            "caverns": shapes,
            "passages": made["passages"],
            "shafts": shafts.iter().map(|k| &k.id).collect::<Vec<_>>(),
            "joins": joined,
            "unsettled": unsettled,
            "warnings": made["warnings"],
        }))
    }

    /// Lays a join for marking `k` between a cave mass and another kind: from the doorway of the
    /// structure standing where its structure end is, or opening onto its surface end. Its id.
    fn draft_join(&mut self, k: &Mark, kind_of: &dyn Fn(&str) -> Option<MassType>) -> Result<String, String> {
        let cave_first = kind_of(&k.from.mass) == Some(MassType::Cave);
        let (cave, other) = if cave_first {
            (&k.from, &k.to)
        } else {
            (&k.to, &k.from)
        };
        let start = match kind_of(&other.mass) {
            Some(MassType::Surface) if matches!(k.kind, MarkKind::Hole | MarkKind::Ladder) => {
                return Err("a shaft up to the open isn't drafted: cut it with caveBrush".into());
            }
            Some(MassType::Surface) => (Start::Open { at: other.at }, Way::To(cave.at)),
            _ => {
                let [x, _, z] = other.at;
                let standing = self.terrain.structures().into_iter().find(|(p, plan)| {
                    let placed = wanderdelve_ground::place(
                        std::sync::Arc::new(wanderdelve_ground::prepare(plan)),
                        p.at,
                        p.turn,
                    );
                    placed.in_footprint(x, z)
                        || placed
                            .doorways()
                            .iter()
                            .any(|d| (d.at[0] - x).hypot(d.at[2] - z) < 4.0)
                });
                let (p, _) = standing.ok_or_else(|| {
                    format!(
                        "no structure stands at {}'s end in {}: draft the structures first",
                        k.id, other.mass
                    )
                })?;
                let door = Start::Door {
                    id: p.id.clone(),
                    at: Some(other.at),
                };
                (door, Way::Out)
            }
        };
        self.dig(|dig, t| {
            let id = next_id(dig.land);
            let join = lay(dig.land, t, &id, &start.0, start.1, &Make::default())?;
            dig.keep_join(t, &join)?;
            Ok(json!(id))
        })
        .map(|v| v.as_str().unwrap_or_default().to_string())
    }
}
