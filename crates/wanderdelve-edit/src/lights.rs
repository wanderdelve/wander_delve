//! The placed lights on a Land that look like another, as JSON: where too many kinds of light meet
//! for each to be drawn as itself (`wanderdelve_render::lighting::crowding`).

use crate::details::Circle;
use serde_json::{Value, json};
use std::sync::Arc;
use wanderdelve_ground::Ground;
use wanderdelve_render::lighting::crowding::crowded;
use wanderdelve_world::World;

/// The lights within `circle` on Land `land` of `world` that look like another, and how many
/// lights are there.
pub fn lights(world: &World, land: &str, circle: Circle) -> anyhow::Result<Value> {
    let ground = Arc::new(Ground::of(world.source.clone(), land));
    let source = wanderdelve_render::views::with_objects(world, ground)?;
    let [x, z] = circle.at;
    let (found, count) = crowded(&*source, x, z, circle.radius);
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let listed: Vec<Value> = found
        .into_iter()
        .map(|c| {
            json!({
                "at": c.source.at.map(round),
                "object": c.object,
                "structure": c.structure,
                "caveMouth": c.object.is_none() && c.structure.is_none(),
                "color": c.source.color,
                "night": c.source.night,
                "kinds": c.kinds,
            })
        })
        .collect();
    Ok(json!({"land": land, "lights": count, "crowded": listed}))
}
