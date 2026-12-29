//! The Character window (C), with what you wear, and the Bags window (B), with your bags and
//! gold: a row of bag slots over one grid of everything you carry, the backpack's slots first and
//! then each bag's. Drag an item onto another place to move it there. A right-click wears it or
//! takes it off, or sells it while a shop's open. Picking one with a click shows what you can do
//! with it at the Bags window's foot: wear or take it off, use it, split a stack, sell it, or
//! destroy it. On a phone those sit against the Bags window's side, where scrolling can't hide
//! them, and as a finger scrolls the bags in place of dragging, a picked item has a button to
//! move it to the next place you tap. The server checks every move and sends what's where after.

use egui::{Color32, RichText, Sense, Stroke, Vec2};
use wanderdelve_protocol::messages::{
    ClientMessage, DestroyItemFromClient, MoveItemFromClient, SellFromClient, ShownItem, SortBagsFromClient,
    UseItemFromClient,
};

use crate::items::{self, Inventory, Look};
use crate::phone_windows::{self, OnPhone, Side};
use crate::theme;

/// How wide a phone's panel of what you can do with the item picked is, beside the bags.
const ACTIONS_W: f32 = 140.0;

/// How big a slot is, in points.
pub const SLOT: f32 = 44.0;

/// How many carried slots a row of the Bags window holds.
const ROW: usize = 8;
/// The widest an item row is, a slot then its name.
const ROW_PX: f32 = 320.0;

/// Who's wearing it, for the Character window and what tooltips say you can't.
#[derive(Debug, Clone, Default)]
pub struct Wearer {
    pub name: String,
    pub level: i64,
    pub class: String,
}

/// The Character and Bags windows' state between frames.
#[derive(Debug, Default)]
pub struct ItemsWindows {
    pub bags_open: bool,
    pub character_open: bool,
    /// The place of the item picked, and whether you've asked to destroy it.
    picked: Option<String>,
    destroying: bool,
    /// Whether the next place you tap is where it goes, on a phone.
    moving: bool,
    /// Whether one was picked just now, so what you can do with it scrolls into view.
    just_picked: bool,
    /// A bag slot whose item you've asked to put on the letter you're writing.
    pub attach: Option<String>,
}

/// What's open that a bag's item can go to: a shop, by its NPC's id, or a letter you're writing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Open {
    pub shop: Option<i64>,
    pub mail: bool,
}

