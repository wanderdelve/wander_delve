use serde_json::json;

use super::body::BodyMesh;
use super::look::Look;
use super::mesh::Paint;
use super::toon::{
    MAN, REGIONS, WOMAN, colored, is_person, person_mesh, person_paints, person_regions, shape_of,
    skeleton_of,
};

fn look(v: serde_json::Value) -> Look {
    Look::from_value(&v)
}

/// The highest a mesh's corners reach.
fn top(mesh: &BodyMesh) -> f32 {
    mesh.positions.chunks(3).map(|p| p[1]).fold(f32::MIN, f32::max)
}

/// How far forward the torso's front reaches, near the middle, between two heights.
fn front_between(mesh: &BodyMesh, low: f32, high: f32) -> f32 {
    mesh.positions
        .chunks(3)
        .filter(|p| p[0].abs() < 0.12 && (low..high).contains(&p[1]))
        .map(|p| p[2])
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_person_stands_as_tall_as_their_look() {
    for height in [5.3, 6.0, 6.4] {
        for body_type in ["male", "andro", "female"] {
            let mesh = person_mesh(&look(
                json!({"hair": "bald", "height": height, "bodyType": body_type}),
            ));
            let lowest = mesh.positions.chunks(3).map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(
                (top(&mesh) - height).abs() < 0.08,
                "{body_type} {height}: {}",
                top(&mesh)
            );
            assert!(lowest.abs() < 0.05, "{body_type}: feet at {lowest}");
        }
    }
}

#[test]
fn a_persons_two_sides_mirror_each_other() {
    let bones = skeleton_of(&shape_of(&look(json!({"bodyType": "female"}))));
    for b in bones.iter().filter(|b| b.name.ends_with("_l")) {
        let right = b.name.replace("_l", "_r");
        let r = bones.iter().find(|o| o.name == right).unwrap();
        assert_eq!([-b.at[0], b.at[1], b.at[2]], r.at, "{}", b.name);
    }
    // Each bone's parent comes before it.
    for (i, b) in bones.iter().enumerate() {
        if let Some(p) = &b.parent {
            assert!(bones[..i].iter().any(|o| &o.name == p), "{}", b.name);
        }
    }
}

#[test]
fn every_corner_is_on_its_bones_in_full() {
    let mesh = person_mesh(&look(json!({"bodyType": "female", "hair": "ponytail"})));
    let n = mesh.positions.len() / 3;
    assert_eq!(mesh.colors.len(), n * 3);
    assert_eq!(mesh.skin_index.len(), n * 4);
    assert_eq!(mesh.parts.len(), n);
    for i in 0..n {
        let sum: f32 = mesh.skin_weight[i * 4..i * 4 + 4].iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
        assert!(
            mesh.skin_index[i * 4..i * 4 + 4]
                .iter()
                .all(|&b| usize::from(b) < mesh.bones.len())
        );
    }
}

#[test]
fn only_a_womans_chest_swells() {
    let shape = |t: &str| shape_of(&look(json!({"bodyType": t})));
    assert!(shape("female").swell > 0.0);
    assert_eq!(shape("male").swell, 0.0);
    assert_eq!(shape("andro").swell, 0.0);
    // An andro body is halfway between a man's and a woman's, grown to its height.
    let (andro, half) = (shape("andro"), MAN.mix(&WOMAN, 0.5));
    let k = andro.crown / half.crown;
    assert!((andro.shoulder_width - half.shoulder_width * k).abs() < 1e-4);
    assert!((andro.torso[1][0] - half.torso[1][0] * k).abs() < 1e-4);
    // The swell stands out over the upper chest, as far as the collarbone.
    let mesh = |t: &str| person_mesh(&look(json!({"bodyType": t, "height": 5.8})));
    let (woman, andro) = (mesh("female"), mesh("andro"));
    let (low, high) = (3.6, 4.2);
    assert!(front_between(&woman, low, high) > front_between(&andro, low, high) + 0.04);
}

#[test]
fn sliders_move_a_body_from_its_types_shape() {
    let plain = shape_of(&look(json!({})));
    let broad = shape_of(&look(json!({"shoulders": 1.0, "waist": 0.0, "legs": 1.0})));
    assert!(broad.shoulder_width > plain.shoulder_width);
    assert!(broad.torso[1][0] < plain.torso[1][0]);
    // Longer legs leave the body as tall, with the rest shorter for it.
    assert!(broad.thigh / broad.crown > plain.thigh / plain.crown);
    assert_eq!(plain.crown, 6.0);
}

#[test]
fn hair_is_its_own_part_and_bald_has_none() {
    let hair_corners = |style: &str| {
        let mesh = person_mesh(&look(json!({"hair": style})));
        let hair = mesh.part_names.iter().position(|p| p == "hair").unwrap() as u16;
        mesh.parts.iter().filter(|&&p| p == hair).count()
    };
    assert_eq!(hair_corners("bald"), 0);
    let short = hair_corners("short");
    assert!(short > 0);
    for style in ["long", "ponytail", "bun", "bob"] {
        assert!(hair_corners(style) > short, "{style}");
    }
}

#[test]
fn people_are_people_and_creatures_are_not() {
    assert!(is_person(&look(json!({}))));
    assert!(is_person(&look(json!({"body": "core:humanoid"}))));
    assert!(!is_person(&look(json!({"body": "orc"}))));
}

/// A look wearing `kind` in every slot, or in `slots`.
fn armored(kind: &str, slots: &[&str]) -> serde_json::Value {
    let armor: serde_json::Map<String, serde_json::Value> = slots
        .iter()
        .map(|s| {
            (
                (*s).to_string(),
                json!({"type": kind, "colors": ["#102030", "#405060"]}),
            )
        })
        .collect();
    json!({"hair": "long", "armor": armor})
}

const SLOTS: [&str; 6] = ["head", "shoulders", "chest", "hands", "legs", "feet"];

/// How many of a mesh's corners are in a part.
fn in_part(mesh: &BodyMesh, part: &str) -> Vec<usize> {
    let p = mesh.part_names.iter().position(|n| n == part).unwrap() as u16;
    (0..mesh.parts.len()).filter(|&i| mesh.parts[i] == p).collect()
}

#[test]
fn every_piece_of_every_type_is_built_in_its_own_colors() {
    for kind in ["cloth", "leather", "chain", "plate"] {
        let mesh = person_mesh(&look(armored(kind, &SLOTS)));
        for slot in SLOTS {
            let corners = in_part(&mesh, &format!("armor:{slot}"));
            assert!(!corners.is_empty(), "{kind} {slot}");
            let main = [0x10, 0x20, 0x30].map(|v| v as f32 / 255.0);
            let trim = [0x40, 0x50, 0x60].map(|v| v as f32 / 255.0);
            let colored = corners.iter().filter(|&&i| {
                let c = &mesh.colors[i * 3..i * 3 + 3];
                (0..3).all(|k| (c[k] - main[k]).abs() < 1e-3) || (0..3).all(|k| (c[k] - trim[k]).abs() < 1e-3)
            });
            assert!(colored.count() * 2 > corners.len(), "{kind} {slot}");
        }
    }
}

#[test]
fn with_no_armor_there_are_no_shoulder_pads() {
    let plain = person_mesh(&look(json!({"hair": "bald"})));
    for slot in SLOTS {
        assert!(in_part(&plain, &format!("armor:{slot}")).is_empty());
    }
    let padded = person_mesh(&look(
        json!({"hair": "bald", "armor": {"shoulders": {"type": "plate", "colors": ["#a8adb5", "#c8a040"]}}}),
    ));
    assert!(!in_part(&padded, "armor:shoulders").is_empty());
}

#[test]
fn only_chain_is_mail() {
    for kind in ["cloth", "leather", "chain", "plate"] {
        let mesh = person_mesh(&look(armored(kind, &SLOTS)));
        let mail = mesh.mail.iter().filter(|&&m| m > 0.0).count();
        assert_eq!(mail > 0, kind == "chain", "{kind}");
        if kind == "chain" {
            assert!(in_part(&mesh, "armor:chest").iter().any(|&i| mesh.mail[i] > 0.0));
        }
    }
}

#[test]
fn a_coif_or_helm_covers_the_hair_and_a_hat_sits_over_it() {
    for (kind, shows) in [
        ("cloth", true),
        ("leather", true),
        ("chain", false),
        ("plate", false),
    ] {
        let mesh = person_mesh(&look(armored(kind, &["head"])));
        assert_eq!(!in_part(&mesh, "hair").is_empty(), shows, "{kind}");
    }
}

#[test]
fn a_robe_hangs_to_the_shins() {
    let mesh = person_mesh(&look(armored("cloth", &["chest"])));
    let lowest = in_part(&mesh, "armor:chest")
        .iter()
        .map(|&i| mesh.positions[i * 3 + 1])
        .fold(f32::MAX, f32::min);
    let knee = skeleton_of(&shape_of(&look(json!({}))))
        .iter()
        .find(|b| b.name == "calf_l")
        .unwrap()
        .at[1] as f32;
    assert!(lowest < knee - 0.3, "{lowest} {knee}");
}

#[test]
fn every_beard_is_its_own_part_and_none_has_none() {
    let beard = |style: &str| in_part(&person_mesh(&look(json!({"beard": style}))), "beard").len();
    assert_eq!(beard("none"), 0);
    for style in ["goatee", "handlebar", "full", "long"] {
        assert!(beard(style) > 0, "{style}");
    }
    assert!(beard("long") > beard("full"));
    assert!(beard("braided") > beard("full"));
}

#[test]
fn a_mouth_follows_its_expression_and_a_grin_shows_teeth() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let neutral = mesh(json!({"expression": "neutral"}));
    let smile = mesh(json!({"expression": "smile"}));
    let grin = mesh(json!({"expression": "grin"}));
    assert_eq!(neutral.positions.len(), smile.positions.len());
    assert_ne!(neutral.positions, smile.positions);
    assert!(grin.positions.len() > smile.positions.len());
    // The eyes' catchlights are white too, so teeth show as more white.
    let white = |m: &BodyMesh| m.colors.chunks(3).filter(|c| c[0] > 0.9 && c[1] > 0.9).count();
    assert!(white(&grin) > white(&smile));
    // Full lips are tinted, thin ones aren't.
    let full = mesh(json!({"lips": "full"}));
    assert_ne!(full.colors, neutral.colors);
}

