//! Body bases (bodybase.go): the rules a humanoid origin's looks keep to, the person base under
//! the origin's own look. A look made or changed outside the character builder is brought inside
//! its origin's base as the character enters.

use serde_json::{Map, Value};

use crate::classes::Origin;

/// The base every humanoid origin's own look goes over.
pub fn person_base() -> Map<String, Value> {
    serde_json::from_str(include_str!("../../../data/stock/person-base.json")).expect("the person base reads")
}

/// The origin's body base, or None for an origin whose body isn't humanoid.
pub fn base_of(o: &Origin) -> Option<Map<String, Value>> {
    if o.body != "humanoid" {
        return None;
    }
    let mut base = person_base();
    for (key, rule) in &o.look {
        if key != "colors" {
            base.insert(key.clone(), rule.clone());
        }
    }
    if let Some(colors) = o.look.get("colors").filter(|c| c.is_object()) {
        base.insert("colors".into(), colors.clone());
    }
    Some(base)
}

/// A humanoid look brought inside its origin's base, so a character made or changed outside the
/// builder still looks like its origin. A look that isn't humanoid, or an origin with no base,
/// stays as it is.
pub fn within_base(look: &Value, origin: Option<&Origin>) -> Value {
    let (Some(base), Some(l)) = (origin.and_then(base_of), look.as_object()) else {
        return look.clone();
    };
    if l.get("body").is_some_and(|b| b != "humanoid") {
        return look.clone();
    }
    Value::Object(within(&base, l))
}

/// The look brought inside the base: each setting the base has a rule for is pinned, clamped into
/// its range or, when it isn't one the base lists, made the first it does. Jewelry and face
/// markings the base doesn't list are taken off.
pub fn within(base: &Map<String, Value>, look: &Map<String, Value>) -> Map<String, Value> {
    let mut out = look.clone();
    for (key, rule) in base {
        if key == "colors" {
            continue;
        }
        if key == "jewelry" || key == "face" {
            if let Some(allowed) = strings_of(rule) {
                out.insert(key.clone(), worn_of(out.get(key), &allowed));
            }
            continue;
        }
        if let Some(v) = within_rule(out.get(key), rule, false) {
            out.insert(key.clone(), v);
        }
    }
    let Some(rules) = base
        .get("colors")
        .and_then(Value::as_object)
        .filter(|r| !r.is_empty())
    else {
        return out;
    };
    let mut colors = out
        .get("colors")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (part, rule) in rules {
        if let Some(v) = within_rule(colors.get(part), rule, true) {
            colors.insert(part.clone(), v);
        }
    }
    out.insert("colors".into(), Value::Object(colors));
    out
}

/// A value brought inside a rule, or None for a rule that isn't one. Colors match whatever their
/// case.
fn within_rule(v: Option<&Value>, rule: &Value, color: bool) -> Option<Value> {
    match rule {
        Value::Number(_) | Value::String(_) => Some(rule.clone()),
        Value::Array(r) => {
            if let Some((lo, hi)) = range_of(r) {
                return Some(match v.and_then(Value::as_f64) {
                    Some(n) => number(n.clamp(lo, hi)),
                    None => number((lo + hi) / 2.0),
                });
            }
            let allowed = strings_of(rule)?;
            let s = v.and_then(Value::as_str).unwrap_or("");
            if allowed
                .iter()
                .any(|a| a == s || (color && a.eq_ignore_ascii_case(s)))
            {
                return Some(Value::String(s.to_string()));
            }
            Some(Value::String(allowed[0].clone()))
        }
        _ => None,
    }
}

fn number(n: f64) -> Value {
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}

/// A [low, high] rule's ends.
fn range_of(r: &[Value]) -> Option<(f64, f64)> {
    let [lo, hi] = r else { return None };
    let (lo, hi) = (lo.as_f64()?, hi.as_f64()?);
    Some((lo.min(hi), lo.max(hi)))
}

/// A list rule's strings.
fn strings_of(rule: &Value) -> Option<Vec<String>> {
    let r = rule.as_array().filter(|r| !r.is_empty())?;
    r.iter().map(|v| v.as_str().map(str::to_string)).collect()
}

/// The worn items the allowed list has.
fn worn_of(worn: Option<&Value>, allowed: &[String]) -> Value {
    let list = worn.and_then(Value::as_array).cloned().unwrap_or_default();
    Value::Array(
        list.into_iter()
            .filter(|v| v.as_str().is_some_and(|s| allowed.iter().any(|a| a == s)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    /// Numbers as Go reads them, all floats, so 4 and 4.0 are the same.
    fn floats(v: &Value) -> Value {
        match v {
            Value::Number(n) => number(n.as_f64().unwrap_or(0.0)),
            Value::Array(a) => Value::Array(a.iter().map(floats).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), floats(v))).collect()),
            _ => v.clone(),
        }
    }

    #[derive(Deserialize)]
    struct Case {
        what: String,
        base: Map<String, Value>,
        look: Map<String, Value>,
        want: Map<String, Value>,
    }

    #[test]
    fn brings_looks_inside_the_base_as_the_builder_does() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../testdata/body-base-cases.json")).unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            let got = within(&c.base, &c.look);
            assert_eq!(
                floats(&Value::Object(got)),
                floats(&Value::Object(c.want)),
                "{}",
                c.what
            );
        }
    }

    #[test]
    fn an_origins_look_goes_over_the_person_base() {
        let mut o = Origin {
            body: "humanoid".into(),
            ..Origin::default()
        };
        o.look = json!({"height": [3.0, 4.0], "tail": "reptile", "colors": {"skin": ["#3a6a3a"]}})
            .as_object()
            .unwrap()
            .clone();
        let base = base_of(&o).unwrap();
        assert_eq!(
            (base["height"].clone(), base["tail"].clone()),
            (json!([3.0, 4.0]), json!("reptile"))
        );
        assert_eq!(base["ears"], "round");
        assert!(base["colors"].is_object());
        assert_eq!(person_base()["tail"], "none", "the person base is untouched");
        o.body = "wolf".into();
        assert!(base_of(&o).is_none());
    }

    #[test]
    fn a_look_that_isnt_humanoid_or_isnt_one_stays() {
        let o = Origin {
            body: "humanoid".into(),
            ..Origin::default()
        };
        let wolf = json!({"body": "wolf", "height": 3.0});
        assert_eq!(within_base(&wolf, Some(&o)), wolf);
        assert_eq!(within_base(&json!("not a look"), Some(&o)), json!("not a look"));
        assert_eq!(within_base(&json!({"height": 9.0}), None), json!({"height": 9.0}));
        assert_ne!(
            within_base(&json!({"height": 9.0}), Some(&o))["height"],
            json!(9.0)
        );
    }
}
