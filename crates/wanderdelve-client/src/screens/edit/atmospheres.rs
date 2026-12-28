//! The controls for a place's atmosphere, its ambient light and fog: each part it can name, ticked
//! to name it, with a colour, a slider or feet to set it to.

use egui::Ui;
use serde_json::{Value, json};
use wanderdelve_edit::atmospheres::Place;
use wanderdelve_world::atmospheres::{
    Atmosphere, CAVE_FOG, CAVE_FOG_FT, CAVE_LIGHT, CAVE_SHADE, SHARE, srgb,
};

use super::EditScreen;

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn bytes(text: Option<&str>, or: [f32; 3]) -> [u8; 3] {
    text.and_then(srgb)
        .unwrap_or(or)
        .map(|c| (c * 255.0).round() as u8)
}

/// A part ticked to name it: `now`, or `fresh` when it's ticked, and `edit` drawing its control.
fn part<T: Clone>(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    now: &mut Option<T>,
    fresh: T,
    edit: impl FnOnce(&mut Ui, &mut T, egui::Id) -> bool,
) -> bool {
    let mut named = now.is_some();
    let check = ui.checkbox(&mut named, label).on_hover_text(hint);
    let mut changed = check.changed();
    if changed {
        *now = named.then_some(fresh);
    }
    match now {
        Some(v) => changed |= edit(ui, v, check.id),
        None => {
            ui.weak("as round it");
        }
    }
    ui.end_row();
    changed
}

fn colour(ui: &mut Ui, v: &mut String, label: egui::Id) -> bool {
    let mut c = bytes(Some(v), CAVE_LIGHT);
    let _ = label;
    let changed = egui::color_picker::color_edit_button_srgb(ui, &mut c).changed();
    if changed {
        *v = hex(c);
    }
    changed
}

fn pair(
    ui: &mut Ui,
    v: &mut [f64; 2],
    label: egui::Id,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
    speed: f64,
) -> bool {
    ui.horizontal(|ui| {
        let [first, second] = v;
        let a = egui::DragValue::new(first)
            .range(range.clone())
            .speed(speed)
            .suffix(unit);
        let a = ui.add(a).labelled_by(label);
        let b = egui::DragValue::new(second)
            .range(range)
            .speed(speed)
            .suffix(unit);
        let b = ui.add(b).labelled_by(label);
        a.changed() || b.changed()
    })
    .inner
}

/// A surface place's light, fog and fog distances to start from when they're ticked: a pale day's.
const SURFACE_LIGHT: [f32; 3] = [1.0, 0.94, 0.85];
const SURFACE_FOG: [f32; 3] = [0.72, 0.77, 0.82];
const SURFACE_FOG_FT: [f64; 2] = [150.0, 900.0];

/// The controls for atmosphere `now`, under a header named `label`, a cave's if `cave`, so ticked
/// parts start from a cave's or the surface's. The atmosphere as changed, None for none, where it's
/// changed.
pub(super) fn atmosphere_ui(
    ui: &mut Ui,
    label: &str,
    now: Option<Atmosphere>,
    cave: bool,
) -> Option<Option<Atmosphere>> {
    let pick = |c: [f32; 3], s: [f32; 3]| hex(bytes(None, if cave { c } else { s }));
    let mut a = now.clone().unwrap_or_default();
    let mut changed = false;
    let header = if now.is_some() {
        label.to_string()
    } else {
        format!("{label}: as round it")
    };
    egui::CollapsingHeader::new(header).id_salt(("atmosphere", label)).show(ui, |ui| {
        egui::Grid::new(("atmosphere grid", label)).num_columns(2).show(ui, |ui| {
            let light = pick(CAVE_LIGHT, SURFACE_LIGHT);
            changed |= part(ui, "Light", "The colour of its ambient light", &mut a.light, light, colour);
            changed |= part(ui, "Strength", "How bright its light is", &mut a.strength, 1.0, |ui, v, l| {
                ui.add(egui::Slider::new(v, 0.0..=4.0)).labelled_by(l).changed()
            });
            let shade = CAVE_SHADE.map(f64::from);
            changed |= part(
                ui,
                "Shade",
                "How much of its light falls on what faces down, and on what faces up",
                &mut a.shade,
                shade,
                |ui, v, l| pair(ui, v, l, 0.0..=4.0, "", 0.01),
            );
            let fog = pick(CAVE_FOG, SURFACE_FOG);
            changed |= part(ui, "Fog", "The colour far things fade into", &mut a.fog, fog, colour);
            let fog_ft = if cave { CAVE_FOG_FT.map(f64::from) } else { SURFACE_FOG_FT };
            changed |= part(
                ui,
                "Fog distance",
                "Where its fog starts, and where nothing shows through it",
                &mut a.fog_ft,
                fog_ft,
                |ui, v, l| pair(ui, v, l, 0.0..=5000.0, " ft", 1.0),
            );
            changed |= part(
                ui,
                "Share",
                "On the surface, how much it tints the day's light and fog; caves and a black sky take it whole",
                &mut a.share,
                f64::from(SHARE),
                |ui, v, l| ui.add(egui::Slider::new(v, 0.0..=1.0)).labelled_by(l).changed(),
            );
        });
    });
    if !changed {
        return None;
    }
    let empty = a == Atmosphere::default();
    Some((!empty).then_some(a))
}

impl EditScreen {
    /// The controls for `place`'s atmosphere, `now` its record's.
    pub(super) fn atmosphere_box(&mut self, ui: &mut Ui, label: &str, place: Place, now: Option<&Value>) {
        if let Some(to) = atmosphere_ui(ui, label, Atmosphere::of(now), false)
            && let Some(editing) = &mut self.editing
        {
            let done = editing.set_atmosphere(&place, to.as_ref());
            self.keep(done.map_err(|e| format!("That wasn't kept: {e}.")));
        }
    }

    /// The controls for cave network `net`'s atmosphere, `now` its record's.
    pub(super) fn cave_atmosphere_box(&mut self, ui: &mut Ui, net: &str, now: Option<&Value>) {
        if let Some(to) = atmosphere_ui(ui, "Atmosphere", Atmosphere::of(now), true) {
            self.do_cave(&json!({"op": "caveAtmosphere", "net": net, "atmosphere": to}));
        }
    }
}
