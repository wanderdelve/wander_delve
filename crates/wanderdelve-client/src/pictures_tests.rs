//! Pictures of the screens, for a person to look over. They need a GPU, so they're ignored
//! unless asked for: `cargo test -p wanderdelve-client -- --ignored pictures`. They land in
//! `target/screens/`.

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::screens::start::Start;
use crate::testing::{click, fresh, harness_from};
use crate::{App, Screen, Shared};

/// Runs frames till no spinner turns, as one does till what it waits for is done, and what's
/// shown has settled.
fn still(harness: &mut Harness<'_, App>) {
    harness.step();
    crate::testing::wait_until(harness, "the spinner", "stopped", |h| {
        h.query_by_role(egui::accesskit::Role::ProgressIndicator)
            .is_none()
    });
    harness.run();
}

/// Draws `screen` in a 1280 by 800 window, after `steps` have clicked through it, and saves it
/// as `<name>.png`.
pub fn picture(
    name: &str,
    screen: impl Screen + 'static,
    shared: Shared,
    steps: impl FnOnce(&mut Harness<'_, App>),
) {
    let mut harness = harness_from(Harness::builder().wgpu(), App::new(screen, shared));
    still(&mut harness);
    steps(&mut harness);
    still(&mut harness);
    let image = harness.render().expect("the GPU draws the screen");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

/// As `picture`, on a phone, saved as `phone-<name>.png`.
fn phone_screen(
    name: &str,
    screen: impl Screen + 'static,
    shared: Shared,
    steps: impl FnOnce(&mut Harness<'_, App>),
) {
    let mut harness = crate::testing::on_a_phone(Harness::builder().wgpu(), screen, shared);
    still(&mut harness);
    steps(&mut harness);
    still(&mut harness);
    let image = harness.render().expect("the GPU draws the screen");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join(format!("phone-{name}.png"))).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_start_screen() {
    let (_dir, shared) = fresh();
    picture("start", Start::default(), shared, |_| {});
    let (_dir, shared) = fresh();
    phone_screen("start", Start::default(), shared, |_| {});
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_credits() {
    let install = |shared: &Shared| {
        let stock = wanderdelve_source::testing::stock_folder().join("stock-gameplay");
        let release = wanderdelve_source::release::build(&stock).unwrap();
        release.write_to(&shared.folders.packages()).unwrap();
    };
    let manifest = wanderdelve_source::testing::stock_folder().join("stock-gameplay/package.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
    let stock = format!("Stock gameplay {}", manifest["version"].as_str().unwrap());
    let stock = stock.as_str();
    let (_dir, shared) = fresh();
    install(&shared);
    picture("credits", Start::default(), shared, |h| click(h, "Credits"));
    let (_dir, shared) = fresh();
    install(&shared);
    picture("credits-stock-gameplay", Start::default(), shared, |h| {
        click(h, "Credits");
        click(h, stock);
    });
    let (_dir, shared) = fresh();
    install(&shared);
    phone_screen("credits-stock-gameplay", Start::default(), shared, |h| {
        click(h, "Credits");
        click(h, stock);
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_options_screen() {
    let (_dir, shared) = fresh();
    picture("options-graphics", Start::default(), shared, |h| {
        click(h, "Options")
    });
    for section in ["Graphics", "Interface"] {
        let (_dir, shared) = fresh();
        let name = format!("options-{}", section.to_lowercase());
        phone_screen(&name, Start::default(), shared, |h| {
            click(h, "Options");
            click(h, section);
        });
    }
    let (_dir, shared) = fresh();
    picture("options-audio", Start::default(), shared, |h| {
        click(h, "Options");
        click(h, "Audio");
    });
    let (_dir, shared) = fresh();
    picture("options-keys", Start::default(), shared, |h| {
        click(h, "Options");
        click(h, "Keybindings");
        click(h, "W");
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_play_screen() {
    use crate::play_screen_tests::{knight_world, world};
    use crate::screens::play::PlayScreen;
    use std::sync::Arc;

    let mut cover = Vec::new();
    image::RgbaImage::from_fn(320, 180, |x, y| {
        image::Rgba([(40 + x / 4) as u8, (50 + y / 3) as u8, 70, 255])
    })
    .write_to(&mut std::io::Cursor::new(&mut cover), image::ImageFormat::Png)
    .unwrap();
    let mut worlds = knight_world();
    worlds.worlds[0].cover = Some(cover.into());
    worlds.worlds.push(world("testbed", "Testbed"));
    let mut broken = world("old", "Old World");
    broken.problem = Some("it's a version 1 world".into());
    worlds.worlds.push(broken);
    worlds.names.lock().unwrap().insert("ember".into(), "Nev".into());

    let (_dir, mut shared) = fresh();
    shared.worlds = Arc::new(worlds);
    let steps = |h: &mut Harness<'_, App>| {
        crate::testing::wait_for(h, "Emberwake");
        click(h, "Emberwake");
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run();
        click(h, "Knight · Praesidium · level 24");
    };
    let worlds = shared.worlds.clone();
    picture("play", PlayScreen::default(), shared, steps);
    let (_dir, mut shared) = fresh();
    shared.worlds = worlds;
    phone_screen("play", PlayScreen::default(), shared, steps);
    let (_dir, shared) = fresh();
    picture("play-empty", PlayScreen::default(), shared, |_| {});
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_making_a_character() {
    use crate::screens::new_character::{Draft, OriginStep};
    use crate::worlds::{ClassChoice, OriginChoice, WorldDetails};
    use serde_json::Value;
    use std::sync::Arc;

    let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let classes: Vec<ClassChoice> = [
        include_str!("../../../stock/stock-gameplay/records/classes/warrior.json"),
        include_str!("../../../stock/stock-gameplay/records/classes/paladin.json"),
        include_str!("../../../stock/stock-gameplay/records/classes/druid.json"),
        include_str!("../../../stock/stock-gameplay/records/classes/mage.json"),
    ]
    .into_iter()
    .map(|text| {
        let class = json(text);
        ClassChoice {
            id: class["id"].as_str().unwrap().into(),
            name: class["name"].as_str().unwrap().into(),
            description: class["description"].as_str().unwrap_or_default().into(),
            specializations: Default::default(),
        }
    })
    .collect();
    let origins: Vec<OriginChoice> = [
        include_str!("../../../stock/stock-gameplay/records/origins/human.json"),
        include_str!("../../../stock/stock-gameplay/records/origins/elf.json"),
        include_str!("../../../stock/stock-gameplay/records/origins/dwarf.json"),
    ]
    .into_iter()
    .map(|text| {
        let origin = json(text);
        OriginChoice {
            id: origin["id"].as_str().unwrap().into(),
            name: origin["name"].as_str().unwrap().into(),
            description: origin["description"].as_str().unwrap_or_default().into(),
            body: origin["body"].as_str().unwrap_or_default().into(),
            look: origin["look"].as_object().cloned().unwrap_or_default(),
            classes: classes.iter().map(|c| c.id.clone()).collect(),
        }
    })
    .collect();
    let details = Arc::new(WorldDetails { origins, classes });
    let shot = |name: &str, steps: &[&str]| {
        let (_dir, shared) = fresh();
        let steps: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
        picture(
            name,
            OriginStep::new(Draft::new("ember", "Emberwake", "Nev", details.clone())),
            shared,
            move |h| {
                for step in &steps {
                    h.get_by_role_and_label(egui::accesskit::Role::Button, step)
                        .click();
                    h.run();
                }
            },
        );
    };
    shot("new-origin", &[]);
    shot("new-class", &["Elf"]);
    shot("new-look", &["Elf", "Paladin"]);
    let (_dir, shared) = fresh();
    let draft = Draft::new("ember", "Emberwake", "Nev", details.clone());
    phone_screen("new-look", OriginStep::new(draft), shared, |h| {
        for step in ["Elf", "Paladin"] {
            h.get_by_role_and_label(egui::accesskit::Role::Button, step)
                .click();
            h.run();
        }
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_join_screen() {
    let server = crate::testing::Server::at_sea();
    for phone in [false, true] {
        let (_dir, shared) = fresh();
        crate::servers::save(
            &shared.folders.servers(),
            &[
                crate::servers::Saved {
                    name: "The club".into(),
                    address: server.addr.clone(),
                },
                crate::servers::Saved {
                    name: "Sam's old box".into(),
                    address: "127.0.0.1:1".into(),
                },
            ],
        )
        .unwrap();
        let steps = |h: &mut Harness<'_, App>| {
            crate::testing::wait_until_shows(h, " / 40 playing");
            h.get_by_label("The club").click();
            h.run_steps(3);
        };
        let screen = crate::screens::join::JoinScreen::default();
        if phone {
            phone_screen("join", screen, shared, steps);
        } else {
            picture("join", screen, shared, steps);
        }
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_play_hud() {
    use crate::options::Interface;
    play_hud_picture(Interface::default(), "play-hud.png");
    let minimal = Interface {
        minimal_frames: true,
        grid_frames: true,
        hide_party_frames: true,
        ..Interface::default()
    };
    play_hud_picture(minimal, "play-hud-minimal.png");
    let both = Interface {
        grid_frames: true,
        grid_vertical: true,
        ..Interface::default()
    };
    play_hud_picture(both, "play-hud-grid.png");
    let phone = Interface {
        minimal_frames: true,
        phone: true,
        ..Interface::default()
    };
    play_hud_picture(phone, "play-hud-phone.png");
    let flicks = Interface {
        minimal_frames: true,
        phone: true,
        grid_frames: true,
        grid_flicks: true,
        hide_party_frames: true,
        ..Interface::default()
    };
    play_hud_picture(flicks, "play-hud-phone-flicks.png");
}

fn play_hud_picture(interface: crate::options::Interface, name: &str) {
    use wanderdelve_protocol::messages::{
        Character, ServerMessage, ShownStatus, SnapshotFromServer, WelcomeFromServer,
    };

    let status = |status: &str, stacks, lasts| ShownStatus {
        status: status.into(),
        stacks,
        lasts,
        ..Default::default()
    };
    let mut scene = crate::scene::Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            level: 6,
            health: 92.0,
            max_health: 140.0,
            absorb: 20.0,
            target: -5,
            class: "cleric".into(),
            statuses: vec![status("Ward of Light", 1, 30.0), status("Fortitude", 1, 0.0)],
            ..Default::default()
        },
        ..Default::default()
    }));
    // Your mana, two thirds full.
    scene.resources.insert("mana".into(), 80.0);
    scene.max_resources.insert("mana".into(), 120.0);
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![
            Character {
                id: -9,
                name: "Wolf".into(),
                health: 70.0,
                max_health: 90.0,
                ..Default::default()
            },
            Character {
                id: -5,
                name: "Mire Lurker".into(),
                npc: true,
                reaction: "hostile".into(),
                level: 9,
                health: 210.0,
                max_health: 300.0,
                target: 1,
                statuses: vec![status("rend", 3, 12.0)],
                ..Default::default()
            },
            Character {
                id: -6,
                name: "Bog Shaman".into(),
                npc: true,
                reaction: "hostile".into(),
                level: 8,
                health: 150.0,
                max_health: 150.0,
                ..Default::default()
            },
        ],
    }));
    scene.focus = -6;
    use wanderdelve_protocol::messages::{
        PartyFromServer, PartyMember, PartyResource, PartyStatusFromServer,
    };
    let member = |id, name: &str, online| PartyMember {
        id,
        name: name.into(),
        online,
        ..PartyMember::default()
    };
    scene.hear(&ServerMessage::Party(PartyFromServer {
        leader: 1,
        members: vec![
            member(1, "Ada", true),
            member(2, "Bob", true),
            member(3, "Cy", true),
            member(4, "Dee", false),
        ],
        ..Default::default()
    }));
    let at = |id, health, kind: &str, death: &str, zone: &str| PartyStatusFromServer {
        id,
        level: 6,
        health,
        max_health: 120.0,
        resource: Some(PartyResource {
            kind: kind.into(),
            have: 40.0,
            max: 100.0,
            ..Default::default()
        }),
        death: death.into(),
        zone: zone.into(),
        ..Default::default()
    };
    for (s, class) in [
        (at(2, 90.0, "mana", "", "Mirefen"), "druid"),
        (at(3, 0.0, "rage", "dead", ""), "knight"),
        (at(4, 60.0, "energy", "", ""), "monk"),
    ] {
        scene.hear(&ServerMessage::PartyStatus(PartyStatusFromServer {
            class: class.into(),
            ..s
        }));
    }
    let looks = crate::looks::Looks::of(
        &[
            ("cleric", "#2b3a6b"),
            ("druid", "#3f7d4a"),
            ("knight", "#4a5f80"),
            ("monk", "#2e7d5b"),
        ]
        .map(|(id, major)| serde_json::json!({"id": id, "colors": {"major": major}})),
    );
    use wanderdelve_protocol::messages::{BarsFromServer, CooldownFromServer, UsedFromServer};
    let bar = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    scene.hear(&ServerMessage::Bars(BarsFromServer {
        bars: vec![
            bar(&[
                "smite",
                "holy fire",
                "heal",
                "flash heal",
                "renew",
                "attack",
                "shield",
                "fortitude",
            ]),
            bar(&["", "dispel", "fade"]),
            vec![],
            vec![],
            bar(&["hearthstone", "mount"]),
        ],
        phone: false,
    }));
    scene.hear(&ServerMessage::Attacking(
        wanderdelve_protocol::messages::AttackingFromServer { target: -2 },
    ));
    for (ability, seconds) in [("holy fire", 14.0), ("shield", 4.2), ("fade", 75.0)] {
        scene.hear(&ServerMessage::Cooldown(CooldownFromServer {
            ability: ability.into(),
            seconds,
        }));
    }
    scene.hear(&ServerMessage::Used(UsedFromServer {
        id: 1,
        ability: "flash heal".into(),
        gcd: 1.5,
        cast_time: 1.5,
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Xp(wanderdelve_protocol::messages::XpFromServer {
        xp: 620,
        next: 1400,
        rested: 300,
        ..Default::default()
    }));
    // A wolf at your heel, and you under water.
    scene.hear(&ServerMessage::Pets(
        wanderdelve_protocol::messages::PetsFromServer {
            pets: vec![wanderdelve_protocol::messages::ShownPet {
                id: -9,
                name: "Wolf".into(),
                ..Default::default()
            }],
        },
    ));
    scene.hear(&ServerMessage::Breath(
        wanderdelve_protocol::messages::BreathFromServer {
            kind: "breath".into(),
            left: 40.0,
            most: 60.0,
            rate: -1.0,
        },
    ));
    scene.advance(0.5);
    let cleric = wanderdelve_rules::combat::Class {
        id: "cleric".into(),
        resources: vec![wanderdelve_rules::combat::Resource {
            key: "mana".into(),
            kind: "mana".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let book = crate::hud::Book::of(&[std::sync::Arc::new(cleric)]);
    let mut log = crate::log::Log::default();
    log.add("You're in Mirefen now.", "status", "");
    log.add("Bob says: anyone seen the lurker?", "say", "Bob");
    log.add("You gain 40 experience.", "status", "");
    log.add("That's out of range.", "error", "");
    log.add("Bob yells: RUN", "yell", "Bob");
    log.whisper("Cy", "Ada", "need a hand?", false, 0.0);
    log.add("Ann: lfg mill", "zone", "Ann");
    let mut maps = crate::map_view::Maps::default();
    let mut quests = crate::quests::Quests::default();
    use wanderdelve_protocol::messages::{QuestEntry, QuestLogFromServer, QuestObjective};
    let objective = |text: &str, have, need| QuestObjective {
        text: text.into(),
        have,
        need,
    };
    let entry = |name: &str, ready, objectives| QuestEntry {
        id: name.into(),
        name: name.into(),
        ready,
        objectives,
        ..Default::default()
    };
    quests.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: vec![
                entry(
                    "A Word with the Miller",
                    true,
                    vec![objective("Speak with the miller", 1, 1)],
                ),
                entry(
                    "Lurkers in the Reeds",
                    false,
                    vec![
                        objective("Mire Lurkers slain", 3, 8),
                        objective("Find where the lurkers drag what they catch", 1, 1),
                    ],
                ),
                entry(
                    "Lights on the Water",
                    false,
                    vec![objective("Light the marsh lamps", 0, 4)],
                ),
            ],
            finished: vec![],
        }),
        0.0,
    );
    let mut harness = Harness::builder()
        .with_size(if interface.phone {
            egui::vec2(851.0, 393.0)
        } else {
            egui::vec2(980.0, 640.0)
        })
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            let shown = crate::hud::frames(ui.painter(), rect, &scene, &book, &looks, &interface);
            // A phone's rows along the edges, its controls, and what a tapped status does.
            if interface.phone {
                crate::phone_hud::cooldowns(ui.painter(), rect, &scene, &book);
                crate::phone_hud::gcd(ui.painter(), rect, &scene);
                crate::hud::xp_bar(ui.painter(), crate::phone_hud::xp_rect(rect), &scene);
                let mut notice = crate::phone_hud::Notice::default();
                notice.show(
                    "Rend: Bleeds for a share of the attack's damage every 3 seconds.".into(),
                    0.0,
                );
                // Under you in water, then the notice, down the column of alerts.
                let mut column = rect.top() + crate::phone_hud::ALERTS_FROM;
                crate::hud::breath_bars(ui.painter(), rect, &scene, Some(&mut column));
                notice.draw(ui.painter(), rect, 0.5, &mut column);
                let mut announce = crate::phone_hud::Announce::default();
                for (text, kind, who) in [
                    ("Bob says: anyone seen the lurker?", "say", "Bob"),
                    ("Cy whispers: need a hand?", "whisper", "Cy"),
                ] {
                    let line = crate::log::Line {
                        text: text.into(),
                        kind,
                        who: who.into(),
                    };
                    announce.hear(&line, 0.0);
                }
                announce.draw(ui.painter(), rect, 0.5);
                let progress = [
                    ("Mire Lurkers slain: 4/8", false),
                    ("Lights on the Water is ready to hand in.", false),
                    ("Quest failed: Lurkers in the Reeds", true),
                ]
                .map(|(text, failed)| crate::quests::Progress {
                    text: text.into(),
                    failed,
                    until: 3.0,
                });
                // The pet bar centred over the bottom, and the cast bar over it.
                let mut pets = scene.pets.clone();
                let pet_bar = egui::Area::new(egui::Id::unique("pet bar"))
                    .pivot(egui::Align2::CENTER_BOTTOM)
                    .fixed_pos(crate::phone_hud::pet_bar_at(rect))
                    .show(ui.ctx(), |ui| {
                        crate::phone_hud::compact(ui);
                        crate::pets::bar(ui, &mut pets, &book, "cleric", 0);
                    });
                let cast = crate::phone_hud::cast_bar_at(rect, Some(pet_bar.response.rect.top()));
                crate::hud::cast_bar_over(ui.painter(), cast, &scene, &book);
                crate::phone_hud::progress(ui.painter(), rect, cast, &progress);
                let layout = crate::touch::Layout::on(rect, 1.0);
                let mut fingers = crate::touch::Touch::default();
                // A finger flicking the grid's first cell up and right, where it flicks.
                if let Some(grid) = shown.grid.filter(|_| interface.grid_flicks) {
                    let on_grid = |(r, _): &&(egui::Rect, i64)| grid.contains(r.center());
                    fingers.cells = shown.targets.iter().filter(on_grid).copied().collect();
                    let at = fingers.cells[0].0.center();
                    let finger = |phase, pos| egui::Event::Touch {
                        device_id: egui::TouchDeviceId(0),
                        id: egui::TouchId(1),
                        phase,
                        pos,
                        force: None,
                    };
                    let events = [
                        finger(egui::TouchPhase::Start, at),
                        finger(egui::TouchPhase::Move, at + egui::vec2(50.0, -50.0)),
                    ];
                    fingers.feed(&events, &layout, false, false, 0.0, |_| false);
                }
                let named = |_: usize, _: usize| String::from("Flash Heal");
                // The first register's two soonest waits ringed round it, the second's one, and the
                // third flashing as one ends.
                let rings = |b: usize| crate::phone_hud::RegisterWaits {
                    rings: match b {
                        0 => vec![0.3, 0.75],
                        1 => vec![0.6],
                        _ => Vec::new(),
                    },
                    flash: (b == 2).then_some(0.3),
                };
                fingers.draw(ui.painter(), &layout, false, named, rings, None);
                return;
            }
            // A tooltip over your target's first status.
            if let Some((tile, s)) = shown.statuses.iter().find(|(_, s)| s.id == "rend") {
                let lines =
                    crate::tips::status_tip(s, "Bleeds for a share of the attack's damage every 3 seconds.");
                crate::tips::draw(ui.painter(), rect, tile.center(), &lines);
            }
            let keys = crate::keys::KeyBindings::default();
            let mut slots = crate::hud::slot_views(&scene, &book, false, |b, s| {
                crate::keys::label_of(keys.key_of(&crate::keys::slot_action(b, s)))
            });
            // Slots out of reach, short of their cost, and stopped.
            for (k, off) in [
                (3, crate::usable::Off::Far),
                (4, crate::usable::Off::Short),
                (6, crate::usable::Off::Blocked),
            ] {
                slots[k].off = off;
            }
            slots[1].glow = true;
            // One just gone off, one refused, one just pressed and one being cast.
            slots[0].answer = Some((crate::scene::Answer::Went, 0.8));
            slots[5].answer = Some((crate::scene::Answer::Refused, 0.8));
            slots[7].answer = Some((crate::scene::Answer::Pressed, 0.8));
            slots[8].casting = true;
            slots[2].queued = true;
            // Potions on the bar, and oat cakes you've run out of.
            if let [.., cakes, potions] = &mut slots[..12] {
                potions.ability = "item:stock-gameplay:health-potion".into();
                cakes.ability = "item:stock-gameplay:oat-cake".into();
            }
            let mut inventory = crate::items::Inventory::default();
            inventory.hear(&wanderdelve_protocol::messages::ServerMessage::Inventory(
                wanderdelve_protocol::messages::InventoryFromServer {
                    items: vec![wanderdelve_protocol::messages::ShownItem {
                        at: "bag:0".into(),
                        name: "Health Potion".into(),
                        r#use: "item:stock-gameplay:health-potion".into(),
                        count: 4,
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ));
            crate::hud::with_items(&mut slots, &inventory);
            let slot_rects = crate::hud::bars(ui.painter(), rect, &slots);
            crate::hud::xp_bar(ui.painter(), crate::hud::xp_rect(rect), &scene);
            crate::hud::cast_bar(ui.painter(), rect, &scene, &book, &slots);
            crate::hud::breath_bars(ui.painter(), rect, &scene, None);
            // An ability's tooltip over its slot, with its numbers in.
            if let Some((tile, _)) = slot_rects.iter().find(|(_, id)| id == "holy fire") {
                let ability: wanderdelve_rules::combat::Ability = serde_json::from_value(serde_json::json!({
                    "id": "holy fire", "name": "Holy Fire", "range": 90, "castTime": 2, "cooldown": 15,
                    "cost": [{"resource": "mana", "amount": 40}]
                }))
                .unwrap();
                let numbers = [wanderdelve_protocol::messages::AbilityNumber {
                    kind: "damage".into(),
                    school: "holy".into(),
                    min: 38.0,
                    max: 44.0,
                    param: "hit".into(),
                    ..Default::default()
                }];
                let facts = crate::tips::Facts {
                    cooldown_left: 13.5,
                    numbers: Some(&numbers),
                    ..Default::default()
                };
                let tip =
                    crate::tips::ability_tip(&ability, "Burns the target with holy light for {hit}.", &facts);
                crate::tips::draw(ui.painter(), rect, tile.center(), &tip);
            }
            let (bars_left, bars_top) = crate::hud::bottom_bars(rect, &slots);
            // The minimap, with your quests under it, beside the bars down the right.
            let here = crate::map_view::Marks {
                at: [0.0, 0.0],
                yaw: 0.0,
                party: vec![],
                pins: vec![],
                // Off the minimap, so an arrow points to it.
                givers: vec![("!", egui::Color32::from_rgb(0xff, 0xd3, 0x4d), [-900.0, 400.0])],
                quests: vec![],
            };
            let minimap = maps.minimap(ui.ctx(), rect, &here, &[], &[]);
            let right = minimap.right().min(crate::hud::right_bars(rect, &slots) - 8.0);
            crate::quest_view::tracker(
                ui.ctx(),
                egui::pos2(right, minimap.bottom() + 8.0),
                bars_top,
                &quests,
            );
            let (left, bottom, width) = crate::log_view::place(rect, bars_left, bars_top);
            egui::Area::new(egui::Id::unique("log"))
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(egui::pos2(left, bottom))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(110))
                        .corner_radius(4)
                        .inner_margin(4)
                        .show(ui, |ui| {
                            crate::log_view::show(ui, &mut log, &mut Default::default(), width, 0.0)
                        });
                });
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the frames");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join(name)).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn picture_of_chat_on_a_phone() {
    let mut log = crate::log::Log::default();
    log.add("Bob says: anyone seen the lurker?", "say", "Bob");
    log.add("You hit Mire Lurker for 12.", "combat", "");
    log.add("Cy: lfg the drowned hall", "zone", "Cy");
    log.typing = Some("on my way".into());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let rect = ui.ctx().content_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 80, 60));
            let mut look = crate::options::LogLook {
                size: Some([rect.width() - 32.0, rect.height() * 0.45]),
                text_px: None,
            };
            egui::Area::new(egui::Id::unique("log"))
                .fixed_pos(rect.left_top() + egui::vec2(8.0, 8.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(110))
                        .corner_radius(4)
                        .inner_margin(4)
                        .show(ui, |ui| {
                            crate::log_view::show_on(ui, &mut log, &mut look, rect.width() - 32.0, 0.0, true)
                        });
                });
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the frames");
    image
        .save(crate::testing::pictures_dir().join("chat-phone.png"))
        .unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_nameplates() {
    use wanderdelve_protocol::messages::{Character, ServerMessage, SnapshotFromServer, WelcomeFromServer};
    let mut scene = crate::scene::Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            name: "Ada".into(),
            level: 6,
            target: -2,
            ..Default::default()
        },
        ..Default::default()
    }));
    let unit = |id, name: &str, at: [f64; 3], npc, reaction: &str, level, health, dead| Character {
        id,
        name: name.into(),
        at,
        npc,
        reaction: reaction.into(),
        level,
        health,
        max_health: 100.0,
        dead,
        ..Default::default()
    };
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![
            unit(
                -2,
                "Mire Lurker",
                [4.0, 0.0, 30.0],
                true,
                "hostile",
                6,
                60.0,
                false,
            ),
            unit(
                -3,
                "Bog Hulk",
                [-14.0, 0.0, 60.0],
                true,
                "hostile",
                10,
                100.0,
                false,
            ),
            unit(
                -4,
                "Fen Trader",
                [16.0, 0.0, 45.0],
                true,
                "friendly",
                6,
                100.0,
                false,
            ),
            unit(5, "Bob", [-6.0, 0.0, 22.0], false, "", 6, 80.0, false),
            unit(-6, "Old Crab", [8.0, 0.0, 110.0], true, "neutral", 3, 0.0, true),
        ],
    }));
    let mut floats = crate::combat_text::Floats::default();
    let book = crate::hud::Book::default();
    let hit = |on, effect: &str, amount, crit, ticked: &str| wanderdelve_protocol::messages::HitFromServer {
        from: 1,
        on,
        effect: effect.into(),
        amount,
        crit,
        ticked: ticked.into(),
        ..Default::default()
    };
    floats.hit(&hit(-2, "damage", 48.0, true, ""), &book, 0.0);
    floats.hit(&hit(-2, "damage", 7.0, false, "burn"), &book, 0.3);
    floats.hit(&hit(5, "heal", 22.0, false, ""), &book, 0.1);
    scene.advance(0.4);
    let camera = wanderdelve_render::Camera {
        at: glam::Vec3::new(0.0, 10.0, -8.0),
        heading: 0.0,
        tilt: -12.0,
        fov: 60.0,
        aspect: 980.0 / 640.0,
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(980.0, 640.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            crate::hud::plates(ui.painter(), rect, &scene, &camera, &Default::default());
            crate::combat_text::draw(ui.painter(), rect, &scene, &camera, &floats);
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the plates");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("nameplates.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_an_ability_landing() {
    use wanderdelve_protocol::messages::{
        Character, ServerMessage, SnapshotFromServer, UsedFromServer, WelcomeFromServer,
    };
    use wanderdelve_render::{Camera, Gpu, Offscreen, Renderer};

    let raw = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../stock/stock-gameplay/records/classes/druid.json"),
    )
    .unwrap();
    let looks = crate::looks::Looks::of(&[serde_json::from_slice(&raw).unwrap()]);
    let at = |id, x| Character {
        id,
        at: [x, 0.0, 0.0],
        ..Default::default()
    };
    let mut scene = crate::scene::Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: at(1, 0.0),
        ..Default::default()
    }));
    scene.hear(&ServerMessage::Snapshot(SnapshotFromServer {
        characters: vec![at(1, 0.0), at(2, 30.0)],
    }));
    let mut stage = crate::stage::Stage::default();
    stage.used(
        &UsedFromServer {
            id: 1,
            class: "stock-gameplay:druid".into(),
            ability: "briarxdr".into(),
            target: 2,
            cast_time: 1.5,
            ..Default::default()
        },
        &looks,
        &scene,
    );
    let gpu = Gpu::headless().unwrap();
    let mut renderer = Renderer::new(&gpu);
    renderer.particles = Some(stage.particles.clone());
    renderer.shapes = Some(stage.shapes.clone());
    // From the side, looking at where it lands.
    let camera = Camera {
        at: glam::Vec3::new(15.0, 6.0, -30.0),
        heading: 0.0,
        tilt: -5.0,
        fov: 60.0,
        aspect: 1.0,
    };
    let moments = [1.6, 2.2, 2.72, 2.85, 3.1];
    let mut strip = image::RgbaImage::new(moments.len() as u32 * 360, 360);
    for (n, t) in moments.into_iter().enumerate() {
        let mut step: f64 = 0.0;
        while step < t {
            step = (step + 1.0 / 60.0).min(t);
            scene.advance(step);
            stage.frame(&scene);
        }
        let picture = Offscreen::new(&gpu, 360, 360);
        renderer.draw(&gpu, &camera, &picture.view(), (360, 360));
        image::imageops::replace(&mut strip, &picture.read(&gpu), (n * 360) as i64, 0);
    }
    let dir = crate::testing::pictures_dir();
    strip.save(dir.join("ability-landing.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_spellbook() {
    use std::sync::Arc;
    let class: wanderdelve_rules::combat::Class = serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "smite", "name": "Holy Smite", "level": 1},
            {"id": "heal", "name": "Heal", "level": 1},
            {"id": "renew", "name": "Renew", "level": 4},
            {"id": "shield", "name": "Power Word: Shield", "level": 6},
            {"id": "fortitude", "name": "Fortitude", "level": 6}
        ]
    }))
    .unwrap();
    let book = crate::hud::Book::of(&[Arc::new(class)]);
    let mut scene = crate::scene::Scene::default();
    scene.you = Some(wanderdelve_protocol::messages::Character {
        id: 1,
        class: "cleric".into(),
        level: 6,
        ..Default::default()
    });
    let mut spellbook = crate::spellbook::Spellbook::default();
    spellbook.toggle();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(640.0, 420.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            spellbook.show(ui.ctx(), &scene, &book, None);
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the window");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("spellbook.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_a_phone_s_spellbook() {
    use std::sync::Arc;
    use wanderdelve_protocol::messages::{InventoryFromServer, ServerMessage, ShownItem};
    let class: wanderdelve_rules::combat::Class = serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "smite", "name": "Holy Smite", "level": 1},
            {"id": "heal", "name": "Heal", "level": 1},
            {"id": "renew", "name": "Renew", "level": 4}
        ]
    }))
    .unwrap();
    let book = crate::hud::Book::of(&[Arc::new(class)]);
    let mut scene = crate::scene::Scene::default();
    scene.you = Some(wanderdelve_protocol::messages::Character {
        id: 1,
        class: "cleric".into(),
        level: 6,
        ..Default::default()
    });
    let mut inventory = crate::items::Inventory::default();
    inventory.hear(&ServerMessage::Inventory(InventoryFromServer {
        items: vec![ShownItem {
            at: "bag:0".into(),
            name: "Oat Cake".into(),
            r#use: "item:stock:oat-cake".into(),
            ..Default::default()
        }],
        gold: 0,
    }));
    for (page, name) in [
        (crate::spellbook::Page::Abilities, "phone-spellbook.png"),
        (crate::spellbook::Page::Items, "phone-spellbook-items.png"),
    ] {
        let mut spellbook = crate::spellbook::Spellbook::default();
        spellbook.toggle();
        spellbook.page = page;
        let (scene, book, inventory) = (scene.clone(), book.clone(), inventory.clone());
        let mut harness = Harness::builder()
            .with_size(egui::vec2(844.0, 390.0))
            .wgpu()
            .build_ui(move |ui| {
                crate::theme::install(ui.ctx());
                crate::phone_windows::set(ui.ctx(), true);
                spellbook.show(ui.ctx(), &scene, &book, Some(&inventory));
            });
        harness.run();
        let image = harness.render().expect("the GPU draws the window");
        image.save(crate::testing::pictures_dir().join(name)).unwrap();
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_grid_spots() {
    use crate::grid::{CellView, draw};
    use crate::grid_spots::{SpotMark, status_color};
    let mark = |spot, name: &str, text: &str| SpotMark {
        spot,
        color: status_color(name),
        text: text.into(),
    };
    let cell = |id, name: &str, health, spots| CellView {
        id,
        name: name.into(),
        health,
        color: egui::Color32::from_rgb(0x3a, 0x6b, 0xc8),
        spots,
        ..Default::default()
    };
    let cells = [
        cell(
            1,
            "Ada",
            0.9,
            vec![mark("top", "Ward of Light", ""), mark("left", "Mending", "12")],
        ),
        cell(
            2,
            "Bob",
            0.5,
            vec![mark("left", "Mending", "3"), mark("bottomRight", "Bloom", "")],
        ),
        cell(
            3,
            "Cy",
            0.2,
            crate::grid_spots::SPOTS
                .iter()
                .map(|(spot, _)| mark(spot, spot, ""))
                .collect(),
        ),
    ];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(260.0, 70.0))
        .wgpu()
        .build_ui(|ui| {
            crate::theme::install(ui.ctx());
            draw(ui.painter(), egui::pos2(10.0, 10.0), &cells, false);
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the grid");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("grid-spots.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_grid_spots_window() {
    use wanderdelve_protocol::messages::{Character, GridSpot, ServerMessage, WelcomeFromServer};
    let class: wanderdelve_rules::combat::Class = serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "mend", "target": "ally", "effects": [{"type": "status", "affects": "target", "status": "mending"}]},
            {"id": "ward", "target": "ally", "effects": [{"type": "status", "affects": "target", "status": "ward"}]}
        ],
        "statuses": [{"id": "mending", "name": "Mending"}, {"id": "ward", "name": "Ward of Light"}]
    }))
    .unwrap();
    let book = crate::hud::Book::of(&[std::sync::Arc::new(class)]);
    let mut scene = crate::scene::Scene::default();
    scene.hear(&ServerMessage::Welcome(WelcomeFromServer {
        you: Character {
            id: 1,
            class: "cleric".into(),
            ..Default::default()
        },
        ..Default::default()
    }));
    scene.grid_spots = vec![
        GridSpot {
            spot: "top".into(),
            status: "ward".into(),
            ..Default::default()
        },
        GridSpot {
            spot: "left".into(),
            status: "mending".into(),
            color: "#ff8040".into(),
            show: "number".into(),
        },
    ];
    let mut window = crate::grid_spots_view::SpotsWindow { open: true };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(620.0, 420.0))
        .wgpu()
        .build_ui(|ui| {
            crate::theme::install(ui.ctx());
            window.show(ui.ctx(), &mut scene, &book);
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the window");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("grid-spots-window.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_manage() {
    let (dir, shared) = fresh();
    crate::worlds_tests::game_in(dir.path(), "first", "First");
    picture(
        "manage",
        crate::screens::manage::ManageScreen::default(),
        shared,
        |h| {
            h.get_by_label_contains("First").click();
        },
    );
    for (name, picked) in [("manage", "First"), ("manage-new", "+ New Game")] {
        let (dir, shared) = fresh();
        crate::worlds_tests::game_in(dir.path(), "first", "First");
        crate::worlds_tests::newer_small(dir.path());
        let screen = crate::screens::manage::ManageScreen::default();
        phone_screen(name, screen, shared, |h| {
            h.get_by_label_contains(picked).click();
            h.run_steps(3);
        });
    }
    let (dir, shared) = fresh();
    crate::worlds_tests::game_in(dir.path(), "first", "First");
    picture(
        "manage-new",
        crate::screens::manage::ManageScreen::default(),
        shared,
        |h| {
            click(h, "+ New Game");
        },
    );
    let (dir, shared) = fresh();
    crate::worlds_tests::game_in(dir.path(), "first", "First");
    let saves = wanderdelve_saves::Saves::open(dir.path().join("games/first/save.sqlite")).unwrap();
    for (player, class) in [
        ("Ada", "stock-gameplay:warrior"),
        ("Ada", "stock-gameplay:mage"),
        ("Bob", "stock/mage"),
    ] {
        saves
            .create_character(&wanderdelve_protocol::create::NewCharacter {
                player: player.into(),
                origin: "stock-gameplay:human".into(),
                class: class.into(),
                ..Default::default()
            })
            .unwrap();
    }
    drop(saves);
    picture(
        "manage-users",
        crate::screens::manage::ManageScreen::default(),
        shared,
        |h| {
            h.get_by_label_contains("First").click();
            crate::testing::wait_until_shows(h, "Users and characters");
            click(h, "Users and characters");
            crate::testing::wait_until_shows(h, "Ada");
            h.get_by_label_contains("Ada").click();
        },
    );
    let (dir, shared) = fresh();
    crate::worlds_tests::game_in(dir.path(), "first", "First");
    crate::worlds_tests::newer_small(dir.path());
    let manage = crate::screens::manage::ManageScreen::default();
    picture("manage-upgrade", manage, shared, |h| {
        h.get_by_label_contains("First").click();
        crate::testing::wait_for(h, "Upgrade…");
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_editors_erosion_tools() {
    use wanderdelve_source::land::{Chunk, Land};
    use wanderdelve_source::{Manifest, Package};

    let land_dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(land_dir.path()).unwrap();
    let (_dir, shared) = fresh();
    let screen = crate::screens::edit::EditScreen::open(land_dir.path(), None);
    picture("editor-erode", screen, shared, |h| {
        crate::testing::wait_for(h, "Edit hills · main");
        click(h, "Erode");
        let under = h.get_by_label(crate::screens::edit::HINT).rect().bottom();
        let right = 1280.0 - crate::screens::edit::PANEL_WIDTH;
        let middle = egui::pos2(right / 2.0, (under + 800.0) / 2.0);
        for d in [
            egui::vec2(-200.0, -100.0),
            egui::vec2(200.0, -120.0),
            egui::vec2(120.0, 150.0),
        ] {
            let at = middle + d;
            h.event(egui::Event::PointerMoved(at));
            h.step();
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
                h.step();
            }
        }
        h.event(egui::Event::PointerMoved(middle + egui::vec2(-150.0, 120.0)));
    });
}

/// What a phone's bars hold in the pictures: the taps' system actions, and abilities on most
/// flicks.
fn named(bar: usize, slot: usize) -> String {
    let taps = ["Target ahead", "Talk ahead", "Use ahead", "", "", "", "Quick map"];
    match (bar, slot) {
        (b, 0) => taps.get(b).map_or("", |n| n).to_string(),
        (_, s) if s % 3 == 0 => String::new(),
        _ => format!("Holy Fire {bar}.{slot}"),
    }
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_phone_controls() {
    use egui::{Event, TouchDeviceId, TouchId, TouchPhase, vec2};
    // A Pixel 4a 5G held sideways, in points: a register flicked up and right, shift held.
    let mut harness = Harness::builder()
        .with_size(vec2(851.0, 393.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            let layout = crate::touch::Layout::on(rect, 1.0);
            let touch = |id, phase, pos| Event::Touch {
                device_id: TouchDeviceId(0),
                id: TouchId(id),
                phase,
                pos,
                force: None,
            };
            let mut fingers = crate::touch::Touch::default();
            let from = layout.registers[1];
            let events = [
                touch(1, TouchPhase::Start, from),
                touch(1, TouchPhase::Move, from + vec2(45.0, -45.0)),
                touch(2, TouchPhase::Start, layout.shift),
                touch(3, TouchPhase::Start, layout.stick + vec2(10.0, -40.0)),
            ];
            fingers.feed(&events, &layout, true, false, 0.0, |_| false);
            fingers.draw(ui.painter(), &layout, true, named, |_| Default::default(), None);
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the controls");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("phone-controls.png")).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_arranging_a_phone_s_bars() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            let layout = crate::touch::Layout::on(rect, 1.0);
            let mut fingers = crate::touch::Touch::default();
            fingers.binding = true;
            fingers.draw(
                ui.painter(),
                &layout,
                false,
                named,
                |_| Default::default(),
                Some((1, 4)),
            );
        });
    harness.run();
    let image = harness.render().expect("the GPU draws the controls");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join("phone-arranging.png")).unwrap();
}

/// Draws `show` as a phone's screen, with the touch controls under it, and saves it as
/// `phone-<name>.png`.
fn phone_picture(name: &str, mut show: impl FnMut(&egui::Context) + 'static) {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            crate::phone_windows::set(ui.ctx(), true);
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            let layout = crate::touch::Layout::on(rect, 1.0);
            let fingers = crate::touch::Touch::default();
            fingers.draw(
                ui.painter(),
                &layout,
                false,
                |_, _| String::new(),
                |_| Default::default(),
                None,
            );
            show(ui.ctx());
        });
    harness.run_steps(30);
    let image = harness.render().expect("the GPU draws the window");
    let dir = crate::testing::pictures_dir();
    image.save(dir.join(format!("phone-{name}.png"))).unwrap();
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_the_windows_on_a_phone() {
    use crate::items_view::{ItemsWindows, Open, Wearer};
    use wanderdelve_protocol::messages::{
        Character, InventoryFromServer, LootFromServer, MailFromServer, MailLetter, NpcTalk, QuestEntry,
        QuestFromServer, QuestLogFromServer, QuestObjective, ServerMessage, ShownItem, VendorFromServer,
    };
    let item = |at: String, name: &str, quality: &str| ShownItem {
        at,
        name: name.into(),
        quality: quality.into(),
        sell_price: 12,
        price: 45,
        count: 1,
        ..Default::default()
    };
    let names = ["Copper Ring", "Minor Healing Potion", "Linen Cloth", "Worn Boots"];
    let icons = ["linked-rings", "heart-bottle", "rolled-cloth", "boots"];
    let item = move |at: String, name: &str, quality: &str| ShownItem {
        icon: names
            .iter()
            .position(|n| *n == name)
            .map_or("", |k| icons[k])
            .into(),
        ..item(at, name, quality)
    };
    // The stock icons, drawn as they're asked for.
    let stock = wanderdelve_source::testing::fixture_set();
    let icons_from = move |ctx: &egui::Context| {
        crate::icons::draw_inline(ctx);
        crate::icons::show_from(
            ctx,
            Some(stock.clone()),
            Some(wanderdelve_source::testing::FIXTURE),
        );
    };
    let carrying = move || {
        let mut inv = crate::items::Inventory::default();
        let mut items: Vec<_> = (0..14)
            .map(|k| {
                item(
                    format!("bag:{k}"),
                    names[k % 4],
                    ["common", "uncommon", "poor"][k % 3],
                )
            })
            .collect();
        items.push(item("head".into(), "Old Hat", "common"));
        // Ores and a bar that share their icons, told apart by the colours they're drawn in.
        let tinted = [
            ("Copper Ore", "ore", &["#d08a50"][..]),
            ("Tin Ore", "ore", &["#c8d0d8"][..]),
            ("Iron Ore", "ore", &["#b07060", "#706070"][..]),
            ("Gold Ore", "ore", &["#f0d060", "#c09030"][..]),
            ("Copper Bar", "metal-bar", &["#e0a070", "#a05a30"][..]),
        ];
        for (k, (name, icon, colors)) in tinted.into_iter().enumerate() {
            items.push(ShownItem {
                icon: icon.into(),
                icon_colors: colors.iter().map(|c| c.to_string()).collect(),
                ..item(format!("bag:{}", 14 + k), name, "common")
            });
        }
        inv.hear(&ServerMessage::Inventory(InventoryFromServer {
            items,
            gold: 10_203,
        }));
        inv
    };
    let wearer = || Wearer {
        name: "Nev".into(),
        level: 3,
        class: "Knight".into(),
    };
    let bags = |character: bool| {
        let mut windows = ItemsWindows::default();
        windows.bags_open = true;
        windows.character_open = character;
        windows
    };

    let (inv, mut windows, icons) = (carrying(), bags(true), icons_from.clone());
    phone_picture("bags", move |ctx| {
        icons(ctx);
        windows.show(ctx, &inv, &wearer(), 0, Open::default());
    });

    let (inv, mut windows) = (carrying(), bags(false));
    let mut shop = crate::vendor::Shop::default();
    shop.hear(&ServerMessage::Vendor(VendorFromServer {
        npc: 5,
        items: (0..9)
            .map(|k| item(format!("vendor:{k}"), names[k % 4], "common"))
            .collect(),
        repairs: true,
    }));
    let icons = icons_from.clone();
    phone_picture("shop", move |ctx| {
        icons(ctx);
        shop.show(ctx, &inv, None, 3);
        let open = Open {
            shop: Some(5),
            mail: false,
        };
        windows.show(ctx, &inv, &wearer(), 0, open);
    });

    let letters = ServerMessage::Mail(MailFromServer {
        open: true,
        letters: vec![MailLetter {
            id: 1,
            from: "Ada".into(),
            subject: "Spare cloth".into(),
            body: "For your bags.".into(),
            gold: 150,
            ..Default::default()
        }],
        sent: false,
    });
    for (name, tab) in [("mail", None), ("mail-write", Some("Write"))] {
        let (inv, mut windows) = (carrying(), bags(false));
        let mut mail = crate::mail::Mail::default();
        mail.hear(&letters);
        let mut window = crate::mail_view::MailWindow::default();
        if tab.is_some() {
            window.write_one();
        }
        phone_picture(name, move |ctx| {
            window.show(ctx, &mut mail, &inv, 0.0);
            windows.show(ctx, &inv, &wearer(), 0, Open::default());
        });
    }

    let mut loot = crate::loot::Loot::default();
    loot.hear(
        &ServerMessage::Loot(LootFromServer {
            gold: 25,
            items: (0..4)
                .map(|k| item(format!("loot:{k}"), names[k], "common"))
                .collect(),
            ..Default::default()
        }),
        0.0,
    );
    phone_picture("loot", move |ctx| {
        crate::loot_view::show(ctx, &mut loot, 0.0, 3);
    });

    let says = "The lurkers came up out of the reeds at dusk, and they haven't gone back. ".repeat(5);
    let npc = Character {
        id: 7,
        name: "Captain Hollis".into(),
        talk: Some(NpcTalk {
            says: vec![says.clone()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut quests = crate::quests::Quests::default();
    let (t, _) = crate::talk::Talking::start(&npc, &Default::default(), &quests, |_| 0).unwrap();
    let mut talking = Some(t);
    let none = crate::quests::Quests::default();
    phone_picture("talk", move |ctx| {
        crate::quest_view::talk_window(ctx, &mut talking, &none);
    });

    quests.hear(
        &ServerMessage::Quest(QuestFromServer {
            npc: 7,
            id: "lurk".into(),
            name: "Lurkers in the Reeds".into(),
            state: "ready".into(),
            text: says.clone(),
            money: 500,
            xp: 120,
            choice: vec![
                item(String::new(), "Reed Cutter", "uncommon"),
                item(String::new(), "Marsh Cloak", "uncommon"),
            ],
            ..Default::default()
        }),
        0.0,
    );
    let mut windows = crate::quest_view::QuestWindows::default();
    phone_picture("quest", move |ctx| {
        windows.show(ctx, &mut quests, 3);
    });

    let mut quests = crate::quests::Quests::default();
    quests.hear(
        &ServerMessage::QuestLog(QuestLogFromServer {
            quests: [
                "Lurkers in the Reeds",
                "Lights on the Water",
                "A Potion for Hollis",
            ]
            .iter()
            .map(|name| QuestEntry {
                id: (*name).into(),
                name: (*name).into(),
                level: 4,
                summary: "Clear the reeds by the mill.".into(),
                text: says.clone(),
                objectives: vec![QuestObjective {
                    text: "Mire Lurkers slain".into(),
                    have: 3,
                    need: 8,
                }],
                turn_in: "Captain Hollis".into(),
                ..Default::default()
            })
            .collect(),
            ..Default::default()
        }),
        0.0,
    );
    let mut windows = crate::quest_view::QuestWindows::default();
    windows.log_open = true;
    phone_picture("quest-log", move |ctx| {
        windows.show(ctx, &mut quests, 3);
    });
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screens over"]
fn pictures_of_a_phone_s_picked_bag_item() {
    use crate::items_view::{ItemsWindows, Open, Wearer};
    use wanderdelve_protocol::messages::{InventoryFromServer, ServerMessage, ShownItem};
    let mut inv = crate::items::Inventory::default();
    let item = |at: &str, name: &str| ShownItem {
        at: at.into(),
        name: name.into(),
        count: 1,
        ..Default::default()
    };
    let mut items: Vec<ShownItem> = (0..12).map(|k| item(&format!("bag:{k}"), "Rock")).collect();
    items.push(ShownItem {
        r#use: "minor-healing".into(),
        count: 4,
        sell_price: 5,
        ..item("bag:13", "Minor Healing Potion")
    });
    inv.hear(&ServerMessage::Inventory(InventoryFromServer {
        items,
        gold: 120,
    }));
    let mut windows = ItemsWindows::default();
    windows.bags_open = true;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .wgpu()
        .build_ui(move |ui| {
            crate::theme::install(ui.ctx());
            crate::phone_windows::set(ui.ctx(), true);
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_rgb(70, 90, 70));
            let open = Open {
                shop: Some(5),
                mail: false,
            };
            windows.show(ui.ctx(), &inv, &Wearer::default(), 0, open);
        });
    harness.run_steps(5);
    harness.get_by_label("Minor Healing Potion").click();
    harness.run_steps(30);
    let image = harness.render().expect("the GPU draws the window");
    image
        .save(crate::testing::pictures_dir().join("phone-picked-bag-item.png"))
        .unwrap();
}
