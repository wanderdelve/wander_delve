//! The play screen's windows: showing them, opening them by their keys, and Escape closing them.

use wanderdelve_protocol::messages::{Character, ClientMessage, MarkFromClient};

use crate::Shared;
use crate::net::Connection;

use super::session::Session;

impl Session {
    /// Shows the windows round the view, each sending what you ask in it.
    pub(super) fn show_windows(&mut self, ctx: &egui::Context, shared: &mut Shared) {
        // On a phone, alerts stack down the middle from under what's said.
        let on_phone = shared.options.interface.phone_mode();
        self.alerts = on_phone.then_some(ctx.content_rect().top() + crate::phone_hud::ALERTS_FROM);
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
        let now = self.scene.now();
        if let Some(answer) =
            crate::social_view::invite_prompt(ctx, &mut self.social, now, self.alerts.as_mut())
        {
            self.conn.send(answer);
        }
        self.show_unit_menu(ctx);
        self.show_marker_menu(ctx);
        let phone = shared.options.interface.phone_mode().then_some(&self.inventory);
        self.spellbook.show(ctx, &self.scene, &self.book, phone);
        self.report_problems(ctx, shared);
        if self.options_open {
            use crate::phone_windows::OnPhone as _;
            use crate::screen::Screen as _;
            let mut open = true;
            egui::Window::new("Options")
                .open(&mut open)
                .collapsible(false)
                .default_width(720.0)
                .on_phone(ctx, crate::phone_windows::Side::Middle)
                .show(ctx, |ui| {
                    self.options_window.ui(ui, shared);
                });
            self.options_open &= open;
        }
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
        crate::professions_view::using_bar(ctx, &self.crafts, self.scene.now());
        let bindings = self.keys.bindings(&shared.options.keys);
        let screen = ctx.content_rect();
        // Said from the menu's first frame, so nothing in it moves.
        let pauses = self.can_pause();
        let walking = &mut self.walking;
        let host = self.host.as_ref();
        let who = self.scene.you.as_ref().map_or("Your", |you| you.name.as_str());
        let (lan, lan_password, lan_problem) = (&mut self.lan, &mut self.lan_password, &mut self.lan_problem);
        let (phone_options, on_a_phone) = (shared.options.interface.phone_mode(), shared.phone);
        let more = |ui: &mut egui::Ui| {
            if pauses {
                ui.label(crate::theme::muted("The world's paused while this is open."));
                ui.add_space(4.0);
            }
            if let Some(why) = walking.as_ref().and_then(|w| w.walk_to.why.as_ref()) {
                ui.label(crate::theme::muted(why.as_str()));
            }
        };
        // A phone's Games are never open to others.
        let lan_port = shared.lan_port;
        let multiplayer = host.filter(|_| !on_a_phone).map(|host| {
            move |ui: &mut egui::Ui| {
                super::open_to_lan(ui, host, who, lan, lan_password, lan_problem, lan_port)
            }
        });
        for message in self.menu.show(
            ctx,
            screen,
            self.scene.now(),
            phone_options,
            |action| crate::keys::label_of(bindings.key_of(action)),
            more,
            multiplayer,
        ) {
            self.conn.send(message);
        }
        let under_chat = on_phone.then(|| crate::touch::Layout::in_window(ctx).top_right());
        crate::mail_view::unread_note(ctx, screen, self.mail.unread, under_chat);
        if let Some(text) = crate::talents_view::left_note(&self.scene, &self.book)
            && crate::talents_view::note(ctx, screen, &text, under_chat)
        {
            self.talents_window.open = true;
        }
        if let Some(class) = crate::menu::pick_a_class(ctx, &self.scene.classes) {
            self.conn.send(ClientMessage::Pick(
                wanderdelve_protocol::messages::PickFromClient { class },
            ));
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
        if let Some(walking) = &self.walking {
            self.travel.keep_by(&walking.linkstones, walking.walker.at);
        }
        if let Some(message) = self.travel.show(ctx) {
            self.conn.send(message);
        }
        for message in crate::objects_view::windows(ctx, &mut self.objects) {
            self.conn.send(message);
        }
        for message in self.record_windows.show(ctx, &self.records) {
            self.conn.send(message);
        }
        for message in self.copies_window.show(ctx, self.scene.now()) {
            self.conn.send(message);
        }
        if let Some(message) = self
            .tavern_window
            .show(ctx, self.scene.party.as_ref(), you, wearer.level)
        {
            self.conn.send(message);
        }
        for message in self.talents_window.show(ctx, &self.scene, &self.book) {
            self.conn.send(message);
        }
        let now = self.scene.now();
        crate::records_view::toast(
            ctx,
            ctx.content_rect(),
            &mut self.records,
            now,
            self.alerts.as_mut(),
        );
        crate::records_view::restart_notice(
            ctx,
            ctx.content_rect(),
            &self.records,
            now,
            self.alerts.as_mut(),
        );
        self.alert.take_if(|(_, until)| now >= *until);
        if let Some((words, _)) = &self.alert {
            crate::records_view::alert(ctx, ctx.content_rect(), words, self.alerts.as_mut());
        }
        self.show_maps(ctx, shared.options.interface.phone_mode());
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
        for message in crate::loot_view::show(ctx, &mut self.loot, self.scene.now(), wearer.level) {
            self.conn.send(message);
        }
    }

    /// The menu a held frame opened, doing what's picked from it: asking the server of a player,
    /// or setting or letting go of your focus.
    fn show_unit_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.unit_menu.take() else {
            return;
        };
        // Players have ids above 0; mobs and pets below.
        let focused = self.scene.focus == menu.id;
        let entries = crate::unit_menu::entries(menu.id > 0, focused);
        let (picked, open) = menu.show(ctx, &entries);
        match picked {
            Some(crate::unit_menu::Pick::Ask(ask)) => {
                let now = self.scene.now();
                if let Some(message) = crate::log_view::line_ask(&mut self.log, ask, &menu.name, now) {
                    self.conn.send(message);
                }
            }
            Some(crate::unit_menu::Pick::Focus) => {
                self.scene.focus = if focused { 0 } else { menu.id };
            }
            Some(crate::unit_menu::Pick::Mark) => self.open_marker_menu(menu.id, menu.at),
            None => {}
        }
        if open {
            self.unit_menu = Some(menu);
        }
    }

