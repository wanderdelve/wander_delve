//! Edit the unit itself. Its placements and their dialogue remain on a Land.
use super::{
    Kind, Obj, Value,
    fields::{Choices, Colorations, options},
    json, word,
};
use crate::form::{self, area, check, group, list, multi, named, number, opts, select, text, whole, words};
use wanderdelve_edit::catalog_factions::standing_ids;

fn line(v: Value) -> Obj {
    v.as_object().unwrap().clone()
}

pub(super) fn draw(ui: &mut egui::Ui, v: &mut Value, kind: Kind, c: &Choices) {
    let npc = kind == Kind::Npc;
    let data = &c.units;
    let factions = options(&data["factions"]);
    let items = options(&data["items"]);
    let mut fields = vec![
        text("name"),
        text("title"),
        area("description"),
        select("creatureType", options(&data["categories"])).label("Category"),
    ];
    if npc {
        fields.extend([
            select("reaction", opts(&["friendly", "neutral"])),
            check("aggressive"),
            list("says", "line", || vec![area("line")], |_| Some(Obj::new()))
                .ordered()
                .list_read_write(
                    |v| {
                        v.and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .map(|s| line(json!({"line":s})))
                            .collect()
                    },
                    |rows| json!(rows.iter().filter_map(|r| r.get("line")).collect::<Vec<_>>()),
                ),
        ]);
    } else {
        fields.extend([
            text("family"),
            select("reaction", opts(&["hostile", "neutral"])),
            check("rare"),
            check("social"),
            check("seesStealth").label("Sees through stealth"),
            select("water", opts(&["aquatic", "amphibious", "hydrophobic"])).none("In and out"),
            whole("variants").min(1.).max(16.),
            check("skinnable"),
            check("yields"),
        ]);
    }
    fields.extend([
        select("classification", opts(&["trivial", "normal", "elite", "boss"])).none("Normal"),
        select("faction", factions.clone()).none("None"),
        words("tags"),
        area("notes"),
    ]);
    if !npc {
        fields.extend([
            check("object").label("An object a fight brings"),
            multi(
                "room",
                named(&[
                    ("cover", "Cover"),
                    ("platform", "Platform"),
                    ("openSky", "Open sky"),
                    ("water", "Water"),
                ]),
            )
            .label("Asks its room for"),
        ]);
    }
    form::draw(
        ui,
        ui.scope_id().with("unit"),
        &fields,
        v.as_object_mut().unwrap(),
    );
    if !npc {
        solo_tag(ui, v);
    }
    ui.collapsing("Appearance", |ui| {
        if v["look"].is_null() {
            return;
        }
        let Some(look) = v["look"].as_object_mut() else {
            return;
        };
        let mut fields = crate::screens::records::class_fields::look_fields();
        let of = c.colorations.clone();
        fields[0] = select("body", options(&data["bodies"])).then(move |l| keep_colorations(l, &of));
        if let Some(f) = fields.iter_mut().find(|f| f.key == "coloration") {
            *f = coloration(look, &c.colorations);
        }
        fields.retain(|f| {
            !crate::look::SLIDERS
                .iter()
                .any(|(key, _)| *key != "height" && f.key == *key)
        });
        form::draw(ui, ui.scope_id().with("look"), &fields, look);
        if look.get("body").is_some_and(|b| b == "humanoid") {
            for (key, title) in crate::look::SLIDERS {
                if key == "height" {
                    continue;
                }
                let mut n = look.get(key).and_then(Value::as_f64).unwrap_or(0.5);
                if ui.add(egui::Slider::new(&mut n, 0.0..=1.0).text(title)).changed() {
                    look.insert(key.into(), json!(n));
                }
            }
        }
    });
    ui.collapsing("Levels and stats", |ui| {
        let mut levels = v["levels"].is_array();
        if ui.checkbox(&mut levels, "Limit levels").changed() {
            if levels {
                v["levels"] = json!([1, 1]);
            } else {
                v.as_object_mut().unwrap().remove("levels");
            }
        }
        if levels {
            for (i, k) in ["Minimum level", "Maximum level"].iter().enumerate() {
                let mut n = v["levels"][i].as_u64().unwrap_or(1);
                let l = ui.label(*k);
                if ui
                    .add(egui::DragValue::new(&mut n).range(1..=999))
                    .labelled_by(l.id)
                    .changed()
                {
                    v["levels"][i] = json!(n);
                }
            }
        }
        let fields = vec![
            number("health").min(0.01),
            number("damage").min(0.01),
            number("armor").min(0.),
            number("aggroRadius").min(0.).max(200.),
            number("speed").min(0.1),
            number("reach").min(0.01),
            group("resists", || {
                ["physical", "holy", "fire", "nature", "frost", "shadow", "arcane"]
                    .into_iter()
                    .map(|school| number(school).min(-100.).max(100.))
                    .collect()
            }),
            group("attack", || {
                vec![
                    number("speed").min(0.5),
                    select(
                        "school",
                        opts(&["holy", "fire", "nature", "frost", "shadow", "arcane"]),
                    )
                    .none("Physical"),
                ]
            }),
            group("resource", || {
                vec![
                    text("key"),
                    text("name"),
                    select("kind", opts(&["mana", "energy", "rage", "points"])),
                    form::color("color"),
                    whole("max"),
                    number("regen"),
                    number("decay"),
                ]
            }),
        ];
        form::draw(
            ui,
            ui.scope_id().with("stats"),
            &fields,
            v.as_object_mut().unwrap(),
        );
    });
    ui.collapsing("Abilities and tactics", |ui| abilities(ui, v, data));
    if !npc {
        ui.collapsing("Phases", |ui| {
            let track = [select("bossTrack", options(&data["bossTracks"]))
                .none("None")
                .label("Boss track")];
            form::draw(
                ui,
                ui.scope_id().with("track"),
                &track,
                v.as_object_mut().unwrap(),
            );
            super::phases::draw(ui, v, form::owned(ability_options(data)))
        });
        ui.collapsing("Layers", |ui| {
            ui.label("Parts of its fight that switch on by its mob's level.");
            super::phases::draw_layers(ui, v, form::owned(ability_options(data)))
        });
    }
    ui.collapsing("Reputation and loot", |ui| {
        let mut fields = vec![list(
            "reputation",
            "standing change",
            move || {
                vec![
                    select("faction", factions.clone()),
                    whole("amount"),
                    select("upTo", opts(&standing_ids())).none("No cap"),
                ]
            },
            |_| Some(line(json!({"amount":1}))),
        )];
        if !npc {
            fields.push(group("loot", move || {
                let items = items.clone();
                vec![
                    number("gold").min(0.),
                    number("junk").min(0.).max(1.),
                    number("gear").min(0.).max(1.),
                    list(
                        "items",
                        "drop",
                        move || vec![select("item", items.clone()), number("chance").min(0.).max(1.)],
                        |_| Some(line(json!({"chance":1}))),
                    ),
                ]
            }));
        }
        form::draw(
            ui,
            ui.scope_id().with("loot"),
            &fields,
            v.as_object_mut().unwrap(),
        );
    });
}

