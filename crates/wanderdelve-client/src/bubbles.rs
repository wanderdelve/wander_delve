//! Speech bubbles: what someone says or yells, in a bubble over their head as well as in the log.
//! Each speaker has one at a time, and a new line takes the place of the last. A bubble stays as
//! long as its line takes to read, between `STAYS_S`'s least and most, and fades at the end. It
//! keeps one size on screen, as nameplates do, sits over the speaker's nameplate, and shows as far
//! off as nameplates do.

use std::collections::BTreeMap;

use egui::{Color32, FontId, Painter, Rect, Stroke, pos2, vec2};
use wanderdelve_protocol::messages::ServerMessage;

use crate::hud;
use crate::scene::Scene;

/// The least and most a bubble stays, in seconds.
pub const STAYS_S: [f64; 2] = [5.0, 15.0];
/// How long a character of a line takes to read, in seconds.
const READ_S: f64 = 0.06;
/// A bubble fades over its last this long, in seconds.
const FADE_S: f64 = 0.5;
/// Past this many lines, the rest is cut with an ellipsis.
const MOST_LINES: usize = 5;

/// A line someone said, over their head.
#[derive(Debug, Clone, PartialEq)]
pub struct Bubble {
    pub yell: bool,
    pub text: String,
    /// When it was said, in the scene's seconds.
    pub from: f64,
}

#[derive(Debug, Default)]
pub struct Bubbles {
    pub by: BTreeMap<i64, Bubble>,
}

/// How long a line's bubble stays, in seconds.
pub fn seconds(text: &str) -> f64 {
    (text.chars().count() as f64 * READ_S).clamp(STAYS_S[0], STAYS_S[1])
}

/// A bubble's opacity, `age` seconds into its `seconds`: whole, then fading over its end.
pub fn opacity(age: f64, seconds: f64) -> f32 {
    ((seconds - age) / FADE_S).clamp(0.0, 1.0) as f32
}

impl Bubbles {
    /// Takes in what the server said at `now`. What others say is masked while `filter`'s on;
    /// `you` is your id.
    pub fn hear(&mut self, message: &ServerMessage, you: i64, now: f64, filter: bool) {
        match message {
            ServerMessage::Chat(m) if m.kind == "say" || m.kind == "yell" => {
                let text = if filter && m.id != you {
                    crate::chat_filter::censored(&m.text)
                } else {
                    m.text.clone()
                };
                self.by.insert(
                    m.id,
                    Bubble {
                        yell: m.kind == "yell",
                        text,
                        from: now,
                    },
                );
            }
            ServerMessage::Welcome(_) => self.by.clear(),
            _ => {}
        }
    }

    /// The bubbles still showing at `now`, dropping those run out.
    pub fn at(&mut self, now: f64) -> &BTreeMap<i64, Bubble> {
        self.by.retain(|_, b| now - b.from < seconds(&b.text));
        &self.by
    }
}

/// Draws the bubbles over their speakers' nameplates in `view`, at `now`.
pub fn draw(
    painter: &Painter,
    view: Rect,
    scene: &Scene,
    camera: &wanderdelve_render::Camera,
    bubbles: &mut Bubbles,
    now: f64,
) {
    let name_px = (hud::NAME_SCREEN * view.height()).max(hud::NAME_MIN_PX);
    let text_px = (name_px * 1.15).max(12.0);
    for (id, b) in bubbles.at(now) {
        let Some(c) = scene.unit(*id) else {
            continue;
        };
        let feet = hud::feet_of(scene, c);
        if feet.distance(camera.at) > hud::PLATE_FT {
            continue;
        }
        let Some(at) = hud::on_view(camera, view, feet + glam::Vec3::Y * hud::PLATE_OVER_FT) else {
            continue;
        };
        let alpha = opacity(now - b.from, seconds(&b.text));
        let fill = Color32::from_rgba_unmultiplied(250, 248, 240, (240.0 * alpha) as u8);
        let ink = if b.yell {
            Color32::from_rgb(0xb3, 0x14, 0x0a)
        } else {
            Color32::from_rgb(0x1c, 0x1c, 0x1c)
        }
        .gamma_multiply(alpha);
        let mut job =
            egui::text::LayoutJob::simple(b.text.clone(), FontId::proportional(text_px), ink, text_px * 16.0);
        job.wrap.max_rows = MOST_LINES;
        job.wrap.overflow_character = Some('…');
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        let pad = text_px * 0.5;
        let tail = text_px * 0.5;
        // Its tail's tip sits over the name, clear of a quest mark there.
        let tip = at - vec2(0.0, name_px * 3.2);
        let size = galley.size() + vec2(pad * 2.0, pad * 2.0);
        let rect = Rect::from_min_size(pos2(tip.x - size.x / 2.0, tip.y - tail - size.y), size);
        painter.rect_filled(rect, pad, fill);
        painter.add(egui::Shape::convex_polygon(
            vec![
                pos2(tip.x - tail, rect.bottom()),
                pos2(tip.x + tail, rect.bottom()),
                tip,
            ],
            fill,
            Stroke::NONE,
        ));
        painter.galley(pos2(rect.center().x, rect.top() + pad), galley, ink);
    }
}