#[test]
fn a_skirt_follows_each_leg_more_toward_its_hem() {
    let mesh = person_mesh(&look(armored("cloth", &["chest"])));
    let names: Vec<&str> = mesh.bones.iter().map(|b| b.name.as_str()).collect();
    let thigh = |side: &str| names.iter().position(|n| *n == format!("thigh_{side}")).unwrap() as u16;
    let on = |i: usize, b: u16| -> f32 {
        (0..4)
            .filter(|&k| mesh.skin_index[i * 4 + k] == b)
            .map(|k| mesh.skin_weight[i * 4 + k])
            .sum()
    };
    let skirt: Vec<usize> = in_part(&mesh, "armor:chest")
        .into_iter()
        .filter(|&i| on(i, thigh("l")) + on(i, thigh("r")) > 0.0)
        .collect();
    assert!(!skirt.is_empty());
    // The lowest corners carry the most of their legs, the left side the left leg's.
    let y = |i: usize| mesh.positions[i * 3 + 1];
    let lowest = skirt
        .iter()
        .copied()
        .min_by(|&a, &b| y(a).total_cmp(&y(b)))
        .unwrap();
    let highest = skirt
        .iter()
        .copied()
        .max_by(|&a, &b| y(a).total_cmp(&y(b)))
        .unwrap();
    let leg = |i: usize| on(i, thigh("l")) + on(i, thigh("r"));
    assert!(leg(lowest) > leg(highest));
    for &i in &skirt {
        let x = mesh.positions[i * 3];
        if x > 0.2 {
            assert!(on(i, thigh("l")) >= on(i, thigh("r")));
        }
    }
}

#[test]
fn the_face_sliders_shape_the_head() {
    // The head's corners: those on the head bone below its middle, the jaw's.
    let jaw = |v: serde_json::Value| {
        let mesh = person_mesh(&look(v));
        let head = mesh.bones.iter().position(|b| b.name == "head").unwrap() as u16;
        let bottom = mesh
            .positions
            .chunks(3)
            .enumerate()
            .filter(|(i, _)| {
                mesh.skin_index[i * 4] == head && mesh.part_names[mesh.parts[*i] as usize] == "head"
            })
            .map(|(_, p)| p[1])
            .fold(f32::MAX, f32::min);
        let wide = mesh
            .positions
            .chunks(3)
            .enumerate()
            .filter(|(i, p)| {
                mesh.skin_index[i * 4] == head
                    && mesh.part_names[mesh.parts[*i] as usize] == "head"
                    && p[1] < bottom + 0.2
            })
            .map(|(_, p)| p[0].abs())
            .fold(0.0f32, f32::max);
        (bottom, wide)
    };
    let plain = jaw(json!({"hair": "bald"}));
    assert!(
        jaw(json!({"hair": "bald", "faceLength": 1.0})).0 < plain.0,
        "a long face reaches lower"
    );
    assert!(
        jaw(json!({"hair": "bald", "jaw": 1.0})).1 > plain.1,
        "a broad jaw is wider"
    );
    assert!(
        jaw(json!({"hair": "bald", "chin": 1.0})).1 < plain.1,
        "a pointed chin is narrower"
    );
}

#[test]
fn each_face_mark_and_piece_of_jewelry_is_drawn() {
    let corners = |v: serde_json::Value| person_mesh(&look(v)).positions.len();
    let plain = corners(json!({}));
    for mark in ["glasses", "sideburns", "scar", "eyepatch", "warpaint"] {
        assert!(corners(json!({"face": [mark]})) > plain, "{mark}");
    }
    for piece in ["earrings", "necklace", "crown"] {
        assert!(corners(json!({"jewelry": [piece]})) > plain, "{piece}");
    }
    // A helm covers where a crown would sit.
    let helm = armored("plate", &["head"]);
    let mut crowned = helm.clone();
    crowned["jewelry"] = json!(["crown"]);
    assert_eq!(corners(crowned), corners(helm));
}

