//! What a piece being shaped wears: images and words laid on its faces, by picking one and clicking
//! a face, and an image tiled over it.
use super::super::{
    drawing::{Picture, amount},
    json, painting, word,
};
use super::{Shaping, Value};
use crate::look::color_of;
use egui::{Color32, Pos2, TextureHandle, TextureOptions};
use std::collections::HashMap;
use wanderdelve_edit::{
    images::GREY_INKS,
    object_faces::{
        Laid, face_at, has_faces, lay_image, move_laid, name_taken, on_a_face, take_off, write_words,
    },
    object_parts::LEAST_FT,
    plan_walls::number,
};
use wanderdelve_render::objects::{images::ink_color, lettering::sign_text};

/// How big an image is shown in the panel, points.
const THUMB_PX: f32 = 44.;
const FAR_FT: f64 = 128.;
const INKS: &str = "abcdefghijklmnopqrstuvwxyz";

/// Something to go on the picked piece's next face clicked.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Placing {
    Image(String),
    Words,
    /// What's there already, by its place in its list.
    Moved(Laid, usize),
}

/// What's asked of an image in the panel: to paint one, or to add one and paint it.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Wanted {
    Paint(String),
    New { kind: &'static str },
}

/// Images as the object being shaped wears them, by id, with the colours each was drawn in.
#[derive(Default)]
pub(super) struct Thumbs(HashMap<String, (Vec<String>, Color32, TextureHandle)>);

impl Thumbs {
    fn get(
        &mut self,
        ctx: &egui::Context,
        p: &Picture,
        colors: &[String],
        under: Color32,
    ) -> egui::load::SizedTexture {
        let kept = self.0.get(&p.id).filter(|t| t.0 == colors && t.1 == under);
        if kept.is_none() {
            let words: Vec<&str> = colors.iter().map(String::as_str).collect();
            let drawn = painting::worn_pixels(&p.image, &words, under);
            let texture = ctx.load_texture(&p.id, drawn, TextureOptions::NEAREST);
            self.0.insert(p.id.clone(), (colors.to_vec(), under, texture));
        }
        egui::load::SizedTexture::new(&self.0[&p.id].2, egui::Vec2::splat(THUMB_PX))
    }
}

/// An ink's colour and what it's called, in an object's colours.
fn inks(colors: &[String]) -> Vec<(char, String, String)> {
    let palette = INKS.chars().zip(colors);
    let greys = GREY_INKS.bytes().map(|ink| {
        let [r, g, b] = ink_color(ink, &[]);
        (char::from(ink), format!("#{r:02x}{g:02x}{b:02x}"))
    });
    let all = palette.map(|(ink, color)| (ink, color.clone())).chain(greys);
    all.map(|(ink, color)| (ink, format!("In {color}"), color))
        .collect()
}

impl Shaping {
    /// Puts what's being placed on the picked piece's face under `p`. Gives whether anything was
    /// to be, though the piece may have been missed.
    pub(super) fn place_laid(&mut self, shown: &super::Shown, p: Pos2, o: &mut Value) -> bool {
        let (Some(placing), Some(super::Part::Piece(k))) = (&self.placing, self.picked) else {
            return false;
        };
        let (from, way) = super::sight(shown, p);
        let Some(seen) = face_at(o, k, from, way) else {
            return true;
        };
        match placing {
            Placing::Image(image) => drop(lay_image(o, k, image, &seen)),
            Placing::Words => drop(write_words(o, k, &seen)),
            Placing::Moved(what, n) => move_laid(o, k, *what, *n, &seen),
        }
        self.placing = None;
        true
    }

