//! The look every screen shares: dark panels, an amber accent, Cinzel headings and Inter text.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke,
    TextStyle, Vec2,
};

/// The window's background.
pub const BACKGROUND: Color32 = Color32::from_rgb(0x12, 0x14, 0x18);
/// Buttons, fields and other raised parts.
pub const PANEL: Color32 = Color32::from_rgb(0x1c, 0x20, 0x27);
/// A raised part under the pointer.
pub const PANEL_HOVER: Color32 = Color32::from_rgb(0x26, 0x2b, 0x33);
/// What's picked: a list row, a tab.
pub const SELECTED: Color32 = Color32::from_rgb(0x2a, 0x26, 0x18);
/// Lines between parts, and round buttons and fields.
pub const BORDER: Color32 = Color32::from_rgb(0x3a, 0x41, 0x4d);
/// Lines between the big parts of a screen.
pub const RULE: Color32 = Color32::from_rgb(0x2c, 0x32, 0x3c);
/// Text.
pub const TEXT: Color32 = Color32::from_rgb(0xeb, 0xe6, 0xdb);
/// Labels and notes.
pub const MUTED: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb3);
/// What can't be used.
pub const DISABLED: Color32 = Color32::from_rgb(0x8a, 0x90, 0x9a);
/// The accent: the main action on a screen, and what's picked.
pub const ACCENT: Color32 = Color32::from_rgb(0xe0, 0xb2, 0x52);
/// Text on the accent.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1a, 0x14, 0x08);

/// Cinzel, for headings.
pub const HEADING_FAMILY: &str = "heading";
/// Inter's heavier weight, for names and labels that stand out.
pub const STRONG_FAMILY: &str = "strong";

/// Puts the fonts and the look into egui. Call it once, before the first frame.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.global_style_mut(style);
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        "Cinzel-Bold",
        include_bytes!("../fonts/Cinzel-Bold.ttf").as_slice(),
    );
    add(
        "Inter-Regular",
        include_bytes!("../fonts/Inter-Regular.ttf").as_slice(),
    );
    add(
        "Inter-SemiBold",
        include_bytes!("../fonts/Inter-SemiBold.ttf").as_slice(),
    );

    // egui's own fonts stay behind ours, for the symbols ours lack.
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &str| {
        let mut names = vec![first.to_owned()];
        names.extend(fallbacks.iter().cloned());
        names
    };
    fonts
        .families
        .insert(FontFamily::Proportional, family("Inter-Regular"));
    fonts
        .families
        .insert(FontFamily::Name(HEADING_FAMILY.into()), family("Cinzel-Bold"));
    fonts
        .families
        .insert(FontFamily::Name(STRONG_FAMILY.into()), family("Inter-SemiBold"));
    // The game has no monospaced font of its own, so code, as Markdown's, is in Inter too.
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    if monospace.is_empty() {
        *monospace = family("Inter-Regular");
    }
    fonts
}

fn style(style: &mut egui::Style) {
    let heading = FontFamily::Name(HEADING_FAMILY.into());
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Body, FontId::proportional(15.0)),
        (TextStyle::Button, FontId::proportional(15.0)),
        (TextStyle::Monospace, FontId::monospace(14.0)),
        (TextStyle::Heading, FontId::new(26.0, heading)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size.y = 34.0;

    let visuals = &mut style.visuals;
    *visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = PANEL;
    visuals.faint_bg_color = PANEL;
    visuals.override_text_color = None;
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    let radius = CornerRadius::same(6);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = BACKGROUND;
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, RULE);
    for (state, fill) in [
        (&mut widgets.inactive, PANEL),
        (&mut widgets.hovered, PANEL_HOVER),
        (&mut widgets.active, SELECTED),
        (&mut widgets.open, PANEL_HOVER),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, BORDER);
        state.fg_stroke = Stroke::new(1.0, TEXT);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
}

/// A heading in Cinzel, at `size` points.
pub fn heading(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name(HEADING_FAMILY.into())))
        .color(TEXT)
}

/// Text in Inter's heavier weight.
pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(STRONG_FAMILY.into()))
}

/// A note or label, in the muted color.
pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

/// A small heading over a list, in capitals.
pub fn section(text: &str) -> RichText {
    strong(text.to_uppercase())
        .size(13.0)
        .color(MUTED)
        .extra_letter_spacing(1.0)
}

/// The main action on a screen: a big button on the accent. It shows greyed out when not
/// `enabled`.
pub fn primary_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    let label = heading(text, 18.0).extra_letter_spacing(2.0);
    let button = if enabled {
        egui::Button::new(label.color(ON_ACCENT)).fill(ACCENT)
    } else {
        egui::Button::new(label.color(DISABLED))
    };
    ui.add_enabled(
        enabled,
        button
            .min_size(Vec2::new(160.0, 48.0))
            .corner_radius(CornerRadius::same(6)),
    )
}

/// A frame for a screen's body: the background, with a margin.
pub fn body_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BACKGROUND)
        .inner_margin(Margin::symmetric(32, 24))
}

/// How wide a drop-down is.
const CHOICE_WIDTH: f32 = 220.0;

/// A drop-down picking `value` from `choices`, each with its label, named by the label `label`.
pub fn choice<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    label: egui::Id,
    value: &mut T,
    choices: impl IntoIterator<Item = (T, String)>,
) {
    let choices: Vec<(T, String)> = choices.into_iter().collect();
    let shown = choices
        .iter()
        .find(|(choice, _)| choice == value)
        .map_or_else(|| "Other".to_owned(), |(_, text)| text.clone());
    egui::ComboBox::from_id_salt(label)
        .selected_text(shown)
        .width(CHOICE_WIDTH)
        .show_ui(ui, |ui| {
            for (choice, text) in choices {
                ui.selectable_value(value, choice, text);
            }
        })
        .response
        .labelled_by(label);
}