impl ItemsWindows {
    /// Draws the windows that are open, giving what to send the server.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        inv: &Inventory,
        wearer: &Wearer,
        target: i64,
        open: Open,
    ) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if self.picked.as_ref().is_some_and(|p| inv.at(p).is_none()) {
            self.picked = None;
            self.destroying = false;
            self.moving = false;
        }
        if self.character_open {
            let mut shown = true;
            egui::Window::new("Character")
                .open(&mut shown)
                .resizable(false)
                .on_phone(ctx, if self.bags_open { Side::Left } else { Side::Middle })
                .show(ctx, |ui| self.character(ui, inv, wearer, open, &mut send));
            self.character_open = shown;
        }
        if self.bags_open {
            let mut shown = true;
            let bags = egui::Window::new("Bags")
                .open(&mut shown)
                .resizable(false)
                .on_phone(ctx, Side::Right)
                .show(ctx, |ui| self.bags(ui, inv, wearer, target, open, &mut send));
            self.bags_open = shown;
            // On a phone what you can do with the item picked sits against the window's side,
            // where the bags scrolling can't take it out of view.
            if let Some(bags) = bags.filter(|_| shown && phone_windows::on(ctx))
                && let Some(place) = self.picked.clone()
                && let Some(item) = inv.at(&place)
            {
                egui::Window::new("Picked item")
                    .title_bar(false)
                    .resizable(false)
                    .order(egui::Order::Foreground)
                    .pivot(egui::Align2::RIGHT_TOP)
                    .fixed_pos(bags.response.rect.left_top() - egui::vec2(4.0, 0.0))
                    .show(ctx, |ui| {
                        ui.set_max_width(ACTIONS_W);
                        self.picked_actions(ui, inv, &place, item, target, open, &mut send);
                    });
                self.just_picked = false;
            }
        }
        send
    }

    fn character(
        &mut self,
        ui: &mut egui::Ui,
        inv: &Inventory,
        wearer: &Wearer,
        open: Open,
        send: &mut Vec<ClientMessage>,
    ) {
        let mut who = format!("Level {}", wearer.level);
        if !wearer.class.is_empty() {
            who += &format!(" {}", wearer.class);
        }
        ui.label(RichText::new(&wearer.name).strong());
        ui.label(theme::muted(who));
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                for slot in items::LEFT_SLOTS {
                    self.cell(ui, inv, slot, wearer.level, open, send);
                }
            });
            ui.add_space(SLOT * 2.0);
            ui.vertical(|ui| {
                for slot in items::RIGHT_SLOTS {
                    self.cell(ui, inv, slot, wearer.level, open, send);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(SLOT);
            for slot in items::HAND_SLOTS {
                self.cell(ui, inv, slot, wearer.level, open, send);
            }
        });
    }

    fn bags(
        &mut self,
        ui: &mut egui::Ui,
        inv: &Inventory,
        wearer: &Wearer,
        target: i64,
        open: Open,
        send: &mut Vec<ClientMessage>,
    ) {
        ui.horizontal(|ui| {
            for k in 0..items::BAG_SLOTS {
                self.cell(ui, inv, &format!("bags:{k}"), wearer.level, open, send);
            }
        });
        ui.add_space(4.0);
        let (_, slots) = inv.bags();
        let row = if phone_windows::on(ui.ctx()) {
            phone_row(phone_windows::part(ui.ctx(), Side::Left).width())
        } else {
            ROW
        };
        egui::Grid::new("carried").spacing([2.0, 2.0]).show(ui, |ui| {
            for i in 0..slots {
                self.cell(ui, inv, &format!("bag:{i}"), wearer.level, open, send);
                if i % row == row - 1 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(crate::mail::coin_words(inv.gold));
            if ui.button("Sort").clicked() {
                send.push(ClientMessage::SortBags(SortBagsFromClient {}));
            }
        });
        if let Some(place) = self.picked.clone()
            && let Some(item) = inv.at(&place)
            && !phone_windows::on(ui.ctx())
        {
            ui.separator();
            let shown = ui.scope(|ui| self.picked_actions(ui, inv, &place, item, target, open, send));
            if std::mem::take(&mut self.just_picked) {
                shown.response.scroll_to_me(None);
            }
        }
    }

    /// What you can do with the item picked.
    #[allow(clippy::too_many_arguments)]
    fn picked_actions(
        &mut self,
        ui: &mut egui::Ui,
        inv: &Inventory,
        place: &str,
        item: &ShownItem,
        target: i64,
        open: Open,
        send: &mut Vec<ClientMessage>,
    ) {
        ui.label(RichText::new(&item.name).color(items::quality_color(&item.quality)));
        if self.destroying {
            ui.label(format!("Destroy {}? It's gone for good.", item.name));
            ui.horizontal(|ui| {
                if ui.button("Destroy it").clicked() {
                    send.push(ClientMessage::DestroyItem(DestroyItemFromClient {
                        slot: place.into(),
                        ..Default::default()
                    }));
                    self.destroying = false;
                    self.picked = None;
                }
                if ui.button("Keep it").clicked() {
                    self.destroying = false;
                }
            });
            return;
        }
        if self.moving {
            ui.label("Tap where it goes.");
            if ui.button("Leave it there").clicked() {
                self.moving = false;
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if phone_windows::on(ui.ctx()) && ui.button("Move to…").clicked() {
                self.moving = true;
            }
            if let Some(to) = inv.quick_move(place) {
                let words = if items::is_equipment(place) {
                    "Take off"
                } else if items::is_equipment(&to) {
                    "Wear"
                } else {
                    "Move"
                };
                if !place.starts_with("bags:") && ui.button(words).clicked() {
                    send.push(move_item(place, &to, 0));
                }
            }
            let usable = !item.r#use.is_empty()
                || item.readable
                || item.starts_quest
                || item.makes
                || item.enchant.is_some();
            if place.starts_with("bag:") && usable && ui.button("Use").clicked() {
                send.push(ClientMessage::UseItem(UseItemFromClient {
                    slot: place.into(),
                    target,
                }));
            }
            if place.starts_with("bag:")
                && item.count > 1
                && let Some(to) = inv.empty_slot()
                && ui.button("Split").clicked()
            {
                send.push(move_item(place, &to, item.count / 2));
            }
            if let Some(npc) = open.shop
                && place.starts_with("bag:")
                && item.sell_price > 0
                && ui
                    .button(format!(
                        "Sell for {}",
                        crate::mail::coin_words(item.sell_price * item.count.max(1))
                    ))
                    .clicked()
            {
                send.push(sell(npc, place));
            }
            if open.mail && place.starts_with("bag:") && ui.button("Attach").clicked() {
                self.attach = Some(place.to_string());
            }
            if ui.button("Destroy").clicked() {
                self.destroying = true;
            }
        });
    }

    /// One place's slot: what's in it, a tooltip, picked by a click, moved by a drag, and quickly
    /// moved, or sold to an open shop, by a right-click.
    fn cell(
        &mut self,
        ui: &mut egui::Ui,
        inv: &Inventory,
        place: &str,
        level: i64,
        open: Open,
        send: &mut Vec<ClientMessage>,
    ) {
        let item = inv.at(place);
        let picked = self.picked.as_deref() == Some(place);
        let response = slot_cell(ui, place, item, picked, level);
        if item.is_some() {
            response.dnd_set_drag_payload(place.to_string());
        }
        if let Some(from) = response.dnd_release_payload::<String>()
            && *from != place
        {
            send.push(move_item(&from, place, 0));
        }
        if response.clicked() && self.moving {
            if let Some(from) = self.picked.take_if(|_| !picked) {
                send.push(move_item(&from, place, 0));
            }
            self.moving = false;
        } else if response.clicked() && item.is_some() {
            self.picked = (!picked).then(|| place.to_string());
            self.just_picked = !picked;
            self.destroying = false;
        }
        // A held finger counts as a right-click, but it only reads what's there.
        if response.secondary_clicked() && !phone_windows::on(ui.ctx()) && item.is_some() {
            match open.shop {
                Some(npc) if place.starts_with("bag:") => send.push(sell(npc, place)),
                _ => {
                    if let Some(to) = inv.quick_move(place) {
                        send.push(move_item(place, &to, 0));
                    }
                }
            }
        }
    }
}

