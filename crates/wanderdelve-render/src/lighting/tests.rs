use super::sources::{Light, light_point, sources_of};
use crate::ground::tiles::PlacedObject;

/// Whether a fixture's face is the lining of slab 3's hole. Slabs have no holes now, so the slab
/// reads without it, and that face is left out.
fn lining(face: &serde_json::Value) -> bool {
    face["slab"] == 3 && face["id"].as_i64().is_some_and(|id| id >= 3)
}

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
            kind: "lamp".into(),
            at: [f(&o["at"][0]), f(&case["y"]), f(&o["at"][1])],
            yaw: f(&o["yaw"]),
            tilt: 0.0,
            spin: 0.0,
            scale: f(&o["scale"]),
            height: 1.0,
            looks: None,
            night: None,
            only_for: None,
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
        kind: "lamp".into(),
        at: [0.0; 3],
        yaw: 0.0,
        tilt: 0.0,
        spin: 0.0,
        scale: 2.0,
        height: 1.0,
        looks: None,
        night: None,
        only_for: None,
    };
    assert!(sources_of(&object, &light, 1.0)[0].night);
    object.night = Some(false);
    let day = &sources_of(&object, &light, 0.5)[0];
    assert!(!day.night);
    assert_eq!(day.radius, 10.0, "scaled with the object and the setting");
}

