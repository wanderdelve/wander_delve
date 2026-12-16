//! Finds on a Land, and the author's notes kept beside its other records.
use crate::{Editing, outlines::inside};
use serde_json::{Map, Value, json};
use wanderdelve_source::{placements::Placement, records::is_id};
type Fields = Map<String, Value>;

/// What's wrong with a secret, as sentences: none for settings that don't say one.
pub fn secret_problems(s: &Fields) -> Vec<String> {
    let Some(secret) = s.get("secret") else {
        return vec![];
    };
    let mut errors = Vec::new();
    if secret != true && secret != "uncounted" {
        errors.push("a secret is true or uncounted".into());
    }
    let loot = s.get("loot");
    if !s
        .get("text")
        .and_then(Value::as_str)
        .is_some_and(|t| !t.trim().is_empty())
        && !loot
            .and_then(|v| v["items"].as_array())
            .is_some_and(|a| !a.is_empty())
    {
        errors.push("a secret needs loot, text to read or both".into());
    }
    if let Some(v) = loot {
        if v.get("table").is_some() {
            errors.push(
                "a secret's loot can't name a table: it never rolls, so it holds only its items".into(),
            );
        }
        if v.get("level").is_some() {
            errors.push("a secret's loot has no table, so no level to roll for".into());
        }
        if v.get("refill").is_some_and(|r| r != "never") {
            errors.push("a secret fills only once".into());
        }
        for item in v["items"].as_array().into_iter().flatten() {
            let name = item["item"].as_str().unwrap_or_default();
            if name.is_empty() {
                errors.push("each item of a secret's needs naming".into());
            }
            if item.get("chance").is_some_and(|c| c.as_f64() != Some(1.0)) {
                errors.push(format!("a secret's {name} needs to drop every time"));
            }
            if item.get("count").is_some_and(|c| {
                c.as_array()
                    .is_none_or(|a| a.len() != 2 || a[0] != a[1] || a[0].as_u64().is_none_or(|v| v == 0))
            }) {
                errors.push(format!("a secret's {name} needs one count, not a range"));
            }
        }
    }
    errors
}

/// Like the browser's secret toggle, keep the minimum guaranteed amount of each item.
pub fn secret_loot(loot: &mut Fields) {
    loot.remove("level");
    loot.remove("table");
    loot.insert("refill".into(), json!("never"));
    if let Some(items) = loot.get_mut("items").and_then(Value::as_array_mut) {
        for item in items.iter_mut().filter_map(Value::as_object_mut) {
            item.remove("chance");
            if let Some(min) = item.get("count").and_then(|v| v.get(0)).cloned() {
                if min == 1 {
                    item.remove("count");
                } else {
                    item.insert("count".into(), json!([min, min]));
                }
            }
        }
    }
}

fn point(r: &Fields) -> Option<[f64; 2]> {
    if let Some(a) = r.get("at").and_then(Value::as_array) {
        return Some([a.first()?.as_f64()?, a.last()?.as_f64()?]);
    }
    let pts = r.get("points").or_else(|| r.get("area"))?.as_array()?;
    let n = pts.len() as f64;
    if pts.is_empty() {
        return None;
    }
    let mut at = [0., 0.];
    for p in pts {
        at[0] += p[0].as_f64()? / n;
        at[1] += p[1].as_f64()? / n;
    }
    Some(at)
}

impl Editing {
    pub fn finds(&self, zone: Option<&str>) -> Result<Value, String> {
        let zones = self.zones();
        if let Some(id) = zone {
            self.zone(id)?;
        }
        let mut counted = 0;
        let mut uncounted = 0;
        let mut readable = 0;
        let objects = self.terrain.read_placed(|placed| {
            placed
                .all()
                .filter_map(|p| {
                    let s = p.settings.as_ref()?;
                    if !s.contains_key("secret") && !s.contains_key("text") {
                        return None;
                    }
                    let z = zones
                        .iter()
                        .find(|z| inside(&z.points, [p.x(), p.z()]))
                        .map(|z| z.id.as_str());
                    if zone.is_some() && zone != z {
                        return None;
                    }
                    counted += i32::from(s.get("secret") == Some(&Value::Bool(true)));
                    uncounted += i32::from(s.get("secret").is_some_and(|v| v == "uncounted"));
                    readable += i32::from(s.contains_key("text"));
                    let mut problems = secret_problems(s);
                    problems.extend(crate::catalog_lore::readable_problems(s));
                    Some(json!({"zone":z,"object":p,"problems":problems}))
                })
                .collect::<Vec<_>>()
        });
        Ok(json!({"counted":counted,"uncounted":uncounted,"readable":readable,"objects":objects}))
    }