/// The colorations of the body a look names.
fn own<'a>(look: &Obj, all: &'a Colorations) -> &'a [String] {
    let body = look.get("body").and_then(Value::as_str).unwrap_or("humanoid");
    let of = all.get(body);
    of.or_else(|| all.get(body.strip_prefix("core:")?))
        .map_or(&[], Vec::as_slice)
}

/// A pick of the body's own colorations. A look that picks among several shows them all till one's
/// picked, and one its body lacks shows so it can be taken away.
fn coloration(look: &Obj, all: &Colorations) -> form::Field {
    let mut names: Vec<_> = own(look, all).iter().map(|n| (n.clone(), n.clone())).collect();
    let several = |v: &Value| {
        let list = v.as_array()?.iter().filter_map(Value::as_str);
        Some(list.collect::<Vec<_>>().join(", "))
    };
    if let Some(held) = look.get("coloration").and_then(several) {
        names.insert(0, (held.clone(), held));
    }
    let any = !names.is_empty();
    select("coloration", form::owned(names))
        .none("The body's own")
        .read_write(
            move |v| v.as_str().map(str::to_string).or_else(|| several(v)),
            |name| json!(name),
        )
        .show(move |l| any || l.contains_key("coloration"))
}

/// Takes away what a look's body, newly picked, has no coloration for.
fn keep_colorations(look: &mut Obj, all: &Colorations) {
    let has = |v: &Value| v.as_str().is_some_and(|n| own(look, all).iter().any(|o| o == n));
    let kept = match look.get("coloration") {
        Some(Value::Array(list)) => {
            let left: Vec<_> = list.iter().filter(|v| has(v)).cloned().collect();
            if left.is_empty() { Value::Null } else { json!(left) }
        }
        Some(one) if has(one) => return,
        _ => Value::Null,
    };
    form::set_key(look, "coloration", kept);
}