/// A slot showing `item`, or the empty place: the item's icon, or its initials where it has none,
/// and how many, in a box edged in its quality's color, red when it's broken, its tooltip on hover, labelled with its name or the place's.
pub fn slot_cell(
    ui: &mut egui::Ui,
    place: &str,
    item: Option<&ShownItem>,
    picked: bool,
    level: i64,
) -> egui::Response {
    // On a phone a finger dragged across it scrolls what it's in.
    let sense = if phone_windows::on(ui.ctx()) {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    cell(ui, place, item, picked, level, sense)
}

/// A row for an item: its slot, then its name in its quality's colour, a click to pick if
/// `picks`, its tooltip on hover, as a quest's rewards list them.
pub fn item_row(
    ui: &mut egui::Ui,
    item: &ShownItem,
    picked: bool,
    picks: bool,
    level: i64,
) -> egui::Response {
    let sense = if picks { Sense::click() } else { Sense::hover() };
    let width = ui.available_width().clamp(SLOT, ROW_PX);
    let (row, response) = ui.allocate_exact_size(Vec2::new(width, SLOT), sense);
    let role = if picks {
        egui::Role::Button
    } else {
        egui::Role::Image
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, &item.name));
    let painter = ui.painter_at(row);
    if picked || response.hovered() && picks {
        painter.rect_filled(row, 4.0, theme::PANEL_HOVER);
    }
    let tile = egui::Rect::from_min_size(row.min, Vec2::splat(SLOT));
    paint_tile(&painter, tile, "", Some(item), picked, false);
    let at = egui::pos2(tile.right() + 8.0, row.center().y);
    let name = painter.layout(
        item.name.clone(),
        egui::FontId::proportional(14.0),
        items::quality_color(&item.quality),
        row.right() - at.x,
    );
    painter.galley(at - egui::vec2(0.0, name.size().y / 2.0), name, theme::TEXT);
    response.on_hover_ui(|ui| tooltip(ui, item, level))
}

fn cell(
    ui: &mut egui::Ui,
    place: &str,
    item: Option<&ShownItem>,
    picked: bool,
    level: i64,
    sense: Sense,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SLOT), sense);
    let label = match item {
        Some(item) => item.name.clone(),
        None => empty_label(place),
    };
    let role = if sense.senses_click() {
        egui::Role::Button
    } else {
        egui::Role::Image
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, &label));
    let painter = ui.painter_at(rect);
    let hovered = response.hovered() && sense.senses_click();
    paint_tile(&painter, rect, place, item, picked, hovered);
    match item {
        Some(item) => response.on_hover_ui(|ui| tooltip(ui, item, level)),
        None => response,
    }
}