#[test]
fn an_other_eye_color_shows_in_one_eye_only() {
    let colors = |v: serde_json::Value| {
        let mesh = person_mesh(&look(v));
        let mut seen: Vec<[u32; 3]> = mesh
            .paint_list
            .iter()
            .filter_map(|p| match p {
                Paint::Rgb(c) => Some(c.map(|v| (v * 1000.0) as u32)),
                _ => None,
            })
            .collect();
        seen.sort();
        seen.dedup();
        seen
    };
    let one = colors(json!({"colors": {"eyes": "#3a5a7a"}}));
    let same = colors(json!({"colors": {"eyes": "#3a5a7a", "otherEye": "#3a5a7a"}}));
    let two = colors(json!({"colors": {"eyes": "#3a5a7a", "otherEye": "#6b4a2a"}}));
    assert_eq!(same, one);
    assert_eq!(two.len(), one.len() + 1);
}

/// A look wearing `kind` in every slot, in `style`.
fn styled(kind: &str, style: &str) -> serde_json::Value {
    let mut v = armored(kind, &["head", "shoulders", "chest", "hands", "legs", "feet"]);
    for piece in v["armor"].as_object_mut().unwrap().values_mut() {
        piece["style"] = json!(style);
    }
    v
}

#[test]
fn tattered_armor_is_holed_and_faded_and_savage_armor_dented_and_spiked() {
    for kind in ["cloth", "leather", "chain", "plate"] {
        let fine = person_mesh(&look(styled(kind, "fine")));
        let tattered = person_mesh(&look(styled(kind, "tattered")));
        let savage = person_mesh(&look(styled(kind, "savage")));
        assert!(
            tattered.positions.len() < fine.positions.len(),
            "{kind}: holes and torn hems"
        );
        assert_ne!(
            tattered.colors,
            fine.colors[..tattered.colors.len()].to_vec(),
            "{kind}: faded"
        );
        assert!(
            savage.positions.len() > fine.positions.len(),
            "{kind}: bone spikes"
        );
        let bone = |m: &BodyMesh| {
            m.colors
                .chunks(3)
                .any(|c| (c[0] - 0.86).abs() < 1e-3 && (c[2] - 0.7).abs() < 1e-3)
        };
        assert!(bone(&savage) && !bone(&fine), "{kind}");
    }
}

#[test]
fn wear_leaves_the_skin_alone() {
    // The skin's color is the one most of a bald, bare body is.
    let plain = person_mesh(&look(json!({"hair": "bald"})));
    let mut seen: Vec<([u32; 3], usize)> = Vec::new();
    for c in plain.colors.chunks(3) {
        let key = [c[0].to_bits(), c[1].to_bits(), c[2].to_bits()];
        match seen.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => seen.push((key, 1)),
        }
    }
    let skin = seen.iter().max_by_key(|(_, n)| *n).unwrap().0;
    let count = |m: &BodyMesh| {
        m.colors
            .chunks(3)
            .filter(|c| [c[0].to_bits(), c[1].to_bits(), c[2].to_bits()] == skin)
            .count()
    };
    let mut worn = styled("leather", "tattered");
    worn["hair"] = json!("bald");
    let mut fine = worn.clone();
    for piece in fine["armor"].as_object_mut().unwrap().values_mut() {
        piece["style"] = json!("fine");
    }
    let (worn, fine) = (count(&person_mesh(&look(worn))), count(&person_mesh(&look(fine))));
    assert!(fine > 0);
    assert_eq!(worn, fine);
}

