//! What shows of quests and talks: the Talk window, with what an NPC says, its quests for you and
//! your choices; the Quest window, a quest as an NPC, object or item tells it, to accept or hand in
//! with its rewards; the Quest log (L), to read and give up the quests you're on; the tracker at the
//! view's right with their objectives; the moments as an objective's done; and the marks over
//! NPCs' heads.

use egui::{Color32, RichText};
use wanderdelve_protocol::messages::{
    ClientMessage, QuestAbandonFromClient, QuestAcceptFromClient, QuestEntry, QuestFromServer,
    QuestHandInFromClient, QuestObjective, QuestOpenFromClient, ShownItem,
};

use crate::items_view::{shown_cell, slot_cell};
use crate::phone_windows::{self, OnPhone, Side};
use crate::quests::{self, Quests};
use crate::scene::Scene;
use crate::talk::{self, Talking};
use crate::theme;

/// The most quests the tracker shows.
pub const TRACKED: usize = 5;
/// How wide the tracker is, and about how tall a line of it.
pub const TRACKER_PX: f32 = 230.0;
const LINE_PX: f32 = 20.0;

/// The windows' state between frames.
#[derive(Debug, Default)]
pub struct QuestWindows {
    /// The quest log's open, and the quest picked in it, and whether you've asked to give it up.
    pub log_open: bool,
    picked: Option<String>,
    abandoning: bool,
    /// The reward picked of a quest's choice, by quest.
    choice: Option<(String, usize)>,
}

/// Draws the Talk window while a talk's shown, giving what to send. The talk ends when it's
/// closed or a choice ends it.
pub fn talk_window(
    ctx: &egui::Context,
    talking: &mut Option<Talking>,
    quests: &Quests,
) -> Vec<ClientMessage> {
    let mut send = Vec::new();
    let Some(t) = talking.as_mut().filter(|t| t.shown) else {
        return send;
    };
    let mut open = true;
    let mut over = false;
    egui::Window::new("Talk")
        .open(&mut open)
        .resizable(false)
        .default_pos([60.0, 140.0])
        .default_width(360.0)
        .on_phone(ctx, Side::Middle)
        .show(ctx, |ui| {
            let wide = if phone_windows::on(ctx) {
                f32::INFINITY
            } else {
                360.0
            };
            ui.set_max_width(wide.min(ui.available_width()));
            phone_windows::beside(
                ui,
                t,
                |ui, t| {
                    ui.label(RichText::new(&t.name).strong());
                    if !t.text().is_empty() {
                        ui.label(t.text());
                    }
                },
                |ui, t| over = answers(ui, t, quests, &mut send),
            );
        });
    if !open {
        send.push(talk::leave());
        over = true;
    }
    if over {
        *talking = None;
    }
    send
}

/// The quests someone you talk to has for you, and what you can say. Gives whether the talk's over.
fn answers(ui: &mut egui::Ui, t: &mut Talking, quests: &Quests, send: &mut Vec<ClientMessage>) -> bool {
    let mut over = false;
    let offered = t.quests(quests).to_vec();
    for q in &offered {
        let color = if q.state == "active" {
            theme::MUTED
        } else {
            theme::ACCENT
        };
        let words = format!("{} ({})", q.name, quests::state_words(&q.state));
        if ui.button(RichText::new(words).color(color)).clicked() {
            send.push(ClientMessage::QuestOpen(QuestOpenFromClient {
                id: t.npc,
                quest: q.id.clone(),
                ..Default::default()
            }));
        }
    }
    if !offered.is_empty() {
        ui.add_space(6.0);
    }
    let choices = t.choices(quests);
    for choice in &choices {
        if ui.button(&choice.text).clicked() {
            let (more, ended) = t.choose(&choice.act);
            send.extend(more);
            over |= ended;
        }
    }
    // Its own goodbye, when nothing they'd have you say is one.
    if !choices.iter().any(|c| t.closes(&c.act)) && ui.button("Goodbye.").clicked() {
        send.push(talk::leave());
        over = true;
    }
    over
}

impl QuestWindows {
    /// The quest picked in the quest log, while it's open.
    pub fn picked(&self) -> Option<&str> {
        self.picked.as_deref().filter(|_| self.log_open)
    }

