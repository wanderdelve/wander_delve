//! The first screen: a picture, the game's name, and the ways in.

use egui::{Color32, Pos2, Rect, Vec2};

use crate::screen::{Nav, Screen};
use crate::screens::get_worlds::GetWorlds;
use crate::screens::join::JoinScreen;
use crate::screens::manage::ManageScreen;
use crate::screens::options::OptionsScreen;
use crate::screens::play::PlayScreen;
use crate::{Shared, theme};

/// The first screen.
#[derive(Debug, Default)]
pub struct Start {
    /// Whether there's a world to play, as last looked. Looked again each time the screen comes
    /// back to the top.
    playable: Option<bool>,
}

/// How tall the picture at the top is, as a share of the window.
const PICTURE_SHARE: f32 = 0.48;
const ITEM_SIZE: Vec2 = Vec2::new(340.0, 50.0);

impl Screen for Start {
    fn title(&self) -> &str {
        "WanderDelve"
    }

    fn has_header(&self) -> bool {
        false
    }

    fn returned(&mut self, _shared: &mut Shared) {
        self.playable = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        let playable = *self.playable.get_or_insert_with(|| shared.worlds.has_any());

        let window = ui.ctx().content_rect();
        // The menu always fits below the picture: its items, the gaps between, and room under.
        // A phone has no editors, and its apps are left rather than quit, so its four items go two
        // by two, as its screen's short.
        let phone = shared.phone;
        let items = if phone { 2.0 } else { 6.0 };
        let menu = items * ITEM_SIZE.y + (items - 1.0) * 12.0 + 24.0 + 48.0;
        let tall = (window.height() * PICTURE_SHARE)
            .min(window.height() - menu)
            .max(120.0);
        let picture = Rect::from_min_size(window.min, Vec2::new(window.width(), tall));
        paint_picture(&ui.ctx().layer_painter(egui::LayerId::background()), picture);
        ui.put(
            Rect::from_min_max(
                picture.left_bottom() + Vec2::new(64.0, -120.0),
                picture.right_bottom() + Vec2::new(-64.0, -28.0),
            ),
            egui::Label::new(
                theme::heading("WanderDelve", 72.0)
                    .extra_letter_spacing(6.0)
                    .color(Color32::from_rgb(0xf4, 0xef, 0xe4)),
            ),
        );
        let painter = ui.ctx().layer_painter(egui::LayerId::background());
        painter.text(
            window.left_bottom() + Vec2::new(24.0, -14.0),
            egui::Align2::LEFT_BOTTOM,
            format!("WanderDelve {}", env!("CARGO_PKG_VERSION")),
            egui::FontId::proportional(12.0),
            theme::MUTED,
        );
        let mut nav = Nav::Stay;

        ui.add_space((picture.bottom() - ui.cursor().top()).max(0.0) + 24.0);
        let gap = 12.0;
        let wide = if phone {
            2.0 * ITEM_SIZE.x + gap
        } else {
            ui.available_width()
        };
        let layout = if phone {
            egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)
        } else {
            egui::Layout::top_down(egui::Align::Center)
        };
        let left = (ui.available_width() - wide) / 2.0;
        let place = Rect::from_min_size(
            ui.cursor().min + Vec2::new(left, 0.0),
            Vec2::new(wide + 1.0, ui.available_height()),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(place).layout(layout), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
            if playable {
                if item(ui, "Play", true, true).clicked() {
                    nav = Nav::open(PlayScreen::default());
                }
            } else if item(ui, "Get a World", true, true)
                .on_hover_text("There's nothing to play yet: download a World to play.")
                .clicked()
            {
                nav = Nav::open(GetWorlds::default());
            }
            if item(ui, "Join", true, false)
                .on_hover_text("Play on a server, downloading the packages it runs that you haven't got.")
                .clicked()
            {
                nav = Nav::open(JoinScreen::default());
            }
            if item(ui, "Manage", true, false)
                .on_hover_text("Your Games: make one, and see what each is made of.")
                .clicked()
            {
                nav = Nav::open(ManageScreen::default());
            }
            #[cfg(feature = "editor")]
            if !phone
                && item(ui, "Build", true, false)
                    .on_hover_text("Make packages: Lands, creatures, items, objects and the rest.")
                    .clicked()
            {
                nav = Nav::open(super::build::Build::default());
            }
            if item(ui, "Options", true, false).clicked() {
                nav = Nav::open(OptionsScreen::default());
            }
            if !phone && item(ui, "Quit", true, false).clicked() {
                nav = Nav::Quit;
            }
        });
        // In the corner across from the version, put last so the menu's laid out as if it weren't.
        let corner = Rect::from_min_max(
            window.right_bottom() + Vec2::new(-120.0, -34.0),
            window.right_bottom() + Vec2::new(-24.0, -10.0),
        );
        let credits = egui::Link::new(egui::RichText::new("Credits").size(12.0).color(theme::MUTED));
        if ui.put(corner, credits).clicked() {
            nav = Nav::open(super::credits::CreditsScreen::default());
        }
        nav
    }
}

