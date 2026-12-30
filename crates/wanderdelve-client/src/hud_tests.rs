use std::sync::Arc;

use wanderdelve_protocol::messages::{Character, ServerMessage, ShownStatus, WelcomeFromServer};
use wanderdelve_rules::combat::{Class, Status};

use crate::hud::{Book, frame_view, initials, name_color};
use crate::scene::Scene;

fn book() -> Book {
    let class = Class {
        id: "mage".into(),
        statuses: vec![
            Status {
                id: "burning".into(),
                name: "Living Flame".into(),
                kind: "debuff".into(),
                icon: "flame".into(),
                icon_colors: vec!["#ff8000".into()],
                ..Default::default()
            },
            Status {
                id: "tracker".into(),
                name: "Tracker".into(),
                kind: "hidden".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    Book::of(&[Arc::new(class)])
}

#[test]
fn a_tile_with_no_icon_shows_its_names_initials() {
    assert_eq!(initials("Living Flame"), "LF");
    assert_eq!(initials("rend"), "RE");
    assert_eq!(initials(""), "?");
}

#[test]
fn names_show_players_blue_and_mobs_by_how_they_take_you() {
    let player = Character::default();
    let mob = |reaction: &str, level| Character {
        npc: true,
        reaction: reaction.into(),
        level,
        ..Default::default()
    };
    assert_eq!(name_color(&player, 5), egui::Color32::from_rgb(0x4d, 0xb8, 0xff));
    assert_eq!(
        name_color(&mob("friendly", 5), 5),
        egui::Color32::from_rgb(0, 0xff, 0)
    );
    assert_eq!(
        name_color(&mob("hostile", 5), 5),
        egui::Color32::from_rgb(0xff, 0, 0)
    );
    assert_eq!(
        name_color(&mob("hostile", 8), 5),
        egui::Color32::from_rgb(0xff, 0x80, 0)
    );
}

#[test]
fn a_frame_shows_its_units_name_health_absorb_and_statuses() {
    let mut scene = Scene::default();
    let you = Character {
        id: 1,
        name: "Ada".into(),
        level: 4,
        health: 30.0,
        max_health: 120.0,
        absorb: 12.0,
        statuses: vec![
            ShownStatus {
                status: "burning".into(),
                class: "mage".into(),
                stacks: 2,
                lasts: 10.0,
                ..Default::default()
            },
            ShownStatus {
                status: "tracker".into(),
                class: "mage".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: you.clone(),
        ..Default::default()
    }));
    scene.advance(4.0);
    let view = frame_view(&scene, &book(), scene.you.as_ref().unwrap(), 4);
    assert_eq!(view.name, "Ada (4)");
    assert_eq!((view.health, view.absorb), (0.25, 0.1));
    assert_eq!(view.text, "30 / 120");
    assert_eq!(view.statuses.len(), 1);
    let burning = &view.statuses[0];
    assert_eq!(
        (burning.letters.as_str(), burning.stacks, burning.debuff),
        ("LF", 2, true)
    );
    assert!((burning.run.unwrap() - 0.4).abs() < 1e-6);
    assert_eq!((burning.class.as_str(), burning.id.as_str()), ("mage", "burning"));
    assert_eq!(burning.name, "Living Flame");
    assert_eq!(burning.left, Some(6.0));
    let orange = egui::Color32::from_rgb(0xff, 0x80, 0x00);
    assert_eq!((burning.icon.as_str(), burning.tint), ("flame", orange.into()));
}

#[test]
fn an_ability_shows_its_own_icon_and_colours_then_a_statuss_then_none() {
    use wanderdelve_rules::combat::Ability;
    let class = Class {
        id: "mage".into(),
        abilities: vec![Ability {
            id: "bolt".into(),
            icon: "lightning".into(),
            icon_colors: vec!["#000000".into(), "#ffffff".into()],
            ..Default::default()
        }],
        statuses: vec![Status {
            id: "chill".into(),
            icon: "snowflake".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let book = Book::of(&[Arc::new(class)]);
    let (icon, tint) = book.icon("mage", "bolt");
    assert_eq!(icon, "lightning");
    assert_eq!((tint.from, tint.to), (egui::Color32::BLACK, egui::Color32::WHITE));
    assert_eq!(
        book.icon("mage", "chill"),
        ("snowflake".into(), egui::Color32::WHITE.into())
    );
    assert_eq!(book.icon("mage", "nothing").0, "");
    assert_eq!(book.icon("other", "bolt").0, "");
}

#[test]
fn a_party_frame_shows_a_members_health_resource_and_where_they_are() {
    use crate::hud::party_view;
    use wanderdelve_protocol::messages::{PartyMember, PartyResource, PartyStatusFromServer};
    let bob = PartyMember {
        id: 2,
        name: "Bob".into(),
        online: true,
        ..PartyMember::default()
    };
    let status = PartyStatusFromServer {
        id: 2,
        level: 5,
        health: 50.0,
        max_health: 200.0,
        resource: Some(PartyResource {
            kind: "mana".into(),
            have: 30.0,
            max: 60.0,
            ..Default::default()
        }),
        zone: "Mirefen".into(),
        ..Default::default()
    };
    let view = party_view(&bob, Some(&status), false);
    assert_eq!(
        (view.name.as_str(), view.health, view.text.as_str()),
        ("Bob (5)", 0.25, "50 / 200")
    );
    assert_eq!(view.resource.map(|r| r.0), Some(0.5));
    assert_eq!(view.place, "in Mirefen");
    assert_eq!(party_view(&bob, Some(&status), true).place, "");
    let hireling = PartyMember {
        hireling: true,
        holds: "moon".into(),
        ..bob.clone()
    };
    let waiting = PartyStatusFromServer {
        id: 2,
        level: 5,
        class: "warrior".into(),
        ..Default::default()
    };
    let view = party_view(&hireling, Some(&waiting), false);
    assert_eq!(
        (view.name.as_str(), view.place.as_str()),
        ("Bob (5)", "waits for a dungeon")
    );
    assert_eq!(view.holds, "moon", "shows the symbol it keeps held");
    let dead = PartyStatusFromServer {
        death: "dead".into(),
        ..status.clone()
    };
    assert_eq!(party_view(&bob, Some(&dead), true).text, "Dead");
    let away = PartyMember { online: false, ..bob };
    let view = party_view(&away, Some(&status), false);
    assert_eq!(
        (
            view.state.as_str(),
            view.text.as_str(),
            view.resource,
            view.place.as_str()
        ),
        ("away", "Away", None, "")
    );
}

#[test]
fn slots_show_what_you_know_with_their_keys_and_waits() {
    use crate::hud::slot_views;
    use wanderdelve_protocol::messages::{CooldownFromServer, LockoutFromServer};
    use wanderdelve_rules::combat::Ability;
    let class = Class {
        id: "cleric".into(),
        abilities: vec![
            Ability {
                id: "smite".into(),
                name: "Holy Smite".into(),
                level: 1,
                school: "holy".into(),
                icon: "sun".into(),
                ..Default::default()
            },
            Ability {
                id: "heal".into(),
                name: "Heal".into(),
                level: 1,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let book = Book::of(&[Arc::new(class)]);
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            class: "cleric".into(),
            level: 3,
            ..Default::default()
        },
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Cooldown(CooldownFromServer {
        ability: "heal".into(),
        seconds: 8.0,
    }));
    scene.hear(&ServerMessage::Lockout(LockoutFromServer {
        school: "holy".into(),
        seconds: 2.0,
    }));
    scene.advance(4.0);
    let slots = slot_views(&scene, &book, false, |b, s| format!("{}{}", b + 1, s + 1));
    assert_eq!(slots.len(), 12);
    let attack = &slots[0];
    assert_eq!(
        (attack.ability.as_str(), attack.letters.as_str(), attack.attacking),
        ("attack", "AT", None)
    );
    let smite = &slots[1];
    assert_eq!(
        (smite.ability.as_str(), smite.letters.as_str(), smite.key.as_str()),
        ("smite", "HS", "12")
    );
    assert!(!smite.locked && smite.to_go == 0.0);
    assert_eq!(
        (smite.icon.as_str(), slots[2].icon.as_str()),
        ("sun", ""),
        "an icon where it names one"
    );
    assert!(smite.answer.is_none() && !smite.casting);
    let heal = &slots[2];
    assert_eq!(
        (heal.letters.as_str(), heal.count.as_str(), heal.to_go),
        ("HE", "4.0", 0.5)
    );
    assert_eq!(slots[3].ability, "");
    scene.hear(&ServerMessage::Attacking(
        wanderdelve_protocol::messages::AttackingFromServer { target: -4 },
    ));
    let slots = slot_views(&scene, &book, false, |b, s| format!("{}{}", b + 1, s + 1));
    assert!(slots[0].attacking.is_some(), "Attack marches while you attack");
    let went = |k: usize| slots[k].answer.map(|(a, _)| a);
    assert_eq!(went(0), Some(crate::scene::Answer::Went));
    assert_eq!(went(1), None);
}

#[test]
fn nameplates_shrink_with_distance_but_your_targets_stays_large() {
    use crate::hud::plate_scale;
    assert_eq!(plate_scale(10.0, false), 1.0);
    assert_eq!(plate_scale(85.0, false), 0.875);
    assert_eq!(plate_scale(400.0, false), 0.75);
    assert_eq!(plate_scale(400.0, true), 1.25);
}

#[test]
fn your_class_plays_with_what_your_origin_gives_it() {
    let mut book = book();
    let origin: wanderdelve_world::Origin = serde_json::from_value(serde_json::json!({
        "id": "stock-gameplay:elf",
        "abilities": [{"id": "sprint", "name": "Sprint"}],
        "statuses": [{"id": "fleet", "name": "Fleet", "kind": "buff"}]
    }))
    .unwrap();
    book.play_as("mage", Some(&origin));
    assert_eq!(book.ability("mage", "sprint").0, "Sprint");
    assert_eq!(book.status("mage", "fleet").0, "Fleet");
    assert_eq!(
        book.status("mage", "burning").0,
        "Living Flame",
        "keeping the class's own"
    );
    book.play_as("nobody", Some(&origin));
}

#[test]
fn an_item_on_a_bar_shows_its_icon_initials_and_how_many_you_carry() {
    use crate::hud::{SlotView, with_items};
    use wanderdelve_protocol::messages::{InventoryFromServer, ShownItem};
    let slot = |ability: &str| SlotView {
        bar: 0,
        slot: 0,
        ability: ability.into(),
        letters: String::new(),
        icon: String::new(),
        tint: egui::Color32::WHITE.into(),
        key: String::new(),
        to_go: 0.0,
        count: String::new(),
        locked: false,
        off: crate::usable::Off::No,
        glow: false,
        queued: false,
        attacking: None,
        answer: None,
        casting: false,
        carried: None,
    };
    let potions = |at: &str, count| ShownItem {
        at: at.into(),
        name: "Health Potion".into(),
        r#use: "item:stock-gameplay:health-potion".into(),
        icon: "heart-bottle".into(),
        icon_colors: vec!["#e04040".into()],
        count,
        ..Default::default()
    };
    let mut inventory = crate::items::Inventory::default();
    inventory.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![potions("bag:0", 3), potions("bag:4", 2)],
        ..Default::default()
    }));
    let mut views = [
        slot("item:stock-gameplay:health-potion"),
        slot("item:stock-gameplay:oat-cake"),
        slot("smite"),
    ];
    with_items(&mut views, &inventory);
    let shown: Vec<_> = views
        .iter()
        .map(|v| (v.letters.as_str(), v.icon.as_str(), v.carried, v.off))
        .collect();
    assert_eq!(
        shown,
        [
            ("HP", "heart-bottle", Some(5), crate::usable::Off::No),
            ("OC", "", Some(0), crate::usable::Off::Blocked),
            ("", "", None, crate::usable::Off::No),
        ]
    );
    let red = egui::Color32::from_rgb(0xe0, 0x40, 0x40);
    assert_eq!(views[0].tint, red.into(), "drawn in its own colour");
}

#[test]
fn the_right_bars_start_below_the_minimap() {
    let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let first = crate::hud::slot_rect(view, crate::bars::BOTTOM_BARS, 0);
    assert!(first.top() >= 232.0, "the minimap reaches down to about 230 px");
    let last = crate::hud::slot_rect(view, crate::bars::BOTTOM_BARS + 1, crate::keys::BAR_SLOTS - 1);
    assert!(last.bottom() < view.bottom());
}

#[test]
fn a_system_action_on_a_slot_shows_its_name() {
    assert_eq!(book().ability("mage", "sys:bags").0, "Bags");
}

#[test]
fn on_a_phone_your_target_says_who_it_fights_and_your_focus_sits_beside_it() {
    let mut scene = Scene::default();
    let unit = |id: i64, name: &str, target: i64| Character {
        id,
        name: name.into(),
        level: 4,
        health: 50.0,
        max_health: 100.0,
        target,
        ..Default::default()
    };
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: unit(1, "Ada", 2),
        ..Default::default()
    }));
    scene.near.insert(2, unit(2, "Boar", 3));
    scene.near.insert(3, unit(3, "Cal", 2));
    scene.focus = 3;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(851.0, 393.0));
    let shown_on = |phone: bool| {
        let interface = crate::options::Interface {
            minimal_frames: true,
            phone,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let mut shown = None;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let ctx = ui.ctx();
            let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), screen);
            let looks = crate::looks::Looks::default();
            shown = Some(crate::hud::frames(
                &painter,
                screen,
                &scene,
                &book(),
                &looks,
                &interface,
            ));
        });
        out.textures_delta.clear();
        let shown = shown.unwrap();
        shown.targets.iter().find(|(_, id)| *id == 3).unwrap().0
    };
    // Your frame and your target's, 140 wide and 12 apart from 48 in, then your focus's beside
    // them.
    let focus = shown_on(true);
    assert_eq!((focus.left(), focus.top()), (48.0 + 2.0 * 152.0, 12.0));
    // On a desktop your target's target has a frame there, and your focus goes under.
    let focus = shown_on(false);
    assert_eq!(focus.left(), 12.0 + 152.0);
    assert!(focus.top() > 12.0);
}

