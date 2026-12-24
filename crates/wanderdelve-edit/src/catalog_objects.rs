//! A built object's shape and solid, following world/builtObjects.js and solid.js.
//! Keep art in the recipe. Play reads the footprint and collision pieces directly.
use crate::catalog_definitions::Fields;
use crate::object_parts::corners_round as corners;
use serde_json::{Value, json};
use std::f64::consts::PI;
use wanderdelve_ground::convex_hull;
use wanderdelve_ground::{ObjectSolid, PlacedSolid, SolidPlacement, SolidRecipe};
use wanderdelve_render::objects::{
    Catalogue, lofi::lofi_recipe, primitives::TYPES, recipe::Recipe, tubes::unpack_tube,
};

type Ring = Vec<[f64; 2]>;

fn within([x, y, z]: [f64; 3]) -> bool {
    x.hypot(z) <= 128.000001 && y.abs() <= 512.000001
}
fn color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}
fn round(v: f64) -> f64 {
    (v * 100.).round() / 100.
}

/// Convex hulls are counterclockwise. An edge with the other hull entirely outside
/// it separates the two, so an arch's posts leave a gap.
fn apart(a: &Ring, b: &Ring) -> bool {
    a.iter().zip(a.iter().cycle().skip(1)).any(|(p, q)| {
        b.iter()
            .all(|v| (q[0] - p[0]) * (v[1] - p[1]) - (q[1] - p[1]) * (v[0] - p[0]) < -1e-9)
    })
}

fn footprint(parts: Vec<Ring>, through: bool) -> Value {
    let (mut x, mut z, mut radius) = (0.0_f64, 0.0_f64, 0.0_f64);
    for [u, v] in parts.iter().flatten() {
        x = x.max(u.abs());
        z = z.max(v.abs());
        radius = radius.max(u.hypot(*v));
    }
    if through || parts.is_empty() {
        return json!({"open":if radius==0.{1.}else{round(radius)}});
    }
    let mut groups: Vec<Vec<usize>> = vec![];
    for (i, a) in parts.iter().enumerate() {
        let mut joined = vec![i];
        for j in (0..groups.len()).rev() {
            if groups[j]
                .iter()
                .any(|&k| !apart(a, &parts[k]) && !apart(&parts[k], a))
            {
                joined.extend(groups.remove(j));
            }
        }
        groups.push(joined);
    }
    if groups.len() > 1 {
        let rings: Vec<_> = groups
            .iter()
            .map(|g| {
                let points: Ring = g.iter().flat_map(|&i| parts[i].iter().copied()).collect();
                convex_hull(&points)
                    .into_iter()
                    .map(|p| p.map(round))
                    .collect::<Ring>()
            })
            .collect();
        json!({"outlines":rings})
    } else if PI * radius * radius <= 4. * x * z {
        json!({"circle":round(radius)})
    } else {
        json!({"rect":[round(2.*x),round(2.*z)]})
    }
}

fn shape(recipe: &Recipe, r: &Fields) -> Result<(Value, f64, Value), String> {
    let mut parts = vec![];
    let mut height = 0.0_f64;
    let mut pieces = vec![];
    let mut add = |points: &[[f64; 3]]| {
        if points.iter().any(|p| p[1] < 7.) {
            parts.push(convex_hull(
                &points.iter().map(|[x, _, z]| [*x, *z]).collect::<Ring>(),
            ));
        }
    };
    let through = r.get("walkThrough") == Some(&Value::Bool(true));
    for (i, p) in recipe.pieces.iter().enumerate() {
        let raw = &r["pieces"][i];
        let bounds = corners(p, [0.; 3], p.size);
        if !bounds.iter().copied().all(within) {
            return Err(format!("piece {i} extends beyond the object's reach"));
        }
        if !p.cut {
            for v in bounds {
                height = height.max(v[1]);
            }
        }
        if (through && recipe.blocks_sight == Some(false))
            || (!p.cut && raw["blocks"] == false)
            || matches!(p.kind.as_str(), "cloud" | "flowingSurface" | "leafset")
        {
            continue;
        }
        let mut piece = json!({"type":p.kind,"at":p.at,"turn":p.turn,"size":p.size});
        if let Some(t) = p.taper
            && t != 1.
        {
            piece["taper"] = json!(t);
        }
        if p.cut {
            piece["cut"] = json!(true);
        } else if p.kind == "tubes" {
            let aspect = p.aspect.unwrap_or(1.).max(1.);
            let reach = aspect / p.sides.map_or(1., |s| (PI / s as f64).cos());
            let mut keep = vec![];
            for tube in p.tubes.iter().flatten() {
                let mut low = vec![];
                let points = unpack_tube(tube).points;
                if points.iter().any(|v| 2. * v[3] * aspect >= 1.) {
                    keep.push(tube);
                }
                for [x, y, z, radius] in points {
                    let v = corners(p, [x, y, z], [2. * radius * reach; 3]);
                    if v.iter().any(|p| p[1] < 7.) {
                        low.extend(v);
                    }
                }
                add(&low);
            }
            if keep.is_empty() {
                continue;
            }
            piece = json!({"type":"tubes","at":p.at,"turn":p.turn,"tubes":keep});
            for k in ["sides", "aspect"] {
                if !raw[k].is_null() {
                    piece[k] = raw[k].clone();
                }
            }
        } else if p.kind != "cards" {
            add(&bounds);
        }
        if let Some(repeat) = raw.get("repeat") {
            piece["repeat"] = repeat.clone();
        }
        pieces.push(piece);
    }
    let mut solid = json!({"pieces":pieces});
    for key in ["walkThrough", "lowBlocking", "blocksSight", "sightCuts"] {
        if let Some(v) = r.get(key) {
            solid[key] = v.clone();
        }
    }
    Ok((footprint(parts, through), round(height), solid))
}

