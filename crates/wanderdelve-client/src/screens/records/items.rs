//! The Items tab: the package's items in a list that filters, a new one by name, and the one
//! picked's form: its slot, type, level, quality, kind, price and the rest, what using it does,
//! and its stats in one of three ways, standard, held to its budget by hand, or free.

use crate::editor::object_settings::LOOKS;
use crate::form;
use serde_json::{Map, Value, json};
use wanderdelve_edit::catalog_items::{
    ARMOR_SLOTS, Choice, DECLARED_KINDS, Mode, SLOTS, guided_stats, item_problems, most_of, weapon_types_for,
};
use wanderdelve_edit::json;
use wanderdelve_rules::items::{ARMOR_TYPES, PRIMARIES, QUALITIES, SECONDARIES, is_weapon, most_secondaries};

use super::RecordsScreen;
use super::fields::{Made, ability_fields, new_status, status_fields};
use crate::screens::widgets::{ask, count, new_named, pick, red};

/// The stats a hand-set item can be given.
const HAND_STATS: [&str; 8] = [
    "stamina",
    "strength",
    "agility",
    "intellect",
    "critRating",
    "hasteRating",
    "masteryRating",
    "versatilityRating",
];

/// The Items tab's state.
#[derive(Default)]
pub(super) struct Items {
    filter: String,
    new_name: String,
    picked: Option<String>,
    /// The way of arriving at its stats picked for the item picked, in place of the one its stats
    /// show.
    mode: Option<Mode>,
    /// The standard choice last applied to the item picked, shown while it still gives its stats:
    /// the stats alone can't always say which choice made them.
    choice: Option<Choice>,
    /// An item to take away that loot tables name, asked about.
    removing: Option<(String, Vec<String>)>,
}

/// One of `r`'s fields as words.
fn text(r: &Map<String, Value>, key: &str) -> String {
    json::text(r, key).to_string()
}

/// One of `r`'s fields as a number, or "".
fn number(r: &Map<String, Value>, key: &str) -> String {
    r.get(key)
        .and_then(Value::as_f64)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

/// What a mode's called.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Guided => "Standard",
        Mode::Budget => "Within budget",
        Mode::Free => "Free",
    }
}

/// The ability `item` casts, if it casts one, with its statuses, and its words for the stage.
pub(super) fn item_ability(item: &Map<String, Value>, key: Vec<String>) -> Option<super::Staged> {
    let ability = item
        .get("use")
        .filter(|u| u.as_object().is_some_and(|u| !u.is_empty()))?;
    let statuses = item
        .get("statuses")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Some(super::Staged {
        key,
        ability: ability.clone(),
        statuses,
        look: None,
    })
}

impl RecordsScreen {
    pub(super) fn items_tab(&mut self, ui: &mut egui::Ui, shared: &mut crate::Shared) {
        self.staged_sides(
            ui,
            shared,
            "items list",
            Self::item_list,
            Self::item_staged,
            Self::item_form,
        );
        self.remove_asking(ui.ctx());
    }

