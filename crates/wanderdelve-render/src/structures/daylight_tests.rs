//! The day in structures, held to what the old client makes of the same plans
//! (testdata/structure-daylight.json, from the cluster's tmp/stock-packages/daylight.mjs), but for
//! the light each level keeps, which is more than the old client's (OLD_SHARES).

use serde_json::Value;
use wanderdelve_ground::{Structure, prepare};

use super::daylight::Daylight;

/// The old client's share of the sky for each light level and outside, and ours: we keep more.
const OLD_SHARES: [(f64, f64); 5] = [(0.0, 0.0), (0.05, 0.2), (0.15, 0.35), (0.45, 0.6), (1.0, 1.0)];

/// Our share for the old client's.
fn ours(old: f64) -> f64 {
    let found = OLD_SHARES.iter().find(|(o, _)| (o - old).abs() < 1e-9);
    found.unwrap_or_else(|| panic!("no level keeps {old}")).1
}

/// Our spill's strength for the old client's: the same two spaces' shares, as ours, apart.
fn our_spill(old: f64) -> f64 {
    let pairs = OLD_SHARES
        .iter()
        .flat_map(|a| OLD_SHARES.iter().map(move |b| (a, b)));
    let (a, b) = pairs
        .filter(|(a, b)| a.0 > b.0)
        .find(|(a, b)| ((a.0 - b.0) * 2.5 - old).abs() < 0.006)
        .unwrap_or_else(|| panic!("no two levels spill {old}"));
    ((a.1 - b.1) * 2.5 * 100.0).round() / 100.0
}

pub(super) fn expected() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/structure-daylight.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Each structure the fixture has, by name.
pub(super) fn plans(expected: &Value) -> Vec<(String, Structure)> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut out: Vec<(String, Structure)> = file["structures"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                crate::structures::themes::stock_worn(serde_json::from_value(v.clone()).unwrap()),
            )
        })
        .collect();
    out.push((
        "rooms".into(),
        crate::structures::themes::stock_worn(
            serde_json::from_value(expected["rooms_structure"].clone()).unwrap(),
        ),
    ));
    out
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap_or(f64::NEG_INFINITY))
        .collect()
}

#[test]
fn the_day_in_each_structure_is_the_old_clients() {
    let expected = expected();
    for (name, plan) in plans(&expected) {
        let want = &expected[&name];
        let prepared = prepare(&plan);
        for c in want["covers"].as_array().unwrap() {
            let at = floats(&c["at"]);
            let top = c["top"].as_f64().unwrap_or(f64::NEG_INFINITY);
            let got = prepared.cover_at(at[0], at[1]);
            assert!(
                (got - top).abs() < 1e-9 || got == top,
                "{name}: over {at:?}: {got} vs {top}"
            );
        }
        let day = Daylight::of(&prepared).unwrap();
        let cells = &want["cells"];
        assert_eq!(day.origin.to_vec(), floats(&cells["origin"]), "{name}");
        assert_eq!(
            day.size.map(|n| n as f64).to_vec(),
            floats(&cells["size"]),
            "{name}"
        );
        let over: Vec<f32> = floats(&cells["over"]).into_iter().map(|v| v as f32).collect();
        assert_eq!(day.over, over, "{name}");
        let dist: Vec<f32> = floats(&cells["dist"]).into_iter().map(|v| v as f32).collect();
        let wrong = day.dist.iter().zip(&dist).filter(|(a, b)| a != b).count();
        assert_eq!(wrong, 0, "{name}: {wrong} cells of {}", dist.len());
        for s in want["samples"].as_array().unwrap() {
            let (at, way) = (floats(&s["at"]), floats(&s["way"]));
            let got = day.at([at[0], at[1], at[2]], [way[0], way[1], way[2]]);
            let want = s["day"].as_f64().unwrap();
            assert!(
                (got - want).abs() < 1e-6,
                "{name}: day at {at:?} facing {way:?}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn each_structures_spaces_indoor_light_and_spills_are_the_old_clients() {
    use super::ambient::{Ambient, Open, SPILL_COLOR, spaces, spills};
    let expected = expected();
    for (name, plan) in plans(&expected) {
        let want = &expected[&name];
        let got: Vec<Value> = spaces(&plan)
            .into_iter()
            .map(|s| {
                serde_json::json!({
                    "floor": s.floor,
                    "room": s.room,
                    "level": s.level,
                    "share": s.share,
                    "open": s.open.map(|o| if o == Open::Outdoors { "outdoors" } else { "aperture" }),
                })
            })
            .collect();
        let spaces_want = want["spaces"].as_array().unwrap();
        assert_eq!(got.len(), spaces_want.len(), "{name}");
        for (g, w) in got.iter().zip(spaces_want) {
            for key in ["floor", "room", "level", "open"] {
                assert_eq!(g[key], w[key], "{name}: {key} of {w}");
            }
            assert_eq!(g["share"].as_f64(), w["share"].as_f64().map(ours), "{name}: {w}");
        }
        let ambient = Ambient::of(&plan);
        for s in want["samples"].as_array().unwrap() {
            let (at, way) = (floats(&s["at"]), floats(&s["way"]));
            let got = ambient.at([at[0], at[1], at[2]], [way[0], way[1], way[2]]);
            assert_eq!(
                got,
                ours(s["indoor"].as_f64().unwrap()),
                "{name}: indoor at {at:?} facing {way:?}"
            );
        }
        let got = spills(&plan);
        let want = want["spills"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{name}: {got:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(g.point.to_vec(), floats(&w["point"]), "{name}");
            assert!(
                (g.radius - w["light"]["radius"].as_f64().unwrap()).abs() < 1e-9,
                "{name}"
            );
            assert_eq!(
                g.strength,
                our_spill(w["light"]["strength"].as_f64().unwrap()),
                "{name}"
            );
            assert_eq!(w["light"]["color"], SPILL_COLOR);
            assert_eq!(w["light"]["motion"], "day");
        }
    }
}
