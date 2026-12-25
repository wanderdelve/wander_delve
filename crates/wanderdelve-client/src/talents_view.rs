//! The Talents window: your specialization as cards, then a row of talent tiles for each tier,
//! lowest level first. Picking one asks the server for the build it makes, and the window shows
//! what the server says back. Away from a rest area only choices not yet made can be made. A note
//! on the screen says how many choices you have yet to make while there are any, and opens the
//! window.

use egui::{Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, vec2};
use wanderdelve_protocol::messages::{BuildFromClient, Character, ClientMessage};
use wanderdelve_rules::combat::{Build, Class, RESTING_ID, SPEC_LEVEL, Talent, remakes};

use crate::hud::Book;
use crate::phone_windows::{OnPhone, Side};
use crate::scene::Scene;
use crate::theme;

const TILE_PX: f32 = 40.0;
const PICKED: Color32 = Color32::from_rgb(0xe8, 0xc0, 0x5a);
pub const REST_LINE: &str =
    "Out of a rest area you can only make choices you haven't made yet. Rest at an inn to change the others.";
const REST_TILE: &str = "You change this only in a rest area.";

/// What a tile shows of a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Yours now.
    Picked,
    /// Yours to pick.
    Open,
    /// It needs another talent above it picked.
    Needs,
    /// Its level is past yours.
    Locked,
    /// Picking it would change a choice you've made, out of a rest area.
    Rest,
}

/// One talent as you see it in its tier.
#[derive(Debug, Clone)]
pub struct Tile<'a> {
    pub talent: &'a Talent,
    pub state: State,
}

/// A tier's talents your specialization can take, with the level it opens at.
#[derive(Debug, Clone)]
pub struct Row<'a> {
    pub tier: String,
    pub level: i64,
    pub tiles: Vec<Tile<'a>>,
}

/// Whether you're in a rest area, holding the status the server puts on you there.
pub fn resting(you: &Character) -> bool {
    you.statuses.iter().any(|s| s.status == RESTING_ID)
}

/// Every tier as someone of this level and allowed build sees it.
pub fn rows<'a>(class: &'a Class, level: i64, build: &Build, resting: bool) -> Vec<Row<'a>> {
    let spec = build.specialization.as_str();
    let mut above = "";
    let mut out = Vec::new();
    for tier in class.tiers() {
        let reached = Class::tier_level(tier) <= level;
        let picked = build.talents.get(tier).map_or("", String::as_str);
        let offered = class.offered(tier, spec, above);
        let tiles = class.talents[tier]
            .iter()
            .filter(|t| t.grants.iter().any(|g| g.spec.is_empty() || g.spec == spec))
            .map(|talent| {
                let state = if talent.id == picked {
                    State::Picked
                } else if !reached {
                    State::Locked
                } else if !offered.iter().any(|t| t.id == talent.id) {
                    State::Needs
                } else if !resting && !picked.is_empty() {
                    State::Rest
                } else {
                    State::Open
                };
                Tile { talent, state }
            })
            .collect();
        out.push(Row {
            tier: tier.clone(),
            level: Class::tier_level(tier),
            tiles,
        });
        above = picked;
    }
    out
}

/// What a specialization's card shows.
pub fn spec_state(build: &Build, level: i64, spec: &str, resting: bool) -> State {
    let to = Build {
        specialization: spec.into(),
        ..build.clone()
    };
    if build.specialization == spec {
        State::Picked
    } else if level < SPEC_LEVEL {
        State::Locked
    } else if !resting && remakes(build, &to) {
        State::Rest
    } else {
        State::Open
    }
}

/// The note saying how many choices you have yet to make, when there are any.
pub fn left_note(scene: &Scene, book: &Book) -> Option<String> {
    let you = scene.you.as_ref()?;
    let class = book.class(&you.class)?;
    match class.picks_left(&scene.build, you.level) {
        0 => None,
        1 => Some("1 choice to make in Talents".into()),
        n => Some(format!("{n} choices to make in Talents")),
    }
}

