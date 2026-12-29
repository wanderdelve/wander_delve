//! The cave panel's regions: parts of the cave you're in drawn in a theme of their own, added round
//! where you are or over the cavern you're in, each changed or taken away from its row.

use serde_json::json;
use wanderdelve_edit::drawn_caves::DrawnCave;

use super::EditScreen;
use super::looks::pick_look;

/// A region's radius where none's been set, feet.
pub(super) const RADIUS_FT: f64 = 30.0;

impl EditScreen {
    pub(super) fn regions_box(&mut self, ui: &mut egui::Ui, cave: &DrawnCave) {
        let net = cave.slug.as_str();
        let [themes, _] = self.looks();
        ui.horizontal_wrapped(|ui| {
            ui.label("Regions");
            let picked = self.caves.region_theme.clone();
            if let Some(to) = pick_look(ui, "drawn in", &themes, picked.as_deref(), "pick a theme", false) {
                self.caves.region_theme = to;
            }
        });
        let theme = self.caves.region_theme.clone();
        ui.horizontal_wrapped(|ui| {
            if self.caves.region_radius <= 0.0 {
                self.caves.region_radius = RADIUS_FT;
            }
            let here = ui
                .add_enabled(theme.is_some(), egui::Button::new("Here"))
                .on_hover_text("Draws the rock round where you are in that theme, as far as the radius");
            let named = ui.label("Radius");
            ui.add(
                egui::DragValue::new(&mut self.caves.region_radius)
                    .range(4.0..=400.0)
                    .suffix(" ft"),
            )
            .labelled_by(named.id);
            let cavern = ui
                .add_enabled(theme.is_some(), egui::Button::new("This cavern"))
                .on_hover_text(
                    "Draws the whole drafted cavern nearest you in that theme, walls, floor and roof",
                );
            let Some(theme) = theme else { return };
            let Some(eye) = self.caves.eye else {
                if here.clicked() || cavern.clicked() {
                    self.caves.say("Fly into the cave to add a region there.");
                }
                return;
            };
            if here.clicked() {
                let op = json!({"op": "caveRegion", "net": net, "theme": theme,
                    "sphere": {"at": eye, "radius": self.caves.region_radius}});
                if let Some(done) = self.do_cave(&op) {
                    self.caves
                        .say(format!("Region {} added.", done["id"].as_str().unwrap_or("")));
                }
            }
            if cavern.clicked() {
                let far = |at: &[f64; 3]| (0..3).map(|i| (at[i] - eye[i]).powi(2)).sum::<f64>();
                let nearest = cave.points.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
                let Some((point, _)) = nearest else {
                    return self.caves.refuse("this cave has no drafted caverns");
                };
                let op = json!({"op": "caveRegion", "net": net, "theme": theme, "cavern": point});
                if let Some(done) = self.do_cave(&op) {
                    self.caves.say(format!(
                        "Region {} covers cavern {point}.",
                        done["id"].as_str().unwrap_or("")
                    ));
                }
            }
        });
        for r in &cave.cave_regions() {
            ui.horizontal_wrapped(|ui| {
                let shape = if r.sphere.is_some() { "sphere" } else { "prism" };
                ui.label(format!("Region {}, a {shape}", r.id));
                if let Some(Some(to)) = pick_look(
                    ui,
                    &format!("{} in", r.id),
                    &themes,
                    Some(&r.theme),
                    "none",
                    false,
                ) {
                    self.do_cave(&json!({"op": "caveRegion", "net": net, "id": r.id, "theme": to}));
                }
                if ui
                    .button("Remove")
                    .on_hover_text("Takes the region away")
                    .clicked()
                {
                    self.do_cave(&json!({"op": "caveRegion", "net": net, "id": r.id, "remove": true}));
                }
            });
        }
    }
}
