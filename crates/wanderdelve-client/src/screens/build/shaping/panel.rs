//! Beside an object being shaped: the handles, its pieces, the points it shines from, and what's
//! picked.
use super::super::{
    drawing::{Picture, amount},
    json,
};
use super::{Key, Mode, Part, SNAP_DEG, SNAP_FT, Shaping, Value};
use crate::{
    look::{color_of, hex_of},
    theme,
};
use wanderdelve_edit::{
    object_parts::{
        LEAST_FT, MOST_LIGHTS, MOST_PIECES, add_light_point, add_piece, copy_piece, light_points,
        palette_place, piece_count, resize,
    },
    plan_walls::number,
};
use wanderdelve_render::objects::primitives::TYPES;

pub(super) const MODES: [(Mode, &str, Key); 3] = [
    (Mode::Move, "Move (G)", Key::G),
    (Mode::Turn, "Turn (R)", Key::R),
    (Mode::Size, "Size (S)", Key::S),
];
/// How far from the middle something can be put, and how big it can be, feet.
const FAR_FT: f64 = 128.;
const NEW_COLOR: &str = "#a08060";

/// A colour of the palette as a button. Gives whether it's clicked.
pub(in super::super) fn swatch(ui: &mut egui::Ui, color: &str, name: &str, lit: bool) -> bool {
    let edge = if lit {
        egui::Stroke::new(2., egui::Color32::WHITE)
    } else {
        egui::Stroke::new(1., egui::Color32::BLACK)
    };
    let button = egui::Button::new("")
        .fill(color_of(color))
        .stroke(edge)
        .min_size(egui::Vec2::splat(22.));
    let r = ui.add(button).on_hover_text(name);
    let label = name.to_owned();
    r.widget_info(move || egui::WidgetInfo::selected(egui::Role::RadioButton, true, lit, &label));
    r.clicked()
}