/// Draws the note above the mail's, or under it on a phone, and says whether it was clicked.
pub fn note(ctx: &egui::Context, screen: egui::Rect, text: &str, phone_right: Option<f32>) -> bool {
    let (pivot, at) = match phone_right {
        Some(right) => (egui::Align2::RIGHT_TOP, egui::pos2(right, screen.top() + 64.0)),
        None => (
            egui::Align2::RIGHT_BOTTOM,
            screen.right_bottom() + egui::vec2(-12.0, -72.0),
        ),
    };
    egui::Area::new(egui::Id::unique("talents to pick"))
        .pivot(pivot)
        .fixed_pos(at)
        .show(ctx, |ui| {
            ui.add(egui::Button::new(egui::RichText::new(text).color(PICKED)).frame(false))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
        })
        .inner
}

/// The window's state between frames.
#[derive(Debug, Default)]
pub struct TalentsWindow {
    pub open: bool,
    /// What the strip at the bottom says: a choice's name and lines.
    shown: Option<(String, Vec<String>)>,
}

impl TalentsWindow {
    /// Draws the window if it's open, giving the build to ask for when you pick something.
    pub fn show(&mut self, ctx: &egui::Context, scene: &Scene, book: &Book) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if !self.open {
            return send;
        }
        let Some(you) = scene.you.as_ref() else {
            return send;
        };
        let mut open = true;
        egui::Window::new("Talents")
            .open(&mut open)
            .default_size([520.0, 480.0])
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| match book.class(&you.class) {
                Some(class) => self.contents(ui, class, you, &scene.build, book, &mut send),
                None => {
                    ui.label(theme::muted("Pick a class first."));
                }
            });
        self.open = open;
        send
    }

    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        class: &Class,
        you: &Character,
        build: &Build,
        book: &Book,
        send: &mut Vec<ClientMessage>,
    ) {
        let level = you.level;
        let build = class.allowed(build, level);
        let resting = resting(you);
        let made = !build.specialization.is_empty() || !build.talents.is_empty();
        let mut ask = |want: Build| {
            let b = class.allowed(&want, level);
            send.push(ClientMessage::Build(BuildFromClient {
                ask: 0,
                specialization: b.specialization,
                talents: b.talents,
            }));
        };
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            if !resting && made {
                ui.label(theme::muted(REST_LINE));
            }
            if !class.specializations.is_empty() {
                ui.label(theme::section("Specialization"));
                ui.horizontal_wrapped(|ui| {
                    for spec in &class.specializations {
                        let state = spec_state(&build, level, &spec.id, resting);
                        let icon = (!spec.status.is_empty()).then_some(spec.status.as_str());
                        let icon = icon.or(spec.abilities.first().map(String::as_str)).unwrap_or("");
                        let tile = tile(ui, book, &class.id, icon, &spec.name, state);
                        let mut lines = vec![spec.description.clone()];
                        match state {
                            State::Locked => lines.push(format!("You choose at level {SPEC_LEVEL}.")),
                            State::Rest => lines.push(REST_TILE.into()),
                            _ => {}
                        }
                        if tile.hovered() {
                            self.shown = Some((spec.name.clone(), lines));
                        }
                        if tile.clicked() && state == State::Open {
                            ask(Build {
                                specialization: spec.id.clone(),
                                ..build.clone()
                            });
                        }
                    }
                });
                ui.add_space(8.0);
            }
            ui.label(theme::section("Talents"));
            let rows = rows(class, level, &build, resting);
            if rows.is_empty() {
                ui.label(theme::muted("Your class has no talents."));
            }
            for row in rows {
                ui.horizontal(|ui| {
                    let reached = row.level <= level;
                    let at = format!("{:>2}", row.level);
                    ui.add_sized(
                        [28.0, TILE_PX],
                        egui::Label::new(if reached {
                            egui::RichText::new(at)
                        } else {
                            theme::muted(at)
                        }),
                    );
                    for Tile { talent, state } in row.tiles {
                        let icon = talent
                            .grants
                            .iter()
                            .map(|g| {
                                if g.ability.is_empty() {
                                    &g.status
                                } else {
                                    &g.ability
                                }
                            })
                            .next()
                            .map_or("", String::as_str);
                        let name = if talent.name.is_empty() {
                            &talent.id
                        } else {
                            &talent.name
                        };
                        let tile = tile(ui, book, &class.id, icon, name, state);
                        let mut lines = vec![talent.said_for(&build.specialization)];
                        if !talent.requires.is_empty() {
                            let above = class.talents.values().flatten().find(|t| t.id == talent.requires);
                            let needed = above.map_or(&talent.requires, |t| &t.name);
                            lines.push(format!("Needs {needed} above it."));
                        }
                        match state {
                            State::Locked => lines.push(format!("Opens at level {}.", row.level)),
                            State::Rest => lines.push(REST_TILE.into()),
                            _ => {}
                        }
                        if tile.hovered() {
                            self.shown = Some((name.clone(), lines));
                        }
                        if tile.clicked() && state == State::Open {
                            let mut want = build.clone();
                            want.talents.insert(row.tier.clone(), talent.id.clone());
                            ask(want);
                        }
                    }
                });
            }
        });
        // What you point at shows under the choices, clear of their scrolling.
        ui.separator();
        match &self.shown {
            Some((name, lines)) => {
                ui.label(egui::RichText::new(name).strong());
                for line in lines.iter().filter(|l| !l.is_empty()) {
                    ui.label(line);
                }
            }
            None => {
                ui.label(theme::muted("Point at something to see what it does."));
            }
        }
    }
}

