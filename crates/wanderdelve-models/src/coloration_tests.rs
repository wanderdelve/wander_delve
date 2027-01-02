use serde_json::{Value, json};

use super::bodies::{Bodies, BodyDef};
use super::look::Look;
use super::recipe::resolve_recipe_value;

/// A boar body with two colorations any look may pick and one worn only where named.
fn bodies(colorations: Value) -> Bodies {
    let mut bodies = Bodies::new();
    bodies.insert(
        "boar",
        BodyDef::from_value(&json!({"skeleton": "quadruped", "colorations": colorations})),
    );
    bodies
}

fn three() -> Value {
    json!([
        {"name": "wild", "pattern": "standard", "colors": {"coat": "#4a3a30"}},
        {"name": "grey-touched", "pattern": "standard", "weight": 0, "colors": {"coat": "#6a6a64"}},
        {"name": "black", "pattern": "standard", "weight": 2, "colors": {"coat": "#1a1818"}}
    ])
}

/// The coloration a recipe's look wears, with random numbers stepping evenly through 0 to 1.
fn picks(bodies: &Bodies, recipe: Value) -> Vec<String> {
    (0..50)
        .map(|i| {
            let mut n = f64::from(i) / 50.0;
            let mut random = move || {
                n = (n + 0.013) % 1.0;
                n
            };
            let look = resolve_recipe_value(&recipe, bodies, &|_, _| None, &mut random);
            look["coloration"].as_str().unwrap_or_default().to_string()
        })
        .collect()
}

#[test]
fn a_coloration_of_weight_zero_is_never_picked_at_random() {
    let picked = picks(&bodies(three()), json!({"body": "boar"}));
    assert!(picked.iter().all(|c| c != "grey-touched"), "{picked:?}");
    assert!(picked.iter().any(|c| c == "wild"));
    assert!(picked.iter().any(|c| c == "black"));
}

#[test]
fn a_look_that_names_a_coloration_of_weight_zero_wears_it() {
    let bodies = bodies(three());
    let picked = picks(&bodies, json!({"body": "boar", "coloration": "grey-touched"}));
    assert!(picked.iter().all(|c| c == "grey-touched"), "{picked:?}");
    let picked = picks(
        &bodies,
        json!({"body": "boar", "coloration": ["grey-touched", "wild"]}),
    );
    assert!(picked.iter().any(|c| c == "grey-touched"), "{picked:?}");
    assert!(picked.iter().any(|c| c == "wild"));
}

#[test]
fn a_body_whose_colorations_all_weigh_zero_wears_its_first() {
    let bodies = bodies(json!([
        {"name": "ash", "pattern": "standard", "weight": 0, "colors": {}},
        {"name": "soot", "pattern": "standard", "weight": 0, "colors": {}}
    ]));
    let picked = picks(&bodies, json!({"body": "boar"}));
    assert!(picked.iter().all(|c| c == "ash"), "{picked:?}");
}

#[test]
fn a_look_naming_no_coloration_is_painted_in_the_first_that_random_picks_can_land_on() {
    let bodies = bodies(json!([
        {"name": "grey-touched", "pattern": "standard", "weight": 0, "colors": {"skin": "#6a6a64"}},
        {"name": "wild", "pattern": "standard", "colors": {"skin": "#4a3a30"}}
    ]));
    let look = Look {
        body: "boar".into(),
        ..Look::default()
    };
    let colored = super::bodies::colored(&look, &bodies);
    let skin = colored.colors.iter().find(|(k, _)| k == "skin");
    assert_eq!(skin.map(|(_, v)| v.as_str()), Some("#4a3a30"));
}
