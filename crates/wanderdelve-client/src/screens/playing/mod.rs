//! Playing: on a server, once it's checked that it runs the world you picked, or alone, on the
//! app's own server.

mod connect;
mod session;

use std::sync::Arc;
use std::time::Instant;

use egui::{PointerButton, Vec2};
use wanderdelve_protocol::messages::{
    AbilityNumbersFromClient, AcceptResurrectFromClient, AttackFromClient, BarsFromClient, ClientMessage,
    PickFromClient, ReleaseFromClient, ResurrectFromClient, TargetFromClient, UseFromClient,
};
use wanderdelve_render::day_night::sky_at;
use wanderdelve_render::sky::Sky;

use crate::camera_rig::Drag;
use crate::keys::KeyBindings;
use crate::net::{Connection, Login};
use crate::scene::Scene;
use crate::screen::{Nav, Screen};
use crate::solo::{Host, Lan};
use crate::walking::{Walking, held_in};
use crate::{Shared, WorldView, theme};
use crate::{death, hud, targeting};
use wanderdelve_protocol::login::Credentials;

use connect::Stage;
use session::Session;

/// The Playing screen. Leaving it leaves the game.
pub struct PlayingScreen {
    /// The server's address, or none to play alone.
    addr: Option<String>,
    world: String,
    login: Login,
    /// The login the server asks for, if it asks.
    logs_in: Option<Credentials>,
    stage: Stage,
    /// The tries to enter again since the connection dropped, while it's getting back in.
    reconnecting: Option<u32>,
    /// The World's cover, shown while it starts, and its texture once made.
    splash: Option<Arc<[u8]>>,
    splash_texture: Option<Option<egui::TextureHandle>>,
}

impl PlayingScreen {
    /// Plays as `login` in your world `world`, on the server at `addr`, logging in as `logs_in` if
    /// it asks.
    pub fn new(addr: &str, world: &str, login: Login, logs_in: Option<Credentials>) -> PlayingScreen {
        PlayingScreen::on(Some(addr.into()), world, login, logs_in)
    }

    /// The same, showing `cover`, a PNG, while the world starts.
    pub fn with_splash(mut self, cover: Option<Arc<[u8]>>) -> PlayingScreen {
        self.splash = cover;
        self
    }

    /// Plays as `login` in your world `world`, alone.
    pub fn solo(world: &str, login: Login) -> PlayingScreen {
        PlayingScreen::on(None, world, login, None)
    }

    /// Plays as `login` in your world `world`, on the server at `addr` or alone, not started yet.
    fn on(addr: Option<String>, world: &str, login: Login, logs_in: Option<Credentials>) -> PlayingScreen {
        PlayingScreen {
            addr,
            world: world.into(),
            login,
            logs_in,
            stage: Stage::Waiting,
            reconnecting: None,
            splash: None,
            splash_texture: None,
        }
    }
}

impl Screen for PlayingScreen {
    fn title(&self) -> &str {
        "Playing"
    }

    fn ui_share(&self, shared: &Shared) -> Option<f32> {
        matches!(self.stage, Stage::Playing(_)).then_some(shared.options.interface.size)
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if let Some(nav) = self.advance(ui.ctx(), shared) {
            return nav;
        }
        match &self.stage {
            Stage::Waiting | Stage::Checking(_) | Stage::Starting(_) => self.loading_page(ui),
            Stage::Retrying { .. } => self.retrying_page(ui),
            Stage::Ended(_) => self.ended_page(ui),
            Stage::Playing(_) => self.playing(ui, shared),
        }
    }
}

