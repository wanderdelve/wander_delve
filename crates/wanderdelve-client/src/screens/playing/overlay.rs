//! What's drawn over the world view: the HUD, the tooltips, the pet bar, the log and the death
//! panel.

use egui::Vec2;
use wanderdelve_protocol::messages::{
    AbilityNumbersFromClient, AcceptResurrectFromClient, BarsFromClient, ClientMessage, ReleaseFromClient,
    ResurrectFromClient,
};

use crate::walking::Walking;
use crate::{Shared, death, hud};

use super::session::Session;

impl Session {
    /// The HUD over the view `rect`: what's over everyone's heads, the party frames, your bars,
    /// the cast and breath bars, what you carry, and what's under the pointer. Gives the slots
    /// as they show.
    pub(super) fn hud(
        &mut self,
        ui: &egui::Ui,
        shared: &Shared,
        rect: egui::Rect,
        response: &egui::Response,
        walking: &Walking,
    ) -> Vec<hud::SlotView> {
        let hud_painter = ui.painter().with_clip_rect(rect);
        // Tooltips show over everything, windows too.
        let tips_painter = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("tips")))
            .with_clip_rect(rect);
        let scene = &self.scene;
        if let Some(camera) = walking.last_camera() {
            hud::target_ring(&hud_painter, rect, scene, camera);
            hud::plates(&hud_painter, rect, scene, camera);
            crate::quest_view::marks(&hud_painter, rect, scene, &self.quests, camera);
            crate::bubbles::draw(&hud_painter, rect, scene, camera, &mut self.bubbles, scene.now());
            self.floats.age(scene.now());
            crate::combat_text::draw(&hud_painter, rect, scene, camera, &self.floats);
        }
        self.party_frames = hud::frames(
            &hud_painter,
            rect,
            scene,
            &self.book,
            &self.looks,
            &shared.options.interface,
        );
        let keys = self.keys.bindings(&shared.options.keys);
        let mut shown_slots = hud::slot_views(scene, &self.book, self.carry.is_some(), |b, s| {
            crate::keys::label_of(keys.key_of(&crate::keys::slot_action(b, s)))
        });
        hud::with_items(&mut shown_slots, &self.inventory);
        self.slots = hud::bars(&hud_painter, rect, &shown_slots);
        hud::cast_bar(&hud_painter, rect, scene, &self.book, &shown_slots);
        hud::breath_bars(&hud_painter, rect, scene);
        // What you carry follows the pointer, and goes where you let go of it.
        if let Some(c) = self.carry.as_ref() {
            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let Some(at) = pointer {
                let class = self.scene.you.as_ref().map_or("", |you| you.class.as_str());
                let name = match self.inventory.of_use(&c.id) {
                    Some((item, _)) => item.name.clone(),
                    None => self.book.ability(class, &c.id).0,
                };
                hud::carried(&tips_painter, at, &hud::initials(&name));
            }
            if ui.input(|i| i.pointer.any_released()) {
                let onto = pointer.and_then(|at| hud::slot_under(rect, &shown_slots, at));
                if let Some(bars) = crate::arrange::dropped(&hud::your_bars(&self.scene, &self.book), c, onto)
                {
                    self.scene.bars = Some(bars.clone());
                    self.conn
                        .send(ClientMessage::Bars(BarsFromClient { bars, phone: false }));
                }
                self.carry = None;
            }
        }
        self.slot_views = shown_slots.clone();
        self.tooltip(ui, rect, response, &tips_painter);
        shown_slots
    }

    /// What's under the pointer says what it is: something you can use, a status, or an ability or item on a slot or in
    /// the spellbook, whose numbers the server's asked for now and then while it shows.
    fn tooltip(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        painter: &egui::Painter,
    ) {
        let pointer = ui.ctx().pointer_hover_pos();
        let tip = pointer.filter(|_| self.carry.is_none()).and_then(|at| {
            if let Some(id) = self.spellbook.hovered.as_deref() {
                return Some(id.to_string());
            }
            if !response.hovered() {
                return None;
            }
            if let Some(s) = hud::status_under(&self.party_frames, at) {
                let description = self
                    .looks
                    .status(&s.class, &s.id)
                    .map_or("", |l| l.description.as_str());
                crate::tips::draw(painter, rect, at, &crate::tips::status_tip(s, description));
                return None;
            }
            let slot = self.slots.iter().find(|(r, _)| r.contains(at));
            if slot.is_none()
                && let Some(words) = &self.hovered_thing
            {
                let tip = crate::tips::Tip {
                    name: words.clone(),
                    ..Default::default()
                };
                crate::tips::draw(painter, rect, at, &tip);
            }
            slot.map(|(_, id)| id.clone())
        });
        // An item's slot says what the item is.
        let item = tip.as_deref().and_then(|id| self.inventory.of_use(id));
        if let (Some(at), Some((item, _))) = (pointer, item) {
            let level = self.scene.you.as_ref().map_or(1, |y| y.level);
            crate::tips::draw(painter, rect, at, &crate::tips::item_tip(item, level));
        } else if let (Some(at), Some(id)) = (pointer, tip)
            && let Some((tip, ask)) =
                crate::tips::your_ability_tip(&id, &self.scene, &self.book, &mut self.numbers)
        {
            if ask {
                self.conn
                    .send(ClientMessage::AbilityNumbers(AbilityNumbersFromClient {
                        ability: id,
                    }));
            }
            crate::tips::draw(painter, rect, at, &tip);
        }
    }

    /// The pet bar, over the cast bar at the bottom bars' left, `bars_left`.
    pub(super) fn pet_bar(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        bars_left: f32,
        shown_slots: &[hud::SlotView],
    ) {
        if self.scene.pets.is_empty() {
            return;
        }
        let (target, class) = self
            .scene
            .you
            .as_ref()
            .map_or((0, String::new()), |y| (y.target, y.class.clone()));
        egui::Area::new(egui::Id::unique("pet bar"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(bars_left, hud::pet_bar_bottom(rect, shown_slots)))
            .show(ctx, |ui| {
                for asked in crate::pets::bar(ui, &mut self.scene.pets, &self.book, &class, target) {
                    match asked {
                        crate::pets::Asked::Send(m) => self.conn.send(m),
                        crate::pets::Asked::PickSpot => {
                            self.picking_pet_spot = true;
                            self.log
                                .add("Click the ground for your pet to go to.", "status", "");
                        }
                    }
                }
            });
    }

    /// The log and the meter, at the view's bottom left beside the bars at `bars_left` and
    /// `bars_top`, keeping what you change of them in the options and what you type.
    pub(super) fn log_area(
        &mut self,
        ctx: &egui::Context,
        shared: &mut Shared,
        rect: egui::Rect,
        bars_left: f32,
        bars_top: f32,
    ) {
        let (left, bottom, width) = crate::log_view::place(rect, bars_left, bars_top);
        self.log.drop_quiet_whispers(self.scene.now());
        egui::Area::new(egui::Id::unique("log"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(left, bottom))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(110))
                    .corner_radius(4)
                    .inner_margin(4)
                    .show(ui, |ui| {
                        crate::meter::show(ui, &mut self.meter);
                        if self.meter.open != shared.options.interface.meter_open {
                            shared.options.interface.meter_open = self.meter.open;
                            self.interface_changed = true;
                        }
                        let before = shared.options.interface.log.clone();
                        let log = &mut self.log;
                        let typed = log.typed.latest().0;
                        let last_typed = log.typed.latest().1.map(str::to_owned);
                        if let Some(ask) = crate::log_view::show(
                            ui,
                            log,
                            &mut shared.options.interface.log,
                            width,
                            self.scene.now(),
                        ) {
                            self.conn.send(ask);
                        }
                        self.interface_changed |= shared.options.interface.log != before;
                        if let Some(on) = log.filter_set.take() {
                            shared.options.interface.chat_filter = on;
                            self.interface_changed = true;
                        }
                        if log.typed.latest() != (typed, last_typed.as_deref())
                            && let Err(e) = log.typed.save(&shared.folders.typed())
                        {
                            log.add(format!("Couldn't keep what you typed: {e}"), "error", "");
                        }
                    });
            });
    }
}

/// The death panel over the top of the view `view`, and what its buttons ask of the server.
pub(super) fn death_panel(ui: &mut egui::Ui, view: egui::Rect, panel: &death::Panel) -> Vec<ClientMessage> {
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
