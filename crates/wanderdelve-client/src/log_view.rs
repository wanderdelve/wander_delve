//! The log's window on the play screen, as the old client lays it out: at the bottom left of the
//! view, its tabs over its lines, each line coloured by its type, kept short of the action bars.

use egui::{Color32, RichText, ScrollArea};

use wanderdelve_protocol::messages::{ClientMessage, CommandFromClient, GuildChatFromClient};

use crate::log::Log;

/// Its least and most width, how far short of the action bars it stops, and its lines' height.
const MIN_W: f32 = 220.0;
const MAX_W: f32 = 440.0;
const BAR_GAP: f32 = 8.0;
const LINES_H: f32 = 140.0;
/// Its text's size.
const FONT_PX: f32 = 13.0;

/// A line's colour, by its type.
pub fn color_of(kind: &str) -> Color32 {
    let hex = match kind {
        "reply" => 0xffe070,
        "error" => 0xff7a6a,
        "combat" => 0xd8d8d8,
        "debug" => 0xa8a8a8,
        "say" => 0xf4f4f4,
        "yell" => 0xff4a3d,
        "zone" => 0xffc8a0,
        "world" => 0xa8e0c8,
        "party" => 0xa8b8ff,
        "guild" => 0x7fe07a,
        "whisper" => 0xff9cf0,
        _ => 0xffffff,
    };
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Where the log goes in the view `view`, with the bottom action bars' left edge at `bars_left`
/// and their top at `bars_top`: its left, its bottom and its width. Where there's too little
/// room beside the bars it goes over them.
pub fn place(view: egui::Rect, bars_left: f32, bars_top: f32) -> (f32, f32, f32) {
    let left = view.left() + 12.0;
    let room = bars_left - BAR_GAP - left;
    if room >= MIN_W {
        (left, view.bottom() - 16.0, room.min(MAX_W))
    } else {
        (left, bars_top - BAR_GAP, MIN_W)
    }
}

/// What the menu on a line someone said does with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineAsk {
    Whisper,
    Invite,
    Ally,
    Ignore,
}

impl LineAsk {
    pub const ALL: [LineAsk; 4] = [LineAsk::Whisper, LineAsk::Invite, LineAsk::Ally, LineAsk::Ignore];

    pub fn label(self) -> &'static str {
        match self {
            LineAsk::Whisper => "Whisper",
            LineAsk::Invite => "Invite to party",
            LineAsk::Ally => "Add as ally",
            LineAsk::Ignore => "Ignore",
        }
    }
}

/// Does what a line's menu asks of `who`: a whisper opens their tab to type in, and the rest
/// ask the server, as the Social window does.
pub fn line_ask(log: &mut Log, ask: LineAsk, who: &str, now: f64) -> Option<ClientMessage> {
    let command = match ask {
        LineAsk::Whisper => {
            let at = log.whisper_tab(who, now);
            log.show(at);
            log.typing.get_or_insert_with(String::new);
            return None;
        }
        LineAsk::Invite => "invite",
        LineAsk::Ally => "ally",
        LineAsk::Ignore => "ignore",
    };
    Some(ClientMessage::Command(CommandFromClient {
        line: format!("/{command} {who}"),
    }))
}

/// Draws the log's tabs and lines, `width` wide, a click on a tab opening it, and under them the
/// box you type in while it's open, at `now` in seconds. A right click on a line someone said
/// gives a menu of what to do with them. Gives what a line typed or the menu asks to send, or a
/// request for the guild's recent chat as its tab opens.
pub fn show(ui: &mut egui::Ui, log: &mut Log, width: f32, now: f64) -> Option<ClientMessage> {
    ui.set_width(width);
    // Small and tight, as a log over the world is, whatever the screens' own style.
    let style = ui.style_mut();
    style.spacing.button_padding = egui::vec2(5.0, 1.0);
    style.spacing.item_spacing = egui::vec2(4.0, 1.0);
    style.spacing.interact_size.y = 16.0;
    for (text, size) in [
        (egui::TextStyle::Body, FONT_PX),
        (egui::TextStyle::Button, FONT_PX),
    ] {
        if let Some(font) = style.text_styles.get_mut(&text) {
            font.size = size;
        }
    }
    let mut opened = None;
    ui.horizontal_wrapped(|ui| {
        for k in 0..log.tabs.len() {
            let tab = &log.tabs[k];
            let name = if tab.unread {
                RichText::new(format!("{} •", tab.name)).color(Color32::from_rgb(0xff, 0xd0, 0x70))
            } else {
                RichText::new(&tab.name)
            };
            if ui.selectable_label(k == log.open, name).clicked() {
                log.show(k);
                opened = Some(k);
            }
        }
    });
    // The guild tab asks for the guild's recent chat as it opens.
    let guild = opened
        .filter(|k| log.tabs[*k].id == "guild")
        .map(|_| ClientMessage::GuildChat(GuildChatFromClient {}));
    let open = log.open;
    let mut asked = None;
    ScrollArea::vertical()
        .id_salt(("log lines", log.tabs[open].id.as_str()))
        .max_height(LINES_H)
        .min_scrolled_height(LINES_H)
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(width - 12.0);
            for line in &log.tabs[open].lines {
                let shown = ui.label(RichText::new(&line.text).color(color_of(line.kind)));
                if !line.who.is_empty() {
                    shown.context_menu(|ui| {
                        ui.label(RichText::new(&line.who).strong());
                        for ask in LineAsk::ALL {
                            if ui.button(ask.label()).clicked() {
                                asked = Some((ask, line.who.clone()));
                                ui.close();
                            }
                        }
                    });
                }
            }
        });
    if let Some((ask, who)) = asked
        && let Some(message) = line_ask(log, ask, &who, now)
    {
        return Some(message);
    }
    typing(ui, log, now).or(guild)
}

/// Opens the box to type in on Enter, or on a slash with the slash in it, while nothing else
/// takes the keyboard.
pub fn open_on_keys(ctx: &egui::Context, log: &mut Log) {
    if log.typing.is_some() || ctx.egui_wants_keyboard_input() {
        return;
    }
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
            log.typing = Some(String::new());
        } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Slash) {
            log.typing = Some("/".into());
            // The slash typed comes as text too; the box has it already.
            i.events
                .retain(|e| !matches!(e, egui::Event::Text(t) if t == "/"));
        }
    });
}

/// The box you type in: Enter takes its line and closes it, Escape closes it, and up and down
/// go back through what you've typed.
fn typing(ui: &mut egui::Ui, log: &mut Log, now: f64) -> Option<ClientMessage> {
    let mut text = log.typing.take()?;
    let (up, down, escape) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
        )
    });
    if escape {
        return None;
    }
    if up {
        text = log.typed.up(&text);
    } else if down {
        text = log.typed.down();
    }
    let hint = log.hint();
    let response = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text(hint)
            .char_limit(255)
            .desired_width(f32::INFINITY),
    );
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        return log.submit(&text, now);
    }
    if !response.has_focus() && !response.lost_focus() {
        response.request_focus();
    }
    if (up || down)
        && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), response.id)
    {
        let end = egui::text::CCursor::new(text.chars().count());
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ui.ctx(), response.id);
    }
    if response.lost_focus() {
        return None;
    }
    log.typing = Some(text);
    None
}
