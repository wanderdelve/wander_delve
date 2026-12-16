//! An image objects wear, painted pixel by pixel: with a pen, a fill and an eraser, in the colours of
//! an object that wears it and in greys. Each stroke goes in the package as a step.
#[cfg(test)]
mod tests;

use super::{Catalog, Kind, Named, Value, json, word};
use crate::{form, look::color_of, theme};
use egui::{Color32, Key, Modifiers, PointerButton, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use wanderdelve_edit::images::{DECAL_PX, GREY_INKS, KINDS, Pixel, Pixels, TILED_PX, worn};
use wanderdelve_render::objects::images::{Image, ink_color};

/// How many copies of a tiled image its preview shows each way, and how big it is, points.
const COPIES: f32 = 3.;
const PREVIEW_PX: f32 = 216.;
/// What's under a clear pixel where no object says.
const UNDER: Color32 = Color32::from_gray(0x80);
const INKS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
/// How much lighter and darker the checks over a clear pixel are.
const CHECK: f32 = 0.18;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Pen,
    Fill,
    Eraser,
}

const TOOLS: [(Tool, &str, Key); 3] = [
    (Tool::Pen, "Pen (B)", Key::B),
    (Tool::Fill, "Fill (G)", Key::G),
    (Tool::Eraser, "Eraser (E)", Key::E),
];

/// The objects that can wear an image, and the collections it can be in.
type Worn<'a> = (&'a [Named], &'a std::collections::BTreeSet<String>);

/// The object an image is painted for, whose palette its inks name.
#[derive(Debug, Clone, Default, PartialEq)]
struct Wearer {
    id: String,
    colors: Vec<String>,
    /// The colour under the image, as its piece is.
    under: Option<Color32>,
}

impl Wearer {
    /// Object `id`, `o`, as `image` is worn by it.
    fn of(id: &str, o: &Value, image: &str) -> Self {
        let mut pieces = o["pieces"].as_array().into_iter().flatten();
        let colors = colors(o);
        let wearing = pieces.find(|p| worn(&json!({"pieces": [p]})).contains(image));
        let place = wearing.map_or(0, |p| p["color"].as_u64().unwrap_or_default() as usize);
        Self {
            id: id.to_owned(),
            under: colors.get(place).map(|c| color_of(c)),
            colors,
        }
    }
}

/// An object's palette, as its hex colours.
pub(super) fn colors(o: &Value) -> Vec<String> {
    let palette = o["palette"].as_array().into_iter().flatten();
    palette.map(|s| word(s, "color").to_owned()).collect()
}

pub(super) struct Painter {
    tool: Tool,
    ink: u8,
    /// How strong the ink is in quarters, none painting clear.
    opacity: u8,
    /// The image whose wearers were looked for, and the one it's shown on.
    seen: Option<String>,
    wearer: Wearer,
    /// The pixel a stroke's reached, and whether it clears.
    stroke: Option<([i32; 2], bool)>,
    /// What's drawn, and what from.
    shown: Option<(Value, Wearer, TextureHandle, TextureHandle)>,
    note: Option<String>,
    /// The object this was come to from, to go back to, and whether that's been asked for.
    pub from: Option<Named>,
    pub back: bool,
}

impl Default for Painter {
    fn default() -> Self {
        Self {
            tool: Tool::Pen,
            ink: b'7',
            opacity: 4,
            seen: None,
            wearer: Wearer::default(),
            stroke: None,
            shown: None,
            note: None,
            from: None,
            back: false,
        }
    }
}

/// `over` laid on `under`, as strongly as its alpha says.
fn laid(over: &[u8], under: Color32) -> Color32 {
    let part = f32::from(over[3]) / 255.;
    under.lerp_to_gamma(Color32::from_rgb(over[0], over[1], over[2]), part)
}

/// An image's pixels as they're worn, over `under`.
pub(super) fn worn_pixels(image: &Image, colors: &[&str], under: Color32) -> egui::ColorImage {
    let size = image.size();
    let pixels = image.rgba(colors).chunks(4).map(|p| laid(p, under)).collect();
    egui::ColorImage::new([size, size], pixels)
}