#[test]
fn lights_see_the_spots_the_old_client_says_on_the_ground_and_slabs_past_hills_and_slabs() {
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
    let (mut blocked, mut hidden_by_hills, mut faces_seen) = (0, 0, 0);
    for case in theirs["lights"].as_array().unwrap() {
        let light: Reach = Reach {
            at: std::array::from_fn(|k| case["light"]["at"][k].as_f64().unwrap()),
            radius: case["light"]["radius"].as_f64().unwrap(),
        };
        let ours = ground_record(light, &blockers, &height_at, &super::records::never);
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
        let faces = super::records::record(light, &blockers, &height_at, &super::records::never).faces;
        let want_faces: Vec<&serde_json::Value> = case["faces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| !lining(w))
            .collect();
        assert_eq!(faces.len(), want_faces.len(), "{light:?}");
        for (f, w) in faces.iter().zip(want_faces) {
            assert_eq!(f.blocker as u64, w["slab"].as_u64().unwrap());
            assert_eq!(i64::from(f.face.id), w["id"].as_i64().unwrap());
            assert_eq!(
                (f.face.nu as u64, f.face.nv as u64),
                (w["nu"].as_u64().unwrap(), w["nv"].as_u64().unwrap())
            );
            let bits: Vec<u8> = f.spots.iter().map(|s| *s as u8).collect();
            let want: Vec<u8> = w["bits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(bits, want, "{light:?}: slab {} face {}", f.blocker, f.face.id);
            faces_seen += 1;
        }
        let open = ground_record(light, &[], &height_at, &super::records::never);
        blocked += open.spots.iter().zip(&ours.spots).filter(|(a, b)| a != b).count();
        hidden_by_hills += ours.spots.iter().filter(|s| **s == Spot::Hidden).count();
    }
    assert!(blocked > 0, "the slabs are in the way of some");
    assert!(
        faces_seen >= 9,
        "lit faces: tops, undersides, sides, a hole's and a flight's"
    );
    assert!(hidden_by_hills > 0);
}

#[test]
fn lights_get_the_channels_the_old_client_gives_them() {
    use super::channels::{Lit, assign_channels};
    let theirs = fixture("light-channels.json");
    let colors = &theirs["colors"];
    let color_of = |p: u16| {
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
                let palette = l["palette"].as_u64().unwrap() as u16;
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
            let want: Vec<u16> = channels
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_u64().unwrap() as u16)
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
            index: e["index"].as_u64().unwrap() as u16,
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
fn a_shifting_light_holds_steady_and_tells_the_shaders_to_roll_its_patches() {
    use super::palette::{Entry, value};
    use super::sources::Motion;
    let entry = |motion| Entry {
        index: 1,
        color: [1.0, 0.5, 0.1],
        motion,
        night: false,
        variant: 0,
    };
    let steady = value(&entry(Motion::Steady), 1234.0, 0.3, true, 1.0);
    let shift = value(&entry(Motion::Shift), 1234.0, 0.3, true, 1.0);
    assert_eq!(shift[..3], steady[..3], "the same light, steady over time");
    assert_eq!(
        (steady[3], shift[3]),
        (1.0, 3.0),
        "dimmed by the day, and shifting"
    );
    let night = Entry {
        night: true,
        ..entry(Motion::Shift)
    };
    assert_eq!(value(&night, 0.0, 1.0, true, 1.0)[3], 2.0);
}

#[test]
fn like_lights_share_a_palette_entry_and_each_setting_keeps_its_own() {
    use super::palette::Palette;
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
    // Hundreds of settings each get their own entry, and those seen before keep theirs.
    for n in 0..1000 {
        palette.entry_of(&source(format!("#00{:04x}", n)));
    }
    assert_eq!(palette.entry_of(&source("#123456".into())).index, 1003);
    assert_eq!(palette.entry_of(&source("#00ff00".into())).index, 2);
    assert_eq!(palette.entry_of(&source("#0003e7".into())).index, 1002);
    assert_eq!(palette.entries().count(), 1003);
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
            &super::records::never,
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
fn a_lamp_lights_the_ground_round_it_in_the_window_and_its_area_says_which_light() {
    use super::window::{GRID_AREAS, LightWork, WINDOW_TEXELS};
    let mut work = LightWork::default();
    let source = Lamps(vec![[100.0, 0.0, 60.0], [130.0, 0.0, 60.0]]);
    let shown = work.work(&source, 100.0, 100.0);
    assert_eq!(shown.lights, 2);
    assert_eq!(shown.entries.len(), 1, "alike, they share a palette entry");
    let entry = shown.entries[0].index;
    // The texel under the first lamp, and one past its reach.
    let texel = |x: f64, z: f64| {
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        let at = (j as usize * WINDOW_TEXELS + i as usize) * 4;
        [&shown.window[0][at..at + 4], &shown.window[1][at..at + 4]].concat()
    };
    let under = texel(96.0, 56.0);
    let channel = under.iter().position(|v| *v > 0).expect("lit under the lamp");
    assert!(under[channel] > 100, "{under:?}");
    assert!(texel(200.0, 200.0).iter().all(|v| *v == 0), "dark past its reach");
    let area = |x: f64, z: f64| {
        let (ax, az) = (
            (x / 32.0).floor() as i64 - shown.grid_at.0,
            (z / 32.0).floor() as i64 - shown.grid_at.1,
        );
        let at = (az as usize * GRID_AREAS + ax as usize) * 4;
        [&shown.grid[0][at..at + 4], &shown.grid[1][at..at + 4]].concat()
    };
    assert_eq!(area(96.0, 56.0)[channel], entry);
    assert!(area(900.0, 900.0).iter().all(|v| *v == 0));
    // Looked at again from near by, nothing's changed.
    let again = work.work(&source, 120.0, 90.0);
    assert_eq!(again.entries, shown.entries);
}

#[test]
fn every_light_round_the_camera_shines_and_none_change_as_it_moves() {
    use super::window::{LightWork, WINDOW_TEXELS};
    // Rows of 300 candles, as a great hall or a town has.
    let lamps = (0..300).map(|k| [f64::from(k % 20) * 12.0, 0.0, f64::from(k / 20) * 12.0]);
    let source = Lamps(lamps.collect());
    let mut work = LightWork::default();
    let mut light = |x: f64| {
        let shown = work.work(&source, x, 90.0);
        assert_eq!(shown.lights, 300);
        let texel = |i: i64, j: i64| {
            let (i, j) = (i - shown.window_at.0, j - shown.window_at.1);
            let at = (j as usize * WINDOW_TEXELS + i as usize) * 4;
            [&shown.window[0][at..at + 4], &shown.window[1][at..at + 4]].concat()
        };
        (0..22)
            .flat_map(|j| (0..30).map(move |i| (i, j)))
            .map(|(i, j)| texel(i, j))
            .collect::<Vec<_>>()
    };
    let here = light(60.0);
    assert!(
        here.iter().all(|t| t.iter().any(|v| *v > 0)),
        "lit from end to end"
    );
    // Past a line where the lights are looked at again, and on to the far end.
    assert_eq!(light(68.0), here);
    assert_eq!(light(230.0), here);
}

/// Flat ground, with lamps 8 ft tall standing on it at night, reaching 40 ft.
struct Lamps(Vec<[f64; 3]>);

impl crate::ground::tiles::TileSource for Lamps {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        self.0
            .iter()
            .filter(|at| (at[0] / 512.0).floor() as i64 == tx && (at[2] / 512.0).floor() as i64 == tz)
            .map(|&at| PlacedObject {
                kind: "lamp".into(),
                at,
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 8.0,
                looks: None,
                night: None,
                only_for: None,
            })
            .collect()
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        (kind == "lamp").then(|| {
            std::sync::Arc::new(
                crate::objects::recipe::Recipe::parse(
                    br##"{"palette": [], "pieces": [], "light": {"color": "#ffb86b", "motion": "flicker", "night": true, "radius": 40, "strength": 1, "at": [0, 8, 0]}}"##,
                )
                .unwrap(),
            )
        })
    }
}

#[test]
fn lights_shed_on_slab_faces_what_the_old_client_sheds() {
    use super::ground::face_adds;
    use super::records::{Reach, record};
    let records = fixture("light-records.json");
    let slabs: Vec<wanderdelve_ground::Slab> = records["slabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| wanderdelve_ground::Slab::read(s.clone()).unwrap())
        .collect();
    let blockers: Vec<&dyn super::records::Blocker> = slabs.iter().map(|s| s as _).collect();
    let height_at = |x: f64, z: f64| Some(10.0 * (x / 40.0).sin() + 6.0 * (z / 33.0).cos() + 0.02 * x);
    let mut ours = Vec::new();
    for (n, case) in records["lights"].as_array().unwrap().iter().enumerate() {
        let at: [f64; 3] = std::array::from_fn(|k| case["light"]["at"][k].as_f64().unwrap());
        let radius = case["light"]["radius"].as_f64().unwrap();
        let strength = 0.5 + n as f64 * 0.4;
        for face in record(
            Reach { at, radius },
            &blockers,
            &height_at,
            &super::records::never,
        )
        .faces
        {
            ours.push((
                n,
                face.blocker,
                face.face.id,
                face_adds(at, radius, strength, &face),
            ));
        }
    }
    let theirs = fixture("light-faces.json");
    let theirs: Vec<&serde_json::Value> = theirs.as_array().unwrap().iter().filter(|w| !lining(w)).collect();
    assert_eq!(ours.len(), theirs.len());
    for ((n, slab, id, adds), want) in ours.iter().zip(theirs) {
        assert_eq!(
            (*n as u64, *slab as u64, i64::from(*id)),
            (
                want["light"].as_u64().unwrap(),
                want["slab"].as_u64().unwrap(),
                want["id"].as_i64().unwrap()
            )
        );
        let spots: Vec<u64> = adds.iter().map(|(s, _)| *s as u64).collect();
        let want_spots: Vec<u64> = want["spots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_u64().unwrap())
            .collect();
        assert_eq!(spots, want_spots);
        for ((_, v), w) in adds.iter().zip(want["values"].as_array().unwrap()) {
            let w = w.as_f64().unwrap() as f32;
            assert!((v - w).abs() < 1e-6, "{v} vs {w}");
        }
    }
}

#[test]
fn a_towns_lit_faces_all_fit_the_atlas() {
    use super::atlas::{Atlas, FaceLight, structure_face_key};
    let faces = (0..24_000).map(|n| FaceLight {
        key: structure_face_key(&format!("house{}", n / 400), n % 400),
        nu: 3,
        nv: 3,
        values: vec![[0.5; 8]; 9],
    });
    assert_eq!(Atlas::pack(faces.collect()).left_out, 0);
}

#[test]
fn faces_pack_into_the_atlas_where_the_table_finds_them() {
    use super::atlas::{ATLAS_TEXELS, Atlas, FaceLight, face_key};
    let face = |key, nu, nv, amount: f32| FaceLight {
        key,
        nu,
        nv,
        values: vec![[amount, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, amount]; nu * nv],
    };
    let keys: Vec<u32> = (0..200)
        .map(|n| face_key((n % 7, n / 7), n as usize, 0))
        .collect();
    let mut faces: Vec<FaceLight> = keys.iter().map(|&k| face(k, 5, 3, 0.25)).collect();
    faces.push(face(face_key((0, 0), 0, 2), 40, 2, 0.5));
    faces.push(face(face_key((0, 0), 0, 1), ATLAS_TEXELS + 1, 1, 0.5));
    let atlas = Atlas::pack(faces);
    assert_eq!(atlas.left_out, 1, "one too wide to fit");
    assert_eq!(atlas.find(face_key((0, 0), 0, 1)), None);
    assert_eq!(atlas.find(face_key((9, 9), 9, 9)), None);
    assert_eq!(atlas.images[0][..4], [0, 0, 0, 0], "texel (0, 0) stays black");
    for (key, nu, nv, want) in
        keys.iter()
            .map(|&k| (k, 5, 3, 64u8))
            .chain([(face_key((0, 0), 0, 2), 40, 2, 128)])
    {
        let (x, y) = atlas.find(key).expect("every face that fits is found");
        assert!(x + nu <= ATLAS_TEXELS && y + nv <= atlas.rows);
        let at = (y * ATLAS_TEXELS + x) * 4;
        assert_eq!(
            (atlas.images[0][at], atlas.images[1][at + 3]),
            (want, want),
            "channels 0 and 7"
        );
        let last = ((y + nv - 1) * ATLAS_TEXELS + x + nu - 1) * 4;
        assert_eq!(atlas.images[0][last], want);
    }
}

/// Lamps on a flat ground, a 24 ft square slab 4 ft up on plate (0, 0).
struct LampsAndSlab(Lamps);

impl crate::ground::tiles::TileSource for LampsAndSlab {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.0.ground_height(x, z)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        self.0.placed_objects(tx, tz)
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        self.0.object_recipe(kind)
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        vec![
            wanderdelve_ground::Slab::read(serde_json::json!({
                "at": [100, 4, 100], "turn": [0, 0, 0], "thickness": 1,
                "outline": [[0, 0], [24, 0], [24, 24], [0, 24]]
            }))
            .unwrap(),
        ]
    }
}

#[test]
fn a_lamp_over_a_slab_lights_its_top_in_the_atlas_and_not_its_underside() {
    use super::atlas::{ATLAS_TEXELS, face_key};
    let source = LampsAndSlab(Lamps(vec![[112.0, 6.0, 112.0]]));
    let shown = super::window::LightWork::default().work(&source, 112.0, 112.0);
    let atlas = &shown.atlas;
    let (x, y) = atlas.find(face_key((0, 0), 0, 0)).expect("the top's lit");
    // The top's spots are 8 ft apart, 4 by 4; its middle's under the lamp.
    let channel = (0..8)
        .find(|&c| atlas.images[c >> 2][((y + 1) * ATLAS_TEXELS + x + 1) * 4 + (c & 3)] > 0)
        .expect("some channel");
    let at =
        |i: usize, j: usize| atlas.images[channel >> 2][((y + j) * ATLAS_TEXELS + x + i) * 4 + (channel & 3)];
    assert!(
        at(1, 1) > at(0, 0),
        "brighter under the lamp than at the corner: {} {}",
        at(1, 1),
        at(0, 0)
    );
    assert_eq!(
        atlas.find(face_key((0, 0), 0, 1)),
        None,
        "the underside faces away"
    );
}

#[test]
fn a_lamp_lights_the_air_round_it_but_not_under_a_slab_and_says_where_it_shines_from() {
    use super::air::LAYERS_PER_LEVEL;
    use super::window::WINDOW_TEXELS;
    // The lamp shines from 14 ft over (112, 112), over a slab 3 to 4 ft up from 100 to 124.
    let shown = super::window::LightWork::default().work(
        &LampsAndSlab(Lamps(vec![[112.0, 6.0, 112.0]])),
        112.0,
        112.0,
    );
    let texel = |x: f64, z: f64| {
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        (j as usize * WINDOW_TEXELS + i as usize) * 4
    };
    let amount = |level: usize, x: f64, z: f64| -> u32 {
        let at = texel(x, z);
        (0..2)
            .flat_map(|l| shown.air[level * LAYERS_PER_LEVEL + l][at..at + 4].to_vec())
            .map(u32::from)
            .sum()
    };
    // Under the slab, 1 ft up: hidden. Over it, 8 ft up: lit. Out past it, 1 ft up: lit.
    assert_eq!(amount(0, 112.0, 120.0), 0);
    assert!(amount(1, 112.0, 120.0) > 0);
    assert!(amount(0, 136.0, 112.0) > 0);
    // Far off: nothing.
    assert_eq!(amount(1, 400.0, 400.0), 0);
    // At (136, 112), 8 ft up, the lamp's west of it, and a little up: the way points -x.
    let at = texel(136.0, 112.0);
    let way = &shown.air[LAYERS_PER_LEVEL + 2][at..at + 4];
    assert_eq!(way[3], 255);
    assert!(way[0] < 40 && way[1] >= 128, "{way:?}");
}

#[test]
fn a_structures_fixtures_shine_where_its_placement_turns_them_with_their_own_settings() {
    use super::sources::{Motion, fixture_sources};
    let structure: wanderdelve_ground::Structure = serde_json::from_value(serde_json::json!({
        "floors": [{"id": "f", "y": 2, "height": 10, "lights": [
            {"kind": "chandelier", "at": [10, 0], "up": 9},
            {"kind": "sconce", "at": [4, 4], "up": 6, "yaw": 90},
            {"kind": "lamp", "at": [0, 0], "up": 8, "light": {"color": "#00ff00", "radius": 10, "night": true}},
            {"kind": "torch", "at": [0, 0], "up": 8}
        ]}]
    }))
    .unwrap();
    let placement: wanderdelve_ground::Placement = serde_json::from_value(serde_json::json!({
        "id": "s1", "structure": "hall", "at": [100, 10, 50], "turn": 90
    }))
    .unwrap();
    let sources = fixture_sources(&placement, &structure, 1.0);
    assert_eq!(sources.len(), 3, "no such fixture as a torch");
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
    // Turned 90°, +x goes to +z. A chandelier hangs where it's put; a sconce's flame stands 0.7 ft
    // out from its wall and 0.6 ft up.
    assert!(near(sources[0].at, [100.0, 21.0, 60.0]), "{:?}", sources[0].at);
    assert_eq!(
        (sources[0].radius, sources[0].strength, sources[0].motion),
        (38.0, 1.3, Motion::Flicker)
    );
    assert!(near(sources[1].at, [96.0, 18.6, 54.7]), "{:?}", sources[1].at);
    assert_eq!(
        (sources[2].color.as_str(), sources[2].radius, sources[2].night),
        ("#00ff00", 10.0, true)
    );
    assert_eq!(sources[2].strength, 1.0);
}

/// A brazier by a long wall, in a structure placed at (100, 0, 100): its light 3.2 ft over
/// (110, 120), the wall running north and south at x = 120, 10 ft high.
struct WalledBrazier(bool);

impl crate::ground::tiles::TileSource for WalledBrazier {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn plate_structures(
        &self,
        px: i64,
        pz: i64,
    ) -> Vec<(
        wanderdelve_ground::Placement,
        std::sync::Arc<wanderdelve_ground::Structure>,
    )> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let walls = if self.0 {
            serde_json::json!([{"from": [20, -20], "to": [20, 60]}])
        } else {
            serde_json::json!([])
        };
        let structure = serde_json::from_value(serde_json::json!({
            "id": "hall", "floors": [{"id": "f", "y": 0, "height": 10, "walls": walls,
                "lights": [{"kind": "brazier", "at": [10, 20], "up": 0}]}]
        }))
        .unwrap();
        let placement = serde_json::from_value(serde_json::json!({
            "id": "p1", "structure": "hall", "at": [100, 0, 100], "turn": 0
        }))
        .unwrap();
        vec![(placement, std::sync::Arc::new(structure))]
    }
}

#[test]
fn a_structures_walls_keep_its_lights_in() {
    use super::window::{LightWork, WINDOW_TEXELS};
    let lit = |walled: bool, x: f64, z: f64| -> u32 {
        let shown = LightWork::default().work(&WalledBrazier(walled), 110.0, 120.0);
        assert_eq!(shown.lights, 1);
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        let at = (j as usize * WINDOW_TEXELS + i as usize) * 4;
        (0..2)
            .flat_map(|l| shown.window[l][at..at + 4].to_vec())
            .map(u32::from)
            .sum()
    };
    assert!(lit(true, 104.0, 120.0) > 0, "on its side of the wall");
    assert_eq!(lit(true, 128.0, 120.0), 0, "past the wall");
    assert!(lit(false, 128.0, 120.0) > 0, "with no wall");
}

#[test]
fn a_structures_fixture_lights_its_own_wall_in_the_atlas() {
    use super::window::LightWork;
    let shown = LightWork::default().work(&WalledBrazier(true), 110.0, 120.0);
    // The wall's faces are keyed by the placement, their keys' top bit set; one of them is lit.
    let lit = shown
        .atlas
        .table
        .iter()
        .filter(|[key, _]| key & 0x8000_0000 != 0)
        .count();
    assert!(lit > 0, "the wall facing the brazier is lit");
    let none = LightWork::default().work(&WalledBrazier(false), 110.0, 120.0);
    assert_eq!(
        none.atlas.table.iter().filter(|[key, _]| *key != 0).count(),
        0,
        "no wall, no faces lit"
    );
}

/// A lamp shining from 8 ft over (100, 100), with a thing standing at (112, 100): 6 ft high, its
/// footprint a circle `circle` ft round.
struct LampAndBoulder(f64);

impl crate::ground::tiles::TileSource for LampAndBoulder {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        Lamps(vec![[100.0, 0.0, 100.0]]).placed_objects(tx, tz)
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        Lamps(Vec::new()).object_recipe(kind)
    }
    fn tile_things(&self, tx: i64, tz: i64) -> Vec<wanderdelve_ground::Thing> {
        if (tx, tz) != (0, 0) || self.0 == 0.0 {
            return Vec::new();
        }
        vec![wanderdelve_ground::Thing {
            kind: "boulder".into(),
            x: 112.0,
            z: 100.0,
            height: 6.0,
            scale: 1.0,
            footprint: wanderdelve_ground::Footprint {
                circle: self.0,
                ..Default::default()
            },
            seated: true,
            ..Default::default()
        }]
    }
}

#[test]
fn a_boulder_shades_the_ground_behind_it_from_a_lamp_but_a_slim_post_doesnt() {
    use super::window::{LightWork, WINDOW_TEXELS};
    let lit = |circle: f64, x: f64| -> u32 {
        let shown = LightWork::default().work(&LampAndBoulder(circle), 100.0, 100.0);
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (100 / 8) as i64 - shown.window_at.1,
        );
        let at = (j as usize * WINDOW_TEXELS + i as usize) * 4;
        (0..2)
            .flat_map(|l| shown.window[l][at..at + 4].to_vec())
            .map(u32::from)
            .sum()
    };
    assert!(lit(0.0, 120.0) > 0, "nothing in the way");
    assert_eq!(lit(3.0, 120.0), 0, "behind the boulder");
    assert!(lit(3.0, 96.0) > 0, "on the lamp's other side");
    assert!(lit(0.5, 120.0) > 0, "a post too slim to cast shade");
}

#[test]
fn near_glows_fade_toward_being_seen_and_far_ones_always_show() {
    use super::halos::Fades;
    use super::window::Halo;
    let halo = |id: &str, near: bool, seen: bool| Halo {
        id: id.into(),
        at: [1.0, 2.0, 3.0],
        palette: 4,
        size: 7.0,
        bright: 0.5,
        near,
        seen,
    };
    let mut fades = Fades::default();
    let (near, far) = fades.step(
        &[
            halo("a", true, true),
            halo("b", true, false),
            halo("c", false, false),
        ],
        0.016,
    );
    assert_eq!(
        near.iter().map(|h| h.light[2]).collect::<Vec<_>>(),
        vec![1.0, 0.0],
        "new ones show as they're seen"
    );
    assert_eq!(far.len(), 1);
    assert_eq!(far[0].at, [1.0, 2.0, 3.0, 7.0]);
    assert_eq!(far[0].light, [4.0, 0.5, 1.0, 0.0]);
    // "a" goes out of sight: it fades over a sixth of a second.
    let (near, _) = fades.step(&[halo("a", true, false)], 0.1);
    assert!((near[0].light[2] - 0.4).abs() < 1e-6, "{:?}", near[0]);
    let (near, _) = fades.step(&[halo("a", true, false)], 0.1);
    assert_eq!(near[0].light[2], 0.0);
}

#[test]
fn a_lights_glow_is_near_and_seen_but_not_through_a_wall_and_far_ones_arent_looked_at() {
    use super::window::{LightWork, NEAR_HALO_FT};
    let mut work = LightWork::default();
    // The brazier's light is 3.2 ft over (110, 120); the wall runs along x = 120.
    let (inside, _) = work.halos(&WalledBrazier(true), [100.0, 5.0, 120.0], 1000.0);
    assert_eq!(inside.len(), 1);
    assert!(inside[0].near && inside[0].seen, "{:?}", inside[0]);
    assert_eq!(inside[0].size, 30.0 * 0.28);
    let (outside, _) = work.halos(&WalledBrazier(true), [140.0, 5.0, 120.0], 1000.0);
    assert!(outside[0].near && !outside[0].seen, "behind the wall");
    let (far, _) = work.halos(
        &WalledBrazier(true),
        [110.0 + NEAR_HALO_FT + 50.0, 5.0, 120.0],
        1000.0,
    );
    assert!(!far[0].near && !far[0].seen);
    assert!(
        work.halos(&WalledBrazier(true), [2000.0, 5.0, 120.0], 1000.0)
            .0
            .is_empty(),
        "out of sight"
    );
}

#[test]
fn near_glows_go_and_come_as_the_camera_rounds_a_wall_between_looks_at_the_lights() {
    use super::sight::Glances;
    use super::window::LightWork;
    let source: crate::ground::loader::Shared = std::sync::Arc::new(WalledBrazier(true));
    // The lights are looked at once, from inside, and the camera then goes out through the wall.
    let (mut halos, sight) = LightWork::default().halos(source.as_ref(), [100.0, 5.0, 120.0], 1000.0);
    let sight = std::sync::Arc::new(sight);
    let mut glances = Glances::new(source);
    let mut look = |x: f64| {
        glances.follow(&sight, [x, 5.0, 120.0], &mut halos);
        while glances.busy() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            glances.follow(&sight, [x, 5.0, 120.0], &mut halos);
        }
        halos[0].seen
    };
    assert!(look(100.0), "inside");
    assert!(!look(126.0), "just outside");
    assert!(look(118.0), "back in");
}