impl PlayingScreen {
    fn playing(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let Stage::Playing(session) = &mut self.stage else {
            return Nav::Stay;
        };
        let Session {
            server,
            message,
            conn,
            scene,
            walking,
            last_frame,
            day,
            host,
            lan,
            lan_password,
            lan_problem,
            book,
            party_frames,
            slots,
            slot_views,
            carry,
            interface_changed,
            kept_read,
            log,
            meter,
            keys,
            floats,
            stage,
            looks,
            social,
            social_window,
            spellbook,
            spots_window,
            picking_pet_spot,
            mail,
            mail_window,
            inventory,
            items_windows,
            loot,
            shop,
            quests,
            talking,
            dialogues,
            quest_windows,
            crafts,
            profession_windows,
            maps,
            source,
            records,
            record_windows,
            objects,
            library,
            library_windows,
            menu,
            bubbles,
            numbers,
            erred,
            windows_open,
            footsteps,
            music,
            stingers,
            ..
        } = session.as_mut();
        // What you typed lately and the meter's state carry on from your last session.
        if !*kept_read {
            *kept_read = true;
            log.typed = crate::log::Typed::read(&shared.folders.typed());
            meter.open = shared.options.interface.meter_open;
        }
        keys.poll();
        keys.window(ui.ctx(), &shared.options.keys, host.as_ref());
        let you = scene.you.as_ref().map_or(0, |you| you.id);
        let asked = social_window.show(ui.ctx(), social, scene.party.as_ref(), you, unix_now());
        for message in asked.send {
            conn.send(message);
        }
        if let Some(name) = asked.whisper {
            let at = log.whisper_tab(&name, scene.now());
            log.show(at);
            log.typing.get_or_insert_with(String::new);
        }
        if let Some(answer) = crate::social_view::invite_prompt(ui.ctx(), social, scene.now()) {
            conn.send(answer);
        }
        spellbook.show(ui.ctx(), scene, book);
        if let Some(ask) = spots_window.show(ui.ctx(), scene, book) {
            conn.send(ask);
        }
        // Under the party grid, a button to pick what its spots show.
        if let Some(grid) = party_frames.grid {
            egui::Area::new(egui::Id::unique("grid spots button"))
                .fixed_pos(grid.left_bottom() + egui::vec2(0.0, 4.0))
                .show(ui.ctx(), |ui| {
                    if ui
                        .small_button("Spots")
                        .on_hover_text("Pick what the spots round each cell show")
                        .clicked()
                    {
                        spots_window.open = !spots_window.open;
                    }
                });
        }
        if let Some(id) = spellbook.picked.take() {
            *carry = Some(crate::arrange::Carry { id, from: None });
        }
        let here = walking
            .as_ref()
            .map(|w| w.walker.at)
            .or(scene.you.as_ref().map(|y| y.at));
        for message in mail_window.show(ui.ctx(), mail, inventory, unix_now()) {
            conn.send(message);
        }
        let wearer = scene
            .you
            .as_ref()
            .map_or_else(Default::default, |y| crate::items_view::Wearer {
                name: y.name.clone(),
                level: y.level,
                class: y.class.clone(),
            });
        let target = scene.you.as_ref().map_or(0, |y| y.target);
        for message in shop.show(ui.ctx(), inventory, scene.unit(target), wearer.level) {
            send_ending_talk(message, talking, conn);
        }
        for message in crate::quest_view::talk_window(ui.ctx(), talking, quests) {
            conn.send(message);
        }
        for message in profession_windows.show(ui.ctx(), crafts) {
            send_ending_talk(message, talking, conn);
        }
        for message in crate::objects_view::reach_prompts(ui.ctx(), crafts, objects, scene.unit(target), here)
        {
            conn.send(message);
        }
        crate::professions_view::using_bar(ui.ctx(), crafts, scene.now());
        let bindings = keys.bindings(&shared.options.keys);
        for message in menu.show(ui.ctx(), ui.ctx().content_rect(), scene.now(), |action| {
            crate::keys::label_of(bindings.key_of(action))
        }) {
            conn.send(message);
        }
        let asked = library_windows.show(ui.ctx(), library, objects, wearer.level);
        for message in asked.send {
            conn.send(message);
        }
        if asked.secrets {
            record_windows.secrets_open = true;
            conn.send(ClientMessage::FoundSecrets(
                wanderdelve_protocol::messages::FoundSecretsFromClient {},
            ));
        }
        for message in crate::objects_view::windows(ui.ctx(), objects) {
            conn.send(message);
        }
        for message in record_windows.show(ui.ctx(), records) {
            conn.send(message);
        }
        crate::records_view::toast(ui.ctx(), ui.ctx().content_rect(), records, scene.now());
        crate::records_view::restart_notice(ui.ctx(), ui.ctx().content_rect(), records, scene.now());
        if let Some(walking) = walking.as_ref() {
            maps.keep(
                ui.ctx(),
                &walking.continent,
                &walking.ground,
                [walking.walker.at[0], walking.walker.at[2]],
            );
            let marks = crate::map_view::Marks::of(
                scene,
                &walking.continent,
                [walking.walker.at[0], walking.walker.at[2]],
                walking.walker.yaw,
                quests,
                quest_windows.picked(),
            );
            maps.minimap(
                ui.ctx(),
                ui.ctx().content_rect(),
                &marks,
                &crafts.nodes,
                &crafts.professions,
            );
            maps.show(ui.ctx(), &marks);
            maps.banner(ui.ctx(), ui.ctx().content_rect());
        }
        if talking.is_none()
            && shop.npc().is_none()
            && crafts.trainer.is_none()
            && let Some(npc) = crate::quest_view::talk_prompt(ui.ctx(), scene.unit(target), here)
        {
            start_talk(npc, dialogues, quests, talking, conn);
        }
        for message in quest_windows.show(ui.ctx(), quests, wearer.level) {
            conn.send(message);
        }
        let open = crate::items_view::Open {
            shop: shop.npc(),
            mail: mail_window.writing(mail),
        };
        // A usable item dragged out of your bags can go on your bars, as an ability does.
        if carry.is_none()
            && let Some(place) = egui::DragAndDrop::payload::<String>(ui.ctx())
        {
            *carry = crate::arrange::from_bags(inventory, &place);
        }
        for message in items_windows.show(ui.ctx(), inventory, &wearer, target, open) {
            conn.send(message);
        }
        if let Some(place) = items_windows.attach.take() {
            mail_window.attach(&place);
        }
        for message in crate::loot_view::show(
            ui.ctx(),
            loot,
            here,
            scene.now(),
            wearer.level,
            shared.options.interface.auto_loot,
        ) {
            conn.send(message);
        }
        if let Some(at) = here
            && let Some(ask) = crate::mail_view::check_mail(ui.ctx(), mail, at)
        {
            conn.send(ask);
        }
        let mut nav = Nav::Stay;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.label(theme::section("Server"));
                ui.label(server.as_str());
                if !message.is_empty() {
                    ui.label(theme::muted(message.as_str()));
                }
                ui.add_space(12.0);
                if !scene.classes.is_empty() {
                    ui.label(theme::section("Pick a class"));
                    for class in &scene.classes {
                        if ui.button(class).clicked() {
                            conn.send(ClientMessage::Pick(PickFromClient { class: class.clone() }));
                        }
                    }
                    ui.add_space(12.0);
                }
                ui.label(theme::section("You"));
                match &scene.you {
                    Some(you) => {
                        ui.label(&you.name);
                        let here = walking.as_ref().map_or(you.at, |w| w.walker.at);
                        ui.label(theme::muted(at(here)));
                    }
                    None => {
                        ui.label(theme::muted("Entering…"));
                    }
                }
                match mail.unread {
                    0 => {}
                    1 => {
                        ui.label(theme::muted("You have an unread letter."));
                    }
                    n => {
                        ui.label(theme::muted(format!("You have {n} unread letters.")));
                    }
                }
                ui.add_space(12.0);
                ui.label(theme::section("Near you"));
                if scene.near.is_empty() {
                    ui.label(theme::muted("No one."));
                }
                for character in scene.near.values() {
                    ui.label(format!("{} · {}", character.name, at(character.at)));
                }
                if let Some(walking) = walking.as_mut() {
                    ui.add_space(12.0);
                    let label = if walking.walk_to.on {
                        "Walk to: on"
                    } else {
                        "Walk to: off"
                    };
                    if ui.button(label).clicked() {
                        walking.walk_to.toggle(&mut walking.walker);
                    }
                    if let Some(why) = &walking.walk_to.why {
                        ui.label(theme::muted(why.as_str()));
                    }
                }
                if let Some(host) = host {
                    ui.add_space(12.0);
                    let who = scene.you.as_ref().map_or("Your", |you| you.name.as_str());
                    open_to_lan(ui, host, who, lan, lan_password, lan_problem, shared.lan_port);
                }
                ui.add_space(16.0);
                // Leave goes at once, as the menu's Leave now does, and so does being logged off.
                if ui.button("Leave").clicked() || menu.leave {
                    nav = Nav::Back;
                }
            });
            ui.separator();
            let (rect, response) = ui.allocate_exact_size(
                ui.available_size().max(Vec2::splat(1.0)),
                egui::Sense::click_and_drag(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "World view"));
            let Some(walking) = walking else {
                ui.painter().rect_filled(rect, 8.0, theme::PANEL);
                return;
            };
            let now = Instant::now();
            let dt = last_frame.map_or(0.0, |at| (now - at).as_secs_f64());
            *last_frame = Some(now);
            crate::log_view::open_on_keys(ui.ctx(), log);
            // A drag that starts on a slot picks its ability up, rather than swinging the camera.
            if carry.is_none()
                && crate::arrange::can_pick_up(shared.options.interface.lock_bars, spellbook.open)
                && response.drag_started_by(PointerButton::Primary)
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                && let Some(from) = hud::slot_under(rect, slot_views, origin)
                && let Some(v) = slot_views.iter().find(|v| (v.bar, v.slot) == from)
                && !v.ability.is_empty()
            {
                *carry = Some(crate::arrange::Carry {
                    id: v.ability.clone(),
                    from: Some(from),
                });
            }
            let mut pressed = steer(
                ui,
                &response,
                walking,
                keys.bindings(&shared.options.keys),
                carry.is_some(),
            );
            // What's picked from the menu runs as its key does.
            pressed.extend(menu.take_picked());
            if pressed.contains(&"keySettings") {
                keys.open = !keys.open;
            }
            if pressed.contains(&"spellbook") {
                spellbook.toggle();
            }
            if pressed.contains(&"quests") {
                quest_windows.log_open = !quest_windows.log_open;
            }
            if pressed.contains(&"professions") {
                profession_windows.open = !profession_windows.open;
            }
            if pressed.contains(&"map") {
                maps.open = !maps.open;
            }
            if pressed.contains(&"achievements") {
                for message in record_windows.toggle_achievements() {
                    conn.send(message);
                }
            }
            if pressed.contains(&"library") {
                for message in library_windows.toggle() {
                    conn.send(message);
                }
            }
            if pressed.contains(&"reputation") {
                record_windows.reputation_open = !record_windows.reputation_open;
            }
            if pressed.contains(&"bags") {
                items_windows.bags_open = !items_windows.bags_open;
            }
            if pressed.contains(&"character") {
                items_windows.character_open = !items_windows.character_open;
            }
            if pressed.contains(&"social") {
                let mut asked = crate::social_view::Asked::default();
                social_window.toggle(&mut asked);
                for message in asked.send {
                    conn.send(message);
                }
            }
            // Who shows where, for picking a target.
            let shown = match (walking.last_camera(), scene.you.as_ref()) {
                (Some(camera), Some(_)) => targeting::seen(
                    scene.near.values().map(|c| (c, scene.shown_at(c))),
                    camera,
                    [rect.left(), rect.top()],
                    [rect.width(), rect.height()],
                    walking.walker.at,
                ),
                _ => Vec::new(),
            };
            let target = scene.you.as_ref().map_or(0, |you| you.target);
            let mut pick = None;
            if target != 0
                && let Some(you) = scene.you.as_ref()
            {
                let gap = scene.unit(target).map(|c| {
                    (c.at[0] - you.at[0])
                        .hypot(c.at[2] - you.at[2])
                        .hypot(c.at[1] - you.at[1])
                });
                let in_party = scene
                    .party
                    .as_ref()
                    .is_some_and(|p| p.members.iter().any(|m| m.id == target));
                if targeting::drops_target(gap, in_party) {
                    pick = Some(0);
                }
            }
            // Abilities to use: those whose slots' keys were pressed, or whose slot was clicked.
            let mut uses: Vec<String> = Vec::new();
            for action in &pressed {
                if let Some(id) = slot_of(action).and_then(|(b, s)| slot_at(scene, book, b, s)) {
                    uses.push(id);
                }
            }
            if pressed.contains(&"secretsFound") {
                record_windows.secrets_open = true;
                conn.send(ClientMessage::FoundSecrets(
                    wanderdelve_protocol::messages::FoundSecretsFromClient {},
                ));
            }
            // Escape calls off logging off, closes the windows, lets go of your target, or opens
            // the menu, unless a text field has the keys.
            // Play takes Escape, so it never goes back a screen as it does elsewhere.
            let windows = [
                shop.open.is_some(),
                loot.open.is_some(),
                talking.is_some(),
                quests.open.is_some(),
                crafts.crafting.is_some(),
                crafts.trainer.is_some(),
                objects.open.is_some(),
                objects.reading.is_some(),
                library.inspected.is_some(),
                menu.open,
                quest_windows.log_open,
                profession_windows.open,
                maps.open,
                record_windows.achievements_open,
                record_windows.reputation_open,
                record_windows.secrets_open,
                library_windows.library_open,
                items_windows.bags_open,
                items_windows.character_open,
                social_window.open,
                mail.open,
                spellbook.open,
                spots_window.open,
                keys.open,
            ]
            .into_iter()
            .filter(|open| *open)
            .count();
            // A window opening turns a page, one closing shuts a book, and an error says no.
            if let Some(cue) = crate::interface_sounds::Cue::windows(*windows_open, windows) {
                crate::interface_sounds::ask(ui.ctx(), cue);
            }
            *windows_open = windows;
            if std::mem::take(erred) {
                crate::interface_sounds::ask(ui.ctx(), crate::interface_sounds::Cue::Error);
            }
            let escaped = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if escaped {
                let open = windows > 0 || *picking_pet_spot;
                let taken = ui.ctx().egui_wants_keyboard_input();
                match crate::menu::escape(taken, menu.logging_off.is_some(), open, target != 0) {
                    crate::menu::Escape::Nothing => {}
                    crate::menu::Escape::Stay => conn.send(crate::menu::stay()),
                    crate::menu::Escape::Close => {
                        // Each is taken, so none is left open by another's being so.
                        let talks = [
                            shop.open.take().is_some(),
                            talking.take().is_some(),
                            crafts.trainer.take().is_some(),
                            objects.open.take().is_some(),
                        ];
                        if talks.contains(&true) {
                            conn.send(crate::talk::leave());
                        }
                        if crafts.crafting.take().is_some() {
                            conn.send(ClientMessage::CraftOpen(
                                wanderdelve_protocol::messages::CraftOpenFromClient {
                                    profession: String::new(),
                                },
                            ));
                        }
                        loot.open = None;
                        quests.open = None;
                        objects.reading = None;
                        library.inspected = None;
                        menu.open = false;
                        quest_windows.log_open = false;
                        profession_windows.open = false;
                        maps.open = false;
                        record_windows.achievements_open = false;
                        record_windows.reputation_open = false;
                        record_windows.secrets_open = false;
                        library_windows.library_open = false;
                        items_windows.bags_open = false;
                        items_windows.character_open = false;
                        social_window.open = false;
                        mail.open = false;
                        spellbook.open = false;
                        spots_window.open = false;
                        *picking_pet_spot = false;
                        keys.open = false;
                    }
                    crate::menu::Escape::Untarget => pick = Some(0),
                    crate::menu::Escape::Menu => menu.open = true,
                }
            }
            if pressed.contains(&"target") {
                pick = Some(targeting::next_target(&shown, target).unwrap_or(0));
            }
            if pressed.contains(&"focus") {
                scene.toggle_focus();
            }
            if pressed.contains(&"targetFocus") && scene.focus != 0 {
                pick = Some(scene.focus);
            }
            // Move To: a click on the ground sends your pet there.
            if *picking_pet_spot
                && response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                *picking_pet_spot = false;
                let [x, y] = view_point(rect, pos);
                match walking.ground_at(x, y) {
                    Some(spot) => {
                        conn.send(crate::pets::move_to(spot));
                        if let Some(pet) = scene.pets.first_mut() {
                            pet.order = "moveTo".into();
                        }
                    }
                    None => log.add("Your pet can't go there.", "error", ""),
                }
            } else if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                // A click on someone targets them; elsewhere it lets go of your target, and walks
                // there where walking to a click is on.
                let on_frame = party_frames
                    .targets
                    .iter()
                    .find(|(r, _)| r.contains(pos))
                    .map(|(_, id)| *id);
                let on_slot = slots
                    .iter()
                    .find(|(r, _)| r.contains(pos))
                    .map(|(_, id)| id.clone());
                let picked = on_frame.or_else(|| targeting::pick_nearest(&shown, pos.x, pos.y));
                if let Some(id) = on_slot {
                    uses.push(id);
                } else {
                    pick = Some(picked.unwrap_or(0));
                    // A click on a body that holds something for you opens it, and one on an NPC
                    // in reach that talks, talks to it.
                    if let Some(body) = picked.filter(|id| loot.bodies.contains(id)) {
                        conn.send(loot.opening(body, String::new(), shared.options.interface.auto_loot));
                    }
                    if let Some(npc) = picked
                        .and_then(|id| scene.unit(id))
                        .filter(|c| crate::talk::can_talk(c, walking.walker.at))
                        .cloned()
                    {
                        start_talk(&npc, dialogues, quests, talking, conn);
                    }
                }
                if picked.is_none() && uses.is_empty() {
                    let [x, y] = view_point(rect, pos);
                    if let Some(ask) = walking.click(x, y) {
                        conn.send(ask);
                    }
                }
            }
            if let Some(picked) = pick
                && picked != target
                && let Some(you) = scene.you.as_mut()
            {
                you.target = picked;
                conn.send(ClientMessage::Target(TargetFromClient { target: picked }));
            }
            let target = scene.you.as_ref().map_or(0, |you| you.target);
            for ability in uses {
                if ability == crate::bars::ATTACK {
                    match crate::bars::attack_toggle(scene.attacking, target) {
                        Ok(target) => conn.send(ClientMessage::Attack(AttackFromClient { target })),
                        Err(why) => log.add(why, "error", ""),
                    }
                    continue;
                }
                // An item on a bar is used from your bags.
                if crate::items::is_item_use(&ability) {
                    match inventory.carrying_use(&ability) {
                        Some(slot) => conn.send(ClientMessage::UseItem(
                            wanderdelve_protocol::messages::UseItemFromClient {
                                slot: slot.to_string(),
                                target,
                            },
                        )),
                        None => log.add("You have none left.", "error", ""),
                    }
                    continue;
                }
                conn.send(ClientMessage::Use(UseFromClient {
                    ability,
                    target,
                    spot: None,
                }));
            }
            if let Some(report) = walking.step(dt) {
                conn.send(report);
            }
            let pixels = ui.ctx().pixels_per_point();
            let size = (
                (rect.width() * pixels).round().max(1.0) as u32,
                (rect.height() * pixels).round().max(1.0) as u32,
            );
            let camera = walking.camera(dt, rect.width() / rect.height().max(1.0));
            // Where everyone's drawn this frame, for what's placed over them.
            scene.shown = walking
                .others
                .drawn
                .iter()
                .map(|(id, d)| (*id, d.shown))
                .collect();
            if let Some(you) = scene.you.as_ref() {
                scene.shown.insert(you.id, walking.walker.at);
            }
            // Everyone's footfalls, heard from where you stand, the way the camera looks.
            shared
                .audio
                .hear_from(crate::audio::Ears::of(walking.walker.at, &camera));
            for step in footsteps.frame(dt, &crate::cast::bodies(scene, walking)) {
                let how = crate::audio::How {
                    at: Some(step.at),
                    mine: step.mine,
                    ..Default::default()
                };
                shared.audio.start(crate::audio::Bus::Effects, &step.sound(), how);
            }
            stage.auras(scene, looks);
            stage.frame(scene);
            // What abilities sound like, and what their casts held fading as they end.
            for heard in std::mem::take(&mut stage.heard) {
                let how = crate::audio::How {
                    at: Some(heard.at),
                    mine: heard.mine,
                    looped: heard.looped,
                    delay: heard.delay,
                    held_by: heard.held_by,
                };
                shared.audio.start(crate::audio::Bus::Effects, &heard.sound, how);
            }
            for run in std::mem::take(&mut stage.hushed) {
                shared.audio.hush(run);
            }
            // Everyone sees the same sky: the server's time of day, run on by this clock.
            let cycles = day
                .as_ref()
                .map(|(clock, said)| clock.cycles(now.duration_since(*said).as_secs_f64()));
            let sky = cycles.map_or_else(Sky::day, |cycles| Sky::at(&sky_at(cycles)));
            // The score for where you are, its night pieces once it's mostly dark.
            let [x, y, z] = walking.walker.at;
            let cave = walking.ground.cave_net(x, y, z).ok().flatten();
            let here = source.as_ref().map(|source| crate::music_places::Here {
                source,
                continent: &walking.continent,
                zone: &maps.zone,
                location: &maps.location,
                cave: cave.as_deref(),
                at: [x, z],
                night: cycles.is_some_and(|c| wanderdelve_render::day_night::darkness(c) > 0.5),
            });
            music.frame(dt, here, &mut shared.audio);
            for kind in std::mem::take(stingers) {
                music.sting(kind, &mut shared.audio);
            }
            // You and everyone near, posed as you move.
            let packages = crate::packages::folder(&shared.folders.packages());
            let kit = crate::packages::kit(&packages);
            let figures = {
                let units = crate::cast::units(scene, walking);
                let mut cast = std::mem::take(&mut walking.cast);
                let figures = cast.frame(&kit, &units, dt);
                walking.cast = cast;
                figures
            };
            *walking.figures.lock().expect("the figures' lock") = figures;
            // The ground's drawn with the packages' objects and the world's own on it.
            let drawn = walking.drawn.get_or_insert_with(|| {
                Arc::new(wanderdelve_render::objects::WithObjects {
                    inner: walking.ground.clone(),
                    catalogue: crate::packages::catalogue_with(
                        &packages,
                        source.as_ref().and_then(|s| s.files()).map(|f| &**f),
                    ),
                })
            });
            shared.view = Some(WorldView {
                size,
                camera,
                sky,
                ground: drawn.clone(),
                particles: Some(stage.particles.clone()),
                shapes: Some(stage.shapes.clone()),
                figures: Some(walking.figures.clone()),
            });
            match shared.view_texture {
                Some(texture) => {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(rect, 8.0, theme::PANEL);
                }
            }
            let hud_painter = ui.painter().with_clip_rect(rect);
            // Tooltips show over everything, windows too.
            let tips_painter = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("tips")))
                .with_clip_rect(rect);
            if let Some(camera) = walking.last_camera() {
                hud::target_ring(&hud_painter, rect, scene, camera);
                hud::plates(&hud_painter, rect, scene, camera);
                crate::quest_view::marks(&hud_painter, rect, scene, quests, camera);
                crate::bubbles::draw(&hud_painter, rect, scene, camera, bubbles, scene.now());
                floats.age(scene.now());
                crate::combat_text::draw(&hud_painter, rect, scene, camera, floats);
            }
            *party_frames = hud::frames(&hud_painter, rect, scene, book, looks, &shared.options.interface);
            let keys = keys.bindings(&shared.options.keys);
            let mut shown_slots = hud::slot_views(scene, book, carry.is_some(), |b, s| {
                crate::keys::label_of(keys.key_of(&crate::keys::slot_action(b, s)))
            });
            hud::with_items(&mut shown_slots, inventory);
            *slots = hud::bars(&hud_painter, rect, &shown_slots);
            hud::cast_bar(&hud_painter, rect, scene, book, &shown_slots);
            hud::breath_bars(&hud_painter, rect, scene);
            // What you carry follows the pointer, and goes where you let go of it.
            if let Some(c) = carry.as_ref() {
                let pointer = ui.input(|i| i.pointer.latest_pos());
                if let Some(at) = pointer {
                    let class = scene.you.as_ref().map_or("", |you| you.class.as_str());
                    let name = match inventory.of_use(&c.id) {
                        Some((item, _)) => item.name.clone(),
                        None => book.ability(class, &c.id).0,
                    };
                    hud::carried(&tips_painter, at, &hud::initials(&name));
                }
                if ui.input(|i| i.pointer.any_released()) {
                    let onto = pointer.and_then(|at| hud::slot_under(rect, &shown_slots, at));
                    if let Some(bars) = crate::arrange::dropped(&hud::your_bars(scene, book), c, onto) {
                        scene.bars = Some(bars.clone());
                        conn.send(ClientMessage::Bars(BarsFromClient { bars, phone: false }));
                    }
                    *carry = None;
                }
            }
            *slot_views = shown_slots.clone();
            // What's under the pointer says what it is: a status, or an ability on a slot or in
            // the spellbook, whose numbers the server's asked for now and then while it shows.
            let pointer = ui.ctx().pointer_hover_pos();
            let tip = pointer.filter(|_| carry.is_none()).and_then(|at| {
                if let Some(id) = spellbook.hovered.as_deref() {
                    return Some(id.to_string());
                }
                if !response.hovered() {
                    return None;
                }
                if let Some(s) = hud::status_under(party_frames, at) {
                    let description = looks
                        .status(&s.class, &s.id)
                        .map_or("", |l| l.description.as_str());
                    crate::tips::draw(&tips_painter, rect, at, &crate::tips::status_tip(s, description));
                    return None;
                }
                slots
                    .iter()
                    .find(|(r, _)| r.contains(at))
                    .map(|(_, id)| id.clone())
            });
            // An item's slot says what the item is.
            let item = tip.as_deref().and_then(|id| inventory.of_use(id));
            if let (Some(at), Some((item, _))) = (pointer, item) {
                let level = scene.you.as_ref().map_or(1, |y| y.level);
                crate::tips::draw(&tips_painter, rect, at, &crate::tips::item_tip(item, level));
            } else if let (Some(at), Some(id)) = (pointer, tip)
                && let Some((tip, ask)) = crate::tips::your_ability_tip(&id, scene, book, numbers)
            {
                if ask {
                    conn.send(ClientMessage::AbilityNumbers(AbilityNumbersFromClient {
                        ability: id,
                    }));
                }
                crate::tips::draw(&tips_painter, rect, at, &tip);
            }
            let (bars_left, bars_top) = hud::bottom_bars(rect, &shown_slots);
            // The pet bar, over the cast bar at the bottom bars' left.
            if !scene.pets.is_empty() {
                let (target, class) = scene
                    .you
                    .as_ref()
                    .map_or((0, String::new()), |y| (y.target, y.class.clone()));
                egui::Area::new(egui::Id::unique("pet bar"))
                    .pivot(egui::Align2::LEFT_BOTTOM)
                    .fixed_pos(egui::pos2(bars_left, hud::pet_bar_bottom(rect, &shown_slots)))
                    .show(ui.ctx(), |ui| {
                        for asked in crate::pets::bar(ui, &mut scene.pets, book, &class, target) {
                            match asked {
                                crate::pets::Asked::Send(m) => conn.send(m),
                                crate::pets::Asked::PickSpot => {
                                    *picking_pet_spot = true;
                                    log.add("Click the ground for your pet to go to.", "status", "");
                                }
                            }
                        }
                    });
            }
            let (left, bottom, width) = crate::log_view::place(rect, bars_left, bars_top);
            log.drop_quiet_whispers(scene.now());
            egui::Area::new(egui::Id::unique("log"))
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(egui::pos2(left, bottom))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(110))
                        .corner_radius(4)
                        .inner_margin(4)
                        .show(ui, |ui| {
                            crate::meter::show(ui, meter);
                            if meter.open != shared.options.interface.meter_open {
                                shared.options.interface.meter_open = meter.open;
                                *interface_changed = true;
                            }
                            let before = shared.options.interface.log.clone();
                            let typed = log.typed.latest().0;
                            let last_typed = log.typed.latest().1.map(str::to_owned);
                            if let Some(ask) = crate::log_view::show(
                                ui,
                                log,
                                &mut shared.options.interface.log,
                                width,
                                scene.now(),
                            ) {
                                conn.send(ask);
                            }
                            *interface_changed |= shared.options.interface.log != before;
                            if let Some(on) = log.filter_set.take() {
                                shared.options.interface.chat_filter = on;
                                *interface_changed = true;
                            }
                            if log.typed.latest() != (typed, last_typed.as_deref())
                                && let Err(e) = log.typed.save(&shared.folders.typed())
                            {
                                log.add(format!("Couldn't keep what you typed: {e}"), "error", "");
                            }
                        });
                });
            // The log's look and the meter's state are kept once you let go of them.
            if *interface_changed && !ui.input(|i| i.pointer.any_down()) {
                *interface_changed = false;
                if let Err(e) = shared.save_options() {
                    log.add(format!("Couldn't keep the log's look: {e}"), "error", "");
                }
            }
            if let Some(panel) = death::panel(scene, walking.walker.at) {
                for ask in death_panel(ui, rect, &panel) {
                    if matches!(ask, ClientMessage::AcceptResurrect(_)) {
                        scene.offer = None;
                    }
                    conn.send(ask);
                }
            }
            // The world moves on every frame.
            ui.ctx().request_repaint();
        });
        nav
    }
}