    fn item_list(&mut self, ui: &mut egui::Ui) {
        let Ok(c) = &self.catalog else {
            return;
        };
        let rows = c.items();
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            ui.add(egui::TextEdit::singleline(&mut self.items.filter).desired_width(180.0))
                .labelled_by(label.id);
        });
        let (field, clicked) = new_named(ui, "New item", "Add item", &mut self.items.new_name, 130.0);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let add = clicked || entered && !self.items.new_name.trim().is_empty();
        if add && let Ok(c) = &mut self.catalog {
            let done = c.add_item(&self.items.new_name, &Map::new()).map(|id| {
                self.items.picked = Some(id);
                self.items.mode = None;
                self.items.new_name.clear();
            });
            self.finish(done);
        }
        ui.separator();
        let find = self.items.filter.trim().to_lowercase();
        let shown: Vec<_> = rows
            .into_iter()
            .filter(|r| find.is_empty() || r.name.to_lowercase().contains(&find) || r.id.contains(&find))
            .collect();
        ui.label(count(shown.len(), "item"));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for r in shown {
                let slot = SLOTS.iter().find(|(k, _)| *k == r.slot).map_or("", |(_, n)| n);
                let line = format!("{} · {} {} · {slot}", r.name, r.quality, r.item_level);
                if pick(ui, &mut self.items.picked, &r.id, &line) {
                    self.items.mode = None;
                    self.items.choice = None;
                    self.typing.clear();
                }
            }
        });
    }

    fn change_item(&mut self, id: &str, fields: Map<String, Value>) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.change_item(id, &fields).map(drop);
        self.finish(done);
    }

    /// The ability the item picked casts, if it casts one.
    fn item_staged(&mut self) -> Option<super::Staged> {
        let id = self.items.picked.clone()?;
        let item = self.catalog.as_ref().ok()?.item(&id).ok()?;
        item_ability(&item, vec!["item".into(), id])
    }

    fn item_form(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.items.picked.clone() else {
            ui.label(crate::theme::muted("Pick an item, or add one"));
            return;
        };
        let Some(r) = self.catalog.as_ref().ok().and_then(|c| c.item(&id).ok()) else {
            self.items.picked = None;
            return;
        };
        ui.heading(text(&r, "name"));
        ui.label(crate::theme::muted(format!("id {id}")));
        for p in item_problems(&r) {
            ui.label(red(p));
        }
        let mut fields = Map::new();
        let field_id = |key: &str| egui::Id::unique(("item", id.clone(), key.to_string()));
        egui::Grid::new("item fields").num_columns(2).show(ui, |ui| {
            if let Some(t) = self.field(ui, field_id("name"), "Name", &text(&r, "name"), "") {
                fields.insert("name".into(), json!(t.trim()));
            }
            ui.end_row();
            let level = number(&r, "itemLevel");
            if let Some(t) = self.field(ui, field_id("itemLevel"), "Item level", &level, "") {
                match t.trim().parse::<i64>() {
                    Ok(l) => {
                        fields.insert("itemLevel".into(), json!(l));
                    }
                    Err(_) => self.problem = Some("the item level is a whole number".into()),
                }
            }
            ui.end_row();
            combo(
                ui,
                "Quality",
                &text(&r, "quality"),
                QUALITIES.iter().map(|q| (*q, *q)),
                |q| {
                    fields.insert("quality".into(), json!(q));
                },
            );
            ui.end_row();
            let slot = text(&r, "slot");
            combo(ui, "Slot", &slot, SLOTS.iter().copied(), |s| {
                fields.insert("slot".into(), json!(s));
            });
            ui.end_row();
            if ARMOR_SLOTS.contains(&slot.as_str()) {
                combo(
                    ui,
                    "Armor type",
                    &text(&r, "armorType"),
                    ARMOR_TYPES.iter().map(|a| (*a, *a)),
                    |a| {
                        fields.insert("armorType".into(), json!(a));
                    },
                );
                ui.end_row();
            }
            let kinds = weapon_types_for(&slot);
            if !kinds.is_empty() {
                combo(
                    ui,
                    "Weapon type",
                    &text(&r, "weaponType"),
                    kinds.iter().map(|k| (*k, *k)),
                    |k| {
                        fields.insert("weaponType".into(), json!(k));
                    },
                );
                ui.end_row();
            }
            let kind = text(&r, "kind");
            let kinds = [("", "worked out")].into_iter().chain(DECLARED_KINDS);
            combo(ui, "Kind", &kind, kinds, |k| {
                fields.insert("kind".into(), if k.is_empty() { Value::Null } else { json!(k) });
            });
            ui.end_row();
            let numbers = [
                ("price", "Price in copper"),
                ("stack", "Stack size"),
                ("slots", "Bag slots"),
                ("requiredLevel", "Required level"),
                ("speed", "Swing time, s"),
            ];
            for (key, label) in numbers {
                if let Some(t) = self.field(ui, field_id(key), label, &number(&r, key), "") {
                    match t.trim() {
                        "" => {
                            fields.insert(key.into(), Value::Null);
                        }
                        t => match form::number_in(t) {
                            Some(n) if n.fract() == 0.0 => {
                                fields.insert(key.into(), json!(n as i64));
                            }
                            Some(n) => {
                                fields.insert(key.into(), json!(n));
                            }
                            None => self.problem = Some(format!("{} is a number", label.to_lowercase())),
                        },
                    }
                }
                ui.end_row();
            }
            let words = text(&r, "description");
            if let Some(t) = self.field(ui, field_id("description"), "Flavor text", &words, "") {
                let t = t.trim();
                fields.insert(
                    "description".into(),
                    if t.is_empty() { Value::Null } else { json!(t) },
                );
            }
            ui.end_row();
        });
        if let Some(look) = item_look(ui, &id, &r) {
            fields.extend(look);
        }
        if is_weapon(&text(&r, "weaponType")) {
            let mut caster = r.get("caster").and_then(Value::as_bool).unwrap_or(false);
            if ui
                .checkbox(
                    &mut caster,
                    "Caster weapon: spell power in place of weapon damage",
                )
                .changed()
            {
                fields.insert("caster".into(), if caster { json!(true) } else { Value::Null });
            }
        }
        if !fields.is_empty() {
            self.change_item(&id, fields);
            return;
        }
        ui.separator();
        self.item_text(ui, &id, &r);
        ui.separator();
        self.item_use(ui, &id, &r);
        ui.separator();
        self.item_stats(ui, &id, &r);
        ui.separator();
        if ui.button("Remove item").clicked() {
            let naming = self
                .catalog
                .as_ref()
                .map(|c| c.naming_item(&id))
                .unwrap_or_default();
            if naming.is_empty() {
                self.remove_item(&id);
            } else {
                self.items.removing = Some((id.clone(), naming));
            }
        }
    }

    /// The text using it from the bags shows, with its look, whether the Library keeps it and its
    /// set there. Clearing the text takes them away, and the lore it shows.
    fn item_text(&mut self, ui: &mut egui::Ui, id: &str, r: &Map<String, Value>) {
        let mut fields = Map::new();
        let words = text(r, "text");
        egui::CollapsingHeader::new("Text to read")
            .id_salt(("item text", id))
            .default_open(!words.is_empty())
            .show(ui, |ui| {
                let fid = |part: &str| egui::Id::unique(("item text", id.to_string(), part.to_string()));
                let hint = "# heading, *emphasis*, a blank line between paragraphs, --- between pages";
                let label = "Text, read by using it";
                if let Some(t) = self.sized_field(ui, fid("text"), label, &words, hint, (520.0, 6)) {
                    if t.trim().is_empty() {
                        let gone = ["text", "look", "inLibrary", "set", "lore"];
                        fields.extend(gone.map(|k| (k.to_string(), Value::Null)));
                    } else {
                        fields.insert("text".into(), json!(t));
                    }
                }
                if words.is_empty() {
                    return;
                }
                ui.horizontal(|ui| {
                    let look = Some(text(r, "look")).filter(|l| !l.is_empty());
                    let look = look.unwrap_or_else(|| LOOKS[0].into());
                    combo(ui, "Look", &look, LOOKS.iter().map(|l| (*l, *l)), |l| {
                        let own = if l == LOOKS[0] { Value::Null } else { json!(l) };
                        fields.insert("look".into(), own);
                    });
                    let mut kept = r.get("inLibrary").and_then(Value::as_bool).unwrap_or(true);
                    if ui.checkbox(&mut kept, "Keep in the Library").changed() {
                        let own = if kept { Value::Null } else { json!(false) };
                        fields.insert("inLibrary".into(), own);
                    }
                    if let Some(t) = self.field(ui, fid("set"), "Set", &text(r, "set"), "none") {
                        let t = t.trim();
                        let own = if t.is_empty() { Value::Null } else { json!(t) };
                        fields.insert("set".into(), own);
                    }
                });
                crate::objects_view::preview(ui, fid("preview"), &words);
            });
        if !fields.is_empty() {
            self.change_item(id, fields);
        }
    }

    /// What using it does: whether it's used up, the ability it casts and the statuses that puts
    /// on, each in a form of its fields.
    fn item_use(&mut self, ui: &mut egui::Ui, id: &str, r: &Map<String, Value>) {
        ui.strong("Using it");
        let mut consumed = r.get("consumed").and_then(Value::as_bool).unwrap_or(false);
        if ui.checkbox(&mut consumed, "Used up when it's used").changed() {
            let v = if consumed { json!(true) } else { Value::Null };
            self.change_item(id, Map::from_iter([("consumed".into(), v)]));
        }
        // What the ability names among the item's own.
        let mut holder = Map::new();
        if let Some(statuses) = r.get("statuses") {
            holder.insert("statuses".into(), statuses.clone());
        }
        let made = Made::of(&holder);
        let mut ability = r
            .get("use")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let set = !ability.is_empty();
        let mut changed = false;
        egui::CollapsingHeader::new("Ability it casts")
            .id_salt(("item use", id))
            .default_open(set)
            .show(ui, |ui| {
                let fid = egui::Id::unique(("item use form", id.to_string()));
                changed = form::draw(ui, fid, &ability_fields(&made), &mut ability);
            });
        if changed {
            self.change_item(id, Map::from_iter([("use".into(), Value::Object(ability))]));
            return;
        }
        let statuses = {
            let made = made.clone();
            form::list(
                "statuses",
                "status",
                move || {
                    let mut f = vec![form::text("id").hint("what its ability names it by")];
                    f.extend(status_fields(&made));
                    f
                },
                |held| Some(new_status(held)),
            )
            .label("statuses it puts on")
        };
        let mut held = Map::new();
        if let Some(s) = r.get("statuses") {
            held.insert("statuses".into(), s.clone());
        }
        let fid = egui::Id::unique(("item statuses", id.to_string()));
        if form::draw(ui, fid, &[statuses], &mut held) {
            let v = held.remove("statuses").unwrap_or(Value::Null);
            self.change_item(id, Map::from_iter([("statuses".into(), v)]));
        }
    }

    /// Its stats: its budget and what they come to, the way they're arrived at, and that way's
    /// controls.
    fn item_stats(&mut self, ui: &mut egui::Ui, id: &str, r: &Map<String, Value>) {
        let Some(budget) = self.catalog.as_ref().ok().and_then(|c| c.item_budget(id).ok()) else {
            return;
        };
        ui.strong("Stats");
        ui.label(format!("Budget {:.0} · spent {:.0}", budget.budget, budget.spent));
        let was = self.items.mode.unwrap_or(budget.mode);
        let mut mode = was;
        ui.horizontal(|ui| {
            for m in [Mode::Guided, Mode::Budget, Mode::Free] {
                ui.selectable_value(&mut mode, m, mode_name(m));
            }
        });
        if mode != was {
            self.items.mode = Some(mode);
            if mode == Mode::Guided {
                let choice = budget.choice.clone().unwrap_or_default();
                self.guide(id, &choice);
                return;
            }
        }
        let stats: Vec<(String, f64)> = r
            .get("stats")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        match mode {
            Mode::Guided => {
                let applied = self
                    .items
                    .choice
                    .clone()
                    .filter(|c| r.get("stats") == Some(&json!(guided_stats(r, c))));
                let choice = applied.or(budget.choice).unwrap_or_default();
                self.guided(ui, id, r, choice);
            }
            Mode::Budget | Mode::Free => {
                let within = mode == Mode::Budget;
                let mut set = None;
                egui::Grid::new("item stats").num_columns(2).show(ui, |ui| {
                    for (stat, n) in &stats {
                        let label = ui.label(stat);
                        let mut v = *n;
                        let most = if within { most_of(r, stat) } else { 100_000.0 };
                        let changed = ui
                            .add(egui::DragValue::new(&mut v).range(0.0..=most).speed(1.0))
                            .labelled_by(label.id)
                            .changed();
                        if changed {
                            set = Some((stat.clone(), v.round()));
                        }
                        ui.end_row();
                    }
                });
                let mut adding = String::new();
                egui::ComboBox::from_label("Add stat")
                    .selected_text("")
                    .show_ui(ui, |ui| {
                        for s in HAND_STATS.iter().filter(|s| !stats.iter().any(|(k, _)| k == *s)) {
                            ui.selectable_value(&mut adding, s.to_string(), *s);
                        }
                    });
                if !adding.is_empty() {
                    set = Some((adding, 0.0));
                }
                if let Some((stat, n)) = set {
                    let mut all: Map<String, Value> =
                        stats.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
                    all.insert(stat, json!(n as i64));
                    self.change_item(id, Map::from_iter([("stats".into(), Value::Object(all))]));
                }
                if budget.spent > budget.budget + 0.5
                    && ui.button("Fit to budget").clicked()
                    && let Ok(c) = &mut self.catalog
                {
                    let done = c.fit_item(id).map(drop);
                    self.finish(done);
                }
            }
        }
    }

    /// Standard stats' choice: the primary, the secondaries its quality allows, and their split.
    fn guided(&mut self, ui: &mut egui::Ui, id: &str, r: &Map<String, Value>, was: Choice) {
        let mut choice = was.clone();
        let primaries = [("primary", "whichever the wearer uses"), ("", "none")]
            .into_iter()
            .chain(PRIMARIES.iter().map(|p| (*p, *p)));
        let primary = choice.primary.clone();
        combo(ui, "Primary stat", &primary, primaries, |p| {
            choice.primary = p.to_string()
        });
        let most = most_secondaries(&text(r, "quality")).max(0) as usize;
        ui.label(format!("Secondaries, {most} at most"));
        ui.horizontal_wrapped(|ui| {
            for s in SECONDARIES {
                let mut on = choice.secondaries.iter().any(|c| c == s);
                let can = on || choice.secondaries.len() < most;
                if ui.add_enabled(can, egui::Checkbox::new(&mut on, *s)).changed() {
                    if on {
                        choice.secondaries.push(s.to_string());
                    } else {
                        choice.secondaries.retain(|c| c != s);
                    }
                }
            }
        });
        if choice.secondaries.len() >= 2 {
            ui.horizontal(|ui| {
                let label = ui.label("First secondary's share");
                ui.add(egui::Slider::new(&mut choice.split, 0..=100).suffix("%"))
                    .labelled_by(label.id);
            });
        }
        if choice != was {
            self.guide(id, &choice);
        }
    }

    fn guide(&mut self, id: &str, choice: &Choice) {
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.guide_item(id, choice).map(drop);
        if done.is_ok() {
            self.items.choice = Some(choice.clone());
        }
        self.finish(done);
    }

    fn remove_item(&mut self, id: &str) {
        let anyway = self.items.removing.is_some();
        let Ok(c) = &mut self.catalog else {
            return;
        };
        let done = c.remove_items(&[id.to_string()], anyway);
        if done.is_ok() {
            self.items.picked = None;
        }
        self.finish(done);
    }

    /// Asks before taking away an item loot tables name.
    fn remove_asking(&mut self, ctx: &egui::Context) {
        let Some((id, naming)) = self.items.removing.clone() else {
            return;
        };
        let why = format!("{} name it.", naming.join(", "));
        let answer = ask(ctx, "Remove item?", why, "Remove anyway");
        match answer {
            Some(true) => {
                self.remove_item(&id);
                self.items.removing = None;
            }
            Some(false) => self.items.removing = None,
            None => {}
        }
    }
}