#[test]
fn a_frame_s_line_under_its_bar_makes_it_taller() {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    let mut view = frame_view(&scene, &book(), scene.you.as_ref().unwrap(), 4);
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let ctx = ui.ctx();
        let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
        let look = crate::hud::FrameLook::MINIMAL;
        let (plain, _) = crate::hud::draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
        view.under = "fighting Cal".into();
        let (taller, _) = crate::hud::draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
        assert_eq!(taller.height() - plain.height(), 14.0);
    });
    out.textures_delta.clear();
}

#[test]
fn the_xp_bar_shows_how_far_into_your_level_you_are_and_your_rested_past_it() {
    use wanderdelve_protocol::messages::XpFromServer;
    let xp = |xp, next, rested| XpFromServer {
        xp,
        next,
        rested,
        ..Default::default()
    };
    assert_eq!(crate::hud::xp_shares(&xp(250, 1000, 250)), Some((0.25, 0.5)));
    assert_eq!(crate::hud::xp_shares(&xp(900, 1000, 500)), Some((0.9, 1.0)));
    assert_eq!(crate::hud::xp_shares(&xp(0, 0, 0)), None, "none at the level cap");
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Xp(xp(10, 100, 0)));
    assert_eq!(scene.xp.as_ref().map(|x| x.xp), Some(10));
}