#[test]
fn the_skys_light_spills_into_a_structures_darker_rooms_shining_with_the_day() {
    use super::palette::{Entry, value};
    use super::sources::{Motion, fixture_sources};
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/structure-daylight.json");
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rooms: wanderdelve_ground::Structure =
        serde_json::from_value(file["rooms_structure"].clone()).unwrap();
    let placement = wanderdelve_ground::Placement {
        at: [100.0, 5.0, 200.0],
        turn: 90.0,
        ..Default::default()
    };
    let spills: Vec<_> = fixture_sources(&placement, &rooms, 1.0)
        .into_iter()
        .filter(|s| s.motion == Motion::Day)
        .collect();
    // Through the doorway into the dark room, and down the stairwell from the lit loft.
    assert_eq!(spills.len(), 2);
    let doorway = &spills[0];
    // (19, 3.5, 10) in its own feet, turned a quarter.
    let want = [100.0 - 10.0, 8.5, 200.0 + 19.0];
    assert!(
        doorway.at.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
        "{:?}",
        doorway.at
    );
    assert_eq!(
        (doorway.radius, doorway.strength, doorway.color.as_str()),
        (18.0, 1.63, "#dde6f2")
    );
    let entry = Entry {
        index: 1,
        color: [0.5, 0.6, 0.7],
        motion: Motion::Day,
        night: false,
        variant: 0,
    };
    assert_eq!(
        value(&entry, 0.0, 0.0, false, 0.2),
        [0.5, 0.6, 0.7, 0.0],
        "by day, whether lights are on or not"
    );
    assert_eq!(
        value(&entry, 0.0, 1.0, true, 1.0),
        [0.0, 0.0, 0.0, 0.0],
        "out at night"
    );
}

