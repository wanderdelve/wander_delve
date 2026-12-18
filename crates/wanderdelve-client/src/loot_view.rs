//! The Loot window, open on what you've looted while it holds something for you: its items and
//! gold to take one at a time or all at once. Group loot rolls ask Need, Greed or Pass, counting
//! down. A body or a lootable placed object opens with a right-click on it.

use egui::RichText;
use wanderdelve_protocol::messages::{ClientMessage, LootRollFromClient};

use crate::items_view::{SLOT, slot_cell};
use crate::loot::Loot;
use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// Draws the Loot window while something's open, and the rolls waiting,
/// giving what to send. `now` is the scene's time in seconds, and
/// `level` yours, for tooltips.
pub fn show(ctx: &egui::Context, loot: &mut Loot, now: f64, level: i64) -> Vec<ClientMessage> {
    let mut send: Vec<ClientMessage> = loot.auto_step(now).into_iter().collect();
    if loot.emptying() {
        ctx.request_repaint();
    }
    if let Some(open) = loot.shown() {
        let leaving = loot.leaving(now).map(|(slot, out)| (slot.to_owned(), out));
        // A row auto-loot is taking slides right and fades as it goes.
        let row = |ui: &mut egui::Ui, slot: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                if let Some((_, out)) = leaving.as_ref().filter(|(s, _)| s == slot) {
                    ui.multiply_opacity(1.0 - out);
                    ui.add_space(60.0 * out);
                }
                add(ui);
            });
        };
        let mut taken = None;
        let mut shown = true;
        egui::Window::new("Loot")
            .open(&mut shown)
            .resizable(false)
            .default_pos([360.0, 200.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                if open.gold > 0 {
                    row(ui, "gold", &mut |ui| {
                        if ui
                            .button(format!("Take {}", crate::mail::coin_words(open.gold)))
                            .clicked()
                        {
                            taken = Some("gold".to_owned());
                        }
                    });
                }
                for item in &open.items {
                    row(ui, &item.at, &mut |ui| {
                        if slot_cell(ui, &item.at, Some(item), false, level).clicked() {
                            taken = Some(item.at.clone());
                        }
                        let mut name =
                            RichText::new(&item.name).color(crate::items::quality_color(&item.quality));
                        if item.count > 1 {
                            name = RichText::new(format!("{} ×{}", item.name, item.count))
                                .color(crate::items::quality_color(&item.quality));
                        }
                        ui.add_sized([180.0, SLOT], egui::Label::new(name));
                    });
                }
                if ui.button("Take all").clicked() {
                    taken = Some("all".to_owned());
                }
            });
        if !shown {
            loot.close();
        } else if let Some(slot) = taken {
            send.extend(loot.take(&slot));
        }
    }
    let level_now = level;
    // In from the bottom right corner, or on a phone, left of the registers.
    let rolls_at = if crate::phone_windows::on(ctx) {
        let right = crate::touch::Layout::in_window(ctx).registers_left() - 12.0;
        egui::vec2(right - ctx.content_rect().right(), -110.0)
    } else {
        egui::vec2(-20.0, -200.0)
    };
    let rolls: Vec<_> = loot.rolls_at(now).to_vec();
    for (k, roll) in rolls.iter().enumerate() {
        let mut answer = None;
        egui::Area::new(egui::Id::unique(("loot roll", roll.roll.roll)))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                rolls_at + egui::vec2(0.0, -70.0 * k as f32),
            )
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        slot_cell(ui, "roll", Some(&roll.roll.item), false, level_now);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&roll.roll.item.name)
                                    .color(crate::items::quality_color(&roll.roll.item.quality)),
                            );
                            ui.label(theme::muted(format!("{} s", (roll.until - now).max(0.0).ceil())));
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(roll.roll.need, egui::Button::new("Need"))
                                    .clicked()
                                {
                                    answer = Some("need");
                                }
                                if ui.button("Greed").clicked() {
                                    answer = Some("greed");
                                }
                                if ui.button("Pass").clicked() {
                                    answer = Some("pass");
                                }
                            });
                        });
                    });
                });
            });
        if let Some(want) = answer {
            send.push(ClientMessage::LootRoll(LootRollFromClient {
                roll: roll.roll.roll,
                want: want.into(),
            }));
            loot.rolls.retain(|r| r.roll.roll != roll.roll.roll);
        }
    }
    if !rolls.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
    send
}