#[test]
fn a_friendly_npc_shows_its_bar_only_once_its_hurt_or_targeted() {
    use crate::hud::shows_bar;
    let unit = |npc: bool, reaction: &str, health: f64| Character {
        id: 7,
        npc,
        reaction: reaction.into(),
        health,
        max_health: 100.0,
        ..Default::default()
    };
    assert!(
        !shows_bar(&unit(true, "friendly", 100.0), 0),
        "unhurt, a name alone"
    );
    assert!(shows_bar(&unit(true, "friendly", 100.0), 7), "your target");
    assert!(shows_bar(&unit(true, "friendly", 60.0), 0), "hurt");
    assert!(
        shows_bar(&unit(true, "hostile", 100.0), 0),
        "an enemy keeps its bar"
    );
    assert!(shows_bar(&unit(false, "", 100.0), 0), "and a player theirs");
}

#[test]
fn a_stealth_seer_shows_its_mark_only_while_youre_stealthed() {
    use crate::hud::shows_seer_mark;
    let seer = |sees_stealth: bool, dead: bool| Character {
        id: 7,
        sees_stealth,
        dead,
        ..Default::default()
    };
    let you = |stealth: &str| Character {
        id: 1,
        stealth: stealth.into(),
        ..Default::default()
    };
    assert!(
        shows_seer_mark(&seer(true, false), &you("seen")),
        "you're stealthed"
    );
    assert!(!shows_seer_mark(&seer(true, false), &you("")), "you aren't");
    assert!(
        !shows_seer_mark(&seer(false, false), &you("seen")),
        "it can't see you"
    );
    assert!(!shows_seer_mark(&seer(true, true), &you("seen")), "it's dead");
}