/// The made-up cave of cavefield.mjs: a tunnel bending into a room with a pillar, and a shaft up
/// to the ground's mouth.
fn made_up_cave(ci: i64, cj: i64, c: i64) -> super::cave_field::Air {
    use super::cave_field::Air;
    let tunnel = cj == 0 && (0..=12).contains(&ci) && (2..=3).contains(&c);
    let bend = ci == 12 && (0..=8).contains(&cj) && (2..=3).contains(&c);
    let room =
        (8..=16).contains(&ci) && (8..=14).contains(&cj) && (1..=5).contains(&c) && !(ci == 12 && cj == 11);
    let shaft = ci == 0 && cj == 0 && (2..=10).contains(&c);
    if shaft && c >= 9 {
        return Air::Open;
    }
    if tunnel || bend || room || shaft {
        Air::Cave
    } else {
        Air::Rock
    }
}

#[test]
fn light_spreads_through_cave_air_as_the_old_client_spreads_it() {
    use super::cave_field::{CaveField, Seed};
    let floats = |v: &serde_json::Value| -> Vec<f64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect()
    };
    for (k, light) in fixture("light-cave-field.json")
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let seeds: Vec<Seed> = light["seeds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let at = floats(&s["at"]);
                let dir = floats(&s["dir"]);
                Seed {
                    at: [at[0] as i64, at[1] as i64, at[2] as i64],
                    d: s["d"].as_f64().unwrap(),
                    dir: [dir[0], dir[1], dir[2]],
                }
            })
            .collect();
        let radius = light["radius"].as_f64().unwrap();
        let field = CaveField::new(&seeds, radius, &mut made_up_cave);
        assert_eq!(
            field.reaches_open,
            light["reachesOpen"].as_bool().unwrap(),
            "light {k}"
        );
        assert_eq!(field.bounds.to_vec(), floats(&light["box"]), "light {k}");
        let reached = field.d.iter().filter(|&&d| f64::from(d) < radius).count();
        let points = light["points"].as_array().unwrap();
        assert_eq!(reached, points.len(), "light {k}");
        for p in points {
            let at = floats(&p["at"]);
            let n = field.index[&[at[0] as i64, at[1] as i64, at[2] as i64]];
            // As near as reading the numbers back allows.
            let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
            assert!(
                near(f64::from(field.d[n]), p["d"].as_f64().unwrap()),
                "light {k} at {at:?}"
            );
            let dir = floats(&p["dir"]);
            assert!(
                (0..3).all(|i| near(f64::from(field.dir[n][i]), dir[i])),
                "light {k} at {at:?}"
            );
        }
        for s in light["samples"].as_array().unwrap() {
            let at = floats(&s["at"]);
            let got = field.at([at[0], at[1], at[2]]);
            match &s["found"] {
                serde_json::Value::Null => assert!(got.is_none(), "light {k} at {at:?}: {got:?}"),
                found => {
                    let (d, dir) = got.unwrap_or_else(|| panic!("light {k} at {at:?}"));
                    assert!(
                        (d - found["d"].as_f64().unwrap()).abs() < 1e-9,
                        "light {k} at {at:?}"
                    );
                    let want = floats(&found["dir"]);
                    assert!(
                        (0..3).all(|i| (dir[i] - want[i]).abs() < 1e-12),
                        "light {k} at {at:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_lights_seeds_are_the_grid_cube_round_it() {
    use super::cave_field::light_seeds;
    let seeds = light_seeds([50.0, 10.0, 2.0]);
    assert_eq!(seeds.len(), 8);
    assert_eq!(seeds[0].at, [12, 0, 2]);
    assert_eq!(seeds[7].at, [13, 1, 3]);
    let exactly = light_seeds([50.0, 8.0, 2.0]);
    assert!(exactly.iter().any(|s| s.d == 0.0 && s.dir == [0.0, 1.0, 0.0]));
}

/// Flat ground 40 ft up, over a tunnel 8 to 16 ft up along z = 0 to 4 from x = 0 to 52, with a shaft
/// at its west end up through the ground, 2 ft across, and a sealed room under x = 200.
struct Tunnel;

impl crate::ground::tiles::TileSource for Tunnel {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(40.0)
    }

    fn near_caves(&self, x: f64, z: f64) -> bool {
        x.abs() < 600.0 && z.abs() < 600.0
    }

    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        if (0.0..4.0).contains(&z) && (0.0..4.0).contains(&x) {
            return vec![[8.0, 44.0]];
        }
        if (0.0..4.0).contains(&z) && (0.0..52.0).contains(&x) {
            return vec![[8.0, 16.0]];
        }
        if (200.0..220.0).contains(&x) && (0.0..20.0).contains(&z) {
            return vec![[4.0, 20.0]];
        }
        Vec::new()
    }
}

#[test]
fn caves_air_opens_where_it_reaches_the_ground_and_the_day_shines_in_there() {
    use super::cave_field::Air;
    use super::caves::CaveAir;
    let mut air = CaveAir::default();
    assert!(air.in_cave(&Tunnel, [30.0, 12.0, 2.0]));
    assert!(!air.in_cave(&Tunnel, [30.0, 20.0, 2.0]), "in the rock over it");
    assert!(
        !air.in_cave(&Tunnel, [2.0, 42.0, 2.0]),
        "over the ground, up the shaft"
    );
    assert!(!air.in_cave(&Tunnel, [900.0, 12.0, 2.0]), "far from caves");
    assert_eq!(air.air(&Tunnel, 7, 0, 3), Air::Cave);
    assert_eq!(air.air(&Tunnel, 7, 0, 5), Air::Rock);
    // The shaft's air under the ground, and at it.
    assert_eq!(air.air(&Tunnel, 0, 0, 8), Air::Cave);
    assert_eq!(air.air(&Tunnel, 0, 0, 9), Air::Open);
    assert_eq!(air.air(&Tunnel, 0, 0, 10), Air::Open);
    assert_eq!(air.air(&Tunnel, 0, 0, 11), Air::Open, "a step over the ground");
    assert_eq!(air.air(&Tunnel, 0, 0, 12), Air::Rock);
    let mouths = air.mouths(&Tunnel, 100.0, 0.0, 1100.0);
    assert_eq!(mouths.len(), 1, "the sealed room has none");
    let m = &mouths[0];
    assert_eq!((m.first, m.columns), ((0, 0), 1));
    assert_eq!(m.at, [2.0, 40.0, 2.0]);
    assert_eq!((m.radius, m.reach), (15.0, 15.0), "a small mouth's least reach");
    assert_eq!(
        m.seeds.iter().map(|s| s.at).collect::<Vec<_>>(),
        vec![[0, 0, 10], [0, 0, 9]]
    );
    assert!(air.mouths(&Tunnel, 2000.0, 0.0, 1100.0).is_empty(), "too far off");
}

#[test]
fn the_ground_gives_the_lights_its_caves_air() {
    use crate::ground::tiles::TileSource;
    let ground = crate::testworld::fixture_ground();
    // The fixture's cave opens at (530, 300), its floor 9.5 ft up and its ground 17.6.
    assert!(TileSource::near_caves(&ground, 530.0, 300.0));
    let air = TileSource::cave_air(&ground, 530.0, 300.0);
    assert!(air.iter().any(|s| s[0] <= 10.0 && 10.0 <= s[1]), "{air:?}");
    let mut caves = super::caves::CaveAir::default();
    assert!(caves.in_cave(&ground, [530.0, 12.0, 300.0]));
    assert!(!caves.mouths(&ground, 530.0, 300.0, 1100.0).is_empty());
}

/// The tunnel, with a lamp in it near its shaft, and one in its sealed room.
struct TunnelLamps;

impl crate::ground::tiles::TileSource for TunnelLamps {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        Tunnel.ground_height(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        Tunnel.near_caves(x, z)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        Tunnel.cave_air(x, z)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        Lamps(vec![[10.0, 2.0, 2.0], [210.0, 4.0, 10.0]]).placed_objects(tx, tz)
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        Lamps(Vec::new()).object_recipe(kind)
    }
}

#[test]
fn lights_in_caves_and_the_day_at_their_mouths_spread_through_the_caves_air() {
    use super::window::LightWork;
    use crate::ground::tiles::TileSource;
    let shown = LightWork::default().work(&TunnelLamps, 100.0, 0.0);
    assert_eq!(shown.lights, 2);
    // Each lamp's, then the day's at the shaft.
    assert_eq!(shown.caves.len(), 3);
    let [tunnel, room, mouth] = [0, 1, 2].map(|k| &shown.caves[k]);
    assert!(tunnel.field.at([30.0, 12.0, 2.0]).is_some(), "along the tunnel");
    assert!(tunnel.field.at([210.0, 12.0, 10.0]).is_none());
    assert!(tunnel.field.reaches_open, "up the shaft");
    assert!(!room.field.reaches_open && room.field.at([212.0, 12.0, 12.0]).is_some());
    assert_eq!((mouth.radius, mouth.strength), (15.0, 1.0));
    assert!(
        mouth.field.at([2.0, 30.0, 2.0]).is_some(),
        "the day down the shaft"
    );
    let day = shown
        .entries
        .iter()
        .find(|e| e.motion == super::sources::Motion::Day);
    assert!(day.is_some(), "the day has its palette entry");
    // The lamps are lit only at night, but in caves they shine by day too.
    assert!(shown.entries.iter().all(|e| !e.night), "{:?}", shown.entries);
    // The sealed room's lamp lights nothing on the ground over it.
    let texel = |x: f64, z: f64| {
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        let at = (j as usize * super::window::WINDOW_TEXELS + i as usize) * 4;
        [&shown.window[0][at..at + 4], &shown.window[1][at..at + 4]].concat()
    };
    assert!(texel(208.0, 8.0).iter().all(|v| *v == 0));
    let again = LightWork::default().work(&TunnelLamps, 100.0, 0.0);
    assert_eq!(again.caves_key, shown.caves_key, "the same each time");
    assert!(TunnelLamps.near_caves(0.0, 0.0));
}

#[test]
fn cave_rock_takes_more_light_where_it_faces_the_way_the_light_came() {
    use super::caves::rock_light;
    use super::window::{CaveShine, LightWork};
    let shown = LightWork::default().work(&TunnelLamps, 100.0, 0.0);
    let tunnel: &CaveShine = &shown.caves[0];
    // Rock down the tunnel from the lamp, facing back at it and away; and rock out of reach.
    let points = [
        ([20.0, 12.0, 2.0], [-1.0, 0.0, 0.0]),
        ([20.0, 12.0, 2.0], [1.0, 0.0, 0.0]),
        ([80.0, 12.0, 2.0], [-1.0, 0.0, 0.0]),
    ];
    let lit = rock_light(&points, std::slice::from_ref(tunnel));
    let c = tunnel.channel;
    assert!(lit[0][c] > lit[1][c] * 2.0 && lit[1][c] > 0.0, "{lit:?}");
    assert!(lit[2].iter().all(|v| *v == 0.0), "{lit:?}");
    assert!(rock_light(&points, &[]).iter().flatten().all(|v| *v == 0.0));
}

#[test]
fn whats_in_a_caves_air_takes_its_light_and_the_way_it_comes() {
    use super::caves::point_light;
    use super::window::LightWork;
    let shown = LightWork::default().work(&TunnelLamps, 100.0, 0.0);
    let tunnel = &shown.caves[0];
    // Down the tunnel from the lamp, its light comes back up the tunnel.
    let (value, way) = point_light([20.0, 12.0, 2.0], std::slice::from_ref(tunnel));
    assert!(value[tunnel.channel] > 0.0, "{value:?}");
    assert!(way[0] < 0.0 && way[0].abs() > way[2].abs(), "{way:?}");
    let (none, _) = point_light([80.0, 12.0, 2.0], std::slice::from_ref(tunnel));
    assert!(none.iter().all(|v| *v == 0.0), "out of reach: {none:?}");
}

/// The lamp and slab, the slab there only while it's true.
struct SlabGoes(LampsAndSlab, std::sync::atomic::AtomicBool);

impl crate::ground::tiles::TileSource for SlabGoes {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        self.0.tile(tx, tz)
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        self.0.ground_height(x, z)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        self.0.placed_objects(tx, tz)
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        self.0.object_recipe(kind)
    }
    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<wanderdelve_ground::Slab> {
        match self.1.load(std::sync::atomic::Ordering::Relaxed) {
            true => self.0.plate_slabs(px, pz),
            false => Vec::new(),
        }
    }
}

