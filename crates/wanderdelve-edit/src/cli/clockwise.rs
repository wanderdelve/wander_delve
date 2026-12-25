//! Which way the commands count turns: clockwise from above, for everything they place or face.
//! Structures keep their turns that way. Objects, slabs, units, arrivals, Linkstones, portals and
//! caves' headings keep theirs the other way round, as the game turns them, so the commands count
//! those the other way as they read and print them.

use std::f64::consts::TAU;

use serde_json::{Map, Value};

/// Turn `deg`, counted the other way round, from 0 up to 360.
pub(super) fn degrees(deg: f64) -> f64 {
    let turned = (-deg).rem_euclid(360.0);
    if turned >= 360.0 - 1e-9 { 0.0 } else { turned }
}

/// Facing `yaw` in radians, counted the other way round.
pub(super) fn radians(yaw: f64) -> f64 {
    if yaw == 0.0 { 0.0 } else { -yaw }
}

/// Each object `v` is, or each in it where it's a list, changed by `f`.
fn each(v: &mut Value, f: &impl Fn(&mut Map<String, Value>)) {
    match v {
        Value::Object(o) => f(o),
        Value::Array(list) => list.iter_mut().for_each(|v| each(v, f)),
        _ => {}
    }
}

/// Number `key` of `o`, where it has one, changed by `f`.
fn number(o: &mut Map<String, Value>, key: &str, f: impl Fn(f64) -> f64) {
    if let Some(n) = o.get(key).and_then(Value::as_f64) {
        o.insert(key.into(), Value::from(f(n)));
    }
}

/// Placed objects as they're printed: their turns and spins clockwise.
pub(super) fn objects(mut v: Value) -> Value {
    each(&mut v, &|o| {
        number(o, "turn", degrees);
        number(o, "spin", degrees);
    });
    v
}

/// Slabs as they're printed: their yaws clockwise. A slab's yaw runs from -180 to 180.
pub(super) fn slabs(mut v: Value) -> Value {
    each(&mut v, &|o| {
        if let Some(yaw) = o.get_mut("turn").and_then(|t| t.get_mut(0))
            && let Some(n) = yaw.as_f64()
        {
            *yaw = Value::from(if n == 0.0 { 0.0 } else { -n });
        }
    });
    v
}

/// Units as they're printed: the ways they face, in degrees, clockwise.
pub(super) fn units(mut v: Value) -> Value {
    each(&mut v, &|o| number(o, "yaw", degrees));
    v
}

/// Arrivals, Linkstones and portals as they're printed: the ways they and those arriving face, in
/// radians from 0 to a whole turn, clockwise.
pub(super) fn facings(mut v: Value) -> Value {
    let round = |yaw: f64| {
        let turned = ((TAU - yaw.rem_euclid(TAU)) * 1e9).round() / 1e9;
        if turned >= TAU - 1e-9 { 0.0 } else { turned }
    };
    each(&mut v, &|o| {
        number(o, "yaw", round);
        number(o, "arrive", round);
    });
    v
}

/// What a template stamped as it's printed: its objects' and slabs' turns clockwise.
pub(super) fn stamped(mut v: Value) -> Value {
    for (key, turned) in [("objects", objects as fn(Value) -> Value), ("slabs", slabs)] {
        if let Some(part) = v.get_mut(key) {
            *part = turned(part.take());
        }
    }
    v
}

/// Unit changes as they're given: a yaw among them clockwise.
pub(super) fn unit_changes(mut changes: Map<String, Value>) -> Map<String, Value> {
    number(&mut changes, "yaw", degrees);
    changes
}

/// A slab drawn as it's given: a floor's yaw clockwise.
pub(super) fn drawn(mut shape: Value) -> Value {
    if let Some(o) = shape
        .as_object_mut()
        .filter(|o| o.get("shape").and_then(Value::as_str) == Some("floor"))
    {
        number(o, "yaw", |yaw| if yaw == 0.0 { 0.0 } else { -yaw });
    }
    shape
}

/// A cave operation as it's given: the headings it takes clockwise. An entrance, a stamp and a
/// join's way take `yaw`, changing an entrance takes it among its `fields`, and roughing out takes
/// each cavern's.
pub(super) fn cave_op(mut op: Value) -> Value {
    let Some(o) = op.as_object_mut() else {
        return op;
    };
    match o.get("op").and_then(Value::as_str) {
        Some("caveEntrance" | "caveStamp" | "caveJoin") => number(o, "yaw", degrees),
        Some("caveSet") => {
            if let Some(fields) = o.get_mut("fields").and_then(Value::as_object_mut) {
                number(fields, "yaw", degrees);
            }
        }
        Some("caveRoughOut") => {
            if let Some(caverns) = o.get_mut("caverns") {
                each(caverns, &|c| number(c, "yaw", degrees));
            }
        }
        _ => {}
    }
    op
}

/// What a cave operation says, as it's printed: the networks' entrances' headings clockwise.
pub(super) fn caves(mut v: Value) -> Value {
    each(&mut v, &|net| {
        if let Some(entrances) = net.get_mut("entrances") {
            each(entrances, &|e| number(e, "yaw", degrees));
        }
    });
    v
}

/// Entrances as they're printed: their headings clockwise.
pub(super) fn entrances(mut v: Value) -> Value {
    each(&mut v, &|e| number(e, "yaw", degrees));
    v
}