#[test]
fn your_frame_shows_your_main_resource_under_your_health() {
    use wanderdelve_rules::combat::Resource;
    let resource = |key: &str, kind: &str| Resource {
        key: key.into(),
        kind: kind.into(),
        ..Default::default()
    };
    let class = Class {
        id: "mage".into(),
        resources: vec![resource("charges", "points"), resource("mana", "mana")],
        ..Default::default()
    };
    let book = Book::of(&[Arc::new(class)]);
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            class: "mage".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    scene.resources.insert("mana".into(), 30.0);
    scene.max_resources.insert("mana".into(), 120.0);
    let (share, color) = crate::hud::your_resource(&scene, &book).expect("points are passed over");
    assert_eq!(share, 0.25);
    assert_eq!(color, egui::Color32::from_rgb(0x3b, 0x6f, 0xd8));
    assert!(
        crate::hud::your_resource(&scene, &self::book()).is_none(),
        "a class with none"
    );

    let mut view = frame_view(&scene, &book, scene.you.as_ref().unwrap(), 4);
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let painter = egui::Painter::new(
            ui.ctx().clone(),
            egui::LayerId::background(),
            egui::Rect::EVERYTHING,
        );
        let look = crate::hud::FrameLook::MINIMAL;
        let (plain, _) = crate::hud::draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
        view.resource = Some((share, color));
        let (taller, _) = crate::hud::draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
        assert_eq!(
            taller.height() - plain.height(),
            6.0,
            "a bar 4 tall, 2 under its health"
        );
    });
    out.textures_delta.clear();
}

