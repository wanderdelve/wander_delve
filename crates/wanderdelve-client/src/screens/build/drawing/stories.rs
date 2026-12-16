//! A plan's floors as a whole, what joins them, and its roofs.
use super::{Drag, Drawing, Lists, Part, Tool, Value, json, number_at, panel};
use crate::theme;
use egui::Painter;
use wanderdelve_edit::{
    plan_hull::{DECK_FT, decks_that_fit, rehull},
    plan_moves::{
        self, Climb, doorways, floor, floor_name, is_ship, new_passage, new_slope, parts_of, rise_snapped,
        slide_floor, slope_dragged, slope_grips, steepness,
    },
    plan_problems::{Problem, dismiss},
    plan_shapes::{moved_piece, outlines, piece_ring},
    plan_stories::{
        ROOFS, add_floor, add_roof, bends, eaves, fit_roofs, has_ridge, make_ground, new_roof, remove_floor,
        restyled, slopes, thickness,
    },
    plan_walls::{Point, number},
};
use wanderdelve_ground::{falls_flat, outline_points};

/// How near a doorway's middle the pointer has to be to pick it for a passage, feet.
const DOORWAY_FT: f64 = 3.;

const CLIMBS: [(Climb, &str); 3] = [
    (Climb::Straight, "Straight"),
    (Climb::Switchback, "Switchback"),
    (Climb::Spiral, "Spiral"),
];
const AMBIENT: [(&str, &str); 4] = [
    ("pitch-dark", "Pitch dark"),
    ("dark", "Dark"),
    ("dim", "Dim"),
    ("lit", "Lit"),
];

fn middle(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}

/// Sets `v[key]`, or leaves it out for an empty choice.
fn set_word(v: &mut Value, key: &str, word: String) {
    if !word.is_empty() {
        v[key] = json!(word);
    } else if let Some(o) = v.as_object_mut() {
        o.remove(key);
    }
}

impl Drawing {
    pub(super) fn add_slope(&mut self, plan: &mut Value, a: Point, b: Point) {
        let (kind, climb) = self.slope;
        let here = self.here(plan);
        match new_slope(plan, &here, a, b, kind, climb) {
            Ok(slope) => {
                let mut at = 0;
                let added = self.change(plan, |plan, _| {
                    at = add_connection(plan, slope);
                    Ok(())
                });
                if added {
                    self.picked = Some(Part::Connection(at));
                }
            }
            Err(why) => self.note = Some(why),
        }
    }

    /// The id of the floor shown.
    pub(super) fn here(&self, plan: &Value) -> String {
        let n = self.index(plan);
        let id = n.and_then(|n| plan["floors"][n]["id"].as_str());
        id.unwrap_or_default().to_owned()
    }

    pub(super) fn move_floor(&mut self, plan: &mut Value, by: [f64; 3], turns: i32) {
        let here = self.here(plan);
        let mut moved = [0.; 3];
        let done = self.change(plan, |plan, _| {
            moved = slide_floor(plan, &here, by, turns);
            Ok(())
        });
        if done {
            self.follow(moved);
        }
    }

    pub(super) fn add_roof(&mut self, plan: &mut Value, outline: Value) {
        let style = self.roof;
        let mut at = 0;
        let added = self.change(plan, |plan, _| {
            let roof = new_roof(plan, outline, style);
            at = add_roof(plan, roof);
            Ok(())
        });
        if added {
            self.picked = Some(Part::Roof(at));
        }
    }

    /// The doorway of any floor nearest `p`: its floor and its middle.
    fn doorway_at(&self, plan: &Value, p: Point) -> Option<(String, Point)> {
        let gap = |m: Point| (m[0] - p[0]).hypot(m[1] - p[1]);
        doorways(plan)
            .into_iter()
            .filter(|d| d.floor.get("passage").is_none() && gap(d.middle) <= DOORWAY_FT)
            .min_by(|a, b| gap(a.middle).total_cmp(&gap(b.middle)))
            .map(|d| (d.floor["id"].as_str().unwrap_or_default().to_owned(), d.middle))
    }