#[test]
fn a_lamp_shines_where_a_slab_was_once_its_tile_has_changed() {
    use super::window::{LightWork, Shown, WINDOW_TEXELS};
    let source = SlabGoes(LampsAndSlab(Lamps(vec![[112.0, 6.0, 112.0]])), true.into());
    let mut work = LightWork::default();
    // How lit the air is under the slab, 1 ft up.
    let under = |shown: &Shown| -> u32 {
        let at = |v: f64, from: i64| ((v / 8.0) as i64 - from) as usize;
        let (i, j) = (at(112.0, shown.window_at.0), at(120.0, shown.window_at.1));
        let texel = (j * WINDOW_TEXELS + i) * 4;
        let layers = shown.air[..2].iter().flat_map(|l| &l[texel..texel + 4]);
        layers.map(|&v| u32::from(v)).sum()
    };
    let lit = |work: &mut LightWork| under(&work.work(&source, 112.0, 112.0));
    assert_eq!(lit(&mut work), 0);
    source.1.store(false, std::sync::atomic::Ordering::Relaxed);
    work.forget(&[(5, 5)]);
    assert_eq!(lit(&mut work), 0, "kept, as nothing near it has changed");
    work.forget(&[(0, 0)]);
    assert!(lit(&mut work) > 0);
}

