//! What shows of professions: the Professions window (N), each with your skill, Craft and
//! Unlearn; the Craft window, the recipes you know and the one picked to make; the Trainer window
//! a trainer's talk opens; Gather, Skin and Reel in buttons by what's in reach, since objects
//! aren't drawn yet; and a bar while you gather or make something.

use egui::{Color32, RichText};
use wanderdelve_protocol::messages::{
    Character, ClientMessage, CraftFromClient, CraftOpenFromClient, CraftRecipe, ReelFromClient,
    TrainFromClient, TrainerFromServer, UnlearnFromClient, UseObjectFromClient,
};

use crate::mail::coin_words;
use crate::professions::{self, Crafts, SKIN_PREFIX, SKIN_REACH_FT};
use crate::theme;

const SHORT: Color32 = Color32::from_rgb(0xe0, 0x50, 0x50);

/// The windows' state between frames.
#[derive(Debug, Default)]
pub struct ProfessionWindows {
    pub open: bool,
    /// The profession you've asked to unlearn, waiting on Unlearn or Keep it.
    unlearning: Option<String>,
    /// The recipe picked in the Craft window, and how many to make.
    picked: Option<String>,
    count: i64,
    /// Whether the Trainer window lists what you can't learn yet.
    unlearnable: bool,
}