fn id(p: &Value) -> &str {
    p.as_str().unwrap_or_else(|| word(p, "id"))
}
/// Every ability a creature can pick: the package's own and each kit's.
fn ability_options(data: &Value) -> Vec<(String, String)> {
    let mut abilities = options(&data["abilities"]).as_ref().clone();
    for kit in data["kits"].as_array().into_iter().flatten() {
        for a in kit["abilities"].as_array().into_iter().flatten() {
            let key = format!("{}/{}", word(kit, "id"), id(a));
            abilities.push((key.clone(), key));
        }
    }
    abilities
}

fn abilities(ui: &mut egui::Ui, v: &mut Value, data: &Value) {
    let mut statuses = options(&data["statuses"]).as_ref().clone();
    let abilities = ability_options(data);
    let mut params = std::collections::BTreeMap::new();
    for kit in data["kits"].as_array().into_iter().flatten() {
        for a in kit["abilities"].as_array().into_iter().flatten() {
            let key = format!("{}/{}", word(kit, "id"), id(a));
            params.insert(key.clone(), &a["params"]);
        }
        for s in kit["statuses"].as_array().into_iter().flatten() {
            let key = format!("{}/{}", word(kit, "id"), id(s));
            statuses.push((key.clone(), key));
        }
    }
    let mut picks = v["abilities"].as_array().cloned().unwrap_or_default();
    let old = picks.clone();
    egui::ComboBox::from_label("Add ability")
        .selected_text("Choose")
        .show_ui(ui, |ui| {
            for (k, label) in &abilities {
                if !picks.iter().any(|p| id(p) == k) && ui.selectable_label(false, label).clicked() {
                    picks.push(json!(k));
                }
            }
        });
    let mut remove = None;
    for (i, p) in picks.iter_mut().enumerate() {
        let key = id(p).to_owned();
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.strong(&key);
                if ui.small_button("Unpick").clicked() {
                    remove = Some(i);
                }
            });
            if let Some(fields) = params.get(&key).and_then(|x| x.as_object()) {
                for (name, rule) in fields {
                    let default = rule["default"].as_f64().unwrap_or_default();
                    let mut n = p["params"][name].as_f64().unwrap_or(default);
                    let lo = rule["min"].as_f64().unwrap_or_default();
                    let hi = rule["max"].as_f64().unwrap_or(1.);
                    if ui.add(egui::Slider::new(&mut n, lo..=hi).text(name)).changed() {
                        if p.is_string() {
                            *p = json!({"id":key,"params":{}});
                        }
                        p["params"][name] = json!(n);
                    }
                }
            }
        });
    }
    if let Some(i) = remove {
        picks.remove(i);
    }
    let ids: Vec<_> = picks.iter().map(|p| id(p).to_owned()).collect();
    if old != picks {
        form::set_key(v.as_object_mut().unwrap(), "abilities", Value::Array(picks));
    }
    let fields = [
        select("onDeath", form::owned(abilities)).none("None"),
        select("stealthed", form::owned(statuses)).none("None"),
    ];
    form::draw(
        ui,
        ui.scope_id().with("status"),
        &fields,
        v.as_object_mut().unwrap(),
    );
    let mut mode = word(&v["tactics"], "type").to_owned();
    if mode.is_empty() {
        mode = "random".into();
    }
    let before = mode.clone();
    egui::ComboBox::from_label("Tactics")
        .selected_text(&mode)
        .show_ui(ui, |ui| {
            for t in ["random", "priority", "rotation"] {
                ui.selectable_value(&mut mode, t.into(), t);
            }
        });
    if mode != before {
        set_tactics(v, &mode, &ids);
    }
    if mode == "random" {
        return;
    }
    let mut order = v["tactics"]["abilities"].as_array().cloned().unwrap_or_default();
    let original = order.clone();
    let mut action = None;
    for (i, a) in order.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(id(a));
            if i > 0 && ui.small_button("Earlier").clicked() {
                action = Some((i, true));
            }
            if ui.small_button("Take out").clicked() {
                action = Some((i, false));
            }
        });
    }
    if let Some((i, up)) = action {
        if up {
            order.swap(i, i - 1);
        } else {
            order.remove(i);
        }
    }
    for k in ids {
        if v["onDeath"] != k && ui.small_button(format!("Append {k}")).clicked() {
            order.push(json!(k));
        }
    }
    if order != original {
        v["tactics"]["abilities"] = json!(order);
    }
}

/// Sets how a creature picks its abilities. An order it had stays, and one that's needed starts as
/// the abilities it has, `ids`, but the one it uses as it dies.
fn set_tactics(v: &mut Value, mode: &str, ids: &[String]) {
    let mut order = v["tactics"]["abilities"].as_array().cloned().unwrap_or_default();
    if order.is_empty() {
        order = ids
            .iter()
            .filter(|k| v["onDeath"] != **k)
            .map(|k| json!(k))
            .collect();
    }
    v["tactics"] = json!({"type": mode});
    if mode != "random" {
        v["tactics"]["abilities"] = json!(order);
    }
}