/// A creature's look on the person skeleton: an orc, say, with `more` over it.
fn creature(more: serde_json::Value) -> serde_json::Value {
    let mut v = json!({"body": "orc", "hair": "bald"});
    for (k, x) in more.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn a_monster_has_glowing_slit_eyes_and_a_smaller_head_and_a_person_neither() {
    let person = person_mesh(&look(json!({"hair": "bald"})));
    let monster = person_mesh(&look(creature(json!({}))));
    assert!(!person.glows.iter().any(|g| *g));
    assert!(monster.glows.iter().any(|g| *g));
    assert_eq!(monster.glows.len(), monster.positions.len() / 3);
    assert!(shape_of(&look(creature(json!({})))).head < shape_of(&look(json!({}))).head);
}

#[test]
fn a_creatures_plain_eyes_glare_and_its_head_is_a_persons_with_the_head_slider_past_its_low_end() {
    use super::toon::{eye_style_of, head_slider};
    assert_eq!(eye_style_of(&look(json!({}))), "ring");
    assert_eq!(eye_style_of(&look(creature(json!({})))), "glare");
    assert_eq!(
        eye_style_of(&look(creature(json!({"eyeStyle": "beady"})))),
        "beady"
    );
    assert_eq!(head_slider(&look(json!({"head": 0.3}))), 0.3);
    // A creature's head is 0.84 of a person's; the slider's low end gives 0.88.
    let want = 0.5 - 0.16 / 0.12 * 0.5;
    assert!((head_slider(&look(creature(json!({})))) - want).abs() < 1e-4);
    // Even a creature's biggest head, 1.12 of its own, is smaller than a person's plain one.
    let want = 0.5 - (1.0 - 1.12 * 0.84) / 0.12 * 0.5;
    assert!((head_slider(&look(creature(json!({"head": 1.0})))) - want).abs() < 1e-4);
}

#[test]
fn ears_noses_and_tusks_take_their_shapes() {
    // How far out to the side a head's corners reach.
    let wide = |v: serde_json::Value| {
        let mesh = person_mesh(&look(v));
        let head = mesh.bones.iter().position(|b| b.name == "head").unwrap() as u16;
        (0..mesh.positions.len() / 3)
            .filter(|&i| mesh.skin_index[i * 4] == head)
            .map(|i| mesh.positions[i * 3].abs())
            .fold(0.0f32, f32::max)
    };
    let round = wide(creature(json!({"ears": "round"})));
    assert!(wide(creature(json!({"ears": "pointed"}))) > round);
    assert!(wide(creature(json!({"ears": "long"}))) > wide(creature(json!({"ears": "pointed"}))));
    let corners = |v: serde_json::Value| person_mesh(&look(v)).positions.len();
    assert!(corners(creature(json!({"tusks": "small"}))) > corners(creature(json!({"tusks": "none"}))));
    assert!(corners(creature(json!({"nose": "long"}))) > corners(creature(json!({"nose": "human"}))));
}

#[test]
fn a_creature_with_a_bust_has_a_womans_shape() {
    let her = shape_of(&look(creature(json!({"bust": 0.4}))));
    let him = shape_of(&look(creature(json!({}))));
    assert!(her.swell > him.swell);
}

#[test]
fn a_creature_wears_its_bodys_coloration_and_its_paints_over_it() {
    use super::bodies::{Bodies, BodyDef};
    let mut bodies = Bodies::new();
    bodies.insert(
        "orc",
        BodyDef::from_value(&json!({
            "skeleton": "humanoid",
            "patterns": {"standard": {"areas": {"skin": "skin", "eyes": "glow"}}},
            "colorations": [
                {"name": "pale", "pattern": "standard", "colors": {"skin": "#a0b090", "glow": "#ff2010"}},
                {"name": "dark", "pattern": "standard", "colors": {"skin": "#304020", "glow": "#20ff10"}}
            ]
        })),
    );
    let color = |l: &Look, slot: &str| l.colors.iter().find(|(k, _)| k == slot).map(|(_, v)| v.clone());
    let dark = colored(&look(creature(json!({"coloration": "dark"}))), &bodies);
    assert_eq!(color(&dark, "skin").as_deref(), Some("#304020"));
    assert_eq!(color(&dark, "eyes").as_deref(), Some("#20ff10"));
    let painted = colored(
        &look(creature(
            json!({"coloration": "dark", "paints": {"skin": "#112233"}}),
        )),
        &bodies,
    );
    assert_eq!(color(&painted, "skin").as_deref(), Some("#112233"));
}

#[test]
fn every_muzzle_reaches_out_past_the_face() {
    // How far forward a head's corners reach.
    let reach = |v: serde_json::Value| {
        let mesh = person_mesh(&look(v));
        let head = mesh.bones.iter().position(|b| b.name == "head").unwrap() as u16;
        (0..mesh.positions.len() / 3)
            .filter(|&i| mesh.skin_index[i * 4] == head)
            .map(|i| mesh.positions[i * 3 + 2])
            .fold(f32::MIN, f32::max)
    };
    let face = reach(creature(json!({"muzzle": "none"})));
    for kind in ["canine", "reptile", "bovine", "frog", "boar", "bear", "insect"] {
        assert!(reach(creature(json!({"muzzle": kind}))) > face, "{kind}");
    }
    // An insect's great eyes glow more than a slit does.
    let glowing = |v: serde_json::Value| person_mesh(&look(v)).glows.iter().filter(|g| **g).count();
    assert!(glowing(creature(json!({"muzzle": "insect"}))) > glowing(creature(json!({}))));
}

#[test]
fn every_kind_of_horn_is_drawn_and_reaches_above_or_beside_the_head() {
    let top = |v: serde_json::Value| {
        let mesh = person_mesh(&look(v));
        let corners = mesh.positions.len();
        let reach = mesh
            .positions
            .chunks(3)
            .map(|p| p[1].max(p[0].abs() * 3.0))
            .fold(f32::MIN, f32::max);
        (corners, reach)
    };
    let bare = top(creature(json!({"horns": "none"})));
    for kind in ["small", "bull", "ram", "swept", "antennae", "antlers"] {
        let (corners, reach) = top(creature(json!({"horns": kind})));
        assert!(corners > bare.0, "{kind}");
        assert!(reach > bare.1 * 0.99, "{kind}");
    }
}

#[test]
fn a_tail_and_wings_hang_on_bones_of_their_own() {
    let mesh = person_mesh(&look(creature(json!({"tail": "reptile", "wings": "bat"}))));
    let names: Vec<&str> = mesh.bones.iter().map(|b| b.name.as_str()).collect();
    for bone in [
        "tail_01",
        "tail_05",
        "wing_01_l",
        "wing_03_l",
        "wing_01_r",
        "wing_03_r",
    ] {
        assert!(names.contains(&bone), "{bone}");
    }
    // Every extra bone carries some corners.
    for (i, name) in names.iter().enumerate().skip(23) {
        assert!(mesh.skin_index.iter().any(|&b| b as usize == i), "{name}");
    }
    // Parents come before their bones, as the rig needs.
    for (i, b) in mesh.bones.iter().enumerate() {
        if let Some(p) = &b.parent {
            assert!(names[..i].contains(&p.as_str()), "{}", b.name);
        }
    }
    let plain = person_mesh(&look(creature(json!({}))));
    assert_eq!(plain.bones.len(), 23);
    for kind in ["thin", "tuft", "bushy"] {
        assert!(
            person_mesh(&look(creature(json!({"tail": kind}))))
                .positions
                .len()
                > plain.positions.len(),
            "{kind}"
        );
    }
    assert!(
        person_mesh(&look(creature(json!({"wings": "feather"}))))
            .positions
            .len()
            > plain.positions.len()
    );
}

/// A region's corners as they're built: where each is and the bones it follows.
fn region_of(look: &Look, region: &str) -> Vec<([f32; 3], [u16; 4], [f32; 4])> {
    let (mesh, regions) = person_regions(look);
    let r = REGIONS.iter().position(|n| *n == region).unwrap() as u8;
    (0..regions.len())
        .filter(|&c| regions[c] == r)
        .map(|c| {
            (
                [0, 1, 2].map(|k| mesh.positions[c * 3 + k]),
                [0, 1, 2, 3].map(|k| mesh.skin_index[c * 4 + k]),
                [0, 1, 2, 3].map(|k| mesh.skin_weight[c * 4 + k]),
            )
        })
        .collect()
}

#[test]
fn a_regions_shape_comes_from_its_own_slots_piece_alone() {
    // What the other slots wear: nothing, one type throughout, or a mix.
    let others: [[Option<&str>; 6]; 4] = [
        [None; 6],
        [Some("plate"); 6],
        [Some("cloth"); 6],
        [
            Some("leather"),
            Some("chain"),
            Some("cloth"),
            Some("plate"),
            Some("chain"),
            Some("leather"),
        ],
    ];
    let piece =
        |kind: &str, style: &str| json!({"type": kind, "style": style, "colors": ["#102030", "#405060"]});
    for body_type in ["male", "andro", "female"] {
        for (i, slot) in SLOTS.iter().enumerate() {
            let mut own = vec![None];
            for kind in ["cloth", "leather", "chain", "plate"] {
                for style in ["fine", "tattered", "savage"] {
                    own.push(Some(piece(kind, style)));
                }
            }
            for worn in &own {
                let mut want = None;
                for other in &others {
                    let mut armor = serde_json::Map::new();
                    for (j, s) in SLOTS.iter().enumerate() {
                        let p = if j == i {
                            worn.clone()
                        } else {
                            other[j].map(|k| piece(k, "fine"))
                        };
                        if let Some(p) = p {
                            armor.insert((*s).to_string(), p);
                        }
                    }
                    let l = look(json!({"bodyType": body_type, "hair": "long", "armor": armor}));
                    let got = region_of(&l, slot);
                    match &want {
                        None => want = Some(got),
                        Some(w) => assert!(*w == got, "{body_type} {slot} in {worn:?} under {other:?}"),
                    }
                }
                let built = want.unwrap();
                let shown = worn.is_some() || !["head", "shoulders"].contains(slot);
                assert_eq!(!built.is_empty(), shown, "{body_type} {slot} in {worn:?}");
            }
        }
        // The body's own region changes only with the head's piece, which hides hair.
        for helm in [None, Some("cloth"), Some("plate")] {
            let mut want = None;
            for other in &others {
                let mut armor = serde_json::Map::new();
                for (j, s) in SLOTS.iter().enumerate() {
                    let p = if *s == "head" {
                        helm.map(|k| piece(k, "fine"))
                    } else {
                        other[j].map(|k| piece(k, "fine"))
                    };
                    if let Some(p) = p {
                        armor.insert((*s).to_string(), p);
                    }
                }
                let got = region_of(
                    &look(json!({"bodyType": body_type, "hair": "long", "armor": armor})),
                    "body",
                );
                match &want {
                    None => want = Some(got),
                    Some(w) => assert!(*w == got, "{body_type} body under {helm:?} and {other:?}"),
                }
            }
        }
    }
}

#[test]
fn a_steady_body_notes_its_wear_and_keeps_its_corners_at_every_slider_setting() {
    let worn = |style: &str| {
        let piece = json!({"type": "leather", "style": style, "colors": ["#604020", "#a08040"]});
        json!({"bodyType": "andro", "hair": "long", "armor": {"chest": piece, "legs": piece, "feet": piece}})
    };
    let steady = |mut v: serde_json::Value| {
        let mut l = look(v.take());
        l.steady = true;
        person_mesh(&l)
    };
    let fine = person_mesh(&look(worn("fine")));
    let torn = person_mesh(&look(worn("tattered")));
    assert!(
        torn.positions.len() < fine.positions.len(),
        "holes in a tattered piece"
    );
    let noted = steady(worn("tattered"));
    // Its hems are torn either way, but holes only go in as it's read.
    assert!(
        noted.positions.len() > torn.positions.len(),
        "no holes when steady"
    );
    assert!(noted.positions.len() < fine.positions.len(), "torn hems");
    assert!(noted.wears.iter().any(|&w| w > 0));
    // A wear for each piece, each its own seed.
    assert_eq!(noted.wear_list.len(), 3);
    assert!(
        noted
            .wear_list
            .iter()
            .all(|w| w.style == "tattered" && w.holes > 0.0)
    );
    let sliders = [
        "build",
        "limbs",
        "shoulders",
        "waist",
        "hips",
        "jaw",
        "arms",
        "legs",
        "head",
        "faceLength",
        "chin",
        "eyeSize",
        "feet",
        "bust",
        "rear",
    ];
    for body_type in ["male", "andro", "female"] {
        let mut raw = worn("tattered");
        raw["bodyType"] = json!(body_type);
        let middle = steady(raw.clone());
        for slider in sliders {
            for v in [0.0, 1.0] {
                let mut raw = raw.clone();
                raw[slider] = json!(v);
                let m = steady(raw);
                assert_eq!(
                    m.positions.len(),
                    middle.positions.len(),
                    "{body_type} {slider} at {v}"
                );
                assert_eq!(m.wears, middle.wears, "{body_type} {slider} at {v}");
            }
        }
    }
}

#[test]
fn a_persons_paints_name_the_area_each_color_comes_from() {
    let piece = |kind: &str| json!({"type": kind, "colors": ["#a05030", "#30a050"]});
    let colors = json!({"skin": "#c08060", "hair": "#402010", "eyes": "#2040a0", "primary": "#8080c0",
        "secondary": "#604020", "metal": "#d0b040", "paint": "#a02020", "horn": "#e0d0b0"});
    for (body_type, kind) in [
        ("male", None),
        ("andro", Some("leather")),
        ("female", Some("plate")),
        ("male", Some("cloth")),
        ("andro", Some("chain")),
    ] {
        let mut raw = json!({"bodyType": body_type, "hair": "long", "beard": "full", "colors": colors});
        if let Some(k) = kind {
            raw["armor"] = json!({"head": piece(k), "shoulders": piece(k), "chest": piece(k), "hands": piece(k), "legs": piece(k), "feet": piece(k)});
        }
        let mut l = look(raw);
        l.steady = true;
        let mesh = person_mesh(&l);
        let (paints, mixed) = person_paints(&l);
        assert!(mixed.is_empty(), "{body_type} {kind:?}: {} mixed", mixed.len());
        let area = |name: &str| -> [f64; 3] {
            let hexed = |h: &str| super::math::hex(h);
            match name.rsplit_once(':') {
                _ if name == "trousers" && kind.is_some() => hexed("#a05030"),
                _ if name == "trousers" => hexed("#604020"),
                Some((_, "main")) => hexed("#a05030"),
                Some((_, "trim")) => hexed("#30a050"),
                _ => hexed(
                    colors
                        .get(name)
                        .and_then(|v| v.as_str())
                        .unwrap_or(colors["eyes"].as_str().unwrap()),
                ),
            }
        };
        let mut named = 0;
        for (c, p) in paints.iter().enumerate() {
            let want = [0, 1, 2].map(|k| f64::from(mesh.colors[c * 3 + k]));
            let got = match p {
                Paint::Rgb(rgb) => *rgb,
                Paint::Area(a, tone) => {
                    named += 1;
                    area(a).map(|v| (v * *tone).min(1.0))
                }
                Paint::Tinted(a, share) => {
                    named += 1;
                    let c = area(a);
                    [0, 1, 2].map(|k| (c[k] * share[k]).min(1.0))
                }
            };
            assert!(
                (0..3).all(|k| (got[k] - want[k]).abs() < 1e-4),
                "{body_type} {kind:?} corner {c}: {p:?} gives {got:?}, built {want:?}"
            );
        }
        // The rest are the builder's own colors: plain boots and gloves, belts, the eyes' whites.
        assert!(
            named * 3 > paints.len() * 2,
            "{body_type} {kind:?}: {named} of {} named",
            paints.len()
        );
    }
}

#[test]
fn the_undead_are_built_on_a_persons_bones_each_its_own_way() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let sound = |name: &str, m: &BodyMesh| {
        let n = m.positions.len() / 3;
        assert!(n > 0 && n.is_multiple_of(3), "{name}: {n} corners");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{name}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{name}: a corner off its bones"
        );
    };
    let living = mesh(json!({"body": "zombie"}));
    let lowest = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[1]).fold(f32::MAX, f32::min);
    let glowing = |m: &BodyMesh| m.glows.iter().filter(|g| **g).count();
    for flesh in ["bone", "rotting", "drowned", "bog", "wrapped", "shadow", "spirit"] {
        let m = mesh(json!({"body": "zombie", "flesh": flesh}));
        sound(flesh, &m);
        assert_ne!(
            m.positions, living.positions,
            "{flesh} is built as the living are"
        );
    }
    // A skeleton has eyes glowing in its skull, and stands on its feet.
    let bones = mesh(json!({"body": "zombie", "flesh": "bone"}));
    assert!(glowing(&bones) > 0);
    assert!(lowest(&bones) < 0.1);
    // A spirit trailing away floats clear of the ground.
    let trailing = mesh(json!({"body": "zombie", "flesh": "spirit", "lower": "vortex"}));
    sound("vortex", &trailing);
    assert!(lowest(&trailing) > 0.5, "it trails to {}", lowest(&trailing));
    // A headless body carries its head below its shoulders.
    let headless = mesh(json!({"body": "zombie", "headless": true}));
    sound("headless", &headless);
    assert!(top(&headless) < top(&living) - 0.6);
    assert!(headless.positions.len() > living.positions.len());
    // Claws reach past the hands.
    let clawed = mesh(json!({"body": "zombie", "hands": "claws"}));
    assert!(lowest(&clawed) <= lowest(&living));
    assert!(clawed.positions.len() > living.positions.len());
    // A wraith's face is dark but for its eyes.
    let wraith = mesh(json!({"body": "zombie", "flesh": "shadow"}));
    assert!(glowing(&wraith) > 0);
}