/// Hands the keys and mouse to `walking`: moving keys held, toggles pressed, the view dragged
/// with the left button to swing the camera, unless it drags what you carry, or the right to
/// turn, and the wheel over it to zoom. Keys go to a text field instead while one has them.
/// Gives the actions whose keys were pressed this frame.
fn steer(
    ui: &egui::Ui,
    view: &egui::Response,
    walking: &mut Walking,
    keys: &KeyBindings,
    carrying: bool,
) -> Vec<&'static str> {
    let mut actions = Vec::new();
    // Tab moves egui's focus on to the next widget. Pressed with nothing focused, it's play's
    // key, so play takes the focus back.
    let focused = ui.memory(|m| m.focused());
    if walking.focused.is_none()
        && let Some(id) = focused
        && ui.input(|i| i.key_pressed(egui::Key::Tab))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    walking.focused = ui.memory(|m| m.focused());
    if ui.ctx().egui_wants_keyboard_input() {
        walking.held.clear();
    } else {
        let (held, pressed) = ui.input(|i| {
            let pressed: Vec<&'static str> = i
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } => crate::keys::combo_of(*key, *modifiers),
                    _ => None,
                })
                .filter_map(|combo| keys.action_for(&combo))
                .map(|action| action.id.as_str())
                .collect();
            (held_in(i, keys), pressed)
        });
        walking.held = held;
        for action in pressed {
            walking.pressed(action);
            actions.push(action);
        }
    }
    let drag = if view.dragged_by(PointerButton::Secondary) {
        Some(Drag::Turn)
    } else if view.dragged_by(PointerButton::Primary) && !carrying {
        Some(Drag::Swing)
    } else {
        None
    };
    let delta = view.drag_delta();
    walking.drag(drag.map(|d| (d, f64::from(delta.x), f64::from(delta.y))));
    if view.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            walking.wheel(f64::from(wheel));
        }
    }
    actions
}