    /// Draws the Quest window while you look at a quest, and the Quest log while it's open,
    /// giving what to send. `level` is yours, for tooltips.
    pub fn show(&mut self, ctx: &egui::Context, quests: &mut Quests, level: i64) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        // A pick lasts only while you look at handing that quest in.
        let handing_in = quests.open.as_ref().filter(|q| hands_in(&q.state));
        if self.choice.as_ref().map(|(id, _)| id) != handing_in.map(|q| &q.id) {
            self.choice = None;
        }
        if let Some(q) = quests.open.clone() {
            let mut open = true;
            let mut done = false;
            egui::Window::new("Quest")
                .open(&mut open)
                .resizable(false)
                .default_pos([440.0, 140.0])
                .default_width(380.0)
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| {
                    let wide = if phone_windows::on(ctx) {
                        f32::INFINITY
                    } else {
                        380.0
                    };
                    ui.set_max_width(wide.min(ui.available_width()));
                    done = phone_windows::beside(
                        ui,
                        self,
                        |ui, w| w.quest(ui, &q, level),
                        |ui, w| w.quest_answer(ui, &q, &mut send),
                    );
                });
            if !open || done {
                quests.open = None;
            }
        }
        if self.log_open {
            let mut open = true;
            egui::Window::new("Quest log")
                .open(&mut open)
                .default_size([520.0, 420.0])
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| self.log(ui, quests, level, &mut send));
            self.log_open = open;
        }
        send
    }

    /// A quest an NPC, object or item tells.
    fn quest(&mut self, ui: &mut egui::Ui, q: &QuestFromServer, level: i64) {
        ui.label(RichText::new(&q.name).strong().color(theme::ACCENT));
        if !q.text.is_empty() {
            ui.label(&q.text);
        }
        if q.state != "offer" && !q.objectives.is_empty() {
            ui.add_space(4.0);
            objectives(ui, &q.objectives);
        } else if !q.summary.is_empty() {
            ui.add_space(4.0);
            ui.label(theme::muted(&q.summary));
        }
        let picked = self
            .choice
            .as_ref()
            .filter(|(id, _)| *id == q.id)
            .map(|(_, k)| *k);
        let chose = rewards(
            ui,
            q.xp,
            q.money,
            &q.items,
            &q.choice,
            Choosing::of(&q.state, picked),
            level,
        );
        if let Some(k) = chose {
            self.choice = Some((q.id.clone(), k));
        }
        if q.cost > 0 {
            ui.label(theme::muted(format!(
                "Handing it in costs {}.",
                crate::mail::coin_words(q.cost)
            )));
        }
        if let Some(mail) = &q.mail {
            ui.label(theme::muted(format!("{} will send you a letter.", mail.from)));
        }
        for r in &q.reputation {
            ui.label(theme::muted(format!("{} {:+}", r.name, r.amount)));
        }
    }

    /// Accept or Complete, as a quest's state allows. Gives whether it's done with.
    fn quest_answer(
        &mut self,
        ui: &mut egui::Ui,
        q: &QuestFromServer,
        send: &mut Vec<ClientMessage>,
    ) -> bool {
        let mut done = false;
        ui.horizontal_wrapped(|ui| match q.state.as_str() {
            "offer" | "repeat" => {
                if ui.button("Accept").clicked() {
                    send.push(ClientMessage::QuestAccept(QuestAcceptFromClient {
                        id: q.npc,
                        object: q.object.clone(),
                        item: q.item.clone(),
                        quest: q.id.clone(),
                        ..Default::default()
                    }));
                    done = true;
                }
            }
            "ready" | "repeatReady" => {
                let choose = !q.choice.is_empty();
                let chosen = self
                    .choice
                    .as_ref()
                    .filter(|(id, _)| *id == q.id)
                    .map(|(_, k)| *k);
                if choose && chosen.is_none() {
                    ui.label(theme::muted("Pick your reward."));
                }
                if ui
                    .add_enabled(!choose || chosen.is_some(), egui::Button::new("Complete"))
                    .clicked()
                {
                    send.push(ClientMessage::QuestHandIn(QuestHandInFromClient {
                        id: q.npc,
                        object: q.object.clone(),
                        item: q.item.clone(),
                        quest: q.id.clone(),
                        choice: chosen.unwrap_or(0) as i64,
                        ..Default::default()
                    }));
                    done = true;
                }
            }
            _ => {}
        });
        done
    }

    fn log(&mut self, ui: &mut egui::Ui, quests: &Quests, level: i64, send: &mut Vec<ClientMessage>) {
        if quests.log.is_empty() {
            ui.label(theme::muted("You aren't on any quests."));
            return;
        }
        if !quests.log.iter().any(|q| Some(&q.id) == self.picked.as_ref()) {
            self.picked = quests.log.first().map(|q| q.id.clone());
            self.abandoning = false;
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(180.0);
                for q in &quests.log {
                    let mut words = format!("[{}] {}", q.level, q.name);
                    if q.ready {
                        words += " (ready)";
                    }
                    if ui
                        .selectable_label(self.picked.as_ref() == Some(&q.id), words)
                        .clicked()
                    {
                        self.picked = Some(q.id.clone());
                        self.abandoning = false;
                    }
                }
            });
            ui.separator();
            let Some(q) = quests.log.iter().find(|q| Some(&q.id) == self.picked.as_ref()) else {
                return;
            };
            ui.vertical(|ui| {
                ui.set_width(300.0);
                self.entry(ui, q, level, send);
            });
        });
    }

    fn entry(&mut self, ui: &mut egui::Ui, q: &QuestEntry, level: i64, send: &mut Vec<ClientMessage>) {
        ui.label(RichText::new(&q.name).strong().color(theme::ACCENT));
        if !q.summary.is_empty() {
            ui.label(&q.summary);
        }
        ui.add_space(4.0);
        objectives(ui, &q.objectives);
        if !q.turn_in.is_empty() {
            ui.label(theme::muted(format!("Hand it in to {}.", q.turn_in)));
        } else if !q.turn_in_object.is_empty() {
            ui.label(theme::muted(format!("Hand it in at the {}.", q.turn_in_object)));
        }
        egui::CollapsingHeader::new("Description")
            .id_salt(("quest text", q.id.as_str()))
            .show(ui, |ui| ui.label(&q.text));
        rewards(ui, q.xp, q.money, &q.items, &q.choice, Choosing::Later, level);
        ui.add_space(6.0);
        if self.abandoning {
            ui.label(format!("Give up {}?", q.name));
            ui.horizontal(|ui| {
                if ui.button("Give it up").clicked() {
                    send.push(ClientMessage::QuestAbandon(QuestAbandonFromClient {
                        quest: q.id.clone(),
                        ..Default::default()
                    }));
                    self.abandoning = false;
                }
                if ui.button("Keep it").clicked() {
                    self.abandoning = false;
                }
            });
        } else if ui.button("Abandon").clicked() {
            self.abandoning = true;
        }
    }
}