#[test]
fn only_the_undead_are_built_apart_from_a_persons_model() {
    use super::toon::undead::built_apart;
    for v in [
        json!({"flesh": "bone"}),
        json!({"flesh": "drowned"}),
        json!({"lower": "vortex"}),
        json!({"headless": true}),
        json!({"hands": "claws"}),
    ] {
        assert!(built_apart(&look(v.clone())), "{v}");
    }
    for v in [
        json!({}),
        json!({"flesh": "stone"}),
        json!({"bodyType": "female"}),
    ] {
        assert!(!built_apart(&look(v.clone())), "{v}");
    }
}

#[test]
fn every_trolls_trapping_is_built_on_a_persons_bones() {
    use super::look::TRAPPINGS;
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({"body": "troll"}));
    for t in TRAPPINGS {
        let m = mesh(json!({"body": "troll", "trappings": [t]}));
        let n = m.positions.len() / 3;
        assert!(n > plain.positions.len() / 3, "{t} adds nothing");
        assert!(n.is_multiple_of(3), "{t}: {n} corners");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{t}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{t}: a corner off its bones"
        );
    }
    // The cave troll's worms glow.
    let worms = mesh(json!({"body": "troll", "trappings": ["worms"]}));
    assert!(worms.glows.iter().any(|g| *g));
    // A crook stands taller than the head, and a stone crown sits on it.
    for t in ["crook", "stone-crown"] {
        assert!(
            top(&mesh(json!({"body": "troll", "trappings": [t]}))) > top(&plain),
            "{t}"
        );
    }
}

