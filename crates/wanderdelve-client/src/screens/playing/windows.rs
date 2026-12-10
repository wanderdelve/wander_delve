//! The play screen's windows: showing them, opening them by their keys, and Escape closing them.

use wanderdelve_protocol::messages::{Character, ClientMessage};

use crate::Shared;
use crate::net::Connection;

use super::session::Session;

impl Session {
    /// Shows the windows round the view, each sending what you ask in it.
    pub(super) fn show_windows(&mut self, ctx: &egui::Context, shared: &Shared) {
        let you = self.scene.you.as_ref().map_or(0, |you| you.id);
        let asked = self
            .social_window
            .show(ctx, &self.social, self.scene.party.as_ref(), you, unix_now());
        for message in asked.send {
            self.conn.send(message);
        }
        if let Some(name) = asked.whisper {
            let at = self.log.whisper_tab(&name, self.scene.now());
            self.log.show(at);
            self.log.typing.get_or_insert_with(String::new);
        }
        if let Some(answer) = crate::social_view::invite_prompt(ctx, &mut self.social, self.scene.now()) {
            self.conn.send(answer);
        }
        self.spellbook.show(ctx, &self.scene, &self.book);
        if let Some(ask) = self.spots_window.show(ctx, &mut self.scene, &self.book) {
            self.conn.send(ask);
        }
        // Under the party grid, a button to pick what its spots show.
        if let Some(grid) = self.party_frames.grid {
            egui::Area::new(egui::Id::unique("grid spots button"))
                .fixed_pos(grid.left_bottom() + egui::vec2(0.0, 4.0))
                .show(ctx, |ui| {
                    if ui
                        .small_button("Spots")
                        .on_hover_text("Pick what the spots round each cell show")
                        .clicked()
                    {
                        self.spots_window.open = !self.spots_window.open;
                    }
                });
        }
        if let Some(id) = self.spellbook.picked.take() {
            self.carry = Some(crate::arrange::Carry { id, from: None });
        }
        let here = self
            .walking
            .as_ref()
            .map(|w| w.walker.at)
            .or(self.scene.you.as_ref().map(|y| y.at));
        for message in self
            .mail_window
            .show(ctx, &mut self.mail, &self.inventory, unix_now())
        {
            self.conn.send(message);
        }
        let wearer = self
            .scene
            .you
            .as_ref()
            .map_or_else(Default::default, |y| crate::items_view::Wearer {
                name: y.name.clone(),
                level: y.level,
                class: y.class.clone(),
            });
        let target = self.scene.you.as_ref().map_or(0, |y| y.target);
        // Closing the shop ends the talk that opened it.
        for message in self
            .shop
            .show(ctx, &self.inventory, self.scene.unit(target), wearer.level)
        {
            send_ending_talk(message, &mut self.talking, &self.conn);
        }
        for message in crate::quest_view::talk_window(ctx, &mut self.talking, &self.quests) {
            self.conn.send(message);
        }
        // Closing the training ends the talk that opened it.
        for message in self.profession_windows.show(ctx, &mut self.crafts) {
            send_ending_talk(message, &mut self.talking, &self.conn);
        }
        for message in crate::objects_view::reach_prompts(
            ctx,
            &self.crafts,
            &self.objects,
            self.scene.unit(target),
            here,
        ) {
            self.conn.send(message);
        }
        crate::professions_view::using_bar(ctx, &self.crafts, self.scene.now());
        let bindings = self.keys.bindings(&shared.options.keys);
        for message in self
            .menu
            .show(ctx, ctx.content_rect(), self.scene.now(), |action| {
                crate::keys::label_of(bindings.key_of(action))
            })
        {
            self.conn.send(message);
        }
        let asked = self
            .library_windows
            .show(ctx, &mut self.library, &mut self.objects, wearer.level);
        for message in asked.send {
            self.conn.send(message);
        }
        if asked.secrets {
            self.record_windows.secrets_open = true;
            self.conn.send(ClientMessage::FoundSecrets(
                wanderdelve_protocol::messages::FoundSecretsFromClient {},
            ));
        }
        for message in crate::objects_view::windows(ctx, &mut self.objects) {
            self.conn.send(message);
        }
        for message in self.record_windows.show(ctx, &self.records) {
            self.conn.send(message);
        }
        crate::records_view::toast(ctx, ctx.content_rect(), &mut self.records, self.scene.now());
        crate::records_view::restart_notice(ctx, ctx.content_rect(), &self.records, self.scene.now());
        self.show_maps(ctx);
        if self.talking.is_none()
            && self.shop.npc().is_none()
            && self.crafts.trainer.is_none()
            && let Some(npc) = crate::quest_view::talk_prompt(ctx, self.scene.unit(target), here)
        {
            start_talk(npc, &self.dialogues, &self.quests, &mut self.talking, &self.conn);
        }
        for message in self.quest_windows.show(ctx, &mut self.quests, wearer.level) {
            self.conn.send(message);
        }
        let open = crate::items_view::Open {
            shop: self.shop.npc(),
            mail: self.mail_window.writing(&self.mail),
        };
        // A usable item dragged out of your bags can go on your bars, as an ability does.
        if self.carry.is_none()
            && let Some(place) = egui::DragAndDrop::payload::<String>(ctx)
        {
            self.carry = crate::arrange::from_bags(&self.inventory, &place);
        }
        for message in self
            .items_windows
            .show(ctx, &self.inventory, &wearer, target, open)
        {
            self.conn.send(message);
        }
        if let Some(place) = self.items_windows.attach.take() {
            self.mail_window.attach(&place);
        }
        for message in crate::loot_view::show(
            ctx,
            &mut self.loot,
            here,
            self.scene.now(),
            wearer.level,
            shared.options.interface.auto_loot,
        ) {
            self.conn.send(message);
        }
        if let Some(at) = here
            && let Some(ask) = crate::mail_view::check_mail(ctx, &self.mail, at)
        {
            self.conn.send(ask);
        }
    }