    /// The images and words on piece `k`, and ones to put there.
    pub(super) fn wearing(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize, all: &[Picture]) {
        let colors = painting::colors(o);
        let p = &o["pieces"][k];
        let place = p["color"].as_u64().unwrap_or_default() as usize;
        let under = colors.get(place).map_or(Color32::GRAY, |c| color_of(c));
        if has_faces(p) {
            ui.separator();
            self.laid_images(ui, o, k, all, &colors, under);
            ui.separator();
            self.laid_words(ui, o, k, &colors);
            if self.placing.is_some() {
                ui.colored_label(super::PICKED, "Click a face of this piece to put it there.");
                if ui.button("Never mind").clicked() {
                    self.placing = None;
                }
            }
        }
        let p = &o["pieces"][k];
        let tubes = p["type"] == "tubes" && p.get("bark").is_none();
        if has_faces(p) || tubes {
            ui.separator();
            self.tiled(ui, o, k, all, &colors, under);
        }
    }

    /// Images of `kind` to pick from. Gives the one picked.
    fn pick_image(
        &mut self,
        ui: &mut egui::Ui,
        (title, kind): (&str, &'static str),
        all: &[Picture],
        colors: &[String],
        under: Color32,
    ) -> Option<String> {
        let mut picked = None;
        ui.menu_button(title, |ui| {
            ui.set_max_width(260.);
            egui::ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for image in all.iter().filter(|i| i.image.kind == kind) {
                        let texture = self.thumbs.get(ui.ctx(), image, colors, under);
                        let r = ui.add(egui::Button::image(texture)).on_hover_text(&image.name);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &image.name));
                        if r.clicked() {
                            picked = Some(image.id.clone());
                            ui.close();
                        }
                    }
                });
                if ui.button("New image…").clicked() {
                    self.wanted = Some(Wanted::New { kind });
                    ui.close();
                }
            });
        });
        picked
    }

    /// An image's picture and name, and a button to paint it, where it's this package's.
    fn pictured(&mut self, ui: &mut egui::Ui, id: &str, all: &[Picture], colors: &[String], under: Color32) {
        let Some(image) = all.iter().find(|i| i.id == id) else {
            ui.colored_label(Color32::LIGHT_RED, format!("There's no image {id}."));
            return;
        };
        let texture = self.thumbs.get(ui.ctx(), image, colors, under);
        ui.add(egui::Image::new(texture));
        ui.vertical(|ui| {
            ui.label(&image.name);
            let paint = ui.add_enabled(image.own, egui::Button::new("Paint").small());
            if paint.on_disabled_hover_text("It's another package's").clicked() {
                self.wanted = Some(Wanted::Paint(id.to_owned()));
            }
        });
    }

    fn laid_images(
        &mut self,
        ui: &mut egui::Ui,
        o: &mut Value,
        k: usize,
        all: &[Picture],
        colors: &[String],
        under: Color32,
    ) {
        ui.strong("Images on its faces");
        let count = o["pieces"][k]["decals"].as_array().map_or(0, Vec::len);
        for n in 0..count {
            ui.push_id(("decal", n), |ui| {
                let id = word(&o["pieces"][k]["decals"][n], "image").to_owned();
                ui.horizontal(|ui| self.pictured(ui, &id, all, colors, under));
                self.spot(ui, o, k, Laid::Image, n);
            });
        }
        let picked = self.pick_image(ui, ("Put an image on it", "decal"), all, colors, under);
        if let Some(id) = picked {
            self.placing = Some(Placing::Image(id));
        }
    }

    fn laid_words(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize, colors: &[String]) {
        ui.strong("Words on its faces");
        let count = o["pieces"][k]["texts"].as_array().map_or(0, Vec::len);
        for n in 0..count {
            ui.push_id(("text", n), |ui| {
                let held = o["pieces"][k]["texts"][n].clone();
                ui.horizontal(|ui| {
                    let label = ui.label("Says");
                    let mut says = word(&held, "text").to_owned();
                    let typed = egui::TextEdit::singleline(&mut says)
                        .hint_text("letters, digits and - . ! ?")
                        .desired_width(180.);
                    if ui.add(typed).labelled_by(label.id).changed() {
                        // A space being typed stays till there's a word after it.
                        let space = if says.ends_with(' ') { " " } else { "" };
                        o["pieces"][k]["texts"][n]["text"] = json!(format!("{}{space}", sign_text(&says)));
                    }
                });
                ui.horizontal(|ui| {
                    let label = ui.label("Called");
                    let mut name = word(&held, "name").to_owned();
                    let typed = egui::TextEdit::singleline(&mut name).desired_width(180.);
                    let r = ui.add(typed).labelled_by(label.id);
                    let r = r.on_hover_text("What a placement gives its own words by");
                    if r.changed() && !name.trim().is_empty() && !name_taken(o, k, n, &name) {
                        o["pieces"][k]["texts"][n]["name"] = json!(name);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (ink, name, color) in inks(colors) {
                        let lit = word(&held, "ink") == ink.to_string();
                        if super::swatch(ui, &color, &name, lit) {
                            o["pieces"][k]["texts"][n]["ink"] = json!(ink.to_string());
                        }
                    }
                });
                self.spot(ui, o, k, Laid::Words, n);
            });
        }
        if ui.button("Write on it").clicked() {
            self.placing = Some(Placing::Words);
        }
    }

    /// How big something laid on a face is and how it's turned, and buttons to move it and take it
    /// off.
    fn spot(&mut self, ui: &mut egui::Ui, o: &mut Value, k: usize, what: Laid, n: usize) {
        let lost = !on_a_face(o, k, &o["pieces"][k][what.key()][n]);
        let laid = &mut o["pieces"][k][what.key()][n];
        ui.horizontal_wrapped(|ui| {
            for (axis, name) in ["Wide", "Tall"].into_iter().enumerate() {
                let held = laid["size"][axis].as_f64().unwrap_or(1.);
                if let Some(to) = amount(ui, name, held, LEAST_FT..=FAR_FT, " ft") {
                    laid["size"][axis] = number(to);
                }
            }
        });
        let held = laid["turn"].as_f64().unwrap_or_default();
        if let Some(to) = amount(ui, "Turned", held, -180.0..=180., "°") {
            laid["turn"] = number(to);
        }
        if lost {
            ui.colored_label(Color32::LIGHT_RED, "Its face is gone. Move it to another.");
        }
        ui.horizontal(|ui| {
            let moving = Placing::Moved(what, n);
            let lit = self.placing.as_ref() == Some(&moving);
            if ui
                .add(egui::Button::selectable(lit, "Move to another place"))
                .clicked()
            {
                self.placing = Some(moving);
            }
            if ui.button("Take off").clicked() {
                take_off(o, k, what, n);
                self.placing = None;
            }
        });
    }

    fn tiled(
        &mut self,
        ui: &mut egui::Ui,
        o: &mut Value,
        k: usize,
        all: &[Picture],
        colors: &[String],
        under: Color32,
    ) {
        ui.strong("Image repeated all over it");
        if let Some(id) = o["pieces"][k]["tile"]["image"].as_str().map(str::to_owned) {
            ui.horizontal(|ui| self.pictured(ui, &id, all, colors, under));
            let tile = &mut o["pieces"][k]["tile"];
            let held = tile["every"].as_f64().unwrap_or(1.);
            if let Some(to) = amount(ui, "Every", held, LEAST_FT..=FAR_FT, " ft") {
                tile["every"] = number(to);
            }
            let held = tile["jitter"].as_f64().unwrap_or_default();
            let mut jitter = held;
            ui.add(
                egui::Slider::new(&mut jitter, 0.0..=1.)
                    .fixed_decimals(2)
                    .text("Uneven"),
            )
            .on_hover_text("How much lighter or darker each copy may be");
            if jitter != held {
                tile["jitter"] = number((jitter * 100.).round() / 100.);
            }
            if ui.button("Take it off").clicked() {
                o["pieces"][k].as_object_mut().map(|p| p.remove("tile"));
            }
        }
        if let Some(id) = self.pick_image(ui, ("Cover it with an image", "tiled"), all, colors, under) {
            let tile = &mut o["pieces"][k]["tile"];
            if tile.is_object() {
                tile["image"] = json!(id);
            } else {
                *tile = json!({"image": id, "every": 1, "jitter": 0});
            }
        }
    }
}