/// A check for the solo tag, which a boss that plays well alone carries, kept among its tags.
fn solo_tag(ui: &mut egui::Ui, v: &mut Value) {
    let tag = wanderdelve_world::SOLO_TAG;
    let tags = v["tags"].as_array().cloned().unwrap_or_default();
    let mut solo = tags.iter().any(|t| t == tag);
    if ui.checkbox(&mut solo, "Plays well solo").changed() {
        let mut tags: Vec<Value> = tags.into_iter().filter(|t| t != tag).collect();
        if solo {
            tags.push(json!(tag));
        }
        v["tags"] = json!(tags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    use wanderdelve_edit::catalog::Catalog;
    use wanderdelve_source::{Manifest, Package};

    fn look(v: Value) -> Obj {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn a_new_body_keeps_only_the_colorations_it_has() {
        let all = Colorations::new([("boar".to_string(), vec!["black".to_string(), "brown".into()])].into());
        for (held, kept) in [
            (json!("black"), json!("black")),
            (json!("green"), Value::Null),
            (json!(["green", "brown"]), json!(["brown"])),
            (json!(["green"]), Value::Null),
        ] {
            for body in ["boar", "core:boar"] {
                let mut l = look(json!({"body": body, "coloration": held}));
                keep_colorations(&mut l, &all);
                assert_eq!(l.get("coloration").cloned().unwrap_or_default(), kept, "{held}");
            }
        }
        let mut l = look(json!({"body": "humanoid", "coloration": "black"}));
        keep_colorations(&mut l, &all);
        assert_eq!(l, look(json!({"body": "humanoid"})));
    }

    #[test]
    fn a_creature_s_coloration_is_picked_from_its_body_s_and_it_resists_physical() {
        let dir = tempfile::tempdir().unwrap();
        Package::new(Manifest::new("workshop", "Workshop"))
            .write(dir.path())
            .unwrap();
        let root = dir.path().join("assets/bodies");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("boar.json"),
            json!({"name": "boar", "file": "boar.body.json"}).to_string(),
        )
        .unwrap();
        let boar =
            include_str!("../../../../wanderdelve-render/testdata/characters/creatures/boar.body.json");
        std::fs::write(root.join("boar.body.json"), boar).unwrap();
        let mut c = Catalog::open(dir.path()).unwrap();
        c.read_among(&[]).unwrap();
        let choices = Choices::read(&mut c, Kind::Creature).unwrap();
        let names = choices.colorations["boar"].clone();
        assert!(names.len() > 1);

        let v = json!({"name": "Tusker", "look": {"body": "boar", "coloration": names}});
        let mut h = Harness::builder()
            .with_size(egui::vec2(700., 2400.))
            .build_ui_state(
                |ui, v: &mut Value| {
                    crate::theme::install(ui.ctx());
                    draw(ui, v, Kind::Creature, &choices);
                },
                v,
            );
        for part in ["Appearance", "Levels and stats"] {
            h.get_by_label(part).click();
            h.run();
        }
        assert_eq!(h.state()["look"]["coloration"], json!(names), "several are kept");
        h.get_by_label("Coloration").click();
        h.run();
        h.get_by_label(&names[1]).click();
        h.run();
        assert_eq!(h.state()["look"]["coloration"], json!(names[1]));
        h.get_by_label("Coloration").click();
        h.run();
        h.get_by_label("The body's own").click();
        h.run();
        assert!(h.state()["look"].get("coloration").is_none());

        h.get_by_label("Physical").click();
        h.run();
        h.get_by_label("Physical").type_text("25");
        h.run();
        h.key_press(egui::Key::Tab);
        h.run();
        assert_eq!(h.state()["resists"], json!({"physical": 25}));
    }

    #[test]
    fn tactics_start_with_the_creature_s_abilities_and_keep_their_order() {
        let ids = ["bite".to_string(), "howl".to_string(), "burst".to_string()];
        let mut v = json!({"onDeath": "burst"});
        set_tactics(&mut v, "priority", &ids);
        assert_eq!(v["tactics"]["abilities"], json!(["bite", "howl"]));
        v["tactics"]["abilities"] = json!(["howl", "bite"]);
        set_tactics(&mut v, "rotation", &ids);
        assert_eq!(
            v["tactics"],
            json!({"type": "rotation", "abilities": ["howl", "bite"]})
        );
        set_tactics(&mut v, "random", &ids);
        assert_eq!(v["tactics"], json!({"type": "random"}));
    }
}