#[test]
fn a_mobs_frame_stars_a_rare_then_an_elite_or_a_boss() {
    use crate::hud::{Mark, marks_of};
    let mob = |classification: &str, rare| Character {
        npc: true,
        classification: classification.into(),
        rare,
        ..Default::default()
    };
    assert_eq!(marks_of(&mob("normal", false)), vec![]);
    assert_eq!(marks_of(&mob("", true)), vec![Mark::Rare]);
    assert_eq!(marks_of(&mob("elite", false)), vec![Mark::Elite]);
    assert_eq!(marks_of(&mob("boss", false)), vec![Mark::Boss]);
    assert_eq!(marks_of(&mob("elite", true)), vec![Mark::Rare, Mark::Elite]);
    let scene = Scene::default();
    assert_eq!(
        frame_view(&scene, &book(), &mob("boss", false), 4).marks,
        vec![Mark::Boss]
    );
}

#[test]
fn a_star_has_five_tips_round_its_middle_the_first_straight_up() {
    let center = egui::pos2(10.0, 10.0);
    let points = crate::hud::star_points(center, 5.0);
    assert_eq!(points.len(), 10);
    assert!((points[0] - egui::pos2(10.0, 5.0)).length() < 1e-4);
    for (k, p) in points.iter().enumerate() {
        let reach = (*p - center).length();
        let want = if k % 2 == 0 { 5.0 } else { 2.1 };
        assert!((reach - want).abs() < 1e-4, "{k}: {reach}");
    }
}