/// Sends `message`, ending the talk you're in if it closes what the talk opened, as the shop or
/// the training.
fn send_ending_talk(message: ClientMessage, talking: &mut Option<crate::talk::Talking>, conn: &Connection) {
    if matches!(&message, ClientMessage::Talk(t) if t.id == 0) {
        *talking = None;
    }
    conn.send(message);
}

/// Starts talking to `npc`, ending any talk you were in, and sends what that asks.
fn start_talk(
    npc: &wanderdelve_protocol::messages::Character,
    dialogues: &std::collections::BTreeMap<String, wanderdelve_world::dialogues::Dialogue>,
    quests: &crate::quests::Quests,
    talking: &mut Option<crate::talk::Talking>,
    conn: &Connection,
) {
    if let Some((talk, send)) = crate::talk::Talking::start(npc, dialogues, quests, |n| fastrand::usize(..n))
    {
        *talking = Some(talk);
        for message in send {
            conn.send(message);
        }
    }
}

/// The time in seconds since 1970, for how long ago friends were last on.
fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Where `pos` is in the view `rect`, from -1 at the left to 1 at the right, and from -1 at the
/// bottom to 1 at the top.
fn view_point(rect: egui::Rect, pos: egui::Pos2) -> [f32; 2] {
    [
        (pos.x - rect.left()) / rect.width() * 2.0 - 1.0,
        1.0 - (pos.y - rect.top()) / rect.height() * 2.0,
    ]
}

