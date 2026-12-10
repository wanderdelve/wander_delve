use serde_json::Value;

use super::bodies::{Bodies, BodyDef};
use super::math::{hash_at, hypot, js_round, to_int32};
use super::recipe::resolve_recipe_value;

/// A fixture from testdata.
pub(super) fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The sample bodies the fixtures use, from testdata/characters/bodies.
pub(super) fn sample_bodies() -> Bodies {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters/bodies");
    let mut bodies = Bodies::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .trim_end_matches(".body.json")
            .to_string();
        bodies.insert(
            name,
            BodyDef::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        );
    }
    bodies
}

/// A fixture number, NaN where the old client's was not a number (null in JSON).
pub(super) fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// Whether two numbers match within `tol` of the larger's size, NaN matching NaN.
pub(super) fn near(a: f64, b: f64, tol: f64) -> bool {
    (a.is_nan() && b.is_nan()) || (a - b).abs() <= tol * a.abs().max(b.abs()).max(1.0)
}

/// Sums weighted by place, as the fixture's script makes them, leaving out what isn't a number.
pub(super) fn sum(values: impl Iterator<Item = f64>, width: usize) -> f64 {
    values
        .enumerate()
        .filter(|(_, v)| !v.is_nan())
        .map(|(i, v)| (((i / width) % 97) + 1) as f64 * v)
        .sum()
}

/// The fixtures' random numbers: a Park-Miller generator from a seed.
pub(super) fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = (s * 16807) % 2147483647;
        s as f64 / 2147483647.0
    }
}

/// Whether two JSON values match, numbers within a hair.
pub(super) fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-12 * x.abs().max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn recipes_resolve_to_the_looks_the_old_client_picks() {
    let bodies = sample_bodies();
    let looks = fixture("character-looks.json");
    for case in looks["looks"].as_array().unwrap() {
        let mut random = lcg(case["seed"].as_u64().unwrap());
        let got = Value::Object(resolve_recipe_value(&case["recipe"], &bodies, &mut random));
        assert!(
            close(&got, &case["look"]),
            "{}:\n got {got}\nwant {}",
            case["name"],
            case["look"]
        );
    }
}

#[test]
fn numbers_follow_javascripts_rules() {
    assert_eq!(js_round(2.5), 3.0);
    assert_eq!(js_round(-2.5), -2.0);
    assert_eq!(js_round(0.49999999999999994), 0.0);
    assert_eq!(to_int32(4294967296.0 + 5.0), 5);
    assert_eq!(to_int32(2147483648.0), i32::MIN);
    assert_eq!(to_int32(f64::NAN), 0);
    assert_eq!(hypot(&[3.0, 4.0]), 5.0);
    assert_eq!(hypot(&[0.0, 0.0, 0.0]), 0.0);
    // Values the old client's hashAt gives.
    assert_eq!(hash_at(&[0.0, 0.0, 0.0], 0), 0.0);
    assert_eq!(hash_at(&[1.234, -5.6, 7.001], 31), 0.4301459363196045);
    assert_eq!(hash_at(&[3.0, -2.0], 7919 * 3 + 17 + 1), 0.8508731173351407);
    assert_eq!(hypot(&[0.3, -1.7, 2.9]), 3.374907406137241);
    assert_eq!(hypot(&[1e-3, 7.0, 0.1]), 7.000714320696139);
}