#[test]
fn a_tilted_lamps_light_leans_with_it() {
    let lamp = |tilt: f64, spin: f64| PlacedObject {
        kind: "lamp".into(),
        at: [100.0, 10.0, 100.0],
        tilt,
        spin,
        scale: 2.0,
        ..Default::default()
    };
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-9);
    // 5 ft up as built, at twice its size: 10 ft up, or leaning 90° forward, 10 ft out along +z.
    assert!(near(
        light_point([0.0, 5.0, 0.0], &lamp(0.0, 0.0)),
        [100.0, 20.0, 100.0]
    ));
    assert!(near(
        light_point([0.0, 5.0, 0.0], &lamp(std::f64::consts::FRAC_PI_2, 0.0)),
        [100.0, 10.0, 110.0]
    ));
    // Spun a half turn, a point 1 ft in front goes behind.
    assert!(near(
        light_point([0.0, 0.0, 1.0], &lamp(0.0, std::f64::consts::PI)),
        [100.0, 10.0, 98.0]
    ));
}

#[test]
fn a_structures_fixtures_burn_its_themes_fire_colour_room_by_room_unless_they_set_their_own() {
    use super::sources::fixture_sources;
    let mut looks = wanderdelve_ground::StructureLooks::default();
    let theme = |id: &str, fire: Option<&str>| {
        let mut t = serde_json::json!({"id": id, "walls": {"outside": "plaster", "inside": "plaster"},
            "floor": "floorboards", "roof": "slateTiles", "stairs": "woodgrain", "ramp": "stone",
            "foundation": "stoneBlocks", "door": "plain", "window": "plain"});
        if let Some(f) = fire {
            t["fire"] = f.into();
        }
        t
    };
    looks
        .themes
        .insert("manor".into(), theme("manor", Some("#8fb8ff")));
    looks
        .themes
        .insert("crypt".into(), theme("crypt", Some("#7fff6a")));
    looks.themes.insert("hall".into(), theme("hall", None));
    let mut structure: wanderdelve_ground::Structure = serde_json::from_value(serde_json::json!({
        "theme": "manor",
        "floors": [
            {"id": "f", "y": 0, "height": 10,
             "rooms": [{"outline": [[20, 0], [40, 0], [40, 20], [20, 20]], "theme": "crypt"}],
             "lights": [
                {"kind": "sconce", "at": [4, 4], "up": 6},
                {"kind": "candle", "at": [30, 10], "up": 3},
                {"kind": "lamp", "at": [5, 5], "up": 8, "light": {"color": "#ff0000"}}
            ]},
            {"id": "g", "y": 10, "height": 10, "theme": "hall",
             "lights": [{"kind": "brazier", "at": [4, 4], "up": 0}]}
        ]
    }))
    .unwrap();
    structure.looks = Some(Box::leak(Box::new(looks)));
    let placement: wanderdelve_ground::Placement =
        serde_json::from_value(serde_json::json!({"id": "s1", "structure": "s", "at": [0, 0, 0]})).unwrap();
    let colors: Vec<String> = fixture_sources(&placement, &structure, 1.0)
        .into_iter()
        .map(|s| s.color)
        .collect();
    assert_eq!(
        colors,
        ["#8fb8ff", "#7fff6a", "#ff0000", "#ff9a4a"],
        "the manor's, the crypt room's, its own, and ordinary flame on a floor whose theme has none"
    );
}