/// A quest's objectives, a line each, grey once done.
fn objectives(ui: &mut egui::Ui, objectives: &[QuestObjective]) {
    for o in objectives {
        let line = quests::objective_line(&o.text, o.have, o.need);
        let color = if o.have >= o.need {
            theme::MUTED
        } else {
            theme::TEXT
        };
        ui.label(RichText::new(format!("• {line}")).color(color));
    }
}

/// Whether a quest in this state can be handed in, its reward chosen.
fn hands_in(state: &str) -> bool {
    matches!(state, "ready" | "repeatReady")
}

/// Whether you choose among a quest's rewards now, and which you've picked, or only see them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Choosing {
    Later,
    Now(Option<usize>),
}

impl Choosing {
    fn of(state: &str, picked: Option<usize>) -> Choosing {
        if hands_in(state) {
            Choosing::Now(picked)
        } else {
            Choosing::Later
        }
    }
}

/// A quest's rewards: experience, copper, the items it gives and those to choose one of, giving
/// the choice clicked, when you can choose now.
fn rewards(
    ui: &mut egui::Ui,
    xp: i64,
    money: i64,
    items: &[ShownItem],
    choice: &[ShownItem],
    choosing: Choosing,
    level: i64,
) -> Option<usize> {
    if xp == 0 && money == 0 && items.is_empty() && choice.is_empty() {
        return None;
    }
    ui.add_space(4.0);
    ui.label(theme::section("Rewards"));
    let mut paid = Vec::new();
    if xp > 0 {
        paid.push(format!("{xp} experience"));
    }
    if money > 0 {
        paid.push(crate::mail::coin_words(money));
    }
    if !paid.is_empty() {
        ui.label(paid.join(", "));
    }
    if !items.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for item in items {
                shown_cell(ui, item, level);
            }
        });
    }
    let mut chose = None;
    if !choice.is_empty() {
        ui.label(theme::muted(match choosing {
            Choosing::Later => "You'll choose one:",
            Choosing::Now(_) => "Choose one:",
        }));
        ui.horizontal_wrapped(|ui| {
            for (k, item) in choice.iter().enumerate() {
                match choosing {
                    Choosing::Later => {
                        shown_cell(ui, item, level);
                    }
                    Choosing::Now(picked) => {
                        if slot_cell(ui, &item.at, Some(item), picked == Some(k), level).clicked() {
                            chose = Some(k);
                        }
                    }
                }
            }
        });
    }
    chose
}

