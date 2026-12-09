//! Vendors. With a vendor targeted within reach, a Browse goods button talks to it and opens its
//! shop. The Shop window lists what it sells, each bought with a click, so many at a time, and
//! sells your junk or repairs your gear when it repairs. A right-click in your bags, or a picked
//! item's Sell button, sells to it. Walking off, or closing the window, ends the talk.

use egui::RichText;
use wanderdelve_protocol::messages::{
    BuyFromClient, Character, ClientMessage, RepairFromClient, ServerMessage, TalkDoFromClient,
    TalkFromClient, VendorFromServer,
};

use crate::items::Inventory;
use crate::items_view::{SLOT, sell, slot_cell};
use crate::theme;

/// How near an NPC you have to be to talk to it, in feet.
pub const TALK_REACH_FT: f64 = 20.0;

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

    /// Draws the Shop window while a shop's open, and otherwise a Browse goods button while
    /// `target` is a living vendor within reach of `at`, giving what to send.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        inv: &Inventory,
        target: Option<&Character>,
        at: Option<[f64; 3]>,
        level: i64,
    ) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        let Some(open) = self.open.clone() else {
            if let (Some(t), Some(at)) = (target, at)
                && t.vendor
                && !t.dead
                && (t.at[0] - at[0]).hypot(t.at[2] - at[2]) <= TALK_REACH_FT
            {
                egui::Area::new(egui::Id::unique("browse goods"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 250.0])
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            if ui.button(format!("Browse {}'s goods", t.name)).clicked() {
                                send.push(ClientMessage::Talk(TalkFromClient {
                                    id: t.id,
                                    ..Default::default()
                                }));
                                send.push(ClientMessage::TalkDo(TalkDoFromClient {
                                    id: t.id,
                                    r#do: "vendor".into(),
                                    ..Default::default()
                                }));
                            }
                        });
                    });
            }
            return send;
        };
        let title = target
            .filter(|t| t.id == open.npc)
            .map_or("Shop".to_string(), |t| format!("{}'s shop", t.name));
        let mut shown = true;
        egui::Window::new("Shop")
            .title_bar(true)
            .open(&mut shown)
            .resizable(false)
            .default_pos([40.0, 160.0])
            .show(ctx, |ui| {
                ui.label(RichText::new(title).strong());
                ui.horizontal(|ui| {
                    let label = ui.label(theme::muted("Buy at a time"));
                    ui.add(egui::DragValue::new(&mut self.count).range(1..=20))
                        .labelled_by(label.id);
                });
                egui::ScrollArea::vertical()
                    .id_salt("shop goods")
                    .max_height(360.0)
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
                                let buy =
                                    ui.add_enabled(afford, egui::Button::new(format!("Buy {}", item.name)));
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
                ui.label(theme::muted("Right-click what you carry to sell it."));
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