    /// The marker menu, putting the mark picked over its target or clearing them.
    fn show_marker_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.marker_menu.take() else {
            return;
        };
        let now = self.scene.marks.get(&menu.target).map(String::as_str);
        let (picked, open) = menu.show(ctx, self.leads(), now);
        let ask = picked.map(|pick| match pick {
            crate::marker_menu::Pick::Set(mark) => (menu.target, mark),
            crate::marker_menu::Pick::Clear => (menu.target, String::new()),
            crate::marker_menu::Pick::ClearAll => (0, String::new()),
        });
        if let Some((target, mark)) = ask {
            self.conn
                .send(ClientMessage::Mark(MarkFromClient { target, mark }));
        }
        if open {
            self.marker_menu = Some(menu);
        }
    }

    /// Does what marking keys in `pressed` ask: opens the marker menu on your target, puts a
    /// mark over it or clears its mark, or clears every mark.
    pub(super) fn marking(&mut self, pressed: &[&str]) {
        use crate::target_marks::KeyAsk;
        let target = self.scene.you.as_ref().map_or(0, |you| you.target);
        for ask in pressed.iter().filter_map(|a| crate::target_marks::key_ask(a)) {
            if target == 0 && ask != KeyAsk::ClearAll {
                self.log.add("You have no target to mark.", "error", "");
                continue;
            }
            let (target, mark) = match ask {
                KeyAsk::Menu => {
                    // Under the target frame's mark button, or failing that near the top left.
                    let at = self
                        .party_frames
                        .mark_button
                        .map_or(egui::pos2(240.0, 80.0), |(button, _)| button.left_bottom());
                    self.open_marker_menu(target, at);
                    continue;
                }
                KeyAsk::Set(mark) => (target, mark.to_string()),
                KeyAsk::Clear => (target, String::new()),
                KeyAsk::ClearAll => (0, String::new()),
            };
            self.conn
                .send(ClientMessage::Mark(MarkFromClient { target, mark }));
        }
    }

    /// Opens the marker menu on `target` at `at`.
    pub(super) fn open_marker_menu(&mut self, target: i64, at: egui::Pos2) {
        self.marker_menu = Some(crate::marker_menu::MarkerMenu { target, at });
    }

    /// Whether you lead your party, or play alone, so the attack order's yours to give.
    pub(super) fn leads(&self) -> bool {
        let you = self.scene.you.as_ref().map_or(0, |y| y.id);
        self.scene.party.as_ref().is_none_or(|p| p.leader == you)
    }

    /// The map and minimap, once you're in the world, keeping the ground round you.
    /// On a `phone` there's no minimap, and the quest tracker shows in the middle only while the
    /// menu button's held.
    fn show_maps(&mut self, ctx: &egui::Context, phone: bool) {
        let Some(walking) = self.walking.as_ref() else {
            return;
        };
        self.maps.keep(
            ctx,
            &walking.land(),
            &walking.ground,
            [walking.walker.at[0], walking.walker.at[2]],
        );
        let marks = crate::map_view::Marks::of(
            &self.scene,
            &walking.land(),
            [walking.walker.at[0], walking.walker.at[2]],
            walking.walker.yaw,
            &self.quests,
            self.quest_windows.picked(),
            self.maps.your_zone(),
        )
        .with_body(walking.body(&self.scene).as_ref());
        let screen = ctx.content_rect();
        let corner = if phone {
            let half = crate::quest_view::TRACKER_PX / 2.0;
            self.menu
                .tracker
                .then(|| egui::pos2(screen.center().x + half, screen.top() + 48.0))
        } else {
            let minimap =
                self.maps
                    .minimap(ctx, screen, &marks, &self.crafts.nodes, &self.crafts.professions);
            // Under the minimap, beside any bars down the right.
            let bars = crate::hud::right_bars(screen, &self.slot_views);
            Some(egui::pos2(
                minimap.right().min(bars - 8.0),
                minimap.bottom() + 8.0,
            ))
        };
        if let Some(corner) = corner {
            let bottom = crate::hud::bottom_bars(screen, &self.slot_views).1;
            crate::quest_view::tracker(ctx, corner, bottom, &self.quests);
        }
        // A phone says objectives done in its lines of progress.
        if !phone {
            crate::quest_view::moments(ctx, screen, &mut self.quests, self.scene.now());
        }
        self.maps
            .show(ctx, &marks, &self.crafts.nodes, &self.crafts.professions, phone);
        self.maps.show_quick(ctx, &marks, &self.crafts.nodes);
        self.maps.banner(ctx, ctx.content_rect(), self.alerts.as_mut());
    }

    /// Opens or closes the windows whose keys were `pressed`, or that were picked from the menu.
    pub(super) fn toggle_windows(&mut self, pressed: &[&str]) {
        if pressed.contains(&"reportProblem") {
            self.reports.open = !self.reports.open;
        }
        if pressed.contains(&"options") {
            self.options_open = !self.options_open;
        }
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
        if pressed.contains(&"quickMap") {
            self.maps.quick = !self.maps.quick;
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
        if pressed.contains(&"talents") {
            self.talents_window.open = !self.talents_window.open;
        }
        if pressed.contains(&"dungeons")
            && let Some(message) = self.copies_window.toggle()
        {
            self.conn.send(message);
        }
    }

    /// Sounds a window opening or closing since last frame, and the server's errors, and takes
    /// Escape, which calls off logging off, closes the windows, lets go of your `target`, or opens
    /// the menu, unless a text field has the keys. Gives the target to pick, if it lets go.
    /// Play takes Escape, so it never goes back a screen as it does elsewhere.
    pub(super) fn escape(&mut self, ui: &mut egui::Ui, target: i64) -> Option<i64> {
        let windows = self.windows(false);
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
        let open = windows > 0 || self.picking_pet_spot || self.hireling_pick.is_some();
        // A phone's back puts its keyboard away first, so the next one is to close chat.
        let taken = ui.ctx().egui_wants_keyboard_input() && !self.chat_open;
        match crate::menu::escape(taken, self.menu.logging_off.is_some(), open, target != 0) {
            crate::menu::Escape::Nothing => {}
            crate::menu::Escape::Stay => self.conn.send(crate::menu::stay()),
            crate::menu::Escape::Close => {
                if self.chat_open {
                    // Typing is what pulls chat down.
                    self.log.typing = None;
                }
                self.windows(true);
                self.picking_pet_spot = false;
                self.hireling_pick = None;
            }
            crate::menu::Escape::Untarget => return Some(0),
            crate::menu::Escape::Menu => self.menu.open = true,
        }
        None
    }

    /// Closes the windows open, as a click outside them does, but for chat, which a click on
    /// the world leaves down. Gives whether there were any.
    pub(super) fn close_from_outside(&mut self) -> bool {
        if self.picking_pet_spot || self.hireling_pick.is_some() {
            return false;
        }
        let chat = self.chat_open;
        self.chat_open = false;
        let open = self.windows(false) > 0;
        if open {
            self.windows(true);
        }
        self.chat_open = chat;
        open
    }

    /// How many of the windows are open, closing them all if `close`. Closing a talk's window or
    /// the crafting window tells the server. Every window is here once, so it's counted and
    /// closed alike.
    fn windows(&mut self, close: bool) -> usize {
        // Each is taken, so none is left open by another's being so.
        let talks = [
            self.shop.open.shut(close),
            self.talking.shut(close),
            self.crafts.trainer.shut(close),
            self.objects.open.shut(close),
        ];
        if close && talks.contains(&true) {
            self.conn.send(crate::talk::leave());
        }
        let crafting = self.crafts.crafting.shut(close);
        if close && crafting {
            self.conn.send(ClientMessage::CraftOpen(
                wanderdelve_protocol::messages::CraftOpenFromClient {
                    profession: String::new(),
                },
            ));
        }
        let others = [
            self.loot.open.shut(close),
            self.quests.open.shut(close),
            self.objects.reading.shut(close),
            self.library.inspected.shut(close),
            self.menu.open.shut(close),
            self.quest_windows.log_open.shut(close),
            self.profession_windows.open.shut(close),
            self.maps.open.shut(close),
            self.maps.quick.shut(close),
            self.chat_open.shut(close),
            self.record_windows.achievements_open.shut(close),
            self.record_windows.reputation_open.shut(close),
            self.record_windows.secrets_open.shut(close),
            self.copies_window.open.shut(close),
            self.tavern_window.open.shut(close),
            self.talents_window.open.shut(close),
            self.library_windows.library_open.shut(close),
            self.items_windows.bags_open.shut(close),
            self.items_windows.character_open.shut(close),
            self.social_window.open.shut(close),
            self.mail.open.shut(close),
            self.travel.open.shut(close),
            self.spellbook.open.shut(close),
            self.spots_window.open.shut(close),
            self.keys.open.shut(close),
            self.reports.open.shut(close),
            self.options_open.shut(close),
        ];
        talks
            .into_iter()
            .chain([crafting])
            .chain(others)
            .filter(|open| *open)
            .count()
    }
}

/// Whether a window is open, as an `Option` holding something or a `bool` that's true.
trait Window {
    /// Whether it's open, closing it if `close`.
    fn shut(&mut self, close: bool) -> bool;
}

impl<T> Window for Option<T> {
    fn shut(&mut self, close: bool) -> bool {
        if close {
            self.take().is_some()
        } else {
            self.is_some()
        }
    }
}

impl Window for bool {
    fn shut(&mut self, close: bool) -> bool {
        if close { std::mem::take(self) } else { *self }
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