    /// The map and minimap, once you're in the world, keeping the ground round you.
    fn show_maps(&mut self, ctx: &egui::Context) {
        let Some(walking) = self.walking.as_ref() else {
            return;
        };
        self.maps.keep(
            ctx,
            &walking.continent,
            &walking.ground,
            [walking.walker.at[0], walking.walker.at[2]],
        );
        let marks = crate::map_view::Marks::of(
            &self.scene,
            &walking.continent,
            [walking.walker.at[0], walking.walker.at[2]],
            walking.walker.yaw,
            &self.quests,
            self.quest_windows.picked(),
        );
        self.maps.minimap(
            ctx,
            ctx.content_rect(),
            &marks,
            &self.crafts.nodes,
            &self.crafts.professions,
        );
        self.maps.show(ctx, &marks);
        self.maps.banner(ctx, ctx.content_rect());
    }

    /// Opens or closes the windows whose keys were `pressed`, or that were picked from the menu.
    pub(super) fn toggle_windows(&mut self, pressed: &[&str]) {
        if pressed.contains(&"keySettings") {
            self.keys.open = !self.keys.open;
        }
        if pressed.contains(&"spellbook") {
            self.spellbook.toggle();
        }
        if pressed.contains(&"quests") {
            self.quest_windows.log_open = !self.quest_windows.log_open;
        }
        if pressed.contains(&"professions") {
            self.profession_windows.open = !self.profession_windows.open;
        }
        if pressed.contains(&"map") {
            self.maps.open = !self.maps.open;
        }
        if pressed.contains(&"achievements") {
            for message in self.record_windows.toggle_achievements() {
                self.conn.send(message);
            }
        }
        if pressed.contains(&"library") {
            for message in self.library_windows.toggle() {
                self.conn.send(message);
            }
        }
        if pressed.contains(&"reputation") {
            self.record_windows.reputation_open = !self.record_windows.reputation_open;
        }
        if pressed.contains(&"bags") {
            self.items_windows.bags_open = !self.items_windows.bags_open;
        }
        if pressed.contains(&"character") {
            self.items_windows.character_open = !self.items_windows.character_open;
        }
        if pressed.contains(&"social") {
            let mut asked = crate::social_view::Asked::default();
            self.social_window.toggle(&mut asked);
            for message in asked.send {
                self.conn.send(message);
            }
        }
        if pressed.contains(&"secretsFound") {
            self.record_windows.secrets_open = true;
            self.conn.send(ClientMessage::FoundSecrets(
                wanderdelve_protocol::messages::FoundSecretsFromClient {},
            ));
        }
    }