/// The tunnel, with lava over its sealed room's floor, 4 to 7 ft, but for its corner column.
struct TunnelLava;

impl crate::ground::tiles::TileSource for TunnelLava {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        Tunnel.ground_height(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        Tunnel.near_caves(x, z)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        Tunnel.cave_air(x, z)
    }
    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        use wanderdelve_ground::cave_pools::{Liquid, Wet};
        if tile != (0, 0) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for k in 0..5 {
            for i in 0..5 {
                if (i, k) == (4, 4) {
                    continue;
                }
                let at = [200.0 + 4.0 * f64::from(i), 4.0 * f64::from(k)];
                let wet = Wet {
                    bottom: 4.0,
                    ceiling: 20.0,
                    level: 7.0,
                    liquid: Liquid::Lava,
                    flow: None,
                    pool: 0,
                    light: Default::default(),
                };
                out.push((at, wet));
            }
        }
        // Water, which doesn't glow, in the tunnel.
        let water = Wet {
            bottom: 8.0,
            ceiling: 16.0,
            level: 10.0,
            liquid: Liquid::Water,
            flow: None,
            pool: 1,
            light: Default::default(),
        };
        out.push(([30.0, 0.0], water));
        out
    }
}

#[test]
fn a_caves_lava_lights_the_air_over_it_and_the_rock_round_it() {
    use super::caves::{CaveAir, LAVA_LIGHT_COLOR, rock_light};
    use super::window::LightWork;
    let glows = CaveAir::default().glows(&TunnelLava, 100.0, 0.0, 1100.0);
    assert_eq!(glows.len(), 1, "the lava's, not the water's");
    let g = &glows[0].0;
    assert_eq!((g.first, g.columns), ((50, 0), 24));
    // 3 times the root of 384 sq ft.
    assert!((g.radius - 58.79).abs() < 0.01, "{}", g.radius);
    assert!(
        g.seeds.iter().all(|s| s.at[2] == 2 || s.at[2] == 3),
        "just over 7 ft up"
    );
    assert!(CaveAir::default().glows(&Tunnel, 100.0, 0.0, 1100.0).is_empty());

    let shown = LightWork::default().work(&TunnelLava, 100.0, 0.0);
    // The day's at the shaft, then the lava's.
    assert_eq!(shown.caves.len(), 2);
    let lava = &shown.caves[1];
    assert_eq!(lava.strength, 1.0);
    assert!(!lava.field.reaches_open, "the room is sealed");
    let shifting = shown
        .entries
        .iter()
        .filter(|e| e.motion == super::sources::Motion::Shift);
    let reddest = shifting.map(|e| e.color[0] - e.color[2]).fold(f64::MIN, f64::max);
    assert!(
        reddest > 0.5,
        "its entry is {LAVA_LIGHT_COLOR}: {:?}",
        shown.entries
    );
    // Its ceiling over it, facing down at it.
    let lit = rock_light(&[([210.0, 20.0, 10.0], [0.0, -1.0, 0.0])], &shown.caves);
    assert!(lit[0][lava.channel] > 0.0, "{lit:?}");
}

/// `TunnelLava`, its lava lighting as the light given says.
struct TunnelLavaLit(wanderdelve_ground::cave_pools::PoolLight);

impl crate::ground::tiles::TileSource for TunnelLavaLit {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, x: f64, z: f64) -> Option<f64> {
        Tunnel.ground_height(x, z)
    }
    fn near_caves(&self, x: f64, z: f64) -> bool {
        Tunnel.near_caves(x, z)
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        Tunnel.cave_air(x, z)
    }
    fn cave_water(&self, tile: (i64, i64)) -> Vec<([f64; 2], wanderdelve_ground::cave_pools::Wet)> {
        let mut wet = TunnelLava.cave_water(tile);
        for (_, w) in &mut wet {
            w.light = self.0;
        }
        wet
    }
}

#[test]
fn a_pools_light_can_be_switched_off_scaled_or_held_steady() {
    use super::caves::CaveAir;
    use super::sources::Motion;
    use super::window::LightWork;
    use crate::ground::tiles::TileSource;
    use wanderdelve_ground::cave_pools::PoolLight;
    let off = PoolLight {
        on: false,
        ..PoolLight::default()
    };
    assert!(
        CaveAir::default()
            .glows(&TunnelLavaLit(off), 100.0, 0.0, 1100.0)
            .is_empty()
    );
    let scaled = PoolLight {
        reach: 0.5,
        strength: 2.0,
        steady: true,
        ..PoolLight::default()
    };
    let glows = CaveAir::default().glows(&TunnelLavaLit(scaled), 100.0, 0.0, 1100.0);
    assert!((glows[0].0.radius - 29.39).abs() < 0.01, "{}", glows[0].0.radius);
    let shown = LightWork::default().work(&TunnelLavaLit(scaled), 100.0, 0.0);
    assert_eq!(shown.caves[1].strength, 2.0);
    let lava = shown
        .entries
        .iter()
        .find(|e| e.color[0] - e.color[2] > 0.5)
        .unwrap();
    assert_eq!(lava.motion, Motion::Steady);
    assert!(
        TunnelLavaLit(off)
            .cave_water((0, 0))
            .iter()
            .all(|(_, w)| !w.light.on)
    );
}