#[test]
fn every_orcs_trapping_is_built_on_a_persons_bones() {
    use super::look::ORC_TRAPPINGS;
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({}));
    for t in ORC_TRAPPINGS.iter().filter(|t| **t != "bare") {
        let m = mesh(json!({"trappings": [t]}));
        let n = m.positions.len() / 3;
        assert!(n > plain.positions.len() / 3, "{t} adds nothing");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{t}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{t}: off its bones"
        );
    }
    // Muscle hangs its hands lower and spreads its shoulders wider.
    let low = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let wide = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[0].abs()).fold(0.0, f32::max);
    let strong = super::toon::shape_of(&look(json!({"trappings": ["muscle"]})));
    let lean = super::toon::shape_of(&look(json!({})));
    assert!(strong.forearm > lean.forearm * 1.2);
    assert!(wide(&mesh(json!({"trappings": ["muscle"]}))) > wide(&plain));
    assert!(low(&plain).is_finite());
    // Coal, slag, embers and burning tar glow.
    for t in [
        "coal",
        "tongs",
        "slag-ladle",
        "furnace",
        "tar-buckets",
        "canisters",
        "javelins",
        "censer",
    ] {
        assert!(mesh(json!({"trappings": [t]})).glows.iter().any(|g| *g), "{t}");
    }
}

#[test]
fn every_ogres_trapping_is_built_on_a_persons_bones() {
    use super::look::OGRE_TRAPPINGS;
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({}));
    for t in OGRE_TRAPPINGS.iter().filter(|t| **t != "fat") {
        let m = mesh(json!({"trappings": [t]}));
        assert!(m.positions.len() > plain.positions.len(), "{t} adds nothing");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{t}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{t}: off its bones"
        );
    }
    // Fat thickens the limbs and widens the waist.
    let fat = super::toon::shape_of(&look(json!({"trappings": ["fat"]})));
    let lean = super::toon::shape_of(&look(json!({})));
    assert!(fat.limbs[2] > lean.limbs[2] * 1.3 && fat.torso[1][0] > lean.torso[1][0] * 1.4);
    // A loincloth shows skin where trousers and boots would be.
    let n = |m: &BodyMesh| m.colors.len();
    assert_ne!(
        mesh(json!({"trappings": ["loincloth"]})).colors[..n(&plain)],
        plain.colors[..]
    );
    // An ettin has a second head, and a brute's face goes on each.
    let more = |v: serde_json::Value| mesh(v).positions.len() - plain.positions.len();
    let ettin = more(json!({"trappings": ["ettin"]}));
    let one_face = more(json!({"trappings": ["brute-head"]}));
    let both = more(json!({"trappings": ["ettin", "brute-head"]}));
    assert!(ettin > 0 && both - ettin > one_face, "{ettin} {one_face} {both}");
    // Embers, spirits and the pacts' marks glow.
    for t in [
        "ember-club",
        "fire-spirit",
        "pebble-spirit",
        "bog-spirit",
        "wisp",
        "ember-skin",
        "stone-skin",
        "bog-touch",
        "grave-touch",
    ] {
        assert!(mesh(json!({"trappings": [t]})).glows.iter().any(|g| *g), "{t}");
    }
}

#[test]
fn an_ogres_eyes_are_beady_or_one_in_the_middle_of_its_brow() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({}));
    let beady = mesh(json!({"eyeStyle": "beady"}));
    let one = mesh(json!({"eyeStyle": "one"}));
    assert_ne!(beady.positions, plain.positions);
    // One eye is half of two.
    assert!(one.positions.len() < beady.positions.len());
    assert!(!beady.glows.iter().any(|g| *g));
}

#[test]
fn an_orcs_face_has_solid_glowing_eyes_a_flat_nose_and_tusks_from_its_cheeks() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({}));
    let solid = mesh(json!({"eyeStyle": "solid"}));
    assert!(solid.glows.iter().any(|g| *g), "solid eyes glow");
    assert!(!plain.glows.iter().any(|g| *g));
    for v in [json!({"nose": "flat"}), json!({"tusks": "cheek"})] {
        assert_ne!(mesh(v.clone()).positions, plain.positions, "{v}");
    }
}