#[test]
fn a_frames_stars_draw_in_both_looks_without_changing_its_size() {
    use crate::hud::{FrameLook, Mark, draw_frame};
    let scene = Scene::default();
    let mut view = frame_view(&scene, &book(), &Character::default(), 4);
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let painter = egui::Painter::new(
            ui.ctx().clone(),
            egui::LayerId::background(),
            egui::Rect::EVERYTHING,
        );
        for look in [FrameLook::FULL, FrameLook::MINIMAL] {
            view.marks = vec![];
            let (plain, _) = draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
            view.marks = vec![Mark::Rare, Mark::Boss];
            let (marked, _) = draw_frame(&painter, egui::Pos2::ZERO, &view, &look);
            assert_eq!(plain, marked);
        }
    });
    out.textures_delta.clear();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the stars over"]
fn picture_of_frames_stars() {
    use crate::hud::{FrameLook, Mark, draw_frame};
    let scene = Scene::default();
    let book = book();
    let mob = |name: &str, classification: &str, rare| Character {
        npc: true,
        name: name.into(),
        level: 12,
        reaction: "hostile".into(),
        classification: classification.into(),
        rare,
        health: 70.0,
        max_health: 100.0,
        ..Default::default()
    };
    let mobs = [
        mob("Fen Lurker", "normal", false),
        mob("Old Gristle", "", true),
        mob("Bog Brute", "elite", false),
        mob("Grey Widow", "elite", true),
        mob("The Hydra", "boss", false),
    ];
    let views: Vec<_> = mobs.iter().map(|m| frame_view(&scene, &book, m, 10)).collect();
    assert_eq!(views[3].marks, vec![Mark::Rare, Mark::Elite]);
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(420.0, 330.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let painter = ui.painter();
            painter.rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(0x4a, 0x5a, 0x3a));
            for (col, look) in [FrameLook::FULL, FrameLook::MINIMAL].iter().enumerate() {
                let mut y = 8.0;
                for view in &views {
                    let at = egui::pos2(8.0 + col as f32 * 210.0, y);
                    y = draw_frame(painter, at, view, look).0.bottom() + 8.0;
                }
            }
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the frames");
    image
        .save(crate::testing::pictures_dir().join("frame-stars.png"))
        .unwrap();
}

