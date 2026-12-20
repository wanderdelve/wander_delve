//! A package's character flags: what the game remembers of each character. Each has a name and
//! notes for authors.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};
use wanderdelve_world::flags::is_flag_id;

use crate::catalog::Catalog;
use crate::json::set_field;

pub const FLAGS: &str = "flags";

/// A flag as the list shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FlagRow {
    pub id: String,
    pub name: String,
    pub notes: String,
}

impl Catalog {
    /// The package's own flags, by name.
    pub fn flags(&self) -> Vec<FlagRow> {
        let text = |f: &Map<String, Value>, k: &str| {
            f.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
        };
        let mut out: Vec<FlagRow> = self
            .of(FLAGS)
            .map(|(id, f)| FlagRow {
                id: id.to_string(),
                name: text(f, "name"),
                notes: text(f, "notes"),
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Every flag a record of the package can name, its own by id and another's as
    /// `<package>:<id>`, to its name.
    pub fn flag_names(&mut self) -> BTreeMap<String, String> {
        self.nameable(FLAGS).into_iter().map(|n| (n.id, n.name)).collect()
    }

    /// Flag `id`, the package's own.
    pub fn flag(&self, id: &str) -> Result<Map<String, Value>, String> {
        self.get(FLAGS, id)
            .cloned()
            .ok_or_else(|| format!("there's no flag {id}"))
    }

    /// What's wrong with calling flag `id` `name`, or None.
    fn flag_name_problem(&self, id: &str, name: &str) -> Option<String> {
        if name.trim().is_empty() {
            return Some("it needs a name".into());
        }
        self.flags()
            .into_iter()
            .find(|f| f.id != id && f.name.trim().to_lowercase() == name.trim().to_lowercase())
            .map(|f| format!("another flag is called {}", f.name))
    }

    /// Adds a flag named `name`. Gives its id, made from the name.
    pub fn add_flag(&mut self, name: &str) -> Result<String, String> {
        if let Some(problem) = self.flag_name_problem("", name) {
            return Err(problem);
        }
        let id = self.new_id(FLAGS, name);
        if !is_flag_id(&id) {
            return Err(format!(
                "{name} makes no id of 64 letters or fewer: call it something shorter"
            ));
        }
        let mut f = Map::new();
        f.insert("id".into(), json!(id));
        f.insert("name".into(), json!(name.trim()));
        self.set_record(FLAGS, &id, Some(f))?;
        Ok(id)
    }

    /// Changes flag `id`'s name or notes, null taking the notes away. Gives it as changed.
    pub fn change_flag(
        &mut self,
        id: &str,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let mut f = self.flag(id)?;
        for (key, value) in fields {
            if !["name", "notes"].contains(&key.as_str()) {
                return Err(format!("a flag has no field {key}"));
            }
            if !value.is_string() && !value.is_null() {
                return Err(format!("a flag's {key} is text"));
            }
            set_field(&mut f, key, value);
        }
        let name = f.get("name").and_then(Value::as_str).unwrap_or_default();
        if let Some(problem) = self.flag_name_problem(id, name) {
            return Err(problem);
        }
        self.set_record(FLAGS, id, Some(f.clone()))?;
        Ok(f)
    }

    /// Takes flag `id` away.
    pub fn remove_flag(&mut self, id: &str) -> Result<(), String> {
        self.flag(id)?;
        self.set_record(FLAGS, id, None)
    }
}
