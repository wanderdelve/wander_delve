//! The Pick tool's window of settings for what's picked: for one object its id, size, segments, tilt, spin, label, the
//! text read by clicking it, how it blocks, whether its light shines only at night and whether it
//! keeps its height, and which characters it's there for; for several, how they block. Each change is one to undo, a run of typing or
//! a slider's drag as one.

use wanderdelve_edit::building::StructurePlacement;
use wanderdelve_edit::placing::{Change, OwnOr};
use wanderdelve_source::placements::{Blocking, Placement};

use wanderdelve_edit::Editing;
use wanderdelve_edit::finds::secret_problems;

use super::EditScreen;
use super::overlay::details;
use crate::editor::brush::Tool;
use crate::editor::object_loot::{DEFAULT_REFILL_HOURS, Item, Loot, secret_of, secret_settings};
use crate::editor::object_settings::{LOOKS, Readable, night, night_change};
use crate::editor::object_tool::SIZES;
use crate::editor::picked::{self, Picked};
use crate::editor::structure_tool::chosen_of;
use crate::form;

/// The readable and loot fields being typed in, for the object standing where it does.
pub(super) struct Draft {
    at: (String, Vec<f64>),
    readable: Readable,
    loot: Option<Loot>,
}

/// What a blocking's called, or its kind's.
/// What the table list says for none.
const NO_TABLE: &str = "none, its items only";

/// Degrees counted the other way round, 0 up to 360: a placement's counterclockwise spin as the
/// editor shows it, clockwise, and back.
fn clockwise(deg: f64) -> f64 {
    let turned = (-deg).rem_euclid(360.0);
    if turned >= 360.0 - 1e-9 { 0.0 } else { turned }
}

fn blocking_name(blocking: Option<Blocking>) -> &'static str {
    match blocking {
        None => "As its kind",
        Some(Blocking::None) => "Not at all",
        Some(Blocking::Low) => "Near the ground",
        Some(Blocking::Full) => "Fully",
    }
}