/// The tracker, its top right corner at `corner`: the first few quests you're on, with their
/// objectives, as many as fit above `bottom`, and always the first.
pub fn tracker(ctx: &egui::Context, corner: egui::Pos2, bottom: f32, quests: &Quests) {
    if quests.log.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("quest tracker"))
        .fixed_pos(corner)
        .pivot(egui::Align2::RIGHT_TOP)
        .constrain(false)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(90))
                .corner_radius(4.0)
                .inner_margin(4.0)
                .show(ui, |ui| {
                    ui.set_width(TRACKER_PX);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (n, q) in quests.log.iter().take(TRACKED).enumerate() {
                        let tall = LINE_PX * (1 + q.objectives.len()) as f32;
                        if n > 0 && ui.cursor().top() + tall > bottom {
                            break;
                        }
                        tracked(ui, q);
                    }
                });
        });
}

/// A quest as the tracker shows it: its name, and each objective, dimmed once it's done.
fn tracked(ui: &mut egui::Ui, q: &QuestEntry) {
    let name = if q.ready {
        format!("{} (ready)", q.name)
    } else {
        q.name.clone()
    };
    ui.label(RichText::new(name).color(theme::ACCENT).size(13.0));
    for o in &q.objectives {
        let color = if o.have >= o.need {
            theme::MUTED
        } else {
            theme::TEXT
        };
        let line = quests::objective_line(&o.text, o.have, o.need);
        ui.label(RichText::new(format!("  {line}")).color(color).size(12.0));
    }
}

/// The moments showing as objectives are done, over the view's top.
pub fn moments(ctx: &egui::Context, view: egui::Rect, quests: &mut Quests, now: f64) {
    let shown = quests.moments_at(now).to_vec();
    if shown.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("quest moments"))
        .fixed_pos(view.center_top() + egui::vec2(-200.0, 120.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.vertical_centered(|ui| {
                for m in &shown {
                    ui.label(RichText::new(&m.name).color(theme::ACCENT).size(15.0));
                    ui.label(RichText::new(&m.text).color(Color32::WHITE).size(14.0));
                }
            });
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

/// Marks over NPCs' heads show out to this far from the camera, further than their nameplates.
const MARKS_FT: f32 = 600.0;
/// And past the nameplates they shrink, to this share of their size at the last.
const MARK_SMALLEST: f32 = 0.5;

/// How big a mark draws over a head `feet` from the camera, as a share of full size, or None out
/// of its reach.
pub fn mark_scale(feet: f32) -> Option<f32> {
    let past = ((feet - crate::hud::PLATE_FT) / (MARKS_FT - crate::hud::PLATE_FT)).max(0.0);
    (past <= 1.0).then_some(1.0 - past * (1.0 - MARK_SMALLEST))
}

/// How far over an object's top its mark stands, in feet.
const OVER_OBJECT_FT: f32 = 1.5;

/// The marks over NPCs' heads, over their nameplates, and over the objects of `standing` that give
/// or take quests, for a view `height` points tall. The renderer draws them in the scene, so what's
/// nearer the camera hides them.
pub fn marks(
    height: f32,
    scene: &Scene,
    quests: &Quests,
    standing: &[crate::clickables::Standing],
    camera: &wanderdelve_render::Camera,
) -> Vec<wanderdelve_render::passes::marks::Mark> {
    use wanderdelve_render::passes::marks::{Glyph, Mark};
    let height = height.max(1.0);
    let size = (crate::hud::NAME_SCREEN * height).max(crate::hud::NAME_MIN_PX) * 2.4;
    let npcs = scene.near.values().filter_map(|c| {
        let mark = quests.marks.get(&c.id).and_then(|m| quests::mark_of(&m.mark))?;
        let feet = crate::hud::feet_of(scene, c);
        Some((mark, feet, feet + glam::Vec3::Y * crate::hud::PLATE_OVER_FT))
    });
    let objects = standing.iter().filter_map(|s| {
        let mark = quests::mark_of(s.clickable.mark.as_deref()?)?;
        let [x, middle, z] = s.middle.map(|v| v as f32);
        let foot = glam::Vec3::new(x, middle - s.height as f32 / 2.0, z);
        let top = middle + s.height as f32 / 2.0 + OVER_OBJECT_FT;
        Some((mark, foot, glam::Vec3::new(x, top, z)))
    });
    let mut marks = Vec::new();
    for ((mark, color), feet, over) in npcs.chain(objects) {
        let Some(scale) = mark_scale(feet.distance(camera.at)) else {
            continue;
        };
        if camera.to_screen(over).is_none() {
            continue;
        }
        // As tall as the glyph is in a font of `size`, standing as far over the nameplate.
        let size = size * scale / height;
        marks.push(Mark {
            at: over,
            lift: size * 1.05,
            height: size * 0.75,
            glyph: if mark == "?" { Glyph::Ask } else { Glyph::Bang },
            color: [color.r(), color.g(), color.b()].map(|c| f32::from(c) / 255.0),
        });
    }
    marks
}