/// The same with each pixel four, so a clear one's checked lighter and darker.
fn checked_pixels(image: &Image, colors: &[&str], under: Color32) -> egui::ColorImage {
    let size = image.size();
    let rgba = image.rgba(colors);
    let mut pixels = Vec::with_capacity(size * size * 4);
    for k in 0..size * size * 4 {
        let (x, y) = (k % (size * 2), k / (size * 2));
        let p = &rgba[(y / 2 * size + x / 2) * 4..][..4];
        pixels.push(match (p[3], (x + y) % 2) {
            (0, 0) => under.lerp_to_gamma(Color32::WHITE, CHECK),
            (0, _) => under.lerp_to_gamma(Color32::BLACK, CHECK),
            _ => laid(p, under),
        });
    }
    egui::ColorImage::new([size * 2, size * 2], pixels)
}

/// The image in `v`, as it's drawn.
pub(super) fn image_of(v: &Value) -> Option<Image> {
    serde_json::from_value(json!({"kind": v["kind"], "rows": v["rows"]})).ok()
}

impl Painter {
    /// Has who wears the image looked for again, as after an undo or a change to an object.
    pub fn look_again(&mut self) {
        self.seen = None;
    }

    /// Paints in object `id`'s colours.
    pub fn paint_for(&mut self, c: &Catalog, id: &str, image: &str) {
        if let Ok(o) = c.definition(Kind::Object, id) {
            self.wearer = Wearer::of(id, &Value::Object(o), image);
            self.seen = Some(image.to_owned());
        }
    }

    /// Finds who wears `image`: the one it was shown on if that's still there, or else the first
    /// to wear it.
    fn find_wearer(&mut self, c: &Catalog, image: &str, objects: &[Named]) {
        if self.seen.as_deref() == Some(image) {
            return;
        }
        self.seen = Some(image.to_owned());
        let read = |id: &str| c.definition(Kind::Object, id).map(Value::Object).ok();
        let wears = |id: &str| {
            read(id)
                .filter(|o| worn(o).contains(image))
                .map(|o| (id.to_owned(), o))
        };
        let held = self.wearer.id.clone();
        let first = || objects.iter().find_map(|o| wears(&o.id));
        let found = wears(&held)
            .or_else(first)
            .or_else(|| Some((held.clone(), read(&held)?)));
        self.wearer = found.map_or_else(Wearer::default, |(id, o)| Wearer::of(&id, &o, image));
    }

    /// Escape lets go of a stroke. Gives whether there was one.
    pub fn escape(&mut self) -> bool {
        self.stroke.take().is_some()
    }

    /// The pixel the pen leaves.
    fn pixel(&self, clears: bool) -> Option<Pixel> {
        (!clears && self.tool != Tool::Eraser && self.opacity > 0).then_some(Pixel {
            ink: self.ink,
            opacity: self.opacity,
        })
    }