/// Three numbers on a line. Gives what they're changed to.
fn three(
    ui: &mut egui::Ui,
    names: [&str; 3],
    held: [f64; 3],
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> Option<[f64; 3]> {
    let mut now = held;
    ui.horizontal_wrapped(|ui| {
        for (name, n) in names.into_iter().zip(&mut now) {
            if let Some(to) = amount(ui, name, *n, range.clone(), unit) {
                *n = to;
            }
        }
    });
    (now != held).then_some(now)
}

/// A piece in a word or two, with its size.
fn called(k: usize, p: &Value) -> String {
    let size = [0, 1, 2].map(|a| format!("{}", p["size"][a].as_f64().unwrap_or_default()));
    let hole = if p["cut"] == true { "hole, " } else { "" };
    format!(
        "{}. {hole}{} {}",
        k + 1,
        p["type"].as_str().unwrap_or_default(),
        size.join(" × ")
    )
}

impl Shaping {
    pub(super) fn panel(&mut self, ui: &mut egui::Ui, info: &Value, o: &mut Value, images: &[Picture]) {
        ui.label(format!(
            "{} of {MOST_PIECES} pieces, {} triangles, {} solid parts",
            piece_count(o),
            info["triangles"],
            info["parts"]
        ));
        for why in self.wrong.iter().chain(&self.note) {
            ui.colored_label(egui::Color32::LIGHT_RED, why);
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (mode, name, _) in MODES {
                ui.selectable_value(&mut self.doing, mode, name);
            }
        });
        ui.label(theme::muted(match self.doing {
            Mode::Move => {
                "Click a piece to pick it. Drag an arrow to move it along, or the piece to slide it."
            }
            Mode::Turn => "Drag a ring to turn the piece about it.",
            Mode::Size => "Drag a square to take that side out, or the middle to size all of it.",
        }));
        ui.checkbox(&mut self.snap, "Snap")
            .on_hover_text(format!("To {SNAP_FT} ft and {SNAP_DEG} degrees"));
        ui.checkbox(&mut self.level, "Along the object's axes")
            .on_hover_text("Moves and turns a turned piece by the object's axes, not its own");
        ui.separator();
        self.adding(ui, o);
        self.parts_list(ui, o);
        ui.separator();
        match self.picked.filter(|part| part.place(o).is_some()) {
            Some(Part::Piece(k)) => self.piece_panel(ui, o, k, images),
            Some(Part::Light(k)) => self.light_panel(ui, o, k),
            None => {
                ui.label(theme::muted("Nothing picked."));
            }
        }
    }

    fn adding(&mut self, ui: &mut egui::Ui, o: &mut Value) {
        let room = piece_count(o) < MOST_PIECES;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("Add a piece", |ui| {
                    for kind in TYPES {
                        if ui.button(kind).clicked() {
                            let color = match self.picked {
                                Some(Part::Piece(k)) => o["pieces"][k]["color"].as_u64(),
                                _ => None,
                            };
                            let added = add_piece(o, kind, color.unwrap_or_default());
                            self.picked = added.map(Part::Piece);
                            ui.close();
                        }
                    }
                });
            });
            let lights = light_points(o).len();
            if lights == 0 && ui.button("Add a light").clicked() {
                let top = o["height"].as_f64().unwrap_or(1.);
                o["light"] = json!({"color": "#ffb86b", "motion": "steady", "radius": 30, "strength": 1,
                    "at": [0, number((top * 90.).round() / 100.), 0]});
                self.picked = Some(Part::Light(0));
            }
        });
    }

    fn parts_list(&mut self, ui: &mut egui::Ui, o: &Value) {
        let pieces = o["pieces"].as_array().into_iter().flatten().enumerate();
        let mut parts: Vec<(Part, String)> = pieces.map(|(k, p)| (Part::Piece(k), called(k, p))).collect();
        let lights = light_points(o).len();
        parts.extend((0..lights).map(|k| (Part::Light(k), format!("Light {}", k + 1))));
        egui::ScrollArea::vertical()
            .id_salt("pieces")
            .max_height(170.)
            .show(ui, |ui| {
                for (part, name) in parts {
                    if ui.selectable_label(self.picked == Some(part), name).clicked() {
                        self.picked = Some(part);
                        (self.note, self.placing) = (None, None);
                    }
                }
            });
    }

    fn piece_panel(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize, images: &[Picture]) {
        let mut p = o["pieces"][k].clone();
        ui.strong(called(k, &p));
        let kind = p["type"].as_str().unwrap_or_default().to_owned();
        let plain = TYPES.contains(&kind.as_str());
        // One with a shape of its own can't be made into another.
        if plain {
            let mut now = kind.clone();
            egui::ComboBox::from_label("Shape")
                .selected_text(&kind)
                .show_ui(ui, |ui| {
                    for ty in TYPES {
                        ui.selectable_value(&mut now, ty.to_owned(), ty);
                    }
                });
            if now != kind {
                p["type"] = json!(now);
                if now != "cylinder" {
                    p.as_object_mut().map(|p| p.remove("taper"));
                }
                if now == "roundedBox" {
                    p["radius"] = number((radius_most(&p) * 50.).round() / 100.);
                } else {
                    p.as_object_mut().map(|p| p.remove("radius"));
                }
            }
        }
        if kind == "roundedBox" {
            let most = radius_most(&p);
            let held = p["radius"].as_f64().unwrap_or(0.).min(most);
            let mut radius = held;
            let slider = egui::Slider::new(&mut radius, 0.0..=most)
                .fixed_decimals(2)
                .text("Edges' radius");
            ui.add(slider).on_hover_text(
                "Feet: how far its edges and corners are rounded, at most half its smallest side",
            );
            if radius != held {
                p["radius"] = number((radius * 100.).round() / 100.);
            }
        }
        if kind == "cylinder" {
            let held = p["taper"].as_f64().unwrap_or(1.);
            let mut taper = held;
            let slider = egui::Slider::new(&mut taper, 0.0..=1.)
                .fixed_decimals(2)
                .text("Top's width");
            ui.add(slider).on_hover_text("As a share of its bottom's");
            if taper != held {
                p["taper"] = number((taper * 100.).round() / 100.);
            }
        }
        if plain {
            let mut cut = p["cut"] == true;
            let r = ui.checkbox(&mut cut, "Hole");
            if r.on_hover_text("Takes this piece out of the others, its colour on the hole's sides")
                .changed()
            {
                match cut {
                    true => p["cut"] = json!(true),
                    false => drop(p.as_object_mut().map(|p| p.remove("cut"))),
                }
            }
        }
        if plain && p["cut"] != true {
            for (field, label, hover) in [
                (
                    "ground",
                    "Ground",
                    "Drawn as the ground or floor beneath wherever it's put, as a mound or a rock's foot",
                ),
                (
                    "mark",
                    "Mark",
                    "Lies on the ground or floor beneath, its colour fading out into it toward its edge, as a stain",
                ),
            ] {
                let mut on = p[field] == true;
                if ui.checkbox(&mut on, label).on_hover_text(hover).changed() {
                    match on {
                        true => p[field] = json!(true),
                        false => drop(p.as_object_mut().map(|p| p.remove(field))),
                    }
                }
            }
            if p["ground"] != true && p["mark"] != true {
                let held = p["blend"].as_f64();
                let mut on = held.is_some();
                let hover = "Keeps its colour but fades into the ground or floor beneath near its foot, as a heap rising out of it";
                if ui.checkbox(&mut on, "Blend in").on_hover_text(hover).changed() {
                    match on {
                        true => p["blend"] = json!(0.5),
                        false => drop(p.as_object_mut().map(|p| p.remove("blend"))),
                    }
                }
                if let Some(held) = held.filter(|_| on) {
                    let mut feet = held;
                    let slider = egui::Slider::new(&mut feet, 0.1..=3.)
                        .fixed_decimals(1)
                        .text("Blend height");
                    ui.add(slider)
                        .on_hover_text("Feet above where it meets the surface");
                    if feet != held {
                        p["blend"] = number((feet * 10.).round() / 10.);
                    }
                }
            }
        }
        if p["cut"] != true && p["ground"] != true && (plain || ["tubes", "cards"].contains(&kind.as_str())) {
            let held = p["glow"].as_f64().unwrap_or(0.0);
            let mut glow = held;
            let slider = egui::Slider::new(&mut glow, 0.0..=1.)
                .fixed_decimals(2)
                .text("Glow");
            ui.add(slider).on_hover_text(
                "How much it shines by itself, by day, by night or in a cave, as coals or a lamp's glass",
            );
            if glow != held {
                match glow > 0.0 {
                    true => p["glow"] = number((glow * 100.).round() / 100.),
                    false => drop(p.as_object_mut().map(|p| p.remove("glow"))),
                }
            }
        }
        if p["cut"] != true && (plain || ["tubes", "cards"].contains(&kind.as_str())) {
            let mut blocks = p["blocks"] != false;
            let r = ui.checkbox(&mut blocks, "In the way");
            if r.on_hover_text("Stops you and blocks sight, as a banner or vines don't")
                .changed()
            {
                match blocks {
                    true => drop(p.as_object_mut().map(|p| p.remove("blocks"))),
                    false => p["blocks"] = json!(false),
                }
            }
        }
        self.numbers(ui, o, k, &mut p);
        o["pieces"][k] = p;
        self.colours(ui, o, k);
        ui.horizontal(|ui| {
            let room = piece_count(o) < MOST_PIECES;
            if ui.add_enabled(room, egui::Button::new("Copy")).clicked() {
                self.picked = copy_piece(o, k).map(Part::Piece);
            }
            if ui.button("Take out").clicked() {
                self.take_out(o);
            }
        });
        // It may have just gone.
        if self.picked == Some(Part::Piece(k)) && k < piece_count(o) {
            self.wearing(ui, o, k, images);
        }
    }

    /// Where a piece is, how it's turned and how big it is, as numbers.
    fn numbers(&mut self, ui: &mut egui::Ui, o: &Value, k: usize, p: &mut Value) {
        let of = |p: &Value, key: &str| [0, 1, 2].map(|a| p[key][a].as_f64().unwrap_or_default());
        let mut whole = o.clone();
        let mut changed = false;
        ui.label("Middle, east, up and south");
        if let Some(at) = three(ui, ["East", "Up", "South"], of(p, "at"), -FAR_FT..=FAR_FT, " ft") {
            Part::Piece(k).move_to(&mut whole, at);
            changed = true;
        }
        ui.label("Size, across, up and along");
        let size = of(p, "size");
        if let Some(size) = three(ui, ["Wide", "Tall", "Deep"], size, LEAST_FT..=2. * FAR_FT, " ft") {
            resize(&mut whole, k, &p.clone(), size, [0., 1., 0.]);
            changed = true;
        }
        ui.label("Turned, round, forward and over");
        if let Some(turn) = three(ui, ["Yaw", "Pitch", "Roll"], of(p, "turn"), -180.0..=180., "°") {
            Part::Piece(k).turn_to(&mut whole, turn);
            changed = true;
        }
        if changed {
            *p = whole["pieces"][k].clone();
        }
    }

    /// The palette to colour piece `k` from, and a new colour for it.
    fn colours(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize) {
        ui.label("Colour");
        let held = o["pieces"][k]["color"].as_u64().unwrap_or_default() as usize;
        let palette: Vec<String> = o["palette"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| s["color"].as_str().unwrap_or_default().to_owned())
            .collect();
        ui.horizontal_wrapped(|ui| {
            for (n, color) in palette.iter().enumerate() {
                if swatch(ui, color, &format!("Colour {}, {color}", n + 1), n == held) {
                    o["pieces"][k]["color"] = json!(n);
                }
            }
            if ui.button("New colour").clicked() {
                self.new_colour(o, k);
            }
        });
        if let Some(color) = palette.get(held) {
            let mut rgb = color_of(color);
            ui.horizontal(|ui| {
                let words = ui.label("Change this colour");
                let r = ui.color_edit_button_srgba(&mut rgb).labelled_by(words.id);
                let r = r.on_hover_text("Everything in this colour changes with it");
                if r.changed() && hex_of(rgb) != color.to_lowercase() {
                    o["palette"][held]["color"] = json!(hex_of(rgb));
                }
            });
        }
    }

    /// Gives piece `k` a colour of its own, a little off the one it had, to be changed.
    fn new_colour(&mut self, o: &mut Value, k: usize) {
        let taken = |o: &Value, color: &str| {
            let all = o["palette"].as_array().into_iter().flatten();
            all.into_iter().any(|s| s["color"] == color)
        };
        let mut rgb = color_of(NEW_COLOR);
        while taken(o, &hex_of(rgb)) {
            rgb = egui::Color32::from_rgb(rgb.r().wrapping_add(16), rgb.g(), rgb.b().wrapping_add(8));
        }
        match palette_place(o, &hex_of(rgb)) {
            Some(n) => o["pieces"][k]["color"] = json!(n),
            None => self.note = Some("The palette's full.".into()),
        }
    }

    fn light_panel(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize) {
        ui.strong(format!("Light {}", k + 1));
        let Some(at) = Part::Light(k).place(o) else { return };
        if let Some(at) = three(ui, ["East", "Up", "South"], at, -FAR_FT..=FAR_FT, " ft") {
            Part::Light(k).move_to(o, at);
        }
        ui.horizontal(|ui| {
            let room = light_points(o).len() < MOST_LIGHTS;
            let another = ui.add_enabled(room, egui::Button::new("Add another"));
            if another
                .on_hover_text("The same light from another place too, as a rack of candles has")
                .clicked()
            {
                self.picked = add_light_point(o, k).map(Part::Light);
            }
            if ui.button("Take out").clicked() {
                self.take_out(o);
            }
        });
        ui.label(theme::muted(
            "Its colour, reach and strength are in the form beside the 3D view.",
        ));
    }
}

/// The most a rounded box's edges can be rounded: half its smallest side.
fn radius_most(p: &Value) -> f64 {
    let sides = (0..3).map(|a| p["size"][a].as_f64().unwrap_or(0.));
    sides.fold(f64::INFINITY, f64::min) / 2.
}
