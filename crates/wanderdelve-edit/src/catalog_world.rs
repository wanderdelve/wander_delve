//! The World's settings: making a package a World, and changing what no other command does.

use serde_json::{Map, Value, json};
use wanderdelve_world::atmospheres::Atmosphere;

use crate::catalog::Catalog;

impl Catalog {
    /// Makes the package a World called `name`, with nothing else set.
    pub fn make_world(&mut self, name: &str) -> Result<Map<String, Value>, String> {
        if self.world().is_some() {
            return Err("the package is a World already".into());
        }
        let settings = json!({"name": name});
        self.set_record("world", "settings", settings.as_object().cloned())?;
        self.world_settings()
    }

    /// The World's settings.
    pub fn world_settings(&self) -> Result<Map<String, Value>, String> {
        self.world()
            .cloned()
            .ok_or_else(|| "the package isn't a World: it has no world settings".into())
    }

    /// Sets the World's `fields`, null taking one away, and gives its settings as they are then.
    pub fn change_world_settings(
        &mut self,
        fields: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        for (key, value) in fields {
            self.check_setting(key, value)?;
        }
        self.change_world(|world| {
            for (key, value) in fields {
                if value.is_null() {
                    world.remove(key);
                } else {
                    world.insert(key.clone(), value.clone());
                }
            }
            Ok(())
        })?;
        self.world_settings()
    }

    /// Refuses a setting that isn't changed here, or a value it can't have.
    fn check_setting(&mut self, key: &str, value: &Value) -> Result<(), String> {
        let whole = |low: u64, high: u64| {
            let fits = value.is_null() || value.as_u64().is_some_and(|n| (low..=high).contains(&n));
            fits.then_some(())
                .ok_or_else(|| format!("{key} is a whole number from {low} to {high}"))
        };
        match key {
            "name" if value.as_str().is_none_or(|n| n.trim().is_empty()) => {
                Err("a World needs a name".into())
            }
            "levelCap" => whole(1, 60),
            "dailyReset" => whole(0, 23),
            "notes" if !value.is_null() && !value.is_string() => Err("notes are text".into()),
            "classes" if !value.is_null() => self.check_classes(value),
            "atmosphere" if !value.is_null() => Atmosphere::of(Some(value))
                .and_then(|a| a.problem().map(Err).or(Some(Ok(()))))
                .unwrap_or_else(|| {
                    Err("an atmosphere is light, strength, shade, fog, fogFt and share".into())
                }),
            "name" | "notes" | "classes" | "score" | "sounds" | "atmosphere" => Ok(()),
            "origins" => Err("origins are set with `origin offer`".into()),
            "professions" => Err("professions are set with `profession`".into()),
            "joins" => Err("joins are set with `world join`".into()),
            _ => Err(format!(
                "{key} isn't set here: a World's name, levelCap, dailyReset, notes, classes, score, sounds or atmosphere"
            )),
        }
    }

    /// Refuses a list of classes that isn't other packages' classes, each there when the installed
    /// packages are read.
    fn check_classes(&mut self, value: &Value) -> Result<(), String> {
        let ids: Vec<String> = serde_json::from_value(value.clone())
            .map_err(|_| "classes are a list of ids, each <package>:<id>".to_string())?;
        for id in ids {
            if !id.contains(':') {
                return Err(format!(
                    "{id} isn't another package's class, <package>:<id>: the World has its own without listing them"
                ));
            }
            if self.set().is_some() && self.named("classes", &id).is_none() {
                return Err(format!("there's no class {id}"));
            }
        }
        Ok(())
    }
}
