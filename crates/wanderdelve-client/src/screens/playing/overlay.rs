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
            crate::portals::names(&hud_painter, rect, &walking.portals, walking.walker.at, camera);
            let eye = [
                f64::from(camera.at.x),
                f64::from(camera.at.y),
                f64::from(camera.at.z),
            ];
            self.plate_sight.look(&walking.ground, scene, eye, scene.now());
            hud::plates(&hud_painter, rect, scene, camera, self.plate_sight.hidden());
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
        // On a phone the registers fire the bars, so the bars never show, and the cooldowns run
        // along the bottom. With chat hidden, what's said shows near the top, refusals under
        // it, and quest progress lower down.
        let now = scene.now();
        let fresh = self.log.take_fresh();
        if shared.options.interface.phone_mode() {
            shown_slots.clear();
            crate::phone_hud::cooldowns(&hud_painter, rect, scene, &self.book);
            crate::phone_hud::gcd(&hud_painter, rect, scene);
            for line in &fresh {
                if line.kind == "error" {
                    self.notice.show(line.text.clone(), now);
                } else {
                    self.announce.hear(line, now);
                }
            }
            if !self.chat_open {
                self.announce.draw(&hud_painter, rect, now);
            }
            let pet_top = self.pet_bar_top.filter(|_| !self.scene.pets.is_empty());
            let cast = crate::phone_hud::cast_bar_at(rect, pet_top);
            hud::cast_bar_over(&hud_painter, cast, scene, &self.book);
            crate::phone_hud::progress(&hud_painter, rect, cast, self.quests.progress_at(now));
            if let Some(column) = self.alerts.as_mut() {
                self.notice.draw(&tips_painter, rect, now, column);
            }
        }
        let xp = if shared.options.interface.phone_mode() {
            crate::phone_hud::xp_rect(rect)
        } else {
            hud::xp_rect(rect)
        };
        hud::xp_bar(&hud_painter, xp, scene);
        hud::with_items(&mut shown_slots, &self.inventory);
        self.slots = hud::bars(&hud_painter, rect, &shown_slots);
        if !shared.options.interface.phone_mode() {
            hud::cast_bar(&hud_painter, rect, scene, &self.book, &shown_slots);
        }
        hud::breath_bars(&hud_painter, rect, scene, self.alerts.as_mut());
        // What you carry follows the pointer, and goes where you let go of it.
        if let Some(c) = self.carry.as_ref() {
            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let Some(at) = pointer {
                let class = self.scene.you.as_ref().map_or("", |you| you.class.as_str());
                let (name, icon, tint) = match self.inventory.of_use(&c.id) {
                    Some((item, _)) => (
                        item.name.clone(),
                        item.icon.clone(),
                        crate::items::icon_tint(item),
                    ),
                    None => {
                        let (icon, tint) = self.book.icon(class, &c.id);
                        (self.book.ability(class, &c.id).0, icon, tint)
                    }
                };
                hud::carried(&tips_painter, at, &icon, tint, &hud::initials(&name));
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
        // On a phone a held finger asks, and a tap only uses.
        let asks = !crate::phone_windows::on(ui.ctx()) || crate::phone_windows::held(ui.ctx());
        let pointer = ui.ctx().pointer_hover_pos().filter(|_| asks);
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

    /// The pet bar, over the cast bar at the bottom bars' left, `bars_left`, or on a `phone`
    /// centred over the bottom, under the cast bar, wrapping where it's too wide.
    pub(super) fn pet_bar(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        bars_left: f32,
        shown_slots: &[hud::SlotView],
        phone: bool,
    ) {
        if self.scene.pets.is_empty() {
            self.pet_bar_top = None;
            return;
        }
        let (pivot, at) = if phone {
            (egui::Align2::CENTER_BOTTOM, crate::phone_hud::pet_bar_at(rect))
        } else {
            let bottom = hud::pet_bar_bottom(rect, shown_slots);
            (egui::Align2::LEFT_BOTTOM, egui::pos2(bars_left, bottom))
        };
        let (target, class) = self
            .scene
            .you
            .as_ref()
            .map_or((0, String::new()), |y| (y.target, y.class.clone()));
        let shown = egui::Area::new(egui::Id::unique("pet bar"))
            .pivot(pivot)
            .fixed_pos(at)
            .show(ctx, |ui| {
                if phone {
                    crate::phone_hud::compact(ui);
                }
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
        self.pet_bar_top = Some(shown.response.rect.top());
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
        self.log.drop_quiet_whispers(self.scene.now());
        let phone = shared.options.interface.phone_mode();
        // Starting to type pulls it down, and on a phone, pulled down it's to type in; put away,
        // the keyboard goes too.
        self.chat_open |= phone && self.log.typing.is_some();
        if std::mem::take(&mut self.log.put_away) {
            self.chat_open = false;
        }
        if phone && !self.chat_button(ctx, rect) {
            self.log.typing = None;
            self.chat_typed = false;
            return;
        }
        if phone && !self.chat_typed {
            self.log.typing.get_or_insert_with(String::new);
            self.log.focus_box = true;
            self.chat_typed = true;
        }
        let (left, bottom, width) = crate::log_view::place(rect, bars_left, bars_top);
        // On a phone, it's pulled down over the top of the view, as wide as it but for what's the
        // phone's own at its sides, with the size you've set it to on a desktop left as it is.
        let tall = rect.height() * PULLED_DOWN;
        let across = crate::cutouts::across(ctx, rect, rect.top(), rect.top() + tall);
        let pulled = crate::options::LogLook {
            size: Some([across.span() - 8.0, tall]),
            ..shared.options.interface.log.clone()
        };
        let (pivot, at, width) = if phone {
            (
                egui::Align2::LEFT_TOP,
                egui::pos2(across.min, rect.top() + 8.0),
                across.span() - 8.0,
            )
        } else {
            (egui::Align2::LEFT_BOTTOM, egui::pos2(left, bottom), width)
        };
        let shown = egui::Area::new(egui::Id::unique("log"))
            .pivot(pivot)
            .fixed_pos(at)
            .order(if phone {
                egui::Order::Foreground
            } else {
                egui::Order::Middle
            })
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
                        let mut phone_look = pulled.clone();
                        let look = if phone {
                            &mut phone_look
                        } else {
                            &mut shared.options.interface.log
                        };
                        let now = self.scene.now();
                        if let Some(ask) = crate::log_view::show_on(ui, log, look, width, now, phone) {
                            self.conn.send(ask);
                        }
                        if phone {
                            // Only its text's size is kept from a phone.
                            shared.options.interface.log.text_px = phone_look.text_px;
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
        if phone {
            self.swipe_chat_shut(ctx, shown.response.rect);
        }
    }

    /// In phone mode, the button that pulls chat down, or puts it away, by the minimap. Gives
    /// whether chat's down.
    fn chat_button(&mut self, ctx: &egui::Context, rect: egui::Rect) -> bool {
        let layout = crate::touch::Layout::in_window(ctx);
        let at = egui::pos2(layout.top_right(), rect.top() + 8.0);
        egui::Area::new(egui::Id::unique("chat button"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(at)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let unread = self.log.tabs.iter().any(|tab| tab.unread);
                let label = if unread { "chat •" } else { "chat" };
                if ui.selectable_label(self.chat_open, label).clicked() {
                    self.chat_open = !self.chat_open;
                }
            });
        self.chat_open
    }

    /// A finger swiped up on chat, pulled down over `rect`, puts it away, and one swiped across
    /// steps round its tabs.
    fn swipe_chat_shut(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let (down, origin, at) = ctx.input(|i| {
            (
                i.pointer.any_down(),
                i.pointer.press_origin(),
                i.pointer.latest_pos(),
            )
        });
        if down {
            if let (Some(origin), Some(at)) = (origin, at)
                && rect.contains(origin)
            {
                self.chat_swipe = Some((origin, at));
            }
        } else if let Some((from, to)) = self.chat_swipe.take() {
            if crate::touch::swiped_up(from, to) {
                self.chat_open = false;
            } else if let Some(by) = crate::touch::swiped_across(from, to) {
                self.log.step(by);
            }
        }
    }
}

/// How much of the view's height chat takes, pulled down on a phone.
const PULLED_DOWN: f32 = 0.45;

/// The death panel over the top of the view `view`, or on a phone next down its `column` of
/// alerts, and what its buttons ask of the server.
pub(super) fn death_panel(
    ui: &mut egui::Ui,
    view: egui::Rect,
    panel: &death::Panel,
    column: Option<&f32>,
) -> Vec<ClientMessage> {
    let mut asks = Vec::new();
    let area = egui::Area::new(egui::Id::unique("death")).interactable(!panel.quiet());
    crate::phone_hud::placed(area, view, column, |a| {
        a.fixed_pos(view.center_top() + Vec2::new(-170.0, 90.0))
    })
    .show(ui.ctx(), |ui| {
        // With nothing to do, it's only its line, small and plain, over the world.
        let frame = if panel.quiet() {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(120))
                .corner_radius(4.0)
                .inner_margin(4.0)
        } else {
            egui::Frame::popup(ui.style())
        };
        frame.show(ui, |ui| {
            ui.set_width(340.0);
            ui.vertical_centered(|ui| {
                if panel.quiet() {
                    ui.label(egui::RichText::new(&panel.line).small());
                    return;
                }
                ui.label(&panel.line);
                if panel.release && ui.button("Release spirit").clicked() {
                    asks.push(ClientMessage::Release(ReleaseFromClient {}));
                }
                if panel.can_resurrect && ui.button("Resurrect").clicked() {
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
