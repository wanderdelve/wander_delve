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

#[test]
fn a_packages_colorations_join_a_body_worn_only_where_named_with_the_patterns_they_bring() {
    let mut body = BodyDef::from_value(&json!({
        "skeleton": "quadruped",
        "patterns": {"standard": {"areas": {}}},
        "colorations": [{"name": "wild", "pattern": "standard", "colors": {}}]
    }));
    let record = json!({
        "patterns": {
            "blotched": {"areas": {"coat": {"color": "coat", "marks": [{"kind": "patches", "color": "blotch"}]}}},
            "standard": {"areas": {"coat": "belly"}}
        },
        "colorations": [
            {"name": "grey-touched", "pattern": "blotched", "weight": 5, "colors": {"blotch": "#94928a"}},
            {"name": "moss", "pattern": "standard", "colors": {}},
            {"name": "wild", "pattern": "standard", "colors": {}},
            {"name": "lost", "pattern": "nowhere", "colors": {}},
            {"name": "bare", "colors": {}},
            {"pattern": "standard", "colors": {}}
        ]
    });
    let left_out = body.add_colorations(record.as_object().unwrap());
    assert_eq!(
        left_out,
        [
            "pattern standard: the body has one of that name",
            "coloration wild: the body has one of that name",
            "coloration lost: the body has no pattern nowhere",
            "coloration bare: it names no pattern",
            "a coloration without a name",
        ]
    );
    assert_eq!(
        body.patterns["standard"],
        json!({"areas": {}}),
        "a body's own pattern stays"
    );
    assert!(body.patterns.contains_key("blotched"));
    let added: Vec<(&str, &Value)> = body.colorations[1..]
        .iter()
        .map(|c| (c["name"].as_str().unwrap(), &c["weight"]))
        .collect();
    assert_eq!(added, [("grey-touched", &json!(0)), ("moss", &json!(0))]);
}
