//! What shows of placed objects before they're drawn: buttons by what's in reach, to use or read
//! an object, gather, skin or reel in; the window of an object that has quests for you; and the
//! reading window, a readable's pages one at a time, with Accept under the last for the quest it
//! starts.

use egui::RichText;
use wanderdelve_protocol::messages::{
    Character, ClientMessage, QuestAcceptFromClient, QuestOpenFromClient, ReelFromClient, UseObjectFromClient,
};

use crate::objects::{Block, Objects, pages_of};
use crate::professions::{Crafts, SKIN_PREFIX, SKIN_REACH_FT};
use crate::theme;

/// Buttons for what's in reach of `at`, over the view's middle: Use or Read the nearest object,
/// Gather the nearest node, Skin `target` when it's a body you can skin, and Reel in while you
/// fish. Gives what to send.
pub fn reach_prompts(
    ctx: &egui::Context,
    crafts: &Crafts,
    objects: &Objects,
    target: Option<&Character>,
    at: Option<[f64; 3]>,
) -> Vec<ClientMessage> {
    let mut send = Vec::new();
    let Some(at) = at else {
        return send;
    };
    let object = objects.in_reach(at);
    let node = crafts.node_in_reach(at);
    let skin = target.filter(|t| {
        t.dead
            && crafts.skinnable.contains(&t.id)
            && (t.at[0] - at[0]).hypot(t.at[2] - at[2]) <= SKIN_REACH_FT
    });
    if object.is_none() && node.is_none() && skin.is_none() && crafts.fishing.is_none() {
        return send;
    }
    let use_object = |key: String| ClientMessage::UseObject(UseObjectFromClient { key });
    egui::Area::new(egui::Id::unique("reach prompts"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 300.0])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(o) = &object
                        && ui.button(&o.words).clicked()
                    {
                        send.push(use_object(o.key.clone()));
                    }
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

/// Draws a page of a readable.
fn blocks(ui: &mut egui::Ui, blocks: &[Block]) {
    for block in blocks {
        match block {
            Block::Heading(level, words) => {
                let size = [20.0, 17.0, 15.0][(*level as usize).clamp(1, 3) - 1];
                ui.label(RichText::new(words).strong().size(size));
            }
            Block::Paragraph(lines) => {
                ui.label(lines.join("\n"));
                ui.add_space(4.0);
            }
        }
    }
}

/// The buttons that turn the pages where there's more than one, at `page` of `count`. Gives the
/// page to show.
fn turning(ui: &mut egui::Ui, page: usize, count: usize) -> usize {
    if count < 2 {
        return page;
    }
    let back = ui.add_enabled(page > 0, egui::Button::new("Back")).clicked();
    ui.label(theme::muted(format!("Page {} of {count}", page + 1)));
    let on = ui
        .add_enabled(page + 1 < count, egui::Button::new("On"))
        .clicked();
    page + usize::from(on) - usize::from(back)
}

/// Shows `text` as play's reading window does, for an editor, its page kept as `id`.
pub fn preview(ui: &mut egui::Ui, id: egui::Id, text: &str) {
    let pages = pages_of(text);
    if pages.is_empty() {
        return;
    }
    let page = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or_default();
    let page = page.min(pages.len() - 1);
    ui.label(theme::muted("As players read it"));
    let frame = egui::Frame::group(ui.style()).inner_margin(8.0);
    let page = frame
        .show(ui, |ui| {
            ui.set_max_width(380.0);
            blocks(ui, &pages[page]);
            ui.horizontal(|ui| turning(ui, page, pages.len())).inner
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(id, page));
}

/// Draws the window of the object showing you its quests, and the reading window, giving what
/// to send.
pub fn windows(ctx: &egui::Context, objects: &mut Objects) -> Vec<ClientMessage> {
    let mut send = Vec::new();
    if let Some(o) = objects.open.clone() {
        let mut open = true;
        egui::Window::new("Quests here")
            .open(&mut open)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                if o.quests.is_empty() {
                    ui.label(theme::muted("Nothing here for you now."));
                }
                for q in &o.quests {
                    let words = format!("{} ({})", q.name, crate::quests::state_words(&q.state));
                    if ui.button(RichText::new(words).color(theme::ACCENT)).clicked() {
                        send.push(ClientMessage::QuestOpen(QuestOpenFromClient {
                            object: o.object.clone(),
                            quest: q.id.clone(),
                            ..Default::default()
                        }));
                    }
                }
            });
        if !open {
            objects.open = None;
            send.push(crate::talk::leave());
        }
    }
    if let Some(r) = objects.reading.clone() {
        let pages = pages_of(&r.text);
        let page = objects.page.min(pages.len().saturating_sub(1));
        let title = if !r.name.is_empty() {
            r.name.clone()
        } else if !r.kind.is_empty() {
            crate::records::kind_words(&r.kind)
        } else {
            "Reading".into()
        };
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::unique("reading window"))
            .open(&mut open)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                blocks(ui, pages.get(page).map_or(&[], Vec::as_slice));
                ui.horizontal(|ui| {
                    objects.page = turning(ui, page, pages.len());
                    if !r.quest.is_empty() && page + 1 >= pages.len() && ui.button("Accept").clicked() {
                        send.push(ClientMessage::QuestAccept(QuestAcceptFromClient {
                            object: r.object.clone(),
                            item: r.item.clone(),
                            quest: r.quest.clone(),
                            ..Default::default()
                        }));
                        objects.reading = None;
                    }
                });
            });
        if !open {
            objects.reading = None;
        }
    }
    send
}
