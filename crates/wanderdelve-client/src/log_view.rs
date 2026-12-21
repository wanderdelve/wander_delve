//! The log's window on the play screen, as the old client lays it out: at the bottom left of the
//! view, its tabs over its lines, each line coloured by its type, kept short of the action bars.

use egui::{Color32, RichText, ScrollArea};

use wanderdelve_protocol::messages::{ClientMessage, CommandFromClient};

use crate::log::Log;

/// Its least and most width, how far short of the action bars it stops, and its lines' height.
const MIN_W: f32 = 220.0;
const MAX_W: f32 = 440.0;
const BAR_GAP: f32 = 8.0;
const LINES_H: f32 = 140.0;
/// Its text's size, and the least and most it can be set to.
const FONT_PX: f32 = 13.0;
const FONT_RANGE: std::ops::RangeInclusive<f32> = 10.0..=20.0;
/// The least height its lines can be dragged to.
const MIN_H: f32 = 60.0;

/// The width and height of the log's lines and its text's size, by what you've set, with `fit`
/// the width that suits the view and `view` the view it's drawn over.
pub fn sized(look: &crate::options::LogLook, fit: f32, view: egui::Rect) -> (f32, f32, f32) {
    let text = look
        .text_px
        .unwrap_or(FONT_PX)
        .clamp(*FONT_RANGE.start(), *FONT_RANGE.end());
    let Some([w, h]) = look.size else {
        return (fit, LINES_H, text);
    };
    let most_w = (view.width() - 24.0).max(MIN_W);
    let most_h = (view.height() * 0.8).max(MIN_H);
    (w.clamp(MIN_W, most_w), h.clamp(MIN_H, most_h), text)
}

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
    Inspect,
    Whisper,
    Invite,
    Ally,
    Ignore,
}

impl LineAsk {
    pub const ALL: [LineAsk; 5] = [
        LineAsk::Inspect,
        LineAsk::Whisper,
        LineAsk::Invite,
        LineAsk::Ally,
        LineAsk::Ignore,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LineAsk::Inspect => "Inspect",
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
        LineAsk::Inspect => "inspect",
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
/// gives a menu of what to do with them. Gives what a line typed or the menu asks to send.
pub fn show(
    ui: &mut egui::Ui,
    log: &mut Log,
    look: &mut crate::options::LogLook,
    fit: f32,
    now: f64,
) -> Option<ClientMessage> {
    show_on(ui, log, look, fit, now, false)
}

/// The log as `show` draws it, or on a `phone`: the box you type in at its top, staying open as
/// you send, over the open tab's name between arrows that step round the tabs, lit toward the
/// nearest unread one, and no grip to size it.
pub fn show_on(
    ui: &mut egui::Ui,
    log: &mut Log,
    look: &mut crate::options::LogLook,
    fit: f32,
    now: f64,
    phone: bool,
) -> Option<ClientMessage> {
    let view = ui.ctx().content_rect();
    let (width, height, text_px) = sized(look, fit, view);
    ui.set_width(width);
    // Small and tight, as a log over the world is, whatever the screens' own style.
    let style = ui.style_mut();
    style.spacing.button_padding = egui::vec2(5.0, 1.0);
    style.spacing.item_spacing = egui::vec2(4.0, 1.0);
    style.spacing.interact_size.y = 16.0;
    for (text, size) in [
        (egui::TextStyle::Body, text_px),
        (egui::TextStyle::Button, text_px),
    ] {
        if let Some(font) = style.text_styles.get_mut(&text) {
            font.size = size;
        }
    }
    // Its text's size, and a grip at its top right corner to drag it bigger or smaller,
    // which stays put at the bottom left.
    let row = egui::vec2(width, 16.0);
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if phone {
            tab_ring(ui, log);
        } else {
            let (rect, grip) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::drag());
            grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Resize log"));
            let stroke = egui::Stroke::new(1.0, Color32::from_gray(if grip.hovered() { 230 } else { 160 }));
            for k in [4.0, 8.0, 12.0] {
                ui.painter().line_segment(
                    [
                        rect.left_top() + egui::vec2(14.0 - k, 0.0),
                        rect.left_top() + egui::vec2(14.0, k),
                    ],
                    stroke,
                );
            }
            let grip = grip
                .on_hover_text("Drag to resize")
                .on_hover_cursor(egui::CursorIcon::ResizeNeSw);
            if grip.dragged() {
                let d = grip.drag_delta();
                let size = [width + d.x, height - d.y];
                let (w, h, _) = sized(
                    &crate::options::LogLook {
                        size: Some(size),
                        text_px: None,
                    },
                    fit,
                    view,
                );
                look.size = Some([w, h]);
            }
        }
        for (label, what, step) in [("A+", "Larger text", 1.0), ("A-", "Smaller text", -1.0)] {
            if ui.small_button(label).on_hover_text(what).clicked() {
                look.text_px = Some((text_px + step).clamp(*FONT_RANGE.start(), *FONT_RANGE.end()));
            }
        }
    });
    let mut said = None;
    if phone {
        // On a phone the box is at the top, over the keyboard, and stays as you send.
        said = typing(ui, log, now, true);
    }
    ui.horizontal_wrapped(|ui| {
        if phone {
            return;
        }
        for k in 0..log.tabs.len() {
            let tab = &log.tabs[k];
            let name = if tab.unread {
                RichText::new(format!("{} •", tab.name)).color(Color32::from_rgb(0xff, 0xd0, 0x70))
            } else {
                RichText::new(&tab.name)
            };
            if ui.selectable_label(k == log.open, name).clicked() {
                log.show(k);
            }
        }
    });
    let open = log.open;
    let mut asked = None;
    ScrollArea::vertical()
        .id_salt(("log lines", log.tabs[open].id.as_str()))
        .max_height(height)
        .min_scrolled_height(height)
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
    if phone {
        return said;
    }
    typing(ui, log, now, false)
}

