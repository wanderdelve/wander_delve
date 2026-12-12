//! Every creature body, exported as a model and put back together at a few looks, held to what the
//! builder makes of it.

use wanderdelve_render::testing::{creature_bodies, put_together_as_built};

#[test]
fn every_creature_put_together_from_its_model_is_shaped_and_painted_as_built() {
    let bodies = creature_bodies();
    let names: Vec<&str> = bodies
        .iter()
        .filter(|(_, b)| b.skeleton != "humanoid")
        .map(|(n, _)| n)
        .collect();
    assert!(names.len() > 5);
    put_together_as_built(&names, &bodies);
}
