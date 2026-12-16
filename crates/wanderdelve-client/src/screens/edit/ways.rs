//! The Find a way tool: a click where to start and another where to go finds the shortest way between
//! them on foot or swimming, over the ground alone. It's searched a little each frame, the ground it
//! reaches tinted as it spreads.

use std::time::{Duration, Instant};

use egui::{Color32, Stroke};
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_edit::walking::{MOST_FT, Search, WalkSearch, Way};
use wanderdelve_render::camera::Camera;
use wanderdelve_render::shapes::Shape;

use super::{EditScreen, Seen, Tool};
use crate::editor::spread::Spread;
use crate::editor::view::View;

const MILE_FT: f64 = 5280.0;
/// The shortest and longest ways it can be asked for, miles.
const MILES: std::ops::RangeInclusive<f64> = 0.25..=5.0;
/// How long it searches each frame, and how many cells between looks at the clock.
const SLICE: Duration = Duration::from_millis(8);
const CELLS: usize = 1000;
/// How often the tint's made again while it spreads, seconds.
const TINT_EVERY_S: f64 = 0.25;
/// The way's points are this far apart at most, feet, to lie over the ground, and this far over it.
const APART_FT: f64 = 16.0;
const LIFT_FT: f64 = 3.0;
const WALKED: Color32 = Color32::WHITE;
const SWUM: Color32 = Color32::from_rgb(61, 240, 255);

/// A search, what it's reached, and the way once it's found.
struct Looking {
    search: WalkSearch,
    spread: Spread,
    /// The tint as last made, and when.
    tint: Vec<Shape>,
    made: Option<f64>,
    /// Whether it's stopped, and the tint and way are as they'll stay.
    done: bool,
    /// The way found, [x, y, z] ft and whether it's swum to there.
    line: Vec<([f64; 3], bool)>,
    /// The ground's edits when it started.
    edits: u64,
}

pub(super) struct Wayfinding {
    from: Option<[f64; 2]>,
    to: Option<[f64; 2]>,
    pub(super) miles: f64,
    looking: Option<Looking>,
}

impl Default for Wayfinding {
    fn default() -> Self {
        Wayfinding {
            from: None,
            to: None,
            miles: MOST_FT / MILE_FT,
            looking: None,
        }
    }
}

/// The way's points near enough together to lie over the ground.
fn laid(way: &Way, terrain: &Terrain) -> Vec<([f64; 3], bool)> {
    let over = |[x, z]: [f64; 2]| {
        let ground = terrain.height_at(x, z).unwrap_or(0.0);
        let y = ground.max(terrain.water_at(x, z).unwrap_or(ground)) + LIFT_FT;
        [x, y, z]
    };
    let mut out: Vec<_> = way
        .points
        .first()
        .map(|p| (over(p.at), p.swum))
        .into_iter()
        .collect();
    for w in way.points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let pieces = ((b.at[0] - a.at[0]).hypot(b.at[1] - a.at[1]) / APART_FT)
            .ceil()
            .max(1.0);
        for n in 1..=pieces as usize {
            let t = n as f64 / pieces;
            let at = [0, 1].map(|k| a.at[k] + (b.at[k] - a.at[k]) * t);
            out.push((over(at), a.swum && b.swum));
        }
    }
    out
}

impl Wayfinding {
    /// Lays the next end at `at`: the start, then the end, then a new start.
    fn click(&mut self, at: [f64; 2], terrain: &Terrain) {
        if self.from.is_some() && self.to.is_none() {
            self.to = Some(at);
            self.search(terrain);
        } else {
            (self.from, self.to, self.looking) = (Some(at), None, None);
        }
    }

    /// Starts looking, from the beginning.
    fn search(&mut self, terrain: &Terrain) {
        let (Some(from), Some(to)) = (self.from, self.to) else {
            return;
        };
        let most = self.miles * MILE_FT;
        self.looking = Some(Looking {
            search: WalkSearch::new(from, to, most),
            spread: Spread::new(most),
            tint: Vec::new(),
            made: None,
            done: false,
            line: Vec::new(),
            edits: terrain.edits(),
        });
    }

    /// Takes away both ends, if either's laid.
    pub(super) fn escape(&mut self) -> bool {
        self.looking = None;
        self.to = None;
        self.from.take().is_some()
    }

