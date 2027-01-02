use serde_json::{Value, json};

use super::cast::{Act, Cast, Kit, Stance, Unit, Way, look_seed, mark_seed};
use super::clips::SWINGS;

/// A package holding the test bodies' orc, a slime and its model, a wolf with no model, the
/// test packages' person models, the sample clips and a sword, read as a kit.
fn kit() -> (tempfile::TempDir, Kit) {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("stock-models");
    let testdata = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/characters");
    std::fs::create_dir_all(package.join("assets/bodies")).unwrap();
    std::fs::create_dir_all(package.join("assets/clips")).unwrap();
    std::fs::write(
        package.join("package.json"),
        r#"{"slug": "stock-models", "kind": "assets", "name": "Stock models", "version": "0.1", "format": 4, "dependencies": []}"#,
    )
    .unwrap();
    let asset = |kind: &str, id: &str, bytes: Vec<u8>, ext: &str| {
        let folder = package.join("assets").join(kind);
        std::fs::write(folder.join(format!("{id}.{ext}.json")), bytes).unwrap();
        std::fs::write(
            folder.join(format!("{id}.json")),
            format!(r#"{{"name": "{id}", "file": "{id}.{ext}.json"}}"#),
        )
        .unwrap();
    };
    // The old client's orc, as format 3 has it.
    let mut orc: Value =
        serde_json::from_slice(&std::fs::read(testdata.join("bodies/orc.body.json")).unwrap()).unwrap();
    wanderdelve_formats::creature_body_in_3("orc", &mut orc);
    asset("bodies", "orc", serde_json::to_vec(&orc).unwrap(), "body");
    asset(
        "bodies",
        "slime",
        std::fs::read(testdata.join("creatures/slime.body.json")).unwrap(),
        "body",
    );
    asset(
        "bodies",
        "wolf",
        br#"{"skeleton": "quadruped", "look": {}}"#.to_vec(),
        "body",
    );
    asset(
        "clips",
        "baked",
        std::fs::read(testdata.join("clips.json")).unwrap(),
        "clips",
    );
    let weapons = package.join("assets/weapons");
    std::fs::create_dir_all(&weapons).unwrap();
    let sword = crate::testing::model("sword-fine");
    std::fs::write(weapons.join("sword-fine.glb"), super::gltf::write(&sword)).unwrap();
    std::fs::write(
        weapons.join("sword-fine.json"),
        r#"{"name": "Fine sword", "file": "sword-fine.glb"}"#,
    )
    .unwrap();
    let models = package.join("assets/models");
    std::fs::create_dir_all(&models).unwrap();
    let model = crate::testing::model("slime");
    std::fs::write(models.join("slime.glb"), super::gltf::write(&model)).unwrap();
    std::fs::write(
        models.join("slime.json"),
        r#"{"name": "slime", "file": "slime.glb"}"#,
    )
    .unwrap();
    // The test packages' person models, with no options.
    let people = wanderdelve_source::testing::folder().join("stock-models/assets/models");
    for entry in std::fs::read_dir(people).unwrap().flatten() {
        std::fs::copy(entry.path(), models.join(entry.file_name())).unwrap();
    }
    // A Land's own looks for the wolf: one it can wear, and one naming a pattern nobody has.
    let isle = dir.path().join("isle");
    std::fs::create_dir_all(isle.join("records/colorations")).unwrap();
    std::fs::write(
        isle.join("package.json"),
        r#"{"slug": "isle", "name": "Isle", "version": "0.1", "format": 3, "dependencies": []}"#,
    )
    .unwrap();
    std::fs::write(
        isle.join("records/colorations/wolf.json"),
        json!({
            "patterns": {"blotched": {"areas": {"coat": {"color": "coat", "marks": [{"kind": "patches", "color": "blotch"}]}}}},
            "colorations": [
                {"name": "grey-touched", "pattern": "blotched", "weight": 3, "colors": {"coat": "#6a6a64", "blotch": "#94928a"}},
                {"name": "lost", "pattern": "nowhere", "colors": {}}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let set = wanderdelve_source::PackageSet::in_folder(dir.path()).unwrap();
    let kit = Kit::read(&set).unwrap();
    (dir, kit)
}

#[test]
fn a_packages_own_colorations_join_the_body_worn_only_where_named() {
    let (_dir, kit) = kit();
    let wolf = kit.bodies.get("wolf").unwrap();
    assert!(wolf.patterns.contains_key("blotched"));
    let names: Vec<&str> = wolf
        .colorations
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    assert_eq!(
        names,
        ["grey-touched"],
        "one naming a pattern nobody has is left out"
    );
    assert_eq!(wolf.colorations[0]["weight"], 0, "never picked at random");
}

fn unit(id: i64, look: &Value, stance: Stance) -> Unit<'_> {
    Unit {
        id,
        look,
        npc: false,
        variants: 0,
        at: [10.0, 0.0, 20.0],
        yaw: 0.0,
        stance,
        act: None,
        hidden: false,
        stealthed: false,
        size: 0.0,
    }
}

#[test]
fn the_kit_holds_the_packages_bodies_and_clips() {
    let (_dir, kit) = kit();
    assert!(kit.bodies.get("orc").is_some_and(|b| b.skeleton == "humanoid"));
    assert!(kit.bodies.get("wolf").is_some());
    assert_eq!(kit.weapons["sword-fine"].extras["kind"], "sword");
    assert!(
        kit.baked
            .as_ref()
            .is_some_and(|b| b.clips.contains_key("Walk_Loop"))
    );
}

#[test]
fn each_unit_wears_its_marks_its_own_way_and_a_ghosts_body_as_it_did_alive() {
    let seeds: std::collections::HashSet<u32> = (1..=100).map(|i| mark_seed(-i)).collect();
    assert!(seeds.len() > 90, "{} of 100", seeds.len());
    assert!(seeds.iter().all(|&s| s < super::figures::MARK_SEEDS));
    // A ghost's body is drawn as unit -(1 << 40) less its player's id (death.rs's corpse_id).
    let corpse = -(1i64 << 40) - 42;
    assert_eq!(mark_seed(corpse), mark_seed(42));
}

#[test]
fn looks_fill_in_from_the_seeds_the_old_client_gave_them() {
    // Mobs share their creature's few looks; players, NPCs and corpses keep their own.
    let wolves: std::collections::HashSet<i64> = (1..=100).map(|i| look_seed(-i, false, 0)).collect();
    assert_eq!(wolves.len(), 8);
    assert_eq!(look_seed(-3, false, 0), look_seed(-11, false, 0));
    assert_eq!(
        (1..=100)
            .map(|i| look_seed(-i, false, 3))
            .collect::<std::collections::HashSet<_>>()
            .len(),
        3
    );
    assert_eq!(look_seed(-5, true, 0), -5);
    assert_eq!(look_seed(42, false, 0), 42);
    assert_eq!(look_seed(-(1 << 41), false, 0), -(1 << 41));
}

#[test]
fn everyone_is_drawn_once_made_and_moves_as_they_go() {
    let (_dir, kit) = kit();
    let mut cast = Cast::default();
    let person = json!({"hair": "long"});
    let orc = json!({"body": "orc"});
    let wolf = json!({"body": "wolf"});
    let slime = json!({"body": "slime"});
    let standing = Stance::default();
    let running = Stance {
        speed: 21.0,
        way: Way::Ahead,
        ..Stance::default()
    };
    let units = [
        unit(1, &person, standing.clone()),
        unit(-7, &orc, running.clone()),
        unit(-8, &wolf, standing.clone()),
        unit(-9, &slime, running.clone()),
    ];
    let figures = cast.frame(&kit, &units, 0.1);
    // A creature with no model isn't drawn; the slime is drawn on its own bones.
    assert_eq!(figures.len(), 3);
    assert_eq!(figures[2].matrices.len(), 6, "the slime's bones");
    let again = cast.frame(&kit, &units, 0.1);
    assert_eq!(again[0].mesh.id, figures[0].mesh.id, "made once");
    assert_ne!(again[1].matrices, figures[1].matrices, "the orc runs on");
    // Placed where it stands: its root bone's matrix carries it there.
    let root = glam::Mat4::from_cols_array(&figures[0].matrices[0]);
    assert!((root.w_axis.truncate() - glam::Vec3::new(10.0, 0.0, 20.0)).length() < 1e-4);
    // A new look is made again; one gone is let go.
    let bald = json!({"hair": "bald"});
    let figures = cast.frame(&kit, &[unit(1, &bald, standing.clone())], 0.1);
    assert_ne!(figures[0].mesh.id, again[0].mesh.id);
    // The dead fall once and lie still.
    let dead = Stance {
        dead: true,
        ..Stance::default()
    };
    let first = cast.frame(&kit, &[unit(1, &bald, dead.clone())], 5.0);
    let later = cast.frame(&kit, &[unit(1, &bald, dead)], 5.0);
    assert_eq!(first[0].matrices, later[0].matrices);
    // One hidden isn't drawn, but is kept: shown again, it's the same figure.
    let hidden = Unit {
        hidden: true,
        ..unit(1, &bald, standing.clone())
    };
    assert!(cast.frame(&kit, &[hidden], 0.1).is_empty());
    let shown = cast.frame(&kit, &[unit(1, &bald, standing.clone())], 0.1);
    assert_eq!(shown[0].mesh.id, first[0].mesh.id);
    // One stealthed is drawn see-through.
    let stealthed = Unit {
        stealthed: true,
        size: 0.0,
        ..unit(1, &bald, standing.clone())
    };
    assert!(!shown[0].stealthed && cast.frame(&kit, &[stealthed], 0.1)[0].stealthed);
}

#[test]
fn a_person_has_their_own_body_whatever_model_the_kit_has() {
    let (_dir, mut kit) = kit();
    let person = json!({"hair": "bald", "weapon": "sword", "build": 0.8});
    let units = [unit(1, &person, Stance::default())];
    let built = Cast::default().frame(&kit, &units, 0.1);
    // A model named for the humanoid skeleton doesn't stand in for the person's own.
    kit.models
        .insert("humanoid".into(), crate::testing::model("slime"));
    let made = Cast::default().frame(&kit, &units, 0.1);
    assert_eq!(made[0].matrices, built[0].matrices);
    assert_eq!(made[0].mesh.vertices.len(), built[0].mesh.vertices.len());
    assert_eq!(made[0].mesh.bones, built[0].mesh.bones);
}

#[test]
fn a_person_is_put_together_from_the_model_of_their_body_type_and_isnt_drawn_without_one() {
    let (_dir, mut kit) = kit();
    let person = json!({"bodyType": "female", "hair": "bald", "weapon": "sword", "build": 0.8,
        "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]}}});
    let units = [unit(1, &person, Stance::default())];
    // The test model has no plate, so it's left off.
    let plain = Cast::default().frame(&kit, &units, 0.1);
    // The dressed test model has.
    kit.models.insert(
        "person-curved".into(),
        crate::testing::model("person-curved-dressed"),
    );
    let made = Cast::default().frame(&kit, &units, 0.1);
    assert_eq!(made[0].mesh.bones, plain[0].mesh.bones);
    assert_ne!(made[0].mesh.vertices, plain[0].mesh.vertices, "in plate");
    // The other body types' models don't stand in for it.
    kit.models.remove("person-curved");
    assert!(Cast::default().frame(&kit, &units, 0.1).is_empty());
}

#[test]
fn a_look_naming_its_people_is_drawn_on_that_peoples_model_for_its_body_type() {
    let (_dir, mut kit) = kit();
    let orc = json!({"bodyType": "female", "people": "orc", "hair": "bald", "weapon": "sword",
        "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]}}});
    let units = [unit(1, &orc, Stance::default())];
    // Its people has no models, so it isn't drawn, even with the plain people's there.
    assert!(Cast::default().frame(&kit, &units, 0.1).is_empty());
    // On its people's model, which here has plate the plain one lacks.
    kit.models.insert(
        "person-orc-curved".into(),
        crate::testing::model("person-curved-dressed"),
    );
    let made = Cast::default().frame(&kit, &units, 0.1);
    let plain = json!({"bodyType": "female", "hair": "bald", "weapon": "sword",
        "armor": {"chest": {"type": "plate", "colors": ["#808080", "#404040"]}}});
    let plain = Cast::default().frame(&kit, &[unit(1, &plain, Stance::default())], 0.1);
    assert_ne!(made[0].mesh.vertices, plain[0].mesh.vertices, "in plate");
}

#[test]
fn a_creature_is_drawn_only_from_its_model() {
    let (_dir, mut kit) = kit();
    let slime = json!({"body": "slime", "build": 0.7});
    let units = [unit(-9, &slime, Stance::default())];
    let made = Cast::default().frame(&kit, &units, 0.1);
    let model = kit.models["slime"].clone();
    let drawn = super::assemble::put_together(&model, &super::look::Look::from_value(&slime), &kit.bodies);
    assert_eq!(made[0].mesh.bones, drawn.bones.len());
    kit.models.remove("slime");
    assert!(Cast::default().frame(&kit, &units, 0.1).is_empty());
}

#[test]
fn a_creature_plays_the_clips_its_model_names_for_its_roles() {
    let (_dir, mut kit) = kit();
    let slime = json!({"body": "slime"});
    let units = [unit(-9, &slime, Stance::default())];
    let mut model = kit.models["slime"].clone();
    let idle = model.extras["roles"]["idle"].as_str().unwrap().to_string();
    let other = model
        .clips
        .iter()
        .map(|c| c.name.clone())
        .find(|n| *n != idle)
        .unwrap();
    let posed = |kit: &Kit| Cast::default().frame(kit, &units, 0.3)[0].matrices.clone();
    kit.models.insert("slime".into(), model.clone());
    let as_built = posed(&kit);
    // Standing, it plays whatever its model names its idle.
    model.extras["roles"]["idle"] = json!(other);
    kit.models.insert("slime".into(), model);
    assert_ne!(posed(&kit), as_built);
}

/// How far apart two figures' bones named `which` are, at most.
fn apart(a: &super::figures::Figure, b: &super::figures::Figure, which: impl Fn(&str) -> bool) -> f32 {
    let bones = crate::testing::person(&super::look::Look::from_value(&json!({}))).bones;
    bones
        .iter()
        .enumerate()
        .filter(|(_, bone)| which(&bone.name))
        .flat_map(|(i, _)| a.matrices[i].iter().zip(&b.matrices[i]))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

#[test]
fn people_attack_with_all_of_them_standing_and_above_the_waist_on_the_move() {
    let (_dir, kit) = kit();
    let look = json!({"weapon": "sword"});
    let running = Stance {
        speed: 21.0,
        ..Stance::default()
    };
    let attack = |go, since| Act {
        go,
        role: "attack",
        since,
        looped: false,
    };
    // Each frame a tenth on, with what it does at each, and the last one drawn.
    let drawn = |stance: &Stance, acts: &[Option<Act>]| {
        let mut cast = Cast::default();
        let mut last = None;
        for act in acts {
            let unit = Unit {
                act: *act,
                ..unit(1, &look, stance.clone())
            };
            last = cast.frame(&kit, &[unit], 0.1).pop();
        }
        last.unwrap()
    };
    let swinging = [None, Some(attack(1, 0.2)), Some(attack(1, 0.3))];
    let legs = |bone: &str| {
        ["pelvis", "thigh", "calf", "foot"]
            .iter()
            .any(|p| bone.starts_with(p))
    };
    let hand = |bone: &str| bone == "hand_r";

    let (still, stood) = (
        drawn(&Stance::default(), &[None; 3]),
        drawn(&Stance::default(), &swinging),
    );
    assert!(apart(&still, &stood, hand) > 0.5);
    assert!(apart(&still, &stood, legs) > 0.05);
    let (run, ran) = (drawn(&running, &[None; 3]), drawn(&running, &swinging));
    assert!(apart(&run, &ran, hand) > 0.5);
    assert_eq!(apart(&run, &ran, legs), 0.0, "the legs run on");
    // A kick or spin takes the legs too.
    for role in ["kick", "spinningAttack"] {
        let act = |since| {
            Some(Act {
                role,
                ..attack(1, since)
            })
        };
        let spun = drawn(&running, &[None, act(0.2), act(0.3)]);
        assert!(apart(&run, &spun, legs) > 0.05, "{role}");
    }

    // It eases out of the swing once its clip's over, and is back as it was soon after.
    let mut acts = vec![Some(attack(1, 1.0)); 3];
    acts.push(Some(attack(1, 9.0)));
    let easing = drawn(&Stance::default(), &acts);
    let idle = drawn(&Stance::default(), &[None; 4]);
    assert!(apart(&easing, &idle, hand) > 0.01);
    acts.extend([Some(attack(1, 9.0)); 2]);
    let back = drawn(&Stance::default(), &acts);
    assert!(apart(&back, &drawn(&Stance::default(), &[None; 6]), |_| true) < 1e-6);

    // The dead don't, nor those swimming.
    let dead = Stance {
        dead: true,
        ..Stance::default()
    };
    let swimming = Stance {
        swimming: true,
        ..Stance::default()
    };
    for stance in [dead, swimming] {
        assert_eq!(
            drawn(&stance, &swinging).matrices,
            drawn(&stance, &[None; 3]).matrices
        );
    }
}

#[test]
fn creatures_attack_and_do_the_nearest_they_have_to_the_rest() {
    let (_dir, kit) = kit();
    let slime = json!({"body": "slime"});
    let drawn = |role: Option<&'static str>, looped| {
        let unit = Unit {
            act: role.map(|role| Act {
                go: 1,
                role,
                since: 0.3,
                looped,
            }),
            ..unit(-9, &slime, Stance::default())
        };
        Cast::default().frame(&kit, &[unit], 0.1).pop().unwrap().matrices
    };
    let idle = drawn(None, false);
    for role in ["attack", "bigAttack", "battleCry"] {
        assert_ne!(drawn(Some(role), false), idle, "{role}");
    }
    // It has no spell or shot of its own, and nothing to hold one with.
    assert_eq!(drawn(Some("cast"), false), drawn(Some("battleCry"), false));
    assert_eq!(drawn(Some("shoot"), false), drawn(Some("battleCry"), false));
    assert_eq!(drawn(Some("released"), false), drawn(Some("bigAttack"), false));
    // Nor any kind of swing but its plain one.
    for (kind, plain) in SWINGS {
        assert_eq!(drawn(Some(kind), false), drawn(Some(plain), false), "{kind}");
    }
    assert_eq!(drawn(Some("channel"), true), idle);
}

/// The figures of `units` from `cast` once every body asked for is made.
fn once_made(cast: &mut Cast, kit: &std::sync::Arc<Kit>, units: &[Unit<'_>]) -> Vec<super::figures::Figure> {
    let began = std::time::Instant::now();
    cast.frame_shared(kit, units, 0.1);
    while !cast.settled() {
        assert!(began.elapsed().as_secs() < 30, "made in time");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    cast.frame_shared(kit, units, 0.1)
}

#[test]
fn bodies_built_behind_are_drawn_once_made_and_a_new_look_once_its_made_too() {
    let (_dir, kit) = kit();
    let kit = std::sync::Arc::new(kit);
    let mut cast = Cast::behind();
    let person = json!({"hair": "long"});
    let orc = json!({"body": "orc"});
    let units = [
        unit(1, &person, Stance::default()),
        unit(-7, &orc, Stance::default()),
    ];
    let figures = once_made(&mut cast, &kit, &units);
    assert_eq!(figures.len(), 2, "both, in the order given");
    assert_eq!(
        figures[1].matrices.len(),
        Cast::default().frame(&kit, &units, 0.1)[1].matrices.len()
    );
    let bald = json!({"hair": "bald"});
    let changed = [unit(1, &bald, Stance::default())];
    let meanwhile = cast.frame_shared(&kit, &changed, 0.1);
    let later = once_made(&mut cast, &kit, &changed);
    assert!(
        meanwhile[0].mesh.id == figures[0].mesh.id || meanwhile[0].mesh.id == later[0].mesh.id,
        "the old body till the new one's made"
    );
    assert_ne!(later[0].mesh.id, figures[0].mesh.id);
}

#[test]
fn a_person_using_something_bends_to_it_till_they_move() {
    let (_dir, kit) = kit();
    let person = json!({"hair": "long"});
    let pose = |stance: Stance| {
        let mut cast = Cast::default();
        cast.frame(&kit, &[unit(1, &person, stance)], 0.5)[0]
            .matrices
            .clone()
    };
    let using = Stance {
        using: true,
        ..Stance::default()
    };
    let running = Stance {
        speed: 21.0,
        ..Stance::default()
    };
    assert_ne!(pose(using.clone()), pose(Stance::default()));
    assert_eq!(
        pose(Stance { speed: 21.0, ..using }),
        pose(running),
        "moving, they just move"
    );
}

#[test]
fn a_person_in_stealth_sneaks_as_they_go_and_stands_as_anyone_does() {
    let (_dir, kit) = kit();
    let person = json!({"hair": "long"});
    let pose = |stance: Stance| {
        let mut cast = Cast::default();
        cast.frame(&kit, &[unit(1, &person, stance)], 0.3)[0]
            .matrices
            .clone()
    };
    for way in [Way::Ahead, Way::Left, Way::Right, Way::Back] {
        let running = Stance {
            speed: 12.6,
            way,
            ..Stance::default()
        };
        let sneaking = Stance {
            sneaking: true,
            ..running.clone()
        };
        assert_ne!(pose(sneaking), pose(running), "{way:?}");
    }
    let still = Stance {
        sneaking: true,
        ..Stance::default()
    };
    assert_eq!(pose(still), pose(Stance::default()));
}

#[test]
fn a_person_runs_carrying_a_two_handed_weapon_or_holding_a_one_handed_one_drawn_and_swings_their_arms_with_it_put_away()
 {
    let (_dir, kit) = kit();
    let hand = |look: Value| {
        let running = Stance {
            speed: 21.0,
            way: Way::Ahead,
            ..Stance::default()
        };
        let mut cast = Cast::default();
        cast.frame(&kit, &[unit(1, &look, running)], 0.3)[0]
            .matrices
            .clone()
    };
    let bare = hand(json!({"hair": "long"}));
    assert_ne!(hand(json!({"hair": "long", "weapon": "greatsword"})), bare);
    assert_eq!(
        hand(json!({"hair": "long", "weapon": "greatsword", "sheathed": true})),
        bare
    );
    let sword = hand(json!({"hair": "long", "weapon": "sword"}));
    assert!(sword != bare && sword != hand(json!({"hair": "long", "weapon": "greatsword"})));
}

#[test]
fn a_cultist_is_drawn_without_what_their_model_doesnt_offer() {
    let (_dir, mut kit) = kit();
    let look = |trappings: &[&str]| json!({"bodyType": "female", "hair": "bald", "hands": "bare", "trappings": trappings});
    let (both, cowl) = (look(&["cowl", "ritual-knife"]), look(&["cowl"]));
    // The dressed test model offers both; without the knife is that model with its knife taken out.
    let offered = |values: &[&str]| {
        let mut model = crate::testing::model("person-curved-dressed");
        if !values.contains(&"ritual-knife") {
            model.parts.retain(|p| !p.name.contains("trappings=ritual-knife"));
            let options = model.extras["options"].as_array_mut().unwrap();
            options.retain(|o| o["value"] != "ritual-knife");
        }
        model
    };
    let mesh = |kit: &Kit, look: &Value| {
        Cast::default().frame(kit, &[unit(1, look, Stance::default())], 0.1)[0]
            .mesh
            .vertices
            .clone()
    };
    // Without the knife in the model, it's left off.
    kit.models.insert("person-curved".into(), offered(&["cowl"]));
    assert_eq!(mesh(&kit, &both), mesh(&kit, &cowl));
    // With it, it's worn.
    kit.models
        .insert("person-curved".into(), offered(&["cowl", "ritual-knife"]));
    assert_ne!(mesh(&kit, &both), mesh(&kit, &cowl));
}

#[test]
fn a_body_naming_a_preset_is_its_models_preset_with_its_own_look_over_it() {
    let mut kit = Kit::default();
    kit.models.insert("wolf".into(), crate::testing::model("wolf"));
    let body = |v: Value| super::bodies::BodyDef::from_value(&v);
    let wolf = body(json!({"skeleton": "canine"})).over(&kit.models["wolf"].extras["presets"]["wolf"]);
    // A World's grey wolf: the stock wolf's preset, a little bigger built.
    kit.bodies.insert(
        "grey-wolf",
        body(json!({"skeleton": "canine", "model": "wolf", "preset": "wolf", "look": {"build": 0.9}})),
    );
    kit.bodies.insert(
        "lost",
        body(json!({"skeleton": "canine", "model": "wolf", "preset": "nothing"})),
    );
    kit.lay_presets();
    let grey = kit.bodies.get("grey-wolf").unwrap();
    assert_eq!(grey.look["build"], json!(0.9));
    for (k, v) in &wolf.look {
        if k != "build" {
            assert_eq!(&grey.look[k], v, "{k}");
        }
    }
    assert_eq!(grey.colorations, wolf.colorations);
    assert_eq!(grey.patterns, wolf.patterns);
    // One whose preset isn't there is left as it is.
    assert!(kit.bodies.get("lost").unwrap().look.is_empty());
}

#[test]
fn a_body_eases_to_a_new_size_and_starts_at_its_own() {
    use super::cast::{SIZE_EASE_S, eased_size};
    assert_eq!(eased_size(0.0, 1.5, 0.016), 1.5, "drawn first at its size");
    assert_eq!(eased_size(0.0, 0.0, 0.016), 1.0, "0 is its own");
    let mut shown = 1.0;
    let mut last = shown;
    for _ in 0..10 {
        shown = eased_size(shown, 2.0, 0.016);
        assert!(shown > last && shown < 2.0, "{shown}");
        last = shown;
    }
    let later = eased_size(shown, 2.0, SIZE_EASE_S * 10.0);
    assert!((later - 2.0).abs() < 0.001, "{later}");
    assert!(eased_size(2.0, 1.0, 0.016) < 2.0, "it shrinks back too");
}