/// A place, as `x 10, y -4, z 20` in whole feet.
fn at(at: [f64; 3]) -> String {
    format!("x {:.0}, y {:.0}, z {:.0}", at[0], at[1], at[2])
}

/// Opening the app's own game to the network for friends, and closing it again.
fn open_to_lan(
    ui: &mut egui::Ui,
    host: &Host,
    who: &str,
    lan: &mut Option<Lan>,
    password: &mut String,
    problem: &mut Option<String>,
    port: u16,
) {
    ui.label(theme::section("Friends"));
    if let Some(open) = lan {
        ui.label("Open to LAN. Friends join from Join, or at:");
        for address in &open.addresses {
            ui.add(egui::Label::new(theme::muted(address)).selectable(true));
        }
        ui.label(theme::muted(format!("Password {}", open.password)));
        ui.label(theme::muted(format!("Certificate {}", open.fingerprint)));
        if ui.button("Close to LAN").clicked() {
            *lan = None;
        }
        return;
    }
    let label = ui.label(theme::muted("Password friends join with"));
    ui.add(egui::TextEdit::singleline(password).desired_width(200.0))
        .labelled_by(label.id);
    if ui.button("Open to LAN").clicked() {
        let name = format!("{who}'s game");
        // The usual port, so a saved server stays right; any other if that's taken.
        let opened = host
            .open_to_lan(&name, password.trim(), port)
            .or_else(|_| host.open_to_lan(&name, password.trim(), 0));
        match opened {
            Ok(open) => {
                *lan = Some(open);
                *problem = None;
            }
            Err(why) => *problem = Some(why),
        }
    }
    if let Some(why) = problem {
        ui.label(theme::muted(why.as_str()));
    }
}