    /// Clicks a doorway for a passage: the first, or one on another floor to join it to.
    pub(super) fn join(&mut self, plan: &mut Value, p: Point) {
        let Some(door) = self.doorway_at(plan, p) else {
            return;
        };
        let Some(from) = self.from.take().filter(|from| from.0 != door.0) else {
            self.from = Some(door);
            return;
        };
        match new_passage(plan, (&from.0, from.1), (&door.0, door.1)) {
            Ok(passage) => {
                let id = passage["id"].clone();
                self.change(plan, |plan, _| {
                    add_connection(plan, passage);
                    Ok(())
                });
                // What it's written out as goes after it, so it's found again by its id.
                let all = plan["connections"].as_array();
                let at = all.and_then(|all| all.iter().position(|c| c["id"] == id));
                self.picked = at.map(Part::Connection);
            }
            Err(why) => self.note = Some(why),
        }
    }

    /// The grip of the picked stairs at `p`.
    pub(super) fn grip_at(&self, plan: &Value, p: Point, reach: f64) -> Option<Drag> {
        let Some(Part::Connection(k)) = self.picked else {
            return None;
        };
        slope_grips(plan, &plan["connections"][k])
            .into_iter()
            .find(|(_, _, [a, b])| {
                let m = middle(*a, *b);
                (m[0] - p[0]).hypot(m[1] - p[1]) <= reach
            })
            .map(|(grip, _, _)| Drag::Grip(k, grip))
    }

    /// What's wrong with connection `k`.
    pub(super) fn trouble_of(&self, k: usize) -> Option<&str> {
        let is = |p: &&Problem| p.part == Some(Part::Connection(k)) && !p.dismissed;
        self.problems.1.iter().find(is).map(|p| p.text.as_str())
    }