#[test]
fn an_objects_broad_glowing_pieces_light_round_it_as_they_glow() {
    use super::sources::Motion;
    use crate::objects::recipe::Recipe;
    let parse = |json: &str| Recipe::parse(json.as_bytes()).unwrap();
    // A 6 by 6 ft slab glowing 0.8, and a 2 ft cube glowing 1, off to one side.
    let basin = parse(
        r##"{"palette": [{"color": "#ff8000"}, {"color": "#ffffff"}], "pieces": [
            {"type": "box", "size": [6, 0.5, 6], "at": [0, 1, 0], "glow": 0.8},
            {"type": "box", "size": [2, 2, 2], "at": [8, 1, 0], "glow": 1, "color": 1},
            {"type": "box", "size": [6, 6, 6], "at": [0, -3, 0]}]}"##,
    );
    let light = basin.glow_light().unwrap();
    assert_eq!(light.motion, Motion::Steady);
    // 36 and 4 sq ft: from their middle, by their area, their glows and colours mixed by it.
    assert!((light.at[0] - 0.8).abs() < 1e-9, "{:?}", light.at);
    assert!((light.radius - 3.0 * 40f64.sqrt()).abs() < 1e-9);
    assert!((light.strength - (0.8 * 36.0 + 4.0) / 40.0).abs() < 1e-9);
    assert_eq!(light.color, "#ff8d1a");
    let small = parse(
        r##"{"palette": [{"color": "#ff8000"}], "pieces": [{"type": "box", "size": [3, 1, 3], "at": [0, 0, 0], "glow": 1}]}"##,
    );
    assert!(small.glow_light().is_none(), "under 16 sq ft");
    let dim = parse(
        r##"{"palette": [{"color": "#ff8000"}], "pieces": [{"type": "box", "size": [8, 1, 8], "at": [0, 0, 0], "glow": 0.4}]}"##,
    );
    assert!(dim.glow_light().is_none(), "too faint");
    let lamp = parse(
        r##"{"palette": [{"color": "#ff8000"}], "pieces": [{"type": "box", "size": [8, 1, 8], "at": [0, 0, 0], "glow": 1}],
            "light": {"color": "#ffb86b", "radius": 40, "strength": 1, "at": [0, 8, 0]}}"##,
    );
    assert!(lamp.glow_light().is_none(), "it has its own light");
    let lava = parse(
        r##"{"palette": [{"color": "#c03000"}], "pieces": [{"type": "flowingSurface", "size": [10, 0.2, 10], "at": [0, 0, 0],
            "surface": "lava"}]}"##,
    );
    assert_eq!(lava.glow_light().unwrap().motion, Motion::Shift);
    // Its builder can switch it off, scale it or hold it steady.
    let with = |setting: &str| {
        parse(&format!(
            r##"{{"palette": [{{"color": "#c03000"}}], "pieces": [{{"type": "flowingSurface", "size": [10, 0.2, 10],
                "at": [0, 0, 0], "surface": "lava"}}], "glowLight": {setting}}}"##
        ))
        .glow_light()
    };
    assert!(with(r#"{"on": false}"#).is_none());
    let held = with(r#"{"reach": 0.5, "strength": 2, "steady": true}"#).unwrap();
    assert_eq!(
        (held.radius, held.strength, held.motion),
        (15.0, 2.0, Motion::Steady)
    );
}

/// A lava basin, its glowing pieces its only light, at (100, 0, 100).
struct Basin;

impl crate::ground::tiles::TileSource for Basin {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let mut basin = Lamps(vec![[100.0, 0.0, 100.0]]).placed_objects(tx, tz);
        for b in &mut basin {
            b.kind = "basin".into();
        }
        basin
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<crate::objects::recipe::Recipe>> {
        (kind == "basin").then(|| {
            std::sync::Arc::new(
                crate::objects::recipe::Recipe::parse(
                    br##"{"palette": [{"color": "#ff6000"}], "pieces": [{"type": "box", "size": [6, 0.5, 6], "at": [0, 1, 0], "glow": 1}]}"##,
                )
                .unwrap(),
            )
        })
    }
}

#[test]
fn a_glowing_piece_lights_the_ground_round_it_with_no_lamps_glow() {
    use super::window::LightWork;
    let mut work = LightWork::default();
    let shown = work.work(&Basin, 100.0, 100.0);
    assert_eq!(shown.lights, 1);
    let texel = |x: f64, z: f64| {
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        let at = (j as usize * super::window::WINDOW_TEXELS + i as usize) * 4;
        [&shown.window[0][at..at + 4], &shown.window[1][at..at + 4]].concat()
    };
    assert!(
        texel(104.0, 100.0).iter().any(|v| *v > 0),
        "it lights the ground by it"
    );
    assert!(texel(160.0, 100.0).iter().all(|v| *v == 0), "18 ft at most");
    let (halos, _) = work.halos(&Basin, [100.0, 6.0, 90.0], 500.0);
    assert!(halos.is_empty());
}

/// Flat ground at -6 ft, with a pond of terrain `.0`'s water at 0 over cells 10 to 19 each way of
/// tile (0, 0), 80 ft across.
struct Pond(u16);

impl crate::ground::tiles::TileSource for Pond {
    fn tile(&self, tx: i64, tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        use wanderdelve_ground::{CELL_CORNERS, TILE_CELLS};
        let mut level = vec![f32::NAN; TILE_CELLS * TILE_CELLS];
        if (tx, tz) == (0, 0) {
            for j in 10..20 {
                for i in 10..20 {
                    level[j * TILE_CELLS + i] = 0.0;
                }
            }
        }
        Some(wanderdelve_ground::DrawnTile {
            biomes: wanderdelve_ground::Biomes::stock(),
            heights: vec![-6.0; CELL_CORNERS * CELL_CORNERS],
            terrain: vec![self.0; TILE_CELLS * TILE_CELLS],
            level: Some(level),
            kind: vec![1; TILE_CELLS * TILE_CELLS],
            flow: None,
            paint: None,
            mouth: None,
            road: None,
            ways: None,
        })
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(-6.0)
    }
}

#[test]
fn a_lava_lake_in_the_open_lights_round_it_from_a_few_points_over_it() {
    use super::lava_lakes::LavaLakes;
    use super::sources::Motion;
    use super::window::LightWork;
    let volcanic = wanderdelve_ground::Biomes::stock().first[26] as u16;
    let lights = LavaLakes::default().lights(&Pond(volcanic), 120.0, 120.0, 500.0);
    // 6400 sq ft: a point every 32 ft, nine of them, each reaching the most, 60 ft.
    assert_eq!(lights.len(), 9);
    assert!(
        lights
            .iter()
            .all(|l| l.radius == 60.0 && l.motion == Motion::Shift && l.at[1] == 3.0)
    );
    let share = 3.0 * 32.0 * 32.0 / (std::f64::consts::PI * 3600.0);
    assert!(
        lights.iter().all(|l| (l.strength - share).abs() < 1e-9),
        "{lights:?}"
    );
    assert!(
        LavaLakes::default()
            .lights(&Pond(0), 120.0, 120.0, 500.0)
            .is_empty(),
        "water doesn't glow"
    );
    assert!(
        LavaLakes::default()
            .lights(&Pond(volcanic), 2000.0, 120.0, 500.0)
            .is_empty(),
        "too far"
    );

    let mut work = LightWork::default();
    let shown = work.work(&Pond(volcanic), 120.0, 120.0);
    assert_eq!(shown.lights, 9);
    let texel = |x: f64, z: f64| {
        let (i, j) = (
            (x / 8.0) as i64 - shown.window_at.0,
            (z / 8.0) as i64 - shown.window_at.1,
        );
        let at = (j as usize * super::window::WINDOW_TEXELS + i as usize) * 4;
        [&shown.window[0][at..at + 4], &shown.window[1][at..at + 4]].concat()
    };
    assert!(texel(176.0, 120.0).iter().any(|v| *v > 0), "the shore by it");
    assert!(texel(300.0, 120.0).iter().all(|v| *v == 0), "past its reach");
    let (halos, _) = work.halos(&Pond(volcanic), [120.0, 10.0, 60.0], 500.0);
    assert!(halos.is_empty());
}