impl ProfessionWindows {
    /// Draws the Professions, Craft and Trainer windows, giving what to send.
    pub fn show(&mut self, ctx: &egui::Context, crafts: &mut Crafts) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if self.open {
            let mut open = true;
            egui::Window::new("Professions")
                .open(&mut open)
                .resizable(false)
                .default_width(320.0)
                .show(ctx, |ui| self.professions(ui, crafts, &mut send));
            self.open = open;
        }
        if let Some(c) = crafts.crafting.clone() {
            let mut open = true;
            egui::Window::new(&c.name)
                .id(egui::Id::unique("craft window"))
                .open(&mut open)
                .default_size([520.0, 420.0])
                .show(ctx, |ui| self.craft(ui, &c, &mut send));
            if !open {
                crafts.crafting = None;
                send.push(craft_open(""));
            }
        }
        if let Some(t) = crafts.trainer.clone() {
            let mut open = true;
            egui::Window::new("Trainer")
                .open(&mut open)
                .resizable(false)
                .default_width(420.0)
                .show(ctx, |ui| self.trainer(ui, &t, &mut send));
            if !open {
                crafts.trainer = None;
                send.push(crate::talk::leave());
            }
        }
        send
    }

    fn professions(&mut self, ui: &mut egui::Ui, crafts: &Crafts, send: &mut Vec<ClientMessage>) {
        if crafts.professions.is_empty() {
            ui.label(theme::muted(
                "You haven't learned a profession. Trainers teach them.",
            ));
            return;
        }
        for p in &crafts.professions {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&p.name).strong());
                ui.label(theme::muted(format!("{}, {} / {}", p.rank, p.skill, p.max)));
            });
            ui.add(
                egui::ProgressBar::new(p.skill as f32 / p.max.max(1) as f32)
                    .desired_height(6.0)
                    .desired_width(300.0),
            );
            ui.horizontal(|ui| {
                if self.unlearning.as_ref() == Some(&p.id) {
                    ui.label(format!("Unlearn {}, losing its skill and recipes?", p.name));
                    if ui.button("Unlearn").clicked() {
                        send.push(ClientMessage::Unlearn(UnlearnFromClient {
                            profession: p.id.clone(),
                        }));
                        self.unlearning = None;
                    }
                    if ui.button("Keep it").clicked() {
                        self.unlearning = None;
                    }
                    return;
                }
                if !p.recipes.is_empty() && ui.button(format!("Craft {}", p.name)).clicked() {
                    send.push(craft_open(&p.id));
                }
                if ui.button(format!("Unlearn {}", p.name)).clicked() {
                    self.unlearning = Some(p.id.clone());
                }
            });
            ui.add_space(6.0);
        }
    }

    fn craft(
        &mut self,
        ui: &mut egui::Ui,
        c: &wanderdelve_protocol::messages::CraftingFromServer,
        send: &mut Vec<ClientMessage>,
    ) {
        ui.label(format!("Skill {} / {}", c.skill, c.max));
        if c.recipes.iter().any(|r| r.inspiration) {
            ui.label(theme::muted(professions::inspiration_words(c)));
        }
        if c.recipes.is_empty() {
            ui.label(theme::muted("You don't know any recipes you can make yet."));
            return;
        }
        if !c.recipes.iter().any(|r| Some(&r.id) == self.picked.as_ref()) {
            self.picked = c
                .recipes
                .iter()
                .find(|r| professions::can_create(r))
                .or(c.recipes.first())
                .map(|r| r.id.clone());
            self.count = 1;
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    for r in &c.recipes {
                        let mut words = r.name.clone();
                        if r.can > 0 {
                            words += &format!(" [{}]", r.can);
                        }
                        let text = RichText::new(words).color(professions::recipe_color(&r.color));
                        if ui
                            .selectable_label(self.picked.as_ref() == Some(&r.id), text)
                            .clicked()
                        {
                            self.picked = Some(r.id.clone());
                            self.count = 1;
                        }
                    }
                });
            });
            ui.separator();
            let Some(r) = c.recipes.iter().find(|r| Some(&r.id) == self.picked.as_ref()) else {
                return;
            };
            ui.vertical(|ui| {
                ui.set_width(280.0);
                if r.breaks_down {
                    breakdown(ui, &c.profession, r, send);
                } else {
                    self.recipe(ui, &c.profession, r, c.inspiration, send);
                }
            });
        });
    }

    fn recipe(
        &mut self,
        ui: &mut egui::Ui,
        profession: &str,
        r: &CraftRecipe,
        inspiration: i64,
        send: &mut Vec<ClientMessage>,
    ) {
        let name = if r.makes > 1 {
            format!("{} ×{}", r.name, r.makes)
        } else {
            r.name.clone()
        };
        ui.label(
            RichText::new(name)
                .strong()
                .color(crate::items::quality_color(&r.quality)),
        );
        if !r.description.is_empty() {
            ui.label(&r.description);
        }
        requires(ui, r, inspiration);
        ui.label(theme::section("Reagents"));
        for g in &r.reagents {
            let color = if g.have < g.count { SHORT } else { theme::TEXT };
            ui.label(RichText::new(format!("{}  {}/{}", g.name, g.have, g.count)).color(color));
        }
        ui.add_space(6.0);
        let ready = professions::can_create(r);
        ui.horizontal(|ui| {
            if ui.button("−").clicked() {
                self.count = (self.count - 1).max(1);
            }
            ui.label(self.count.to_string());
            if ui.button("+").clicked() {
                self.count += 1;
            }
            if ui.add_enabled(ready, egui::Button::new("Create")).clicked() {
                send.push(craft(profession, &r.id, self.count, ""));
            }
            if ui.add_enabled(ready, egui::Button::new("Create All")).clicked() {
                send.push(craft(profession, &r.id, r.can, ""));
            }
        });
    }

    fn trainer(&mut self, ui: &mut egui::Ui, t: &TrainerFromServer, send: &mut Vec<ClientMessage>) {
        if t.skill > 0 {
            ui.label(format!("Your {} skill: {}", t.name, t.skill));
        } else {
            ui.label(format!("You don't know {} yet.", t.name));
        }
        ui.checkbox(&mut self.unlearnable, "Show unlearnable");
        let ranks: Vec<_> = t
            .ranks
            .iter()
            .filter(|r| professions::trainer_shows(r.known, &r.blocked_by, self.unlearnable))
            .collect();
        let recipes: Vec<_> = t
            .recipes
            .iter()
            .filter(|r| professions::trainer_shows(r.known, &r.blocked_by, self.unlearnable))
            .collect();
        if ranks.is_empty() && recipes.is_empty() {
            ui.label(theme::muted("Nothing to learn here now."));
            return;
        }
        let row = |ui: &mut egui::Ui, title: &str, detail: String, cost: i64, why: &str, blocked_by: &str| {
            let mut learn = false;
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(220.0);
                    ui.label(RichText::new(title).strong());
                    ui.label(theme::muted(detail));
                });
                let cost_words = if cost > 0 { coin_words(cost) } else { "free".into() };
                let color = if blocked_by == "cost" { SHORT } else { theme::TEXT };
                ui.label(RichText::new(cost_words).color(color));
                if why.is_empty() {
                    learn = ui.button(format!("Learn {title}")).clicked();
                } else {
                    ui.label(RichText::new(why).color(SHORT));
                }
            });
            learn
        };
        for r in ranks {
            let title = format!("{} {}", r.name, t.name);
            let detail = format!("Skill up to {}, from level {}", r.max, r.level);
            if row(ui, &title, detail, r.cost, &r.why, &r.blocked_by) {
                send.push(ClientMessage::Train(TrainFromClient {
                    id: t.npc,
                    rank: r.name.clone(),
                    ..Default::default()
                }));
            }
        }
        if !recipes.is_empty() {
            ui.add_space(4.0);
            ui.label(theme::section("Recipes"));
        }
        for r in recipes {
            let detail = format!("Needs {} skill", r.learn);
            if row(ui, &r.name, detail, r.cost, &r.why, &r.blocked_by) {
                send.push(ClientMessage::Train(TrainFromClient {
                    id: t.npc,
                    recipe: r.id.clone(),
                    ..Default::default()
                }));
            }
        }
    }
}