impl EditScreen {
    /// Makes `change` to what's picked, kept as one change to undo once `done`.
    pub(super) fn change_picked(&mut self, change: &Change, done: bool) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match editing.change_objects(&picked::objects(&self.pick.picked), change) {
            Ok(after) => {
                self.pick.picked = picked::of(
                    after,
                    picked::structures(&self.pick.picked),
                    picked::slabs(&self.pick.picked),
                );
                self.problem = None;
                self.typed |= !done;
            }
            Err(e) => self.problem = Some(e),
        }
        if done {
            editing.end_stroke();
        }
    }

    /// The window of settings for what's picked, while anything is.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if self.brush.tool != Tool::Pick || self.pick.is_empty() || self.pasting.is_some() {
            // Typing cut off as the window goes is still one change to undo.
            self.typing = None;
            if self.draft.take().is_some()
                && let Some(editing) = &mut self.editing
            {
                editing.end_stroke();
            }
            return;
        }
        // A run of typing ends as the field typed in loses the keyboard.
        let focused = ctx.memory(|m| m.focused());
        if let Some(id) = self.typing
            && focused != Some(id)
        {
            self.typing = None;
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
        }
        let structures = picked::structures(&self.pick.picked);
        let slabs = picked::slabs(&self.pick.picked);
        let objects = self.pick.picked.len() - structures.len() - slabs.len();
        let counts = [
            (objects, "object"),
            (structures.len(), "structure"),
            (slabs.len(), "slab"),
        ];
        let title = match counts.iter().filter(|(n, _)| *n > 0).collect::<Vec<_>>()[..] {
            [(1, kind)] => format!("Picked {kind}"),
            [(n, kind)] => format!("{n} {kind}s picked"),
            ref kinds => {
                let each: Vec<String> = kinds.iter().map(|(n, kind)| format!("{n} {kind}s")).collect();
                format!("{} picked: {}", self.pick.picked.len(), each.join(", "))
            }
        };
        let Some(view) = self.view_rect else {
            return;
        };
        details(ctx, "Picked", view, |ui| {
            ui.strong(title);
            if self.pick.picked.len() >= 2
                && ui
                    .button("Save as template…")
                    .on_hover_text("Keep what's picked as a template to stamp")
                    .clicked()
            {
                self.ask_template();
            }
            if !structures.is_empty() {
                self.structure_settings(ui, &structures);
            }
            if !slabs.is_empty() {
                if !structures.is_empty() {
                    ui.separator();
                }
                self.slab_settings(ui, &slabs);
            }
            let others = !structures.is_empty() || !slabs.is_empty();
            if objects > 0 && others {
                ui.separator();
                self.blocking_setting(ui);
            } else if objects == 1 {
                self.one_settings(ui);
            } else if objects > 1 {
                self.blocking_setting(ui);
            }
        });
        if std::mem::take(&mut self.typed) {
            self.typing = ctx.memory(|m| m.focused());
        }
    }

    /// The structures picked: one's name and id, upgrading those on an older version of their
    /// structure, and the objects poking into them, ringed red.
    fn structure_settings(&mut self, ui: &mut egui::Ui, structures: &[StructurePlacement]) {
        if let [one] = structures {
            let name = self
                .shelves
                .as_ref()
                .and_then(|shelves| {
                    chosen_of(shelves)
                        .find(|c| c.kinds.contains(&one.structure))
                        .map(|c| c.name)
                })
                .unwrap_or_else(|| one.structure.clone());
            ui.label(name);
            ui.label(format!("Id {}", one.id));
        }
        let Some(editing) = &mut self.editing else {
            return;
        };
        let older: Vec<String> = structures
            .iter()
            .filter(|s| {
                editing
                    .plan(&s.structure)
                    .is_ok_and(|p| !p.revision_of.is_empty())
            })
            .map(|s| s.id.clone())
            .collect();
        if !older.is_empty() {
            let mut asked = false;
            ui.horizontal(|ui| {
                ui.label(match (structures.len(), older.len()) {
                    (1, _) => "On an older version of its structure".to_string(),
                    (_, 1) => "1 is on an older version of its structure".to_string(),
                    (_, n) => format!("{n} are on older versions of their structures"),
                });
                let up = ui
                    .button("Upgrade")
                    .on_hover_text("Puts it on the latest version, standing where it did");
                asked = up.clicked();
            });
            if asked {
                let done = editing.upgrade_structures(&older);
                if let Ok(after) = &done {
                    for p in &mut self.pick.picked {
                        if let Picked::Structure(s) = p
                            && let Some(new) = after.iter().find(|a| a.id == s.id)
                        {
                            *s = new.clone();
                        }
                    }
                }
                self.keep(done);
            }
        }
        let inside = self.objects_inside().len();
        if inside > 0 {
            let text = match inside {
                1 => "An object pokes into its walls, floors or roofs, ringed red".to_string(),
                n => format!("{n} objects poke into its walls, floors or roofs, ringed red"),
            };
            ui.colored_label(ui.visuals().warn_fg_color, text);
        }
    }

    /// The objects poking into the structures picked, worked out again as what's picked or
    /// the Land changes.
    pub(super) fn objects_inside(&mut self) -> Vec<Placement> {
        let Some(editing) = &mut self.editing else {
            return Vec::new();
        };
        let edits = editing.edits();
        if let Some((of, when, inside)) = &self.inside
            && *of == self.pick.picked
            && *when == edits
        {
            return inside.clone();
        }
        let mut inside: Vec<Placement> = Vec::new();
        for s in picked::structures(&self.pick.picked) {
            for o in editing.objects_inside(&s).unwrap_or_default() {
                if !inside.contains(&o) {
                    inside.push(o);
                }
            }
        }
        self.inside = Some((self.pick.picked.clone(), edits, inside.clone()));
        inside
    }

    /// How what's picked blocks: as its kind, not at all, near the ground or fully.
    fn blocking_setting(&mut self, ui: &mut egui::Ui) {
        let objects = picked::objects(&self.pick.picked);
        let first = objects[0].blocking;
        let same = objects.iter().all(|p| p.blocking == first);
        let shown = if same { blocking_name(first) } else { "Mixed" };
        let mut chosen = None;
        egui::ComboBox::from_label("Blocks")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for b in [
                    None,
                    Some(Blocking::None),
                    Some(Blocking::Low),
                    Some(Blocking::Full),
                ] {
                    if ui
                        .selectable_label(same && first == b, blocking_name(b))
                        .clicked()
                    {
                        chosen = Some(b);
                    }
                }
            });
        if let Some(b) = chosen {
            let blocking = Some(b.map_or(OwnOr::AsKind, OwnOr::Own));
            self.change_picked(
                &Change {
                    blocking,
                    ..Change::default()
                },
                true,
            );
        }
    }

    /// One object's settings.
    fn one_settings(&mut self, ui: &mut egui::Ui) {
        let p = picked::objects(&self.pick.picked)[0].clone();
        let slug = self
            .editing
            .as_ref()
            .map(|e| e.slug().to_string())
            .unwrap_or_default();
        let (s, id) = wanderdelve_source::names::split(&slug, &p.kind);
        let kind = format!("{s}:{id}");
        let known = self.objects.as_ref().and_then(|o| o.reach(&kind, 1.0)).is_some();
        let name = self
            .objects
            .as_ref()
            .map_or(kind.clone(), |o| o.name(&kind).to_string());
        ui.label(name);
        if !known {
            ui.label("Its kind isn't in any package, so it's drawn as a pink box");
            return;
        }
        if let Some(id) = &p.id {
            ui.label(format!("Id {id}"));
        }
        let mut scale = p.scale;
        let size = ui.add(
            egui::Slider::new(&mut scale, SIZES.0..=SIZES.1)
                .logarithmic(true)
                .prefix("×")
                .fixed_decimals(2)
                .text("Size"),
        );
        if size.changed() {
            let change = Change {
                scale: Some(scale),
                ..Change::default()
            };
            self.change_picked(&change, !size.dragged());
        } else if size.drag_stopped()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
        let repeats = self
            .objects
            .as_ref()
            .and_then(|o| o.entry(&kind))
            .is_some_and(|k| k.step.is_some());
        if repeats {
            self.segments_setting(ui, &p);
        }
        egui::CollapsingHeader::new("Tilt and spin")
            .default_open(p.tilt != 0.0 || p.spin != 0.0)
            .show(ui, |ui| self.lean_settings(ui, &p));
        self.blocking_setting(ui);
        let kinds_night = self
            .catalogue
            .as_ref()
            .and_then(|c| c.recipes.get(&kind))
            .and_then(|r| r.light.as_ref())
            .map(|l| l.night);
        if let Some(kinds) = kinds_night {
            let mut on = night(p.settings.as_ref(), kinds);
            if ui.checkbox(&mut on, "Only at night").changed() {
                let change = Change {
                    night: Some(night_change(on, kinds)),
                    ..Change::default()
                };
                self.change_picked(&change, true);
            }
        }
        let mut kept = p.y().is_some();
        if ui
            .checkbox(&mut kept, "Keep its height")
            .on_hover_text("Stay at its height as the ground changes under it")
            .changed()
        {
            let change = Change {
                keep_height: Some(kept),
                ..Change::default()
            };
            self.change_picked(&change, true);
        }
        self.present_settings(ui, &p);
        self.readable_settings(ui, &p);
        let has_loot = p.settings.as_ref().is_some_and(|s| s.contains_key("loot"));
        egui::CollapsingHeader::new("Loot")
            .default_open(has_loot)
            .show(ui, |ui| self.loot_settings(ui));
        self.secret_settings(ui);
    }

    /// How many segments one repeating object has, as a fence's panels or a ladder's rungs. A
    /// drag is one change to undo.
    fn segments_setting(&mut self, ui: &mut egui::Ui, p: &Placement) {
        let mut segments = p.segments;
        let most = wanderdelve_source::placements::MOST_SEGMENTS;
        let slider = ui
            .add(
                egui::Slider::new(&mut segments, 1..=most)
                    .logarithmic(true)
                    .text("Segments"),
            )
            .on_hover_text("How many times it repeats, as a fence's panels or a ladder's rungs");
        if slider.changed() {
            let change = Change {
                segments: Some(segments),
                ..Change::default()
            };
            self.change_picked(&change, !slider.dragged());
        } else if slider.drag_stopped()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
    }

    /// One object's tilt, leaning forward the way it faces, and its spin about its own upright,
    /// clockwise from above as the editor counts every turn. A drag is one change to undo.
    fn lean_settings(&mut self, ui: &mut egui::Ui, p: &Placement) {
        let mut tilt = p.tilt;
        let tilted = ui
            .add(
                egui::Slider::new(&mut tilt, -180.0..=180.0)
                    .suffix("°")
                    .fixed_decimals(1)
                    .text("Tilt"),
            )
            .on_hover_text("How far it leans forward, the way it faces; back for less than 0");
        let mut spin = clockwise(p.spin);
        let spun = ui
            .add(
                egui::Slider::new(&mut spin, 0.0..=359.9)
                    .suffix("°")
                    .fixed_decimals(1)
                    .text("Spin"),
            )
            .on_hover_text("How far it's turned clockwise about its own upright, before it leans");
        for (slider, change) in [
            (
                &tilted,
                Change {
                    tilt: Some(tilt),
                    ..Change::default()
                },
            ),
            (
                &spun,
                Change {
                    spin: Some(clockwise(spin)),
                    ..Change::default()
                },
            ),
        ] {
            if slider.changed() {
                self.change_picked(&change, !slider.dragged());
            } else if slider.drag_stopped()
                && let Some(editing) = &mut self.editing
            {
                editing.end_stroke();
            }
        }
    }

    /// Which characters one object's there for, by the flags they have.
    fn present_settings(&mut self, ui: &mut egui::Ui, p: &Placement) {
        let flags = self.flags.get_or_insert_with(|| {
            let named = self.editing.as_mut().map(Editing::flags).unwrap_or_default();
            form::owned(named.into_iter().map(|f| (f.id, f.name)).collect())
        });
        let flags = flags.clone();
        let (switches, units) = match self.has_switches() {
            false => (Vec::new(), Vec::new()),
            true => {
                let e = self.editing.as_mut().expect("open");
                let switches = e
                    .switches()
                    .iter()
                    .map(|s| (s.id.clone(), s.shown().to_string()))
                    .collect();
                let units: Vec<_> = e.units().into_iter().filter(|u| !u.is_npc()).collect();
                let units = units
                    .iter()
                    .map(|u| (u.id.clone(), format!("{} ({})", e.unit_name(u), u.id)));
                (switches, units.collect())
            }
        };
        let said = p.settings.as_ref().and_then(|s| s.get("present"));
        if flags.is_empty() && switches.is_empty() && units.is_empty() && said.is_none() {
            return;
        }
        let mut present = said.and_then(|v| v.as_object()).cloned().unwrap_or_default();
        let mut fields = vec![
            form::multi("if", flags.clone()).label("Only with"),
            form::multi("unless", flags).label("Not with"),
        ];
        if !switches.is_empty() || !units.is_empty() {
            fields.extend(super::switches::present_switch_fields(
                form::owned(switches),
                form::owned(units),
            ));
        }
        let key = ui.scope_id().with(("present", &p.kind, &p.id));
        let changed = egui::CollapsingHeader::new("Who it's there for")
            .default_open(said.is_some())
            .show(ui, |ui| {
                ui.weak("Characters by their flags, and in a copy by its switches and fights. Creatures take no notice of it once it's only for some.");
                form::draw(ui, key, &fields, &mut present)
            });
        if changed.body_returned == Some(true) {
            let value = match present.is_empty() {
                true => serde_json::Value::Null,
                false => serde_json::Value::Object(present),
            };
            let change = Change {
                settings: Some([("present".to_string(), value)].into_iter().collect()),
                ..Change::default()
            };
            self.change_picked(&change, true);
        }
    }

    /// One object's label and the text read by clicking it, typed in a draft kept while it's
    /// typed, each run of typing one change to undo.
    fn readable_settings(&mut self, ui: &mut egui::Ui, p: &wanderdelve_source::placements::Placement) {
        let at = (p.kind.clone(), p.at.clone());
        if self.draft.as_ref().is_none_or(|d| d.at != at) {
            self.draft = Some(Draft {
                at,
                readable: Readable::of(p.settings.as_ref()),
                loot: Loot::of(p.settings.as_ref().and_then(|s| s.get("loot"))),
            });
        }
        let draft = &mut self.draft.as_mut().expect("just made").readable;
        let (mut changed, mut done) = (false, false);
        let mut typed = |r: egui::Response| {
            changed |= r.changed();
            done |= r.lost_focus();
        };
        ui.horizontal(|ui| {
            let label = ui.label("Label");
            typed(
                ui.add(egui::TextEdit::singleline(&mut draft.label).hint_text("none"))
                    .labelled_by(label.id),
            );
        });
        let mut picked = false;
        egui::CollapsingHeader::new("Text to read")
            .default_open(!draft.text.is_empty())
            .show(ui, |ui| {
                let text = ui.label("Text to read, by clicking it");
                typed(
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.text)
                            .desired_rows(4)
                            .hint_text(
                                "# heading, *emphasis*, a blank line between paragraphs, --- between pages",
                            ),
                    )
                    .labelled_by(text.id),
                );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Look")
                        .selected_text(draft.look.clone())
                        .show_ui(ui, |ui| {
                            for look in LOOKS {
                                picked |= ui
                                    .selectable_value(&mut draft.look, look.to_string(), look)
                                    .clicked();
                            }
                        });
                    picked |= ui
                        .checkbox(&mut draft.in_library, "Keep in the Library")
                        .changed();
                });
                ui.horizontal(|ui| {
                    let set = ui.label("Set");
                    typed(
                        ui.add(egui::TextEdit::singleline(&mut draft.set).hint_text("none"))
                            .labelled_by(set.id),
                    );
                });
                let page = egui::Id::unique("object text preview");
                crate::objects_view::preview(ui, page, &draft.text);
            });
        if changed || picked {
            let change = Change {
                settings: Some(draft.settings()),
                ..Change::default()
            };
            self.change_picked(&change, picked);
        }
        if done
            && !picked
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
    }

    /// One object's loot: whether players can loot it, its table, level, how long it takes to
    /// fill again or that it fills once, and the items it always has a chance of. What's typed
    /// wrong isn't kept till it's put right.
    fn loot_settings(&mut self, ui: &mut egui::Ui) {
        if self.loot_tables.is_none() {
            self.loot_tables = self.editing.as_mut().map(Editing::loot_tables);
        }
        let tables = self.loot_tables.clone().unwrap_or_default();
        let items = self
            .draft
            .as_ref()
            .and_then(|d| d.loot.as_ref())
            .map(|l| l.items.clone())
            .unwrap_or_default();
        let focused = ui.ctx().memory(|m| m.focused());
        if let Some(n) = (0..items.len()).find(|n| Some(egui::Id::unique(("loot item", *n))) == focused) {
            self.hinting = Some(n);
        }
        // Suggestions for the item last typed into, till it names one of them.
        let typing_item = self
            .hinting
            .and_then(|n| Some((n, items.get(n)?.item.clone())))
            .filter(|(_, text)| {
                self.item_hints
                    .as_ref()
                    .is_none_or(|(_, hints)| !hints.iter().any(|h| h.id == *text))
            });
        let hints = match (&typing_item, self.editing.as_mut()) {
            (Some((_, text)), Some(editing)) if !text.is_empty() => {
                if self.item_hints.as_ref().is_none_or(|(t, _)| t != text) {
                    self.item_hints = Some((text.clone(), editing.items_like(text)));
                }
                self.item_hints
                    .as_ref()
                    .map(|(_, h)| h.clone())
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        let mut on = draft.loot.is_some();
        let (mut changed, mut done) = (false, false);
        if ui.checkbox(&mut on, "Players can loot it").changed() {
            draft.loot = on.then(Loot::new);
            (changed, done) = (true, true);
        }
        let mut clicked = false;
        if let Some(loot) = &mut draft.loot {
            let mut typed = |r: egui::Response| {
                changed |= r.changed();
                done |= r.lost_focus();
            };
            ui.horizontal(|ui| {
                if loot.own_table.is_some() {
                    ui.label("Its own table, from its file");
                } else {
                    let shown = match tables.iter().find(|t| t.id == loot.table) {
                        _ if loot.table.is_empty() => NO_TABLE.to_string(),
                        Some(t) => format!("{} ({})", t.name, t.id),
                        None => format!("{}, not in the world", loot.table),
                    };
                    let before = loot.table.clone();
                    egui::ComboBox::from_label("Table")
                        .selected_text(shown)
                        .height(400.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut loot.table, String::new(), NO_TABLE);
                            for t in &tables {
                                ui.selectable_value(
                                    &mut loot.table,
                                    t.id.clone(),
                                    format!("{} ({})", t.name, t.id),
                                );
                            }
                        });
                    if loot.table != before {
                        clicked = true;
                    }
                }
                let label = ui.label("Level");
                typed(
                    ui.add(
                        egui::TextEdit::singleline(&mut loot.level)
                            .desired_width(60.0)
                            .hint_text("zone's middle"),
                    )
                    .labelled_by(label.id),
                );
            });
            ui.horizontal(|ui| {
                let label = ui.label("Fills again after");
                let hint = format!("{DEFAULT_REFILL_HOURS}");
                typed(
                    ui.add_enabled(
                        !loot.once,
                        egui::TextEdit::singleline(&mut loot.hours)
                            .desired_width(50.0)
                            .hint_text(hint),
                    )
                    .labelled_by(label.id),
                );
                ui.label("hours");
                if ui.checkbox(&mut loot.once, "Only once").changed() {
                    clicked = true;
                }
            });
            ui.label("Items it always has a chance of, whatever its table rolls");
            let mut gone = None;
            for (n, item) in loot.items.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let label = ui.label("Item");
                    typed(
                        ui.add(
                            egui::TextEdit::singleline(&mut item.item)
                                .id(egui::Id::unique(("loot item", n)))
                                .desired_width(140.0),
                        )
                        .labelled_by(label.id),
                    );
                    let label = ui.label("chance");
                    typed(
                        ui.add(
                            egui::TextEdit::singleline(&mut item.chance)
                                .desired_width(40.0)
                                .hint_text("1"),
                        )
                        .labelled_by(label.id),
                    );
                    let label = ui.label("count");
                    typed(
                        ui.add(
                            egui::TextEdit::singleline(&mut item.least)
                                .desired_width(30.0)
                                .hint_text("1"),
                        )
                        .labelled_by(label.id),
                    );
                    let label = ui.label("to");
                    typed(
                        ui.add(egui::TextEdit::singleline(&mut item.most).desired_width(30.0))
                            .labelled_by(label.id),
                    );
                    if ui.button("Remove").clicked() {
                        gone = Some(n);
                    }
                });
            }
            // What's typed into the item being typed suggests the items like it, a click taking one.
            if let Some((n, _)) = typing_item.filter(|_| !hints.is_empty()) {
                ui.label(egui::RichText::new("Items like it").weak());
                ui.horizontal_wrapped(|ui| {
                    for hint in &hints {
                        let button = ui.small_button(format!("{} ({})", hint.name, hint.id));
                        // Taken as it's pressed, before the field loses the keyboard.
                        if button.clicked()
                            && let Some(item) = loot.items.get_mut(n)
                        {
                            item.item = hint.id.clone();
                            clicked = true;
                        }
                    }
                });
            }
            if let Some(n) = gone {
                loot.items.remove(n);
                clicked = true;
                self.hinting = None;
            }
            if ui.button("Add an item").clicked() {
                loot.items.push(Item::default());
                clicked = true;
            }
            let problems = loot.problems();
            if !problems.is_empty() {
                ui.label(
                    egui::RichText::new(format!("{}: not kept till it's put right", problems.join("; ")))
                        .color(ui.visuals().error_fg_color),
                );
            }
        }
        changed |= clicked;
        done |= clicked;
        if !changed && !done {
            return;
        }
        let value = match &draft.loot {
            None => Some(serde_json::Value::Null),
            Some(loot) => loot.value(),
        };
        if let Some(value) = value.filter(|_| changed) {
            let mut settings = serde_json::Map::new();
            settings.insert("loot".into(), value);
            let change = Change {
                settings: Some(settings),
                ..Change::default()
            };
            self.change_picked(&change, done);
        } else if done && let Some(editing) = &mut self.editing {
            editing.end_stroke();
        }
    }

    /// Whether one object with loot or text to read is a secret, and counted in its zone if it
    /// is: making it one keeps its loot to a secret's rules.
    fn secret_settings(&mut self, ui: &mut egui::Ui) {
        let objects = picked::objects(&self.pick.picked);
        let settings = objects[0].settings.as_ref();
        let secret = secret_of(settings);
        let has = |key: &str| settings.is_some_and(|s| s.contains_key(key));
        if secret.is_none() && !has("loot") && !has("text") {
            return;
        }
        let mut on = secret.is_some();
        let mut counted = secret.unwrap_or(true);
        let mut changed = ui
            .checkbox(&mut on, "It's a secret")
            .on_hover_text(
                "Found by looking round its scene, once by each character, and listed in Secrets found",
            )
            .changed();
        if on {
            changed |= ui
                .checkbox(&mut counted, "Counted in its zone")
                .on_hover_text("Counted toward its zone's found N of M")
                .changed();
        }
        for problem in settings.map(secret_problems).unwrap_or_default() {
            let red = ui.visuals().error_fg_color;
            ui.label(egui::RichText::new(problem).color(red));
        }
        if changed {
            let loot = Loot::of(settings.and_then(|s| s.get("loot")));
            let change = Change {
                settings: Some(secret_settings(on.then_some(counted), loot.as_ref())),
                ..Change::default()
            };
            self.change_picked(&change, true);
            // Its loot may have changed to keep a secret's rules.
            self.draft = None;
        }
    }
}

#[cfg(test)]
mod tests;