/// A slot's box with `item` in it, or the empty place: the item's icon, or its initials where it
/// has none, and how many, edged in its quality's colour, red when it's broken.
fn paint_tile(
    painter: &egui::Painter,
    rect: egui::Rect,
    place: &str,
    item: Option<&ShownItem>,
    picked: bool,
    hovered: bool,
) {
    let fill = if hovered { theme::PANEL_HOVER } else { theme::PANEL };
    painter.rect_filled(rect, 4.0, fill);
    let edge = match item {
        Some(_) if picked => Stroke::new(2.0, theme::ACCENT),
        Some(item) => Stroke::new(1.5, items::quality_color(&item.quality)),
        None => Stroke::new(1.0, theme::BORDER),
    };
    painter.rect_stroke(rect, 4.0, edge, egui::StrokeKind::Inside);
    let font = egui::FontId::proportional(12.0);
    match item {
        Some(item) => {
            let broken = items::wear_of(item) == "broken";
            let color = match broken {
                true => items::BROKEN,
                false => items::quality_color(&item.quality),
            };
            let tint = items::icon_tint(item);
            let letters = initials(&item.name);
            crate::icons::paint_or_letters(painter, rect, &item.icon, tint, &letters, font.clone(), color);
            if item.count > 1 {
                painter.text(
                    rect.right_bottom() + egui::vec2(-3.0, -2.0),
                    egui::Align2::RIGHT_BOTTOM,
                    item.count.to_string(),
                    egui::FontId::proportional(11.0),
                    theme::TEXT,
                );
            }
        }
        None if items::is_equipment(place) => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                initials(items::slot_name(place)),
                font,
                theme::DISABLED,
            );
        }
        None => {}
    }
}

/// How many slots fit across a phone's Bags window, `width` wide with its edges.
fn phone_row(width: f32) -> usize {
    (((width - 40.0) / (SLOT + 2.0)) as usize).clamp(4, ROW)
}

/// What an empty place is called.
fn empty_label(place: &str) -> String {
    if place.starts_with("bags:") {
        "Empty bag slot".into()
    } else if place.starts_with("bag:") {
        "Empty slot".into()
    } else {
        items::slot_name(place).to_string()
    }
}

/// An item's tooltip: its name in its quality's color, then its lines.
/// The colour of an item tooltip's line, by how it looks.
pub fn look_color(look: Look) -> Color32 {
    match look {
        Look::Plain => theme::TEXT,
        Look::Bad => Color32::from_rgb(0xe0, 0x50, 0x40),
        Look::Rating | Look::Use => Color32::from_rgb(0x40, 0xd0, 0x40),
        Look::Flavor => theme::ACCENT,
        Look::Money => theme::MUTED,
    }
}

pub fn tooltip(ui: &mut egui::Ui, item: &ShownItem, level: i64) {
    ui.set_max_width(280.0);
    ui.label(
        RichText::new(&item.name)
            .strong()
            .color(items::quality_color(&item.quality)),
    );
    for line in items::item_lines(item, level) {
        let color = look_color(line.look);
        if !line.aside.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(line.left).color(color));
                ui.label(RichText::new(line.aside).color(theme::MUTED));
            });
        } else if line.right.is_empty() {
            ui.label(RichText::new(line.left).color(color));
        } else {
            ui.horizontal(|ui| {
                ui.label(RichText::new(line.left).color(color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(line.right).color(color));
                });
            });
        }
    }
}

/// A name's initials, up to three: `Minor Healing Potion` is `MHP`.
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .filter(|c| c.is_alphanumeric())
        .take(3)
        .collect::<String>()
        .to_uppercase()
}

pub fn move_item(from: &str, to: &str, count: i64) -> ClientMessage {
    ClientMessage::MoveItem(MoveItemFromClient {
        from: from.into(),
        to: to.into(),
        count,
        ..Default::default()
    })
}

pub fn sell(npc: i64, place: &str) -> ClientMessage {
    ClientMessage::Sell(SellFromClient {
        id: npc,
        slot: place.into(),
        ..Default::default()
    })
}