    /// What's wrong with the plan, to go to or dismiss.
    pub(super) fn problems_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value) {
        let (gone, open): (Vec<_>, Vec<_>) = self.problems.1.iter().cloned().partition(|p| p.dismissed);
        if gone.is_empty() && open.is_empty() {
            return;
        }
        let title = match open.len() {
            0 => "Nothing wrong but what's dismissed".to_owned(),
            1 => "1 problem".to_owned(),
            n => format!("{n} problems"),
        };
        let tint = if open.is_empty() {
            theme::MUTED
        } else {
            egui::Color32::LIGHT_RED
        };
        let title = egui::RichText::new(title).color(tint);
        egui::CollapsingHeader::new(title)
            .id_salt("problems")
            .show(ui, |ui| {
                for (n, p) in open.iter().chain(&gone).enumerate() {
                    ui.push_id(n, |ui| {
                        let text = egui::RichText::new(&p.text);
                        let text = if p.dismissed {
                            text.color(theme::MUTED)
                        } else {
                            text
                        };
                        if ui.add(egui::Button::new(text).wrap()).clicked() {
                            self.go_to(plan, p);
                        }
                        let action = if p.dismissed {
                            "Bring back"
                        } else {
                            "Not a problem"
                        };
                        if !p.error && ui.small_button(action).clicked() {
                            dismiss(plan, p, !p.dismissed);
                        }
                    });
                }
            });
        ui.separator();
    }

    /// Shows a problem's floor, with what's wrong picked and in the middle of the view.
    fn go_to(&mut self, plan: &Value, p: &Problem) {
        if let Some(id) = p.floor.as_deref().filter(|id| floor(plan, id).is_some()) {
            self.show_floor(id);
        }
        self.take_up(if p.error { Tool::Entrance } else { Tool::Select });
        self.picked = p.part;
        match p.at {
            Some(at) => self.centre = at,
            None => self.scale = None,
        }
    }

    /// Draws the stairs, ramps and drops on floor `n`, the doorways a passage can join, and what's
    /// being moved or drawn of them.
    pub(super) fn paint_joins(&self, painter: &Painter, plan: &Value, n: usize) {
        use super::canvas::{DOOR, DRAWN, PICKED, WAY_IN, WRONG};
        let here = &plan["floors"][n]["id"];
        let at = self.pointer.map(|(_, p)| p);
        let steps = |c: &Value, tint: egui::Color32| {
            let Some(parts) = parts_of(plan, c) else { return };
            self.ring(painter, &outline_points(&parts.footprint), (2., tint));
            for f in &parts.flights {
                let across = [-(f.head[1] - f.foot[1]), f.head[0] - f.foot[0]];
                let l = across[0].hypot(across[1]).max(1e-6);
                let side = across.map(|v| v / l * f.width / 2.);
                let treads = (l / 2.).ceil().max(2.) as usize;
                for k in 1..treads {
                    let m = [0, 1].map(|i| f.foot[i] + (f.head[i] - f.foot[i]) * k as f64 / treads as f64);
                    let ends = [[m[0] - side[0], m[1] - side[1]], [m[0] + side[0], m[1] + side[1]]];
                    self.line(painter, &ends, (1., tint));
                }
                // The way up.
                let (foot, head) = (self.screen(f.foot), self.screen(f.head));
                painter.arrow(foot, (head - foot) * 0.9, (1.5, tint));
            }
        };
        for (k, c) in plan["connections"].as_array().into_iter().flatten().enumerate() {
            let picked = self.picked == Some(Part::Connection(k));
            if c["kind"] == "drop" && c["floor"] == *here {
                for ring in outlines(&json!({"o": [c["outline"]]}), "o") {
                    self.ring(painter, &ring, (2., if picked { PICKED } else { theme::MUTED }));
                }
            }
            if c["lower"] != *here && c["upper"] != *here {
                continue;
            }
            let tint = match (picked, self.trouble_of(k)) {
                (true, _) => PICKED,
                (false, Some(_)) => WRONG,
                _ => theme::TEXT,
            };
            let dragged = match (&self.drag, at) {
                (Some(Drag::Grip(held, grip)), Some(p)) if *held == k => {
                    Some(slope_dragged(plan, c, *grip, p))
                }
                _ => None,
            };
            let c = dragged.as_ref().unwrap_or(c);
            steps(c, tint);
            if picked && self.tool == Tool::Select {
                for (_, _, [a, b]) in slope_grips(plan, c) {
                    self.line(painter, &[a, b], (3., PICKED));
                    self.handle(painter, middle(a, b));
                }
            }
            if dragged.is_some()
                && let Some(deg) = steepness(plan, c)
            {
                self.says(painter, format!("{deg:.0}°"));
            }
        }
        if self.tool == Tool::Passage {
            for f in plan["floors"].as_array().into_iter().flatten() {
                for ring in outlines(f, "areas") {
                    self.ring(painter, &ring, (1., theme::MUTED));
                }
            }
            for d in doorways(plan) {
                if d.floor.get("passage").is_none() {
                    painter.circle_filled(self.screen(d.middle), 5., DOOR);
                }
            }
            if let Some((_, from)) = &self.from {
                painter.circle_filled(self.screen(*from), 7., WAY_IN);
                if let Some((exact, _)) = self.pointer {
                    self.line(painter, &[*from, exact], (2., WAY_IN));
                }
            }
        }
        let Some(p) = at else { return };
        match &self.drag {
            Some(Drag::New(a)) if self.tool == Tool::Stairs => {
                let (kind, climb) = self.slope;
                let here = here.as_str().unwrap_or_default();
                match new_slope(plan, here, *a, p, kind, climb) {
                    Ok(c) => {
                        steps(&c, DRAWN);
                        let deg = steepness(plan, &c).unwrap_or_default();
                        self.says(painter, format!("{deg:.0}°"));
                    }
                    Err(_) => self.line(painter, &[*a, p], (2., WRONG)),
                }
            }
            Some(Drag::Floor(from)) => {
                let by = [p[0] - from[0], p[1] - from[1]];
                for ring in outlines(&plan["floors"][n], "areas") {
                    let moved: Vec<Point> = ring.iter().map(|q| [q[0] + by[0], q[1] + by[1]]).collect();
                    self.ring(painter, &moved, (2., DRAWN));
                }
                self.says(painter, format!("{}, {} ft", by[0], by[1]));
            }
            _ => {}
        }
    }

    /// Draws the plan's roofs from above.
    pub(super) fn paint_roofs(&self, painter: &Painter, plan: &Value) {
        use super::canvas::{DRAWN, PICKED, ROOM};
        for (k, r) in plan["roofs"].as_array().into_iter().flatten().enumerate() {
            let picked = self.picked == Some(Part::Roof(k));
            let mut r = r.clone();
            if let (Some(Drag::Roof(held, from)), Some((_, p))) = (&self.drag, self.pointer)
                && *held == k
            {
                r = moved_piece(&r, [p[0] - from[0], p[1] - from[1]]);
            }
            let tint = if picked { PICKED } else { ROOM };
            for ring in outlines(&json!({"o": [r["outline"]]}), "o") {
                self.ring(painter, &ring, (2.5, tint));
                let m = [0, 1].map(|i| ring.iter().map(|p| p[i]).sum::<f64>() / ring.len() as f64);
                let style = r["style"].as_str().unwrap_or_default();
                if has_ridge(style) {
                    let (s, c) = number_at(&r, "ridge").to_radians().sin_cos();
                    let along = |p: &Point| (p[0] - m[0]) * c + (p[1] - m[1]) * s;
                    let ends = [f64::min, f64::max].map(|most| {
                        let t = ring.iter().map(along).fold(0., most);
                        [m[0] + c * t, m[1] + s * t]
                    });
                    self.line(painter, &ends, (1.5, tint));
                }
                let name = ROOFS
                    .iter()
                    .find(|(id, _)| *id == style)
                    .map_or(style, |(_, name)| name);
                let at = self.screen(m) + egui::vec2(0., 12.);
                let font = egui::FontId::proportional(13.);
                painter.text(at, egui::Align2::CENTER_CENTER, name, font, tint);
            }
        }
        if let (Some(Drag::New(a)), Some((_, p))) = (&self.drag, self.pointer)
            && let Some(piece) = self.new_piece(*a, p)
        {
            self.ring(painter, &piece_ring(&piece).unwrap_or_default(), (2., DRAWN));
            if let Some(size) = super::canvas::size_of(&piece) {
                self.says(painter, size);
            }
        }
    }

    /// The floor shown's own settings, and adding and taking away floors.
    /// A ship's hull: its shape and how big it's built.
    pub(super) fn hull_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, lists: &Lists) {
        let Some(looks) = lists.looks else { return };
        let hulls: Vec<(String, String)> = lists
            .hulls
            .iter()
            .map(|h| (h.id.clone(), h.name.clone()))
            .collect();
        let held = plan["hull"]["shape"].as_str().unwrap_or_default().to_owned();
        let scale = plan["hull"]["scale"].as_f64().unwrap_or(1.);
        let mut next = panel::pick(ui, "Hull", &held, &hulls).map(|shape| (shape, 1.));
        if let Some(hull) = looks.hull(&held, scale) {
            let [lo, hi] = hull.scales();
            if lo < hi
                && let Some(scale) = panel::amount(ui, "Hull scale", scale, lo..=hi, "×")
            {
                next = Some((held, scale));
            }
            if let Some(size) = hull.size() {
                let fit = decks_that_fit(&hull);
                ui.label(theme::muted(format!(
                    "{:.0} ft long, {:.0} ft wide and {:.0} ft deep under the water. Room for {fit} deck{} {DECK_FT} ft apart, cut to the hull.",
                    size.length,
                    size.beam,
                    -size.keel,
                    if fit == 1 { "" } else { "s" }
                )));
            }
        }
        if let Some((shape, scale)) = next
            && self.change(plan, |plan, _| rehull(plan, &shape, scale, looks))
        {
            self.scale = None;
        }
        ui.separator();
    }

    pub(super) fn floor_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, n: usize, lists: &Lists) {
        let here = self.here(plan);
        ui.horizontal_wrapped(|ui| {
            for (name, like) in [("New floor", None), ("Copy this floor", Some(here.as_str()))] {
                if ui.button(name).clicked() {
                    let floors = &plan["floors"];
                    let thick = thickness(plan, &floors[if like.is_some() { n } else { 0 }], lists.looks);
                    let mut id = String::new();
                    let behind = here.clone();
                    let added = self.change(plan, |plan, _| {
                        id = add_floor(plan, like, thick);
                        Ok(())
                    });
                    if added {
                        self.show_floor(&id);
                        self.behind = behind;
                    }
                }
            }
        });
        if self.here(plan) != here {
            return;
        }
        egui::CollapsingHeader::new("This floor").show(ui, |ui| {
            let ship = is_ship(plan);
            let ground = plan["ground"] == here;
            let thick = thickness(plan, &plan["floors"][n], lists.looks);
            let f = &mut plan["floors"][n];
            let mut name = f["name"].as_str().unwrap_or_default().to_owned();
            let label = ui.label("Floor name");
            if ui.text_edit_singleline(&mut name).labelled_by(label.id).changed() {
                set_word(f, "name", name);
            }
            if let Some(high) = panel::feet(ui, "Walls' height", number_at(f, "height"), 1.0..=100.) {
                f["height"] = number(high);
            }
            if let Some(t) = panel::feet(ui, "Thickness", thick, 0.5..=20.) {
                f["thickness"] = number(t);
            }
            panel::pick_named(ui, "Floor theme", f, "theme", "The structure's", &lists.themes);
            panel::pick_word(ui, "Light", f, "ambient", "As it is", &AMBIENT);
            if ground && !ship {
                ui.label(theme::muted(
                    "The ground floor, at 0 ft. Its entrance is the plan's anchor.",
                ));
            } else {
                let y = number_at(&plan["floors"][n], "y");
                if let Some(to) = panel::feet(ui, "Up", y, -200.0..=500.) {
                    plan["floors"][n]["y"] = number(to);
                }
                if ui.button("Sit on what's near").clicked() {
                    plan["floors"][n]["y"] = number(rise_snapped(plan, &here, y, thick));
                }
                if !ground && ui.button("Make it the ground floor").clicked() {
                    let mut moved = [0.; 3];
                    let done = self.change(plan, |plan, _| {
                        moved = make_ground(plan, &here)?;
                        Ok(())
                    });
                    if done {
                        self.follow(moved);
                    }
                }
            }
            ui.horizontal(|ui| {
                for (name, turns) in [("Turn left", -1), ("Turn right", 1)] {
                    if ui.button(name).clicked() {
                        self.move_floor(plan, [0.; 3], turns);
                    }
                }
            });
            if !ground && ui.button("Take this floor away").clicked() {
                let gone = self.change(plan, |plan, _| remove_floor(plan, &here));
                if gone {
                    let ground = plan["ground"].as_str().unwrap_or_default().to_owned();
                    self.show_floor(&ground);
                }
            }
        });
    }

    /// The plan's stairs, ramps, drops and passages, to pick from.
    pub(super) fn joins_panel(&mut self, ui: &mut egui::Ui, plan: &Value) {
        let all = plan["connections"].as_array().map_or(&[][..], Vec::as_slice);
        if all.iter().all(|c| c.get("passage").is_some()) {
            return;
        }
        ui.separator();
        ui.strong("Stairs, ramps and passages");
        for (k, c) in all.iter().enumerate() {
            // A passage's own flight goes with it.
            if c.get("passage").is_some() {
                continue;
            }
            let picked = self.picked == Some(Part::Connection(k));
            if ui
                .push_id(k, |ui| ui.selectable_label(picked, joins(plan, c)))
                .inner
                .clicked()
            {
                let on = c["lower"]
                    .as_str()
                    .or(c["floor"].as_str())
                    .or(c["from"]["floor"].as_str());
                if let Some(on) = on
                    && c["upper"] != self.here(plan)
                {
                    self.show_floor(on);
                }
                self.tool = Tool::Select;
                self.picked = Some(Part::Connection(k));
            }
            if let Some(why) = self.trouble_of(k) {
                ui.colored_label(egui::Color32::LIGHT_RED, why);
            }
        }
    }

    pub(super) fn connection_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value, k: usize) {
        let c = &mut plan["connections"][k];
        ui.strong("Picked join");
        if matches!(c["kind"].as_str(), Some("stairs" | "ramp")) {
            let mut kind = c["kind"].clone();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut kind, json!("stairs"), "As stairs");
                ui.selectable_value(&mut kind, json!("ramp"), "As a ramp");
            });
            if kind != c["kind"] {
                c["kind"] = kind;
                if let Some(o) = c.as_object_mut() {
                    o.remove("steps");
                }
            }
            let mut rail = c["rail"] == true;
            if ui.checkbox(&mut rail, "Rail round its hole").changed() {
                c["rail"] = json!(rail);
            }
            if c["shape"] != "spiral"
                && let Some(wide) = panel::feet(ui, "Width", number_at(c, "width"), 2.0..=100.)
            {
                c["width"] = number(wide);
            }
            if let Some(deg) = steepness(plan, &plan["connections"][k]) {
                let most = plan_moves::STEEPEST_DEG;
                ui.label(format!("Climbs at {deg:.0}°, {most:.0}° at the steepest."));
            }
        }
        if let Some(why) = self.trouble_of(k) {
            ui.colored_label(egui::Color32::LIGHT_RED, why);
        }
    }

    /// What the stairs tool makes.
    pub(super) fn slope_choices(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.slope.0, "stairs", "Stairs");
            ui.selectable_value(&mut self.slope.0, "ramp", "Ramp");
        });
        ui.horizontal_wrapped(|ui| {
            for (climb, name) in CLIMBS {
                ui.selectable_value(&mut self.slope.1, climb, name);
            }
        });
        ui.label(theme::muted(if self.slope.1 == Climb::Spiral {
            "Drag from its middle out to its edge. It climbs to the next floor up."
        } else {
            "Drag its bottom step from side to side. It climbs to the next floor up."
        }));
    }

    pub(super) fn roofs_panel(&mut self, ui: &mut egui::Ui, plan: &mut Value) {
        ui.label(format!("New roofs' eaves are at {} ft.", eaves(plan)));
        let styles = ROOFS.map(|(id, name)| (id.to_owned(), name.to_owned()));
        if let Some(id) = panel::pick(ui, "New roof", self.roof, &styles) {
            self.roof = ROOFS.iter().find(|r| r.0 == id).map_or("gable", |r| r.0);
        }
        if ui.button("Fit to the top floor").clicked() {
            let style = self.roof;
            self.change(plan, |plan, _| fit_roofs(plan, style));
        }
        let Some(Part::Roof(k)) = self.picked else { return };
        let Some(r) = plan["roofs"].get_mut(k) else { return };
        ui.separator();
        ui.strong("Picked roof");
        let style = r["style"].as_str().unwrap_or_default().to_owned();
        if let Some(id) = panel::pick(ui, "Style", &style, &styles) {
            *r = restyled(r, &id);
            return;
        }
        if slopes(&style) || style == "dome" {
            let outline = serde_json::from_value(r["outline"].clone());
            if outline.is_ok_and(|o: Vec<Vec<f64>>| falls_flat(&o)) {
                let why = "It's drawn flat: a sloped roof can't have corners turning in. Draw two that overlap for an L or a T.";
                ui.colored_label(egui::Color32::LIGHT_RED, why);
            }
        }
        let mut numbers = vec![("Eaves", "y", -200.0..=500., " ft")];
        if slopes(&style) {
            numbers.push(("Pitch", "pitch", 5.0..=75., "°"));
        }
        if has_ridge(&style) {
            numbers.push(("Ridge runs at", "ridge", -180.0..=360., "°"));
        }
        numbers.push(("Overhang", "overhang", 0.0..=20., " ft"));
        if style == "gable" {
            numbers.push(("Ends hipped back", "clip", 0.0..=1., ""));
        }
        if bends(&style) {
            numbers.push(("Ridge sags", "sag", 0.0..=20., " ft"));
            let overhang = number_at(r, "overhang");
            numbers.push(("Eaves kick out", "kick", 0.0..=overhang, " ft"));
            if number_at(r, "kick") > 0. {
                numbers.push(("Kicked to", "kickPitch", 0.0..=75., "°"));
            }
        }
        for (name, key, range, unit) in numbers {
            let held = number_at(r, key);
            if let Some(to) = panel::amount(ui, name, held, range, unit) {
                r[key] = number(to);
            }
        }
        if style == "balcony" {
            let edges = [("rail", "Rail"), ("parapet", "Parapet")];
            let held = r["edge"].as_str().unwrap_or("rail").to_owned();
            let edges = edges.map(|(id, name)| (id.to_owned(), name.to_owned()));
            if let Some(id) = panel::pick(ui, "Edge", &held, &edges) {
                r["edge"] = json!(id);
            }
        }
    }
}

/// Adds a connection to a plan. Gives where it is in the list.
fn add_connection(plan: &mut Value, c: Value) -> usize {
    if !plan["connections"].is_array() {
        plan["connections"] = json!([]);
    }
    let Some(all) = plan["connections"].as_array_mut() else {
        return 0;
    };
    all.push(c);
    all.len() - 1
}

/// What a connection joins, in words.
fn joins(plan: &Value, c: &Value) -> String {
    let name = |id: &Value| {
        let id = id.as_str().unwrap_or_default();
        floor(plan, id).map_or(id, floor_name).to_owned()
    };
    match c["kind"].as_str() {
        Some("passage") => format!(
            "Passage from {} to {}",
            name(&c["from"]["floor"]),
            name(&c["to"]["floor"])
        ),
        Some("drop") => format!("Drop through {}", name(&c["floor"])),
        kind => {
            let what = if kind == Some("ramp") { "Ramp" } else { "Stairs" };
            format!("{what} from {} to {}", name(&c["lower"]), name(&c["upper"]))
        }
    }
}
