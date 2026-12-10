use super::sources::{Light, sources_of};
use crate::ground::tiles::PlacedObject;

fn fixture(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn placed_lights_shine_from_where_the_old_client_puts_them() {
    for case in fixture("lights.json").as_array().unwrap() {
        let light: Light = serde_json::from_value(case["light"].clone()).unwrap();
        let o = &case["object"];
        let f = |v: &serde_json::Value| v.as_f64().unwrap();
        let object = PlacedObject {
            kind: "built:lamp".into(),
            at: [f(&o["at"][0]), f(&case["y"]), f(&o["at"][1])],
            yaw: f(&o["yaw"]),
            scale: f(&o["scale"]),
            height: 1.0,
            looks: None,
            night: None,
        };
        let sources = sources_of(&object, &light, 1.0);
        let points = case["points"].as_array().unwrap();
        assert_eq!(sources.len(), points.len());
        for ((s, p), key) in sources.iter().zip(points).zip(case["keys"].as_array().unwrap()) {
            assert!(
                (0..3).all(|k| (s.at[k] - f(&p[k])).abs() < 1e-9),
                "{:?} {p}",
                s.at
            );
            assert_eq!(s.key(), key.as_str().unwrap());
            assert_eq!(s.radius, light.radius * object.scale);
        }
    }
}

#[test]
fn a_placements_own_night_setting_wins_over_its_kinds() {
    let light: Light = serde_json::from_value(serde_json::json!({
        "color": "#ffffff", "night": true, "radius": 10, "strength": 1, "at": [0, 1, 0]
    }))
    .unwrap();
    let mut object = PlacedObject {
        kind: "built:lamp".into(),
        at: [0.0; 3],
        yaw: 0.0,
        scale: 2.0,
        height: 1.0,
        looks: None,
        night: None,
    };
    assert!(sources_of(&object, &light, 1.0)[0].night);
    object.night = Some(false);
    let day = &sources_of(&object, &light, 0.5)[0];
    assert!(!day.night);
    assert_eq!(day.radius, 10.0, "scaled with the object and the setting");
}

#[test]
fn lights_see_the_ground_spots_the_old_client_says_past_hills_and_slabs() {
    use super::records::{Blocker, Reach, Spot, ground_record};
    let theirs = fixture("light-records.json");
    let slabs: Vec<wanderdelve_ground::Slab> = theirs["slabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| wanderdelve_ground::Slab::read(s.clone()).unwrap())
        .collect();
    let blockers: Vec<&dyn Blocker> = slabs.iter().map(|s| s as &dyn Blocker).collect();
    let height_at = |x: f64, z: f64| Some(10.0 * (x / 40.0).sin() + 6.0 * (z / 33.0).cos() + 0.02 * x);
    let (mut blocked, mut hidden_by_hills) = (0, 0);
    for case in theirs["lights"].as_array().unwrap() {
        let light: Reach = Reach {
            at: std::array::from_fn(|k| case["light"]["at"][k].as_f64().unwrap()),
            radius: case["light"]["radius"].as_f64().unwrap(),
        };
        let ours = ground_record(light, &blockers, &height_at);
        let g = &case["ground"];
        assert_eq!(
            (ours.i0, ours.j0),
            (g["i0"].as_i64().unwrap(), g["j0"].as_i64().unwrap())
        );
        assert_eq!(
            (ours.w, ours.h),
            (
                g["w"].as_u64().unwrap() as usize,
                g["h"].as_u64().unwrap() as usize
            )
        );
        let want: Vec<Spot> = g["bits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| if b == 1 { Spot::Seen } else { Spot::Hidden })
            .collect();
        let differ = ours.spots.iter().zip(&want).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{light:?}: {differ} spots differ");
        let open = ground_record(light, &[], &height_at);
        blocked += open.spots.iter().zip(&ours.spots).filter(|(a, b)| a != b).count();
        hidden_by_hills += ours.spots.iter().filter(|s| **s == Spot::Hidden).count();
    }
    assert!(blocked > 0, "the slabs are in the way of some");
    assert!(hidden_by_hills > 0);
}

#[test]
fn lights_get_the_channels_the_old_client_gives_them() {
    use super::channels::{Lit, assign_channels};
    let theirs = fixture("light-channels.json");
    let colors = &theirs["colors"];
    let color_of = |p: u8| {
        let c = colors.get(p.to_string())?;
        Some(std::array::from_fn(|k| c[k].as_f64().unwrap()))
    };
    let mut borrowed_any = false;
    for case in theirs["cases"].as_array().unwrap() {
        let lights: Vec<Lit> = case["lights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                let palette = l["palette"].as_u64().unwrap() as u8;
                Lit {
                    id: l["id"].as_str().unwrap().to_string(),
                    at: std::array::from_fn(|k| l["at"][k].as_f64().unwrap()),
                    radius: l["radius"].as_f64().unwrap(),
                    reach: l["reach"].as_f64(),
                    strength: l["strength"].as_f64().unwrap(),
                    palette,
                    color: color_of(palette).unwrap(),
                }
            })
            .collect();
        let before = case["before"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_string(),
                    p[1].as_u64().unwrap() as usize,
                )
            })
            .collect();
        let ours = assign_channels(&lights, &color_of, &before);
        let want: Vec<usize> = case["channels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap() as usize)
            .collect();
        assert_eq!(ours.channel, want);
        let borrowed: Vec<&str> = case["borrowed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_str().unwrap())
            .collect();
        let ours_borrowed: Vec<&str> = lights
            .iter()
            .zip(&ours.borrowed)
            .filter(|(_, b)| **b)
            .map(|(l, _)| l.id.as_str())
            .collect();
        let mut sorted = borrowed.clone();
        sorted.sort_unstable();
        let mut ours_sorted = ours_borrowed.clone();
        ours_sorted.sort_unstable();
        assert_eq!(ours_sorted, sorted);
        borrowed_any |= !borrowed.is_empty();
        let areas = case["areas"].as_object().unwrap();
        assert_eq!(ours.areas.len(), areas.len());
        for (key, channels) in areas {
            let (ax, az) = key.split_once(',').unwrap();
            let got = ours.areas[&(ax.parse().unwrap(), az.parse().unwrap())];
            let want: Vec<u8> = channels
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(got.to_vec(), want, "area {key}");
        }
    }
    assert!(borrowed_any, "some lights borrow");
}

#[test]
fn the_palette_flickers_pulses_and_waits_for_night_as_the_old_clients() {
    use super::palette::{Entry, dim, value};
    use super::sources::Motion;
    let theirs = fixture("light-palette.json");
    let entries: Vec<Entry> = theirs["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Entry {
            index: e["index"].as_u64().unwrap() as u8,
            color: crate::objects::build::linear(e["hex"].as_str().unwrap()).to_array(),
            motion: serde_json::from_value::<Motion>(e["motion"].clone()).unwrap(),
            night: e["night"].as_bool().unwrap(),
            variant: e["variant"].as_i64().unwrap(),
        })
        .collect();
    for case in theirs["cases"].as_array().unwrap() {
        let f = |k: &str| case[k].as_f64().unwrap();
        assert!((dim(f("dark")) - f("dim")).abs() < 1e-9);
        for (e, want) in entries.iter().zip(case["values"].as_array().unwrap()) {
            let got = value(
                e,
                f("now"),
                f("dark"),
                case["on"].as_bool().unwrap(),
                f("strength"),
            );
            for k in 0..4 {
                assert!(
                    (f64::from(got[k]) - want[k].as_f64().unwrap()).abs() < 1e-5,
                    "{e:?} at {case}: {got:?}"
                );
            }
        }
    }
}

#[test]
fn like_lights_share_a_palette_entry_and_the_last_is_shared_when_full() {
    use super::palette::{PALETTE, Palette};
    use super::sources::{Motion, Source};
    let source = |color: String| Source {
        at: [0.0; 3],
        radius: 10.0,
        strength: 1.0,
        color,
        motion: Motion::Steady,
        night: false,
        variant: 0,
    };
    let mut palette = Palette::default();
    assert_eq!(palette.entry_of(&source("#ff0000".into())).index, 1);
    assert_eq!(palette.entry_of(&source("#00ff00".into())).index, 2);
    assert_eq!(palette.entry_of(&source("#ff0000".into())).index, 1);
    for n in 0..100 {
        palette.entry_of(&source(format!("#0000{n:02x}")));
    }
    assert_eq!(
        palette.entry_of(&source("#123456".into())).index as usize,
        PALETTE - 1
    );
    assert_eq!(palette.entries().count(), PALETTE - 1);
}

#[test]
fn lights_shed_on_the_ground_what_the_old_client_sheds() {
    use super::ground::{Shining, TileLight, add_ground};
    use super::records::{Reach, ground_record};
    let records = fixture("light-records.json");
    let theirs = fixture("light-ground.json");
    let slabs: Vec<wanderdelve_ground::Slab> = records["slabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| wanderdelve_ground::Slab::read(s.clone()).unwrap())
        .collect();
    let blockers: Vec<&dyn super::records::Blocker> = slabs.iter().map(|s| s as _).collect();
    let height_at = |x: f64, z: f64| Some(10.0 * (x / 40.0).sin() + 6.0 * (z / 33.0).cos() + 0.02 * x);
    let mut tiles = TileLight::new();
    for s in theirs["sources"].as_array().unwrap() {
        let f = |k: &str| s[k].as_f64().unwrap();
        let light = Shining {
            at: std::array::from_fn(|k| s["at"][k].as_f64().unwrap()),
            radius: f("radius"),
            strength: f("strength"),
            channel: s["channel"].as_u64().unwrap() as usize,
        };
        let record = ground_record(
            Reach {
                at: light.at,
                radius: light.radius,
            },
            &blockers,
            &height_at,
        );
        add_ground(light, &record, &height_at, &mut tiles);
    }
    let want = theirs["values"].as_array().unwrap();
    let ours: usize = tiles
        .values()
        .map(|v| v.iter().filter(|x| **x != 0.0).count())
        .sum();
    assert_eq!(ours, want.len());
    for v in want {
        let key = (v[0].as_i64().unwrap(), v[1].as_i64().unwrap());
        let got = tiles[&key][v[2].as_u64().unwrap() as usize];
        assert_eq!(f64::from(got), f64::from(v[3].as_f64().unwrap() as f32), "{v}");
    }
}

#[test]
fn a_tiles_light_goes_to_the_shaders_as_two_images_of_bytes() {
    use super::ground::halves;
    let mut values = vec![0.0f32; 2 * 8];
    values[1] = 0.5;
    values[6] = 2.0;
    values[8 + 3] = 1.0 / 255.0;
    let [a, b] = halves(&values);
    assert_eq!(a, [0, 128, 0, 0, 0, 0, 0, 1]);
    assert_eq!(b, [0, 0, 255, 0, 0, 0, 0, 0]);
}