#[test]
fn a_built_bodys_skin_carries_its_colorations_shader_marks_and_nothing_else_does() {
    use super::bodies::{Bodies, BodyDef};
    use super::toon::{marked_person_mesh, skin_marked};
    let mut bodies = Bodies::new();
    bodies.insert(
        "orc",
        BodyDef::from_value(&json!({
            "skeleton": "humanoid",
            "patterns": {"standard": {"areas": {"skin": {"color": "skin", "marks": [
                {"kind": "stripes", "style": "tattoo", "color": "ink", "width": 0.02, "gap": 0.06}
            ]}}}},
            "colorations": [{"name": "rust", "pattern": "standard", "colors": {"skin": "#8a4a38", "ink": "#101010"}}]
        })),
    );
    let orc = colored(
        &look(creature(json!({"body": "orc", "trappings": ["bones"]}))),
        &bodies,
    );
    let m = marked_person_mesh(&orc, &bodies);
    assert_eq!(m.patterns.len(), m.colors.len() / 3);
    let marked = m.patterns.iter().filter(|p| p[0][0] != 0).count();
    assert!(
        marked > 0 && marked < m.patterns.len(),
        "{marked} of {}",
        m.patterns.len()
    );
    bodies.insert(
        "plain",
        BodyDef::from_value(&json!({"skeleton": "humanoid",
            "colorations": [{"name": "a", "colors": {"skin": "#8a4a38"}}]})),
    );
    let plain = colored(&look(creature(json!({"body": "plain"}))), &bodies);
    assert!(marked_person_mesh(&plain, &bodies).patterns.is_empty());
    // Only the marked body is built apart for its marks.
    assert!(skin_marked(&orc, &bodies));
    assert!(!skin_marked(&plain, &bodies));
}

#[test]
fn every_goblins_trapping_is_built_on_a_persons_bones() {
    use super::look::GOBLIN_TRAPPINGS;
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({"body": "goblin"}));
    for t in GOBLIN_TRAPPINGS {
        let m = mesh(json!({"body": "goblin", "trappings": [t]}));
        let n = m.positions.len() / 3;
        assert!(n > plain.positions.len() / 3, "{t} adds nothing");
        assert!(n.is_multiple_of(3), "{t}: {n} corners");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{t}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{t}: a corner off its bones"
        );
    }
    // The sapper's fuse, the hexer's skull eyes and the warlock's fire glow.
    for t in ["kegpack", "skull-staff", "witchfire", "spores", "vials"] {
        assert!(
            mesh(json!({"body": "goblin", "trappings": [t]}))
                .glows
                .iter()
                .any(|g| *g),
            "{t}"
        );
    }
    // Poles stand taller than the head.
    for t in ["skull-staff", "lantern-pole", "hook-pole"] {
        assert!(
            top(&mesh(json!({"body": "goblin", "trappings": [t]}))) > top(&plain),
            "{t}"
        );
    }
    // The right hand holds one thing: the first listed.
    let both = mesh(json!({"body": "goblin", "trappings": ["fork", "club"]}));
    let fork = mesh(json!({"body": "goblin", "trappings": ["fork"]}));
    assert_eq!(both.positions, fork.positions);
}

#[test]
fn a_trolls_nose_ears_hands_and_youth_change_its_shape() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let reach = |m: &BodyMesh, axis: usize| {
        m.positions
            .chunks(3)
            .map(|p| p[axis].abs())
            .fold(0.0f32, f32::max)
    };
    let plain = mesh(json!({"body": "troll"}));
    assert!(reach(&mesh(json!({"body": "troll", "nose": "troll"})), 2) > reach(&plain, 2));
    assert!(reach(&mesh(json!({"body": "troll", "ears": "bat"})), 1) > reach(&plain, 1) - 0.01);
    assert_ne!(
        mesh(json!({"body": "troll", "ears": "bat"})).positions,
        plain.positions
    );
    let great = mesh(json!({"body": "troll", "hands": "great"}));
    assert!(great.positions.len() == plain.positions.len() && great.positions != plain.positions);
    assert!(mesh(json!({"body": "troll", "hands": "webbed"})).positions.len() > plain.positions.len());
    // A young one's head is a bigger share of its height.
    let head_share = |m: &BodyMesh| {
        let ys: Vec<f32> = m.positions.chunks(3).map(|p| p[1]).collect();
        let neck = m
            .bones
            .iter()
            .find(|b| b.name == "head")
            .map(|b| b.at[1] as f32)
            .unwrap();
        (top(m) - neck) / ys.iter().cloned().fold(f32::MIN, f32::max)
    };
    assert!(head_share(&mesh(json!({"body": "troll", "young": true}))) > head_share(&plain) * 1.3);
}

#[test]
fn only_a_trolls_own_parts_are_built_apart_from_a_persons_model() {
    use super::toon::troll::built_apart;
    for v in [
        json!({"young": true}),
        json!({"ears": "bat"}),
        json!({"nose": "troll"}),
        json!({"hands": "webbed"}),
        json!({"hands": "great"}),
        json!({"nose": "flat"}),
        json!({"tusks": "cheek"}),
    ] {
        assert!(built_apart(&look(v.clone())), "{v}");
    }
    for v in [
        json!({}),
        json!({"nose": "long"}),
        json!({"ears": "pointed"}),
        json!({"trappings": ["moss"]}),
        // Eyes are a person's model's options.
        json!({"eyeStyle": "solid"}),
        json!({"eyeStyle": "beady"}),
        json!({"eyeStyle": "one"}),
    ] {
        assert!(!built_apart(&look(v.clone())), "{v}");
    }
}

#[test]
fn every_cult_trapping_is_built_on_a_persons_bones() {
    use super::look::CULT_TRAPPINGS;
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let plain = mesh(json!({}));
    for t in CULT_TRAPPINGS {
        let m = mesh(json!({"trappings": [t]}));
        assert_ne!(m.positions, plain.positions, "{t} changes nothing");
        assert!(m.positions.iter().all(|v| v.is_finite()), "{t}: not finite");
        assert!(
            m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()),
            "{t}: off its bones"
        );
    }
}

#[test]
fn a_cultist_gives_up_the_limbs_it_replaces() {
    let mesh = |t: &[&str]| person_mesh(&look(json!({"trappings": t})));
    // How much of a mesh hangs on a bone.
    let on = |m: &BodyMesh, name: &str| {
        let b = m.bones.iter().position(|b| b.name == name).unwrap();
        (0..m.skin_index.len())
            .filter(|&i| m.skin_index[i] as usize == b && m.skin_weight[i] > 0.0)
            .count()
    };
    let plain = mesh(&[]);
    assert!(on(&plain, "hand_l") > 0 && on(&plain, "foot_r") > 0);
    // A bundle of tongues has no hand; a stilt has no foot.
    assert_eq!(on(&mesh(&["tongue-arm"]), "hand_l"), 0);
    assert_eq!(on(&mesh(&["stilt-leg"]), "foot_r"), 0);
    assert!(on(&mesh(&["tongue-arm"]), "hand_r") > 0);
}