/// A phone's tabs: the open one's name, with an arrow each side stepping round the ring, lit
/// toward the nearest unread tab.
fn tab_ring(ui: &mut egui::Ui, log: &mut Log) {
    let (back, ahead) = log.unread_toward();
    let lit = |on: bool| {
        if on {
            Color32::from_rgb(0xff, 0xd0, 0x70)
        } else {
            Color32::from_gray(150)
        }
    };
    let arrow = |glyph: &str, on: bool| {
        egui::Button::new(RichText::new(glyph).size(18.0).color(lit(on))).min_size(egui::vec2(40.0, 26.0))
    };
    if ui.add(arrow("›", ahead)).clicked() {
        log.step(1);
    }
    ui.label(RichText::new(&log.tab().name).strong());
    if ui.add(arrow("‹", back)).clicked() {
        log.step(-1);
    }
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

/// The box you type in: Enter takes its line and closes it, or on a `phone` keeps it open for
/// the next, Escape closes it, and on a phone so does Close beside it, and up and down go back through what you've typed. On a phone it
/// takes the keyboard as it opens, and again when tapped, keeping it after a line's said.
fn typing(ui: &mut egui::Ui, log: &mut Log, now: f64, phone: bool) -> Option<ClientMessage> {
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
    let edit = egui::TextEdit::singleline(&mut text)
        .hint_text(hint)
        .char_limit(255)
        .desired_width(f32::INFINITY);
    let response = if phone {
        // On a phone, Close beside the box puts chat away, keyboard and all.
        let (close, response) = ui
            .horizontal(|ui| (ui.button("Close").clicked(), ui.add(edit)))
            .inner;
        if close {
            log.put_away = true;
            return None;
        }
        response
    } else {
        ui.add(edit)
    };
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let said = log.submit(&text, now);
        if phone {
            log.typing.get_or_insert_with(String::new);
            log.focus_box = true;
        }
        return said;
    }
    if phone && (response.clicked() || log.focus_box) {
        log.focus_box = false;
        response.request_focus();
    }
    if !response.has_focus() && !response.lost_focus() && !phone {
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
    // A phone's box stays till chat's put away, whatever else you tap.
    if response.lost_focus() && !phone {
        return None;
    }
    log.typing = Some(text);
    None
}
