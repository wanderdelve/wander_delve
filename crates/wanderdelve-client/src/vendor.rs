//! Vendors. Talking to one opens its shop (talk.rs). The Shop window lists what it sells, each bought with a click, so many at a time, and
//! sells your junk or repairs your gear when it repairs. A right-click in your bags, or a picked
//! item's Sell button, sells to it. Walking off, or closing the window, ends the talk.

use egui::RichText;
use wanderdelve_protocol::messages::{
    BuyFromClient, Character, ClientMessage, RepairFromClient, ServerMessage, TalkFromClient,
    VendorFromServer,
};

use crate::items::Inventory;
use crate::items_view::{SLOT, sell, slot_cell};
use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// The shop open, while one is, and how many to buy at a time.
#[derive(Debug)]
pub struct Shop {
    pub open: Option<VendorFromServer>,
    count: u32,
}

impl Default for Shop {
    fn default() -> Shop {
        Shop { open: None, count: 1 }
    }
}

impl Shop {
    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Vendor(m) => self.open = Some(m.clone()),
            ServerMessage::DialogueEnd(m) if self.open.as_ref().is_some_and(|o| o.npc == m.npc) => {
                self.open = None
            }
            ServerMessage::Welcome(_) => self.open = None,
            _ => {}
        }
    }

    /// The NPC whose shop is open.
    pub fn npc(&self) -> Option<i64> {
        self.open.as_ref().map(|o| o.npc)
    }

    /// Draws the Shop window while a shop's open, giving what to send. `target` names the shop
    /// when it's its vendor.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        inv: &Inventory,
        target: Option<&Character>,
        level: i64,
    ) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        let Some(open) = self.open.clone() else {
            return send;
        };
        let title = target
            .filter(|t| t.id == open.npc)
            .map_or("Shop".to_string(), |t| format!("{}'s shop", t.name));
        let phone = crate::phone_windows::on(ctx);
        let mut shown = true;
        egui::Window::new("Shop")
            .title_bar(true)
            .open(&mut shown)
            .resizable(false)
            .default_pos([40.0, 160.0])
            .on_phone(ctx, Side::Right)
            .show(ctx, |ui| {
                ui.label(RichText::new(title).strong());
                ui.horizontal(|ui| {
                    let label = ui.label(theme::muted("Buy at a time"));
                    ui.add(egui::DragValue::new(&mut self.count).range(1..=20))
                        .labelled_by(label.id);
                });
                egui::ScrollArea::vertical()
                    .id_salt("shop goods")
                    .max_height(if phone { f32::INFINITY } else { 360.0 })
                    .show(ui, |ui| {
                        for item in &open.items {
                            ui.horizontal(|ui| {
                                let bought = slot_cell(ui, &item.at, Some(item), false, level).clicked();
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&item.name)
                                            .color(crate::items::quality_color(&item.quality)),
                                    );
                                    ui.label(theme::muted(crate::mail::coin_words(item.price)));
                                });
                                let afford = item.price * i64::from(self.count) <= inv.gold;
                                // Its name's beside it already, and a phone's short of room.
                                let words = if phone {
                                    "Buy".to_string()
                                } else {
                                    format!("Buy {}", item.name)
                                };
                                let buy = ui.add_enabled(afford, egui::Button::new(words));
                                if bought || buy.clicked() {
                                    send.push(ClientMessage::Buy(BuyFromClient {
                                        id: open.npc,
                                        slot: item.at.clone(),
                                        count: i64::from(self.count),
                                        ..Default::default()
                                    }));
                                }
                            });
                            ui.add_space(2.0);
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    let junk = inv
                        .items
                        .iter()
                        .any(|(at, i)| at.starts_with("bag:") && i.quality == "poor" && i.sell_price > 0);
                    if ui.add_enabled(junk, egui::Button::new("Sell junk")).clicked() {
                        send.push(sell(open.npc, "junk"));
                    }
                    let cost = inv.repair_cost();
                    if open.repairs {
                        let words = format!("Repair all ({})", crate::mail::coin_words(cost));
                        if ui
                            .add_enabled(cost > 0 && cost <= inv.gold, egui::Button::new(words))
                            .clicked()
                        {
                            send.push(ClientMessage::Repair(RepairFromClient {
                                id: open.npc,
                                ..Default::default()
                            }));
                        }
                    }
                });
                ui.label(theme::muted(if phone {
                    "Tap something in your bags to sell it."
                } else {
                    "Right-click what you carry to sell it."
                }));
                ui.add_space(SLOT / 8.0);
            });
        if !shown {
            self.open = None;
            send.push(ClientMessage::Talk(TalkFromClient {
                id: 0,
                ..Default::default()
            }));
        }
        send
    }
}