#[test]
fn a_habit_is_a_ragged_sack_over_bare_arms() {
    let robed = |trappings: &[&str]| {
        let mut v = armored("cloth", &["chest"]);
        v["trappings"] = json!(trappings);
        v["colors"] = json!({"skin": "#00ff00"});
        person_mesh(&look(v))
    };
    let robe = robed(&[]);
    let habit = robed(&["habit"]);
    // Rags, patches and creases besides the sleeves.
    assert!(habit.positions.len() > robe.positions.len() + 1000);
    // The arms are bare, so more of it is skin.
    let skin = |m: &BodyMesh| {
        m.colors
            .chunks(3)
            .filter(|c| c[1] > c[0] + 0.4 && c[1] > c[2] + 0.4)
            .count()
    };
    assert!(skin(&robe) > 0);
    assert!(
        skin(&habit) > skin(&robe) + 200,
        "{} {}",
        skin(&habit),
        skin(&robe)
    );
}

#[test]
fn a_reptiles_head_runs_out_into_its_snout() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    // How far forward a mesh reaches.
    let ahead = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[2]).fold(f32::MIN, f32::max);
    let plain = mesh(json!({}));
    let long = mesh(json!({"muzzle": "reptile"}));
    let snub = mesh(json!({"muzzle": "snub"}));
    assert!(ahead(&long) > ahead(&snub) && ahead(&snub) > ahead(&plain));
    for m in [&long, &snub] {
        assert!(m.positions.iter().all(|v| v.is_finite()));
        assert!(m.skin_index.iter().all(|&b| (b as usize) < m.bones.len()));
    }
    // Slit eyes and a snake's nose are drawn their own way on any face.
    assert_ne!(mesh(json!({"eyeStyle": "slit"})).positions, plain.positions);
    assert_ne!(mesh(json!({"nose": "snake"})).positions, plain.positions);
}

#[test]
fn the_scaled_folk_go_barefoot_on_clawed_feet() {
    let shod = |muzzle: &str| {
        let mut v = armored("leather", &["feet", "hands"]);
        v["muzzle"] = json!(muzzle);
        v["colors"] = json!({"skin": "#00ff00"});
        person_mesh(&look(v))
    };
    let (person, lizard) = (shod("none"), shod("reptile"));
    // How much of a mesh hangs on a bone.
    let on = |m: &BodyMesh, name: &str| {
        let b = m.bones.iter().position(|b| b.name == name).unwrap();
        (0..m.skin_index.len())
            .filter(|&i| m.skin_index[i] as usize == b && m.skin_weight[i] > 0.0)
            .count()
    };
    // Its toes and claws, and its fingers.
    assert!(on(&lizard, "ball_l") > on(&person, "ball_l"));
    assert!(on(&lizard, "hand_l") > on(&person, "hand_l"));
    // No boots or gloves: its legs, feet and hands are its green skin.
    let skin = |m: &BodyMesh| {
        m.colors
            .chunks(3)
            .filter(|c| c[1] > c[0] + 0.4 && c[1] > c[2] + 0.4)
            .count()
    };
    assert!(
        skin(&lizard) > skin(&person) + 500,
        "{} {}",
        skin(&lizard),
        skin(&person)
    );
}

#[test]
fn a_naga_slithers_on_a_serpents_body() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let on = |m: &BodyMesh, name: &str| {
        let b = m.bones.iter().position(|b| b.name == name).unwrap();
        (0..m.skin_index.len())
            .filter(|&i| m.skin_index[i] as usize == b && m.skin_weight[i] > 0.0)
            .count()
    };
    let (person, naga) = (mesh(json!({})), mesh(json!({"lower": "serpent"})));
    // No legs: nothing on the shins or feet.
    assert!(on(&person, "calf_l") > 0);
    assert_eq!(on(&naga, "calf_l") + on(&naga, "foot_r"), 0);
    // Its body lies along the ground behind it, held by the root.
    assert!(on(&naga, "root") > on(&person, "root"));
    let behind = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[2]).fold(f32::MAX, f32::min);
    assert!(behind(&naga) < behind(&person) - 2.0);
    assert!(naga.positions.iter().all(|v| v.is_finite()));
}

#[test]
fn a_taur_stands_on_a_beasts_four_legs() {
    let mesh = |v: serde_json::Value| person_mesh(&look(v));
    let on = |m: &BodyMesh, name: &str| {
        let b = m.bones.iter().position(|b| b.name == name).unwrap();
        (0..m.skin_index.len())
            .filter(|&i| m.skin_index[i] as usize == b && m.skin_weight[i] > 0.0)
            .count()
    };
    let behind = |m: &BodyMesh| m.positions.chunks(3).map(|p| p[2]).fold(f32::MAX, f32::min);
    let person = mesh(json!({}));
    for lower in ["horse", "drake"] {
        let taur = mesh(json!({"lower": lower}));
        // A person's legs give way to four of its own, walked by their own bones, and a tail.
        assert_eq!(on(&taur, "calf_l") + on(&taur, "foot_r"), 0, "{lower}");
        for leg in ["fore_01_l", "fore_03_r", "hind_02_l", "hind_03_r", "horsetail_01"] {
            assert!(on(&taur, leg) > 0, "{lower} {leg}");
        }
        assert!(behind(&taur) < behind(&person) - 2.0, "{lower}");
        assert!(taur.positions.iter().all(|v| v.is_finite()));
    }
    // A drake's tail lies out along the ground, past a horse's.
    assert!(behind(&mesh(json!({"lower": "drake"}))) < behind(&mesh(json!({"lower": "horse"}))));
}

#[test]
fn bare_hands_are_a_looks_own_and_trappings_alone_leave_them_wrapped() {
    let hands = |v: serde_json::Value| -> Vec<f32> {
        let (mesh, regions) = person_regions(&look(v));
        (0..regions.len())
            .filter(|&c| REGIONS[regions[c] as usize] == "hands")
            .flat_map(|c| mesh.colors[c * 3..c * 3 + 3].to_vec())
            .collect()
    };
    let plain = hands(json!({"body": "humanoid"}));
    assert!(!plain.is_empty());
    assert_eq!(hands(json!({"body": "humanoid", "trappings": ["cowl"]})), plain);
    assert_ne!(hands(json!({"body": "humanoid", "hands": "bare"})), plain);
}

#[test]
fn what_a_trapping_puts_on_and_the_eyes_are_parts_of_their_own() {
    let parts = |v: serde_json::Value| -> std::collections::BTreeSet<String> {
        let mesh = person_mesh(&look(v));
        mesh.parts
            .iter()
            .map(|&p| mesh.part_names[p as usize].clone())
            .collect()
    };
    let plain = parts(json!({"body": "humanoid"}));
    assert!(plain.contains("eyes"), "{plain:?}");
    let worn = parts(json!({"body": "humanoid", "trappings": ["cowl", "ritual-knife", "face-eyes"]}));
    for t in ["cowl", "ritual-knife", "face-eyes"] {
        assert!(worn.contains(t), "{t} in {worn:?}");
    }
    // Nothing else changes which parts there are.
    let rest: std::collections::BTreeSet<String> = worn
        .into_iter()
        .filter(|p| !["cowl", "ritual-knife", "face-eyes"].contains(&p.as_str()))
        .collect();
    assert_eq!(rest, plain);
}