    /// The image to paint and what it's painted with, in all the room there is.
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        c: &Catalog,
        id: &str,
        v: &mut Value,
        (objects, collections): Worn<'_>,
    ) {
        self.find_wearer(c, id, objects);
        if !ui.ctx().egui_wants_keyboard_input() {
            for (tool, _, key) in TOOLS {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    self.tool = tool;
                }
            }
        }
        ui.horizontal_top(|ui| {
            let room = vec2(ui.available_width() - 300., ui.available_height() - 24.);
            let side = room.min_elem().clamp(256., 1024.);
            ui.vertical(|ui| {
                let (rect, r) =
                    ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click_and_drag());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Image"));
                self.paint(&r, rect, v);
                self.show(ui, rect, v);
                ui.label(theme::muted(
                    "Drag to paint, or with the right button to clear. The checks are clear pixels.",
                ));
            });
            ui.add_space(8.);
            egui::ScrollArea::vertical().id_salt("painting").show(ui, |ui| {
                ui.vertical(|ui| self.panel(ui, c, id, v, (objects, collections)));
            });
        });
    }

    fn paint(&mut self, r: &egui::Response, rect: Rect, v: &mut Value) {
        let Some(mut pixels) = Pixels::of(v) else { return };
        let size = pixels.size() as f32;
        let at = |p: Pos2| {
            let part = (p - rect.min) / rect.size() * size;
            [part.x.floor() as i32, part.y.floor() as i32]
        };
        let (begun, now) = r
            .ctx
            .input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let button = |b| r.ctx.input(|i| i.pointer.button_down(b));
        let clears = button(PointerButton::Secondary);
        if !(button(PointerButton::Primary) || clears) {
            self.stroke = None;
            return;
        }
        let Some(p) = now.filter(|_| r.is_pointer_button_down_on()) else {
            return;
        };
        let to = at(p);
        if begun && self.stroke.is_none() {
            self.stroke = Some((to, clears));
            if let (Tool::Fill, false, true) = (self.tool, clears, rect.contains(p)) {
                let most = pixels.size() - 1;
                pixels.fill(to.map(|k| (k.max(0) as usize).min(most)), self.pixel(false));
                v["rows"] = pixels.rows();
                return;
            }
        }
        let Some((from, clears)) = self.stroke else { return };
        if self.tool != Tool::Fill || clears {
            pixels.line(from, to, self.pixel(clears));
            v["rows"] = pixels.rows();
        }
        self.stroke = Some((to, clears));
    }

    /// The image with its pixels big enough to hit, and lines between them.
    fn show(&mut self, ui: &egui::Ui, rect: Rect, v: &Value) {
        let Some(image) = image_of(v) else { return };
        let as_drawn = |s: &(Value, Wearer, _, _)| s.0 == v["rows"] && s.1 == self.wearer;
        if !self.shown.as_ref().is_some_and(as_drawn) {
            let colors: Vec<&str> = self.wearer.colors.iter().map(String::as_str).collect();
            let under = self.wearer.under.unwrap_or(UNDER);
            let load = |name: &str, image, how| ui.ctx().load_texture(name, image, how);
            self.shown = Some((
                v["rows"].clone(),
                self.wearer.clone(),
                load(
                    "painted",
                    checked_pixels(&image, &colors, under),
                    TextureOptions::NEAREST,
                ),
                load(
                    "worn",
                    worn_pixels(&image, &colors, under),
                    TextureOptions::NEAREST_REPEAT,
                ),
            ));
        }
        let Some((_, _, painted, _)) = &self.shown else {
            return;
        };
        let all = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        ui.painter().image(painted.id(), rect, all, Color32::WHITE);
        let cell = rect.width() / image.size() as f32;
        let line = egui::Stroke::new(1., Color32::from_black_alpha(38));
        for k in 1..image.size() {
            let along = cell * k as f32;
            ui.painter().vline(rect.left() + along, rect.y_range(), line);
            ui.painter().hline(rect.x_range(), rect.top() + along, line);
        }
    }

    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        c: &Catalog,
        id: &str,
        v: &mut Value,
        (objects, collections): Worn<'_>,
    ) {
        if let Some(from) = &self.from
            && ui.button(format!("Back to {}", from.name)).clicked()
        {
            self.back = true;
        }
        ui.horizontal_wrapped(|ui| {
            for (tool, name, _) in TOOLS {
                ui.selectable_value(&mut self.tool, tool, name);
            }
        });
        self.inks(ui, c, id, objects);
        ui.label("Opacity");
        ui.horizontal_wrapped(|ui| {
            for quarters in 0..=4 {
                ui.selectable_value(&mut self.opacity, quarters, format!("{}%", quarters * 25));
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Clear it all").clicked()
                && let Some(p) = Pixels::of(v)
            {
                v["rows"] = Pixels::clear(p.size()).rows();
            }
            if ui
                .button("Import a picture…")
                .on_hover_text("Each pixel in the nearest of these inks")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("A picture to paint over this image")
                    .add_filter("Pictures", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                self.note = self.import(v, &path).err();
            }
        });
        if let Some(why) = &self.note {
            ui.colored_label(Color32::LIGHT_RED, why);
        }
        if v["kind"] == "tiled"
            && let Some((_, _, _, worn)) = &self.shown
        {
            ui.label("Repeated");
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(PREVIEW_PX), egui::Sense::hover());
            let copies = Rect::from_min_max(Pos2::ZERO, pos2(COPIES, COPIES));
            ui.painter().image(worn.id(), rect, copies, Color32::WHITE);
        }
        ui.separator();
        self.shape(ui, v);
        super::gallery::pick_collection(ui, v, collections);
        let fields = [form::text("name"), form::words("tags"), form::area("notes")];
        if let Some(v) = v.as_object_mut() {
            form::draw(ui, ui.scope_id().with("identity"), &fields, v);
        }
    }

    /// Whether it's a decal or tiled, and how many pixels it has.
    fn shape(&mut self, ui: &mut egui::Ui, v: &mut Value) {
        let Some(pixels) = Pixels::of(v) else { return };
        let was = (word(v, "kind").to_owned(), pixels.size());
        let mut now = was.clone();
        let words = |kind: &str| match kind {
            "tiled" => "Tiled, repeated over a piece",
            _ => "Decal, laid on one face",
        };
        egui::ComboBox::from_label("Kind")
            .selected_text(words(&now.0))
            .show_ui(ui, |ui| {
                for kind in KINDS {
                    ui.selectable_value(&mut now.0, kind.to_owned(), words(kind));
                }
            });
        if now.0 == "tiled" {
            ui.horizontal(|ui| {
                ui.label("Pixels");
                for size in TILED_PX {
                    ui.selectable_value(&mut now.1, size, format!("{size} × {size}"));
                }
            });
        } else {
            now.1 = DECAL_PX;
        }
        if now != was {
            v["kind"] = json!(now.0);
            if now.1 != was.1 {
                v["rows"] = pixels.resized(now.1).rows();
            }
        }
    }

    /// The inks: the colours of an object that wears it, to pick, and the greys.
    fn inks(&mut self, ui: &mut egui::Ui, c: &Catalog, id: &str, objects: &[Named]) {
        let name = |o: &Named| {
            if o.name.is_empty() {
                o.id.clone()
            } else {
                o.name.clone()
            }
        };
        let held = objects.iter().find(|o| o.id == self.wearer.id);
        let mut picked = None;
        egui::ComboBox::from_label("Colours of")
            .selected_text(held.map_or("No object".to_owned(), name))
            .show_ui(ui, |ui| {
                for o in objects {
                    if ui.selectable_label(o.id == self.wearer.id, name(o)).clicked() {
                        picked = Some(o.id.clone());
                    }
                }
            });
        if let Some(object) = picked {
            self.paint_for(c, &object, id);
        }
        let colors: Vec<&str> = self.wearer.colors.iter().map(String::as_str).collect();
        let palette = INKS.iter().zip(&colors);
        let palette: Vec<_> = palette.map(|(ink, c)| (*ink, (*c).to_owned())).collect();
        let grey = |ink: u8| {
            let [r, g, b] = ink_color(ink, &[]);
            format!("#{r:02x}{g:02x}{b:02x}")
        };
        let greys: Vec<_> = GREY_INKS.bytes().map(|ink| (ink, grey(ink))).collect();
        for (what, row) in [("Colour", palette), ("Grey", greys)] {
            ui.horizontal_wrapped(|ui| {
                for (n, (ink, color)) in row.into_iter().enumerate() {
                    let name = format!("{what} {}, {color}", n + 1);
                    if super::shaping::swatch(ui, &color, &name, self.ink == ink) {
                        self.ink = ink;
                        // Picking an ink is to paint with it.
                        if self.tool == Tool::Eraser {
                            self.tool = Tool::Pen;
                        }
                        self.opacity = self.opacity.max(1);
                    }
                }
            });
        }
    }

    /// Paints the picture at `path` over all of the image, fitted to it.
    fn import(&self, v: &mut Value, path: &std::path::Path) -> Result<(), String> {
        let picture = image::open(path).map_err(|e| format!("couldn't read that picture: {e}"))?;
        let size = Pixels::of(v).map_or(DECAL_PX, |p| p.size());
        let filter = image::imageops::FilterType::Triangle;
        let fitted = picture.resize_exact(size as u32, size as u32, filter).to_rgba8();
        let colors: Vec<&str> = self.wearer.colors.iter().map(String::as_str).collect();
        v["rows"] = Pixels::from_rgba(size, fitted.as_raw(), &colors).rows();
        Ok(())
    }
}