/// A list labelled `label` showing `now` among `choices`, (value, words) each; `pick` gets the
/// value picked when it changes.
/// The fields of how item `id`, record `r`, shows in bags: its icon by name and the colours it's
/// drawn in. Gives the fields changed, each null where it's taken away.
fn item_look(ui: &mut egui::Ui, id: &str, r: &Map<String, Value>) -> Option<Map<String, Value>> {
    const KEYS: [&str; 2] = ["icon", "iconColors"];
    let fields = [
        form::text("icon").hint("an icon by name"),
        form::color_pair("iconColors")
            .label("icon colors")
            .hint("one or two colors to draw its icon in, two in a gradient; without them, white, or grey for a poor item"),
    ];
    let mut look: Map<String, Value> = KEYS
        .iter()
        .filter_map(|k| r.get(*k).map(|v| (k.to_string(), v.clone())))
        .collect();
    if !form::draw(ui, egui::Id::unique(("item look", id)), &fields, &mut look) {
        return None;
    }
    let changed = KEYS
        .iter()
        .map(|k| (k.to_string(), look.get(*k).cloned().unwrap_or(Value::Null)))
        .filter(|(k, v)| r.get(k) != Some(v) && !(v.is_null() && r.get(k).is_none()))
        .collect();
    Some(changed)
}

pub(super) fn combo<'a>(
    ui: &mut egui::Ui,
    label: &str,
    now: &str,
    choices: impl Iterator<Item = (&'a str, &'a str)>,
    pick: impl FnOnce(&str),
) {
    let choices: Vec<_> = choices.collect();
    let shown = choices.iter().find(|(v, _)| *v == now).map_or(now, |(_, w)| *w);
    let mut picked = now.to_string();
    let l = ui.label(label);
    egui::ComboBox::from_id_salt(("records combo", label))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, w) in &choices {
                ui.selectable_value(&mut picked, v.to_string(), *w);
            }
        })
        .response
        .labelled_by(l.id);
    if picked != now {
        pick(&picked);
    }
}