    pub fn find_object(&self, id: &str) -> Result<Placement, String> {
        self.terrain.read_placed(|placed| {
            let mut it = placed.all().filter(|p| p.id.as_deref() == Some(id));
            let p = it.next().ok_or_else(|| format!("no placed object {id}"))?;
            if it.next().is_some() {
                return Err(format!("more than one object with id {id}"));
            }
            Ok(p.clone())
        })
    }

    /// Include the subjects awaiting a note as well as notes with no corresponding pin.
    pub fn annotations(&self, zone: Option<&str>, pending: bool) -> Result<Vec<Value>, String> {
        let rows = &self.package.lands[&self.land].records;
        let zones = self.zones();
        if let Some(id) = zone {
            self.zone(id)?;
        }
        let mut subjects = std::collections::BTreeMap::new();
        for (kind, table) in [
            ("zones", "zones"),
            ("hubs", "hubs"),
            ("camps", "camps"),
            ("dungeons", "dungeons"),
            ("areas", "regions"),
            ("locations", "locations"),
            ("npcs", "spawns"),
            ("quests", "quests"),
        ] {
            for (id, r) in rows.of(table) {
                if kind == "npcs" && !r.contains_key("npc") {
                    continue;
                }
                subjects.insert(
                    format!("{kind}/{id}"),
                    (point(r), r.get("name").or_else(|| r.get("npc")).cloned()),
                );
            }
        }
        self.terrain.read_placed(|placed| {
            for p in placed.all() {
                if let Some(id) = &p.id {
                    subjects.insert(
                        format!("objects/{id}"),
                        (Some([p.x(), p.z()]), Some(json!(p.kind))),
                    );
                }
            }
        });
        for (id, _) in rows.of("notes") {
            subjects.entry(id.into()).or_default();
        }
        Ok(subjects
            .into_iter()
            .filter_map(|(id, (at, name))| {
                let note = rows.get("notes", &id);
                let name = note.and_then(|n| n.get("name")).cloned().or(name);
                if !pending && note.is_none() {
                    return None;
                }
                let z = note
                    .and_then(|r| r.get("zone")?.as_str())
                    .or_else(|| id.strip_prefix("zones/"))
                    .or_else(|| {
                        at.and_then(|p| zones.iter().find(|z| inside(&z.points, p)).map(|z| z.id.as_str()))
                    });
                if zone.is_some() && zone != z {
                    return None;
                }
                Some(json!({"id":id,"name":name,"zone":z,"at":at,"note":note}))
            })
            .collect())
    }

    pub fn change_note(&mut self, id: &str, patch: Option<&Fields>) -> Result<Option<Fields>, String> {
        if !is_id(id) || !id.contains('/') {
            return Err("give kind/key, for example hubs/harbour".into());
        }
        let rows = &self.package.lands[&self.land].records;
        let old = rows.get("notes", id).cloned();
        if patch.is_none() && old.is_none() {
            return Err(format!("no note {id}"));
        }
        let mut note = old.clone().unwrap_or_default();
        if let Some(patch) = patch {
            for (key, value) in patch {
                if value.is_null() {
                    note.remove(key);
                    continue;
                }
                if !value.is_string()
                    && (matches!(key.as_str(), "name" | "zone")
                        || !value.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
                {
                    return Err(format!("{key} needs text or a list of words"));
                }
                note.insert(key.clone(), value.clone());
            }
        }
        let new = patch.and((!note.is_empty()).then_some(note));
        if old != new {
            self.put_row("notes", id, new.clone())?;
        }
        Ok(new)
    }
}