/// One choice's tile, its icon or letters over its name, drawn as its state says.
fn tile(ui: &mut egui::Ui, book: &Book, class: &str, icon: &str, name: &str, state: State) -> egui::Response {
    let width = 84.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, TILE_PX + 30.0), Sense::click());
    let picks = state == State::Open;
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::Button, picks || state == State::Picked, name);
        info.selected = Some(state == State::Picked);
        info
    });
    let painter = ui.painter();
    let square = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + TILE_PX / 2.0),
        vec2(TILE_PX, TILE_PX),
    );
    painter.rect_filled(
        square,
        CornerRadius::same(4),
        Color32::from_rgba_premultiplied(17, 15, 20, 217),
    );
    let (image, tint) = book.icon(class, icon);
    let letters = crate::hud::initials(name);
    let faded = matches!(state, State::Locked | State::Needs | State::Rest);
    let ink = if faded {
        Color32::from_gray(0x77)
    } else {
        Color32::from_gray(0xee)
    };
    crate::icons::paint_or_letters(
        painter,
        square,
        &image,
        tint,
        &letters,
        FontId::proportional(14.0),
        ink,
    );
    if faded {
        painter.rect_filled(square, CornerRadius::same(4), Color32::from_black_alpha(140));
    }
    let stroke = match state {
        State::Picked => Stroke::new(2.0, PICKED),
        State::Open if response.hovered() => Stroke::new(1.5, Color32::from_gray(0xdd)),
        _ => Stroke::new(1.0, Color32::from_gray(89)),
    };
    painter.rect_stroke(square, CornerRadius::same(4), stroke, StrokeKind::Inside);
    let text = egui::Rect::from_min_max(egui::pos2(rect.left(), square.bottom() + 2.0), rect.max);
    let galley = painter.layout(
        name.to_string(),
        FontId::proportional(11.0),
        if faded {
            Color32::from_gray(0x88)
        } else {
            Color32::from_gray(0xdd)
        },
        width,
    );
    painter.galley(
        egui::pos2(text.center().x - galley.size().x / 2.0, text.top()),
        galley,
        Color32::WHITE,
    );
    if picks {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