/// One of the menu's items, the main one on the accent.
fn item(ui: &mut egui::Ui, name: &str, enabled: bool, main: bool) -> egui::Response {
    let text = theme::heading(name, 20.0).extra_letter_spacing(2.0);
    let button = if !enabled {
        egui::Button::new(text.color(theme::DISABLED)).fill(theme::BACKGROUND)
    } else if main {
        egui::Button::new(text.color(theme::ON_ACCENT)).fill(theme::ACCENT)
    } else {
        egui::Button::new(text)
    };
    ui.add_enabled(enabled, button.min_size(ITEM_SIZE))
}

/// A stand-in for the stock screenshots the start screen will show: a sky at dusk over hills,
/// farther ones paler. Screenshots come when the renderer can take them.
fn paint_picture(painter: &egui::Painter, rect: Rect) {
    let mut sky = egui::Mesh::default();
    let top = Color32::from_rgb(0x1a, 0x24, 0x36);
    let low = Color32::from_rgb(0x9a, 0x62, 0x3c);
    sky.colored_vertex(rect.left_top(), top);
    sky.colored_vertex(rect.right_top(), top);
    sky.colored_vertex(rect.right_bottom(), low);
    sky.colored_vertex(rect.left_bottom(), low);
    sky.add_triangle(0, 1, 2);
    sky.add_triangle(0, 2, 3);
    painter.add(sky);
    painter.circle_filled(
        Pos2::new(
            rect.left() + rect.width() * 0.68,
            rect.top() + rect.height() * 0.62,
        ),
        rect.height() * 0.09,
        Color32::from_rgb(0xf0, 0xc0, 0x78),
    );

    let hills = [
        (0.55, 0.10, 1.3, Color32::from_rgb(0x5a, 0x4a, 0x4e)),
        (0.68, 0.08, 2.1, Color32::from_rgb(0x36, 0x32, 0x3a)),
        (0.82, 0.06, 3.4, Color32::from_rgb(0x1e, 0x20, 0x26)),
    ];
    for (i, (level, rise, waves, color)) in hills.into_iter().enumerate() {
        let mut mesh = egui::Mesh::default();
        let steps = 96;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let phase = i as f32 * 1.7;
            let wave = (t * waves * std::f32::consts::TAU + phase).sin() * 0.6
                + (t * waves * 2.3 * std::f32::consts::TAU + phase * 2.0).sin() * 0.4;
            let x = rect.left() + t * rect.width();
            let y = rect.top() + rect.height() * (level - rise * wave);
            mesh.colored_vertex(Pos2::new(x, y), color);
            mesh.colored_vertex(Pos2::new(x, rect.bottom()), color);
            if step > 0 {
                let at = (step * 2) as u32;
                mesh.add_triangle(at - 2, at - 1, at);
                mesh.add_triangle(at - 1, at + 1, at);
            }
        }
        painter.add(mesh);
    }
    // The last hills fade into the window's background.
    let mut fade = egui::Mesh::default();
    let from = rect.bottom() - rect.height() * 0.12;
    let clear = Color32::from_rgba_unmultiplied(0x12, 0x14, 0x18, 0);
    fade.colored_vertex(Pos2::new(rect.left(), from), clear);
    fade.colored_vertex(Pos2::new(rect.right(), from), clear);
    fade.colored_vertex(rect.right_bottom(), theme::BACKGROUND);
    fade.colored_vertex(rect.left_bottom(), theme::BACKGROUND);
    fade.add_triangle(0, 1, 2);
    fade.add_triangle(0, 2, 3);
    painter.add(fade);
}