    /// Sounds a window opening or closing since last frame, and the server's errors, and takes
    /// Escape, which calls off logging off, closes the windows, lets go of your `target`, or opens
    /// the menu, unless a text field has the keys. Gives the target to pick, if it lets go.
    /// Play takes Escape, so it never goes back a screen as it does elsewhere.
    pub(super) fn escape(&mut self, ui: &mut egui::Ui, target: i64) -> Option<i64> {
        let windows = [
            self.shop.open.is_some(),
            self.loot.open.is_some(),
            self.talking.is_some(),
            self.quests.open.is_some(),
            self.crafts.crafting.is_some(),
            self.crafts.trainer.is_some(),
            self.objects.open.is_some(),
            self.objects.reading.is_some(),
            self.library.inspected.is_some(),
            self.menu.open,
            self.quest_windows.log_open,
            self.profession_windows.open,
            self.maps.open,
            self.record_windows.achievements_open,
            self.record_windows.reputation_open,
            self.record_windows.secrets_open,
            self.library_windows.library_open,
            self.items_windows.bags_open,
            self.items_windows.character_open,
            self.social_window.open,
            self.mail.open,
            self.spellbook.open,
            self.spots_window.open,
            self.keys.open,
        ]
        .into_iter()
        .filter(|open| *open)
        .count();
        // A window opening turns a page, one closing shuts a book, and an error says no.
        if let Some(cue) = crate::interface_sounds::Cue::windows(self.windows_open, windows) {
            crate::interface_sounds::ask(ui.ctx(), cue);
        }
        self.windows_open = windows;
        if std::mem::take(&mut self.erred) {
            crate::interface_sounds::ask(ui.ctx(), crate::interface_sounds::Cue::Error);
        }
        let escaped = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !escaped {
            return None;
        }
        let open = windows > 0 || self.picking_pet_spot;
        let taken = ui.ctx().egui_wants_keyboard_input();
        match crate::menu::escape(taken, self.menu.logging_off.is_some(), open, target != 0) {
            crate::menu::Escape::Nothing => {}
            crate::menu::Escape::Stay => self.conn.send(crate::menu::stay()),
            crate::menu::Escape::Close => {
                // Each is taken, so none is left open by another's being so.
                let talks = [
                    self.shop.open.take().is_some(),
                    self.talking.take().is_some(),
                    self.crafts.trainer.take().is_some(),
                    self.objects.open.take().is_some(),
                ];
                if talks.contains(&true) {
                    self.conn.send(crate::talk::leave());
                }
                if self.crafts.crafting.take().is_some() {
                    self.conn.send(ClientMessage::CraftOpen(
                        wanderdelve_protocol::messages::CraftOpenFromClient {
                            profession: String::new(),
                        },
                    ));
                }
                self.loot.open = None;
                self.quests.open = None;
                self.objects.reading = None;
                self.library.inspected = None;
                self.menu.open = false;
                self.quest_windows.log_open = false;
                self.profession_windows.open = false;
                self.maps.open = false;
                self.record_windows.achievements_open = false;
                self.record_windows.reputation_open = false;
                self.record_windows.secrets_open = false;
                self.library_windows.library_open = false;
                self.items_windows.bags_open = false;
                self.items_windows.character_open = false;
                self.social_window.open = false;
                self.mail.open = false;
                self.spellbook.open = false;
                self.spots_window.open = false;
                self.picking_pet_spot = false;
                self.keys.open = false;
            }
            crate::menu::Escape::Untarget => return Some(0),
            crate::menu::Escape::Menu => self.menu.open = true,
        }
        None
    }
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
pub(super) fn start_talk(
    npc: &Character,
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