#[test]
fn a_party_too_big_for_the_screen_s_height_goes_on_in_another_column() {
    use wanderdelve_protocol::messages::{PartyFromServer, PartyMember};
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    let members: Vec<PartyMember> = (1..=20)
        .map(|id| PartyMember {
            id,
            name: format!("M{id}"),
            online: true,
            ..PartyMember::default()
        })
        .collect();
    scene.hear(&ServerMessage::Party(PartyFromServer {
        leader: 1,
        members,
        ..Default::default()
    }));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 400.0));
    let ctx = egui::Context::default();
    let mut shown = None;
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), screen);
        let interface = crate::options::Interface::default();
        let looks = crate::looks::Looks::default();
        shown = Some(crate::hud::frames(
            &painter,
            screen,
            &scene,
            &book(),
            &looks,
            &interface,
        ));
    });
    out.textures_delta.clear();
    let frames: Vec<egui::Rect> = shown
        .unwrap()
        .targets
        .iter()
        .filter(|(_, id)| (2..=20).contains(id))
        .map(|(r, _)| *r)
        .collect();
    assert_eq!(frames.len(), 19);
    for r in &frames {
        assert!(r.bottom() <= screen.bottom(), "{r:?} runs off the screen");
    }
    let columns: std::collections::BTreeSet<i64> = frames.iter().map(|r| r.left() as i64).collect();
    assert!(columns.len() > 1, "all in one column: {columns:?}");
}

#[test]
fn your_target_s_frame_has_a_mark_button_over_its_badge_corner() {
    let mut scene = Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            target: -9,
            ..Default::default()
        },
        ..Default::default()
    }));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 400.0));
    let shown = |scene: &Scene| {
        let ctx = egui::Context::default();
        let mut shown = None;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), screen);
            let looks = crate::looks::Looks::default();
            let interface = crate::options::Interface::default();
            shown = Some(crate::hud::frames(
                &painter,
                screen,
                scene,
                &book(),
                &looks,
                &interface,
            ));
        });
        out.textures_delta.clear();
        shown.unwrap()
    };
    assert_eq!(shown(&scene).mark_button, None, "no target in sight, no button");
    scene.near.insert(
        -9,
        Character {
            id: -9,
            name: "Goblin".into(),
            npc: true,
            ..Default::default()
        },
    );
    let shown = shown(&scene);
    let (button, id) = shown.mark_button.expect("a button on the target's frame");
    let frame = shown.targets.iter().find(|(_, t)| *t == -9).unwrap().0;
    assert_eq!(id, -9);
    assert!(button.contains(frame.right_top() + egui::vec2(-4.0, 4.0)));
}

#[test]
fn the_leader_has_a_bar_beside_each_hirelings_frame_and_no_one_else_does() {
    use wanderdelve_protocol::messages::{PartyFromServer, PartyMember};
    let shown = |leader: i64| {
        let mut scene = Scene::default();
        scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
            you: Character {
                id: 1,
                name: "Ada".into(),
                ..Default::default()
            },
            ..Default::default()
        }));
        let member = |id: i64, name: &str, hireling: bool| PartyMember {
            id,
            name: name.into(),
            online: true,
            hireling,
            holds: if hireling { "moon".into() } else { String::new() },
            ..PartyMember::default()
        };
        let hired = 1 << 41;
        scene.hear(&ServerMessage::Party(PartyFromServer {
            leader,
            members: vec![
                member(1, "Ada", false),
                member(2, "Bob", false),
                member(hired, "Wren", true),
            ],
            ..Default::default()
        }));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 600.0));
        let ctx = egui::Context::default();
        let mut shown = None;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), screen);
            let looks = crate::looks::Looks::default();
            let interface = crate::options::Interface::default();
            shown = Some(crate::hud::frames(
                &painter,
                screen,
                &scene,
                &book(),
                &looks,
                &interface,
            ));
        });
        out.textures_delta.clear();
        (shown.unwrap(), hired)
    };
    let (led, hired) = shown(1);
    let frame = led.targets.iter().find(|(_, id)| *id == hired).unwrap().0;
    assert_eq!(led.hireling_buttons.len(), 5);
    assert!(
        led.hireling_buttons
            .iter()
            .all(|(r, v, _, _)| v.id == hired && r.left() > frame.right())
    );
    let (following, _) = shown(2);
    assert!(
        following.hireling_buttons.is_empty(),
        "only the leader orders them"
    );
}