    /// Searches on for a little. Gives whether there's more to do.
    fn go_on(&mut self, terrain: &Terrain, now: f64) -> bool {
        let Some(l) = self.looking.as_mut().filter(|l| !l.done) else {
            return false;
        };
        let started = Instant::now();
        while l.search.state == Search::Searching && started.elapsed() < SLICE {
            l.search.step(terrain, CELLS, |r| l.spread.reach(terrain, r));
        }
        l.done = l.search.state != Search::Searching;
        if let Some(way) = &l.search.way {
            l.line = laid(way, terrain);
        }
        if l.done || l.made.is_none_or(|at| now - at >= TINT_EVERY_S) {
            l.tint = l.spread.shapes();
            l.made = Some(now);
        }
        !l.done
    }

    /// How it stands, in words.
    pub(super) fn says(&self) -> String {
        let Some(l) = &self.looking else {
            return match self.from {
                None => "Click where to start.".into(),
                Some(_) => "Click where to go.".into(),
            };
        };
        match l.search.state {
            Search::Searching => format!("Searching: {} cells.", l.search.reached),
            Search::None => format!("No way within {} mi.", self.miles),
            Search::TooFar => "Gave up: it reached too much ground.".into(),
            Search::Found => {
                let way = l.search.way.as_ref().expect("a way found");
                let swum = match way.swum {
                    s if s > 0.0 => format!(", {:.2} mi of it swum", s / MILE_FT),
                    _ => String::new(),
                };
                format!("{:.2} mi on the way{swum}.", way.ft / MILE_FT)
            }
        }
    }
}

impl EditScreen {
    pub(super) fn way_tools(&mut self, ui: &mut egui::Ui) {
        let Some(editing) = &self.editing else { return };
        let terrain = editing.terrain();
        let w = &mut self.ways;
        ui.label("Longest way");
        let longest = ui.add(
            egui::DragValue::new(&mut w.miles)
                .range(MILES)
                .speed(0.05)
                .max_decimals(2)
                .suffix(" mi"),
        );
        let again = ui
            .add_enabled(w.to.is_some(), egui::Button::new("Search again"))
            .on_hover_text("Look again over the ground as it is now");
        if again.clicked() || longest.changed() {
            w.search(terrain);
        }
        if ui
            .add_enabled(w.from.is_some(), egui::Button::new("Clear"))
            .clicked()
        {
            w.escape();
        }
        ui.label(w.says());
        if w.looking.as_ref().is_some_and(|l| l.edits != terrain.edits()) {
            ui.label("The ground's changed since: search again.");
        }
    }

    pub(super) fn way_input(&mut self, pointer: &super::pick::Pointer, hovered: bool) {
        let (Tool::Way, Some(editing)) = (self.brush.tool, &self.editing) else {
            return;
        };
        if pointer.pressed
            && hovered
            && let Some(g) = pointer.ground
        {
            self.ways
                .click([f64::from(g.x), f64::from(g.z)], editing.terrain());
        }
    }

    /// The ground the search has reached, tinted, searching on for a little first.
    pub(super) fn way_shapes(&mut self, ctx: &egui::Context) -> Vec<Shape> {
        let (Tool::Way, Some(editing)) = (self.brush.tool, &self.editing) else {
            return Vec::new();
        };
        if self.ways.go_on(editing.terrain(), ctx.input(|i| i.time)) {
            ctx.request_repaint();
        }
        let tint = self.ways.looking.as_ref().map(|l| l.tint.clone());
        tint.unwrap_or_default()
    }

    /// The way found, and its ends.
    pub(super) fn draw_way(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        let (Tool::Way, Some(editing)) = (self.brush.tool, &self.editing) else {
            return;
        };
        let view = Seen {
            camera,
            rect,
            editing,
        };
        let shown = |[x, y, z]: [f64; 3]| view.screen([x, z], y).map(|s| egui::pos2(s[0], s[1]));
        if let Some(l) = &self.ways.looking {
            let points: Vec<_> = l.line.iter().map(|&(p, swum)| (shown(p), swum)).collect();
            for (px, dark) in [(7.0, true), (4.0, false)] {
                for w in points.windows(2) {
                    let (Some(a), Some(b)) = (w[0].0, w[1].0) else {
                        continue;
                    };
                    let colour = match (dark, w[1].1) {
                        (true, _) => Color32::from_black_alpha(160),
                        (_, true) => SWUM,
                        _ => WALKED,
                    };
                    painter.line_segment([a, b], Stroke::new(px, colour));
                }
            }
        }
        for (name, at) in [("A", self.ways.from), ("B", self.ways.to)] {
            let Some(p) = at.and_then(|at| shown([at[0], view.ground(at) + LIFT_FT, at[1]])) else {
                continue;
            };
            painter.circle(p, 11.0, Color32::from_rgb(40, 42, 54), Stroke::new(2.0, WALKED));
            painter.text(
                p,
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(14.0),
                WALKED,
            );
        }
    }
}