/// The bar and slot, from 0, of a slot's key action, such as `bar2.3`.
fn slot_of(action: &str) -> Option<(usize, usize)> {
    let (bar, slot) = action.strip_prefix("bar")?.split_once('.')?;
    Some((
        bar.parse::<usize>().ok()?.checked_sub(1)?,
        slot.parse::<usize>().ok()?.checked_sub(1)?,
    ))
}

/// The ability in your bar `bar`'s slot `slot`, if one is.
fn slot_at(scene: &Scene, book: &hud::Book, bar: usize, slot: usize) -> Option<String> {
    scene.you.as_ref()?;
    hud::your_bars(scene, book)
        .get(bar)?
        .get(slot)
        .filter(|id| !id.is_empty())
        .cloned()
}

/// The death panel over the top of the view `view`, and what its buttons ask of the server.
fn death_panel(ui: &mut egui::Ui, view: egui::Rect, panel: &death::Panel) -> Vec<ClientMessage> {
    let mut asks = Vec::new();
    egui::Area::new(egui::Id::unique("death"))
        .fixed_pos(view.center_top() + Vec2::new(-170.0, 90.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(340.0);
                ui.vertical_centered(|ui| {
                    ui.label(&panel.line);
                    if panel.release && ui.button("Release spirit").clicked() {
                        asks.push(ClientMessage::Release(ReleaseFromClient {}));
                    }
                    if panel.resurrect
                        && ui
                            .add_enabled(panel.can_resurrect, egui::Button::new("Resurrect"))
                            .clicked()
                    {
                        asks.push(ClientMessage::Resurrect(ResurrectFromClient { healer: false }));
                    }
                    if panel.healer && ui.button("Resurrect here, weakened").clicked() {
                        asks.push(ClientMessage::Resurrect(ResurrectFromClient { healer: true }));
                    }
                    if let Some(offer) = &panel.offer {
                        ui.separator();
                        ui.label(offer);
                        ui.horizontal(|ui| {
                            for (label, accept) in [("Accept", true), ("Decline", false)] {
                                if ui.button(label).clicked() {
                                    asks.push(ClientMessage::AcceptResurrect(AcceptResurrectFromClient {
                                        accept,
                                    }));
                                }
                            }
                        });
                    }
                });
            });
        });
    asks
}