/// What a recipe needs besides reagents: a moment of inspiration, its station and its tool, red
/// when you lack them.
fn requires(ui: &mut egui::Ui, r: &CraftRecipe, inspiration: i64) {
    let mut needs = Vec::new();
    if r.inspiration {
        needs.push(("a moment of inspiration".to_string(), inspiration > 0));
    }
    if !r.station.is_empty() {
        needs.push((professions::station_words(&r.station), r.station_near));
    }
    if !r.tool.is_empty() {
        needs.push((r.tool.clone(), r.tool_have));
    }
    if needs.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label("Requires: ");
        for (k, (need, have)) in needs.iter().enumerate() {
            if k > 0 {
                ui.label(", ");
            }
            ui.label(RichText::new(need).color(if *have { theme::TEXT } else { SHORT }));
        }
    });
}

/// A recipe that breaks gear down: the gear you carry it can, each with Break down, or the skill
/// it needs.
fn breakdown(ui: &mut egui::Ui, profession: &str, r: &CraftRecipe, send: &mut Vec<ClientMessage>) {
    if !r.description.is_empty() {
        ui.label(&r.description);
    }
    requires(ui, r, 0);
    ui.label(theme::section("Gear you can break down"));
    if r.breaks.is_empty() {
        ui.label(theme::muted("Nothing you carry can be broken down."));
    }
    let ready = (r.tool.is_empty() || r.tool_have) && (r.station.is_empty() || r.station_near);
    for g in &r.breaks {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&g.name).color(crate::items::quality_color(&g.quality)));
            if g.ready {
                if ui
                    .add_enabled(ready, egui::Button::new(format!("Break down {}", g.name)))
                    .clicked()
                {
                    send.push(craft(profession, &r.id, 1, &g.at));
                }
            } else {
                ui.label(RichText::new(format!("Needs {}", g.skill)).color(SHORT));
            }
        });
    }
}

fn craft(profession: &str, recipe: &str, count: i64, slot: &str) -> ClientMessage {
    ClientMessage::Craft(CraftFromClient {
        recipe: format!("{profession}/{recipe}"),
        count,
        slot: slot.into(),
    })
}

fn craft_open(profession: &str) -> ClientMessage {
    ClientMessage::CraftOpen(CraftOpenFromClient {
        profession: profession.into(),
    })
}

/// Buttons for what's in reach of `at`: Gather the nearest node, Skin `target` when it's a body
/// you can skin, and Reel in while you fish, over the view's middle. Gives what to send.
pub fn reach_prompts(
    ctx: &egui::Context,
    crafts: &Crafts,
    target: Option<&Character>,
    at: Option<[f64; 3]>,
) -> Vec<ClientMessage> {
    let mut send = Vec::new();
    let Some(at) = at else {
        return send;
    };
    let node = crafts.node_in_reach(at);
    let skin = target.filter(|t| {
        t.dead
            && crafts.skinnable.contains(&t.id)
            && (t.at[0] - at[0]).hypot(t.at[2] - at[2]) <= SKIN_REACH_FT
    });
    if node.is_none() && skin.is_none() && crafts.fishing.is_none() {
        return send;
    }
    let use_object = |key: String| ClientMessage::UseObject(UseObjectFromClient { key });
    egui::Area::new(egui::Id::unique("reach prompts"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 300.0])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(n) = node
                        && ui.button(format!("Gather {}", n.name)).clicked()
                    {
                        send.push(use_object(n.key.clone()));
                    }
                    if let Some(t) = skin
                        && ui.button(format!("Skin {}", t.name)).clicked()
                    {
                        send.push(use_object(format!("{SKIN_PREFIX}{}", t.id)));
                    }
                    if let Some(f) = &crafts.fishing {
                        let words = if f.bite { "Reel in: a bite!" } else { "Reel in" };
                        if ui.button(words).clicked() {
                            send.push(ClientMessage::Reel(ReelFromClient::default()));
                        }
                    }
                });
            });
        });
    send
}

/// The bar while you gather or make something, under the view's middle.
pub fn using_bar(ctx: &egui::Context, crafts: &Crafts, now: f64) {
    let Some((label, share)) = crafts.using_at(now) else {
        return;
    };
    egui::Area::new(egui::Id::unique("using bar"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -200.0])
        .interactable(false)
        .show(ctx, |ui| {
            ui.add(egui::ProgressBar::new(share).text(label).desired_width(260.0));
        });
    ctx.request_repaint();
}
