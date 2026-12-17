//! The cave themes and scores the Land's packages have, read once, and picking one by its title for
//! a cave, a zone or a location.

use wanderdelve_edit::cave_near::Look;
use wanderdelve_edit::music::{Place, SILENCE};

use super::EditScreen;

/// What's read of them, once it's needed.
#[derive(Default)]
pub(super) struct Looks(Option<[Vec<Look>; 2]>);

/// A box to pick one of `looks` in, `now` picked. `unset` is what it says with none, and `silence`
/// offers silence too. Gives what's picked when that changes, None for none.
pub(super) fn pick_look(
    ui: &mut egui::Ui,
    label: &str,
    looks: &[Look],
    now: Option<&str>,
    unset: &str,
    silence: bool,
) -> Option<Option<String>> {
    let title = |name: &str| match looks.iter().find(|l| l.name == name) {
        Some(l) => l.title.clone(),
        None if silence && name == SILENCE => "silence".into(),
        None => name.to_string(),
    };
    let now = now.map(String::from);
    let mut to = now.clone();
    egui::ComboBox::from_label(label)
        .selected_text(now.as_deref().map_or(unset.to_string(), title))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut to, None, unset);
            if silence {
                ui.selectable_value(&mut to, Some(SILENCE.into()), "silence");
            }
            for l in looks {
                ui.selectable_value(&mut to, Some(l.name.clone()), &l.title);
            }
        });
    (to != now).then_some(to)
}

impl EditScreen {
    /// The cave themes the Land's packages have, and their scores.
    pub(super) fn looks(&mut self) -> [Vec<Look>; 2] {
        if self.looks.0.is_none()
            && let Some(editing) = &self.editing
        {
            self.looks.0 = Some(["cave-themes", "scores"].map(|kind| editing.cave_looks(kind)));
        }
        self.looks.0.clone().unwrap_or_default()
    }

    /// The box that picks `place`'s score, `now` its record's. `unset` says whose music it has with
    /// none of its own.
    pub(super) fn music_box(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        place: Place,
        now: Option<&serde_json::Value>,
        unset: &str,
    ) {
        let [_, scores] = self.looks();
        let now = now.and_then(|v| v.as_str());
        if let Some(to) = pick_look(ui, label, &scores, now, unset, true)
            && let Some(editing) = &mut self.editing
        {
            let done = editing.set_music(place, to.as_deref());
            self.keep(done.map_err(|e| format!("That wasn't kept: {e}.")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::caves::tests::{Window, picture, press, window};
    use crate::editor::brush::Tool;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::{Value, json};
    use wanderdelve_edit::Editing;

    fn square(x: f64, side: f64) -> Vec<[f64; 2]> {
        vec![[x, x], [x + side, x], [x + side, x + side], [x, x + side]]
    }

    fn editing(h: &mut Window) -> &mut Editing {
        h.state_mut().0.editing.as_mut().unwrap()
    }

    /// Picks `to` in the box labelled `label`.
    fn choose(h: &mut Window, label: &str, to: &str) {
        press(h, label);
        press(h, to);
    }

    /// The window `builder` makes, its packages holding two scores, with a zone and a location in it,
    /// by id.
    fn with_scores(
        builder: egui_kittest::HarnessBuilder<(super::EditScreen, crate::Shared)>,
    ) -> (tempfile::TempDir, Window, String, String) {
        let (dir, mut h) = window(builder);
        let scores = dir.path().join("installed/bio/assets/scores");
        std::fs::create_dir_all(&scores).unwrap();
        for (id, name) in [("quiet-inn", "Quiet inn"), ("green-vale", "Green vale")] {
            let score = json!({"name": name, "pieces": []});
            std::fs::write(scores.join(format!("{id}.score.json")), score.to_string()).unwrap();
            let meta = json!({"name": name, "file": format!("{id}.score.json")});
            std::fs::write(scores.join(format!("{id}.json")), meta.to_string()).unwrap();
        }
        let installed = dir.path().join("installed");
        editing(&mut h).read_biomes(&[installed]).unwrap();
        let zone = editing(&mut h)
            .add_zone("Glen", &square(100.0, 600.0))
            .unwrap()
            .zone;
        let inn = editing(&mut h)
            .add_location("Inn", &square(300.0, 100.0))
            .unwrap();
        (dir, h, zone.id, inn.id)
    }

    #[test]
    fn a_zones_and_a_locations_music_is_picked_from_the_packages_scores() {
        let (_dir, mut h, zone, inn) = with_scores(Harness::builder());
        h.state_mut().0.brush.tool = Tool::Zone;
        h.state_mut().0.zoning.picked = Some(zone.clone());
        h.run_ok();
        assert!(h.query_by_label("Music").is_some());
        choose(&mut h, "Music", "Green vale");
        let rest = editing(&mut h).zone(&zone).unwrap().rest;
        assert_eq!(rest["score"], "bio:green-vale");

        h.state_mut().0.brush.tool = Tool::Location;
        h.state_mut().0.locating.picked = Some(inn.clone());
        h.run_ok();
        choose(&mut h, "Music", "Quiet inn");
        choose(&mut h, "Music round it", "silence");
        let rest = editing(&mut h).location(&inn).unwrap().rest;
        let scores = [&rest["score"], &rest["regionScore"]];
        assert_eq!(scores, [&json!("bio:quiet-inn"), &json!("none")]);
        choose(&mut h, "Music", "its region's");
        let rest = editing(&mut h).location(&inn).unwrap().rest;
        assert_eq!(rest.get("score"), None::<&Value>);
        press(&mut h, "Undo (Ctrl+Z)");
        let rest = editing(&mut h).location(&inn).unwrap().rest;
        assert_eq!(rest["score"], "bio:quiet-inn", "each pick undoes alone");
    }

    #[test]
    #[ignore = "draws on the GPU"]
    fn pictures_of_a_locations_music() {
        let gpu = wanderdelve_render::Gpu::headless().unwrap();
        let (_dir, mut h, _, inn) = with_scores(Harness::builder().wgpu());
        h.state_mut().0.brush.tool = Tool::Location;
        h.state_mut().0.locating.picked = Some(inn);
        h.run_ok();
        choose(&mut h, "Music", "Quiet inn");
        press(&mut h, "Music round it");
        picture(&mut h, &gpu, "editor-music.png");
    }
}