pub fn prepare_object(r: &mut Fields, before: Option<&Fields>) -> Result<(), String> {
    let recipe: Recipe = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
    if recipe.palette.is_empty() || recipe.palette.iter().any(|s| !color(&s.color)) {
        return Err("give a palette of #rrggbb colours".into());
    }
    if !(1..=32).contains(&recipe.pieces.len()) || recipe.pieces.iter().all(|p| p.cut) {
        return Err("give 1 to 32 pieces, at least one solid".into());
    }
    if let Some(l) = &recipe.light
        && (!color(&l.color)
            || l.radius <= 0.
            || l.radius > 150.
            || l.strength <= 0.
            || l.strength > 4.
            || l.also.len() > 7
            || !within(l.at)
            || !l.also.iter().copied().all(within))
    {
        return Err(
            "a light needs a colour, radius up to 150 ft, strength up to 4 and up to eight points".into(),
        );
    }
    if !(0.0..=0.3).contains(&recipe.color_vary) || recipe.size.is_some_and(|[lo, hi]| lo <= 0. || hi < lo) {
        return Err("invalid size or colour variation".into());
    }
    for (i, p) in recipe.pieces.iter().enumerate() {
        let primitive = TYPES.contains(&p.kind.as_str());
        if (!primitive
            && !["tubes", "cards", "cloud", "flowingSurface", "leafset", "polygon"]
                .contains(&p.kind.as_str()))
            || p.cut && !primitive
            || p.color >= recipe.palette.len()
            || p.size.iter().any(|&v| v <= 0.)
            || p.sides.is_some_and(|n| !(3..=64).contains(&n))
        {
            return Err(format!("invalid shape, size or palette index on piece {i}"));
        }
    }
    // A step with no piece repeated, or a piece marked without a step, just doesn't repeat.
    if let Some(step) = recipe.step
        && !(0.25..=128.).contains(&step.iter().map(|v| v * v).sum::<f64>().sqrt())
    {
        return Err("a repeating object's step is a quarter foot to 128 ft".into());
    }
    if let Some(ladder) = r.get("ladder") {
        let spots: wanderdelve_source::placements::Spots = serde_json::from_value(ladder.clone())
            .map_err(|e| format!("a ladder gives its foot and top spots: {e}"))?;
        if let Some(problem) = spots.problem() {
            return Err(problem);
        }
    }
    // A metadata, palette or lighting edit leaves existing baked geometry alone.
    let keys = [
        "pieces",
        "walkThrough",
        "lowBlocking",
        "blocksSight",
        "sightCuts",
        "height",
        "solid",
        "footprint",
    ];
    if before.is_some_and(|old| old.contains_key("solid") && keys.iter().all(|k| old.get(*k) == r.get(*k))) {
        return Ok(());
    }
    let (footprint, height, solid) = shape(&recipe, r)?;
    let parsed: SolidRecipe = serde_json::from_value(solid.clone()).map_err(|e| e.to_string())?;
    if !ObjectSolid::from_recipe(&parsed).planes_finite() {
        return Err("invalid solid".into());
    }
    r.insert("footprint".into(), footprint);
    r.insert("height".into(), json!(height));
    r.insert("solid".into(), solid);
    Ok(())
}

/// Draw and stand on the same recipes that play uses, without opening a Land.
pub fn object_details(r: &Fields, [x, z]: [f64; 2], wears: &Catalogue) -> Result<Value, String> {
    let recipe: Recipe = serde_json::from_value(json!(r)).map_err(|e| e.to_string())?;
    let solid: SolidRecipe =
        serde_json::from_value(r.get("solid").cloned().ok_or("no solid")?).map_err(|e| e.to_string())?;
    let made = ObjectSolid::from_recipe(&solid);
    let placed = PlacedSolid::new(
        &made,
        SolidPlacement {
            scale: 1.,
            through: solid.walk_through,
            ..Default::default()
        },
    );
    let triangles = |r: &Recipe| wears.triangles(r);
    Ok(
        json!({"parts":made.part_count(),"footholds":placed.footholds(x,z,50f64.to_radians().tan()),
        "triangles":triangles(&recipe),"lofiTriangles":lofi_recipe(&recipe).as_ref().map(triangles)}),
    )
}
