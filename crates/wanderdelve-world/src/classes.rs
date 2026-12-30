//! A world's classes and origins, as the Go server reads them (worlds.go's readClasses,
//! stockclasses.go and origins.go): its own classes in `classes/<id>.json`, the other packages'
//! ones its World record lists in `classes`, as `<slug>:<id>`, and the origins characters are made
//! as, whose abilities, statuses and passives go with their class's.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_rules::combat::{Ability, Class, Passive, Status, reference_problems};

use crate::source::Source;

/// What a character is made as: a people or kind of being, and what it gives its characters
/// beside their class's, in the class format.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub id: String,
    pub name: String,
    /// What its people are like, a sentence or two for choosing one.
    pub description: String,
    pub body: String,
    /// How its characters may look: each setting a rule over the person base's
    /// (`data/stock/person-base.json`): a number or a string pins it, `[low, high]` bounds a
    /// slider and a list of strings limits a choice. `colors` holds a rule for each color.
    pub look: serde_json::Map<String, serde_json::Value>,
    pub abilities: Vec<Ability>,
    pub statuses: Vec<Status>,
    pub passives: Vec<Passive>,
}

impl Origin {
    /// Whether it gives its characters anything beside their class's.
    pub fn grants(&self) -> bool {
        !self.abilities.is_empty() || !self.statuses.is_empty() || !self.passives.is_empty()
    }
}

/// A class from its JSON, with what every class has.
fn class_from(raw: &[u8]) -> Result<Class, serde_json::Error> {
    let mut c: Class = serde_json::from_slice(raw)?;
    c.with_builtins();
    for problem in c.read_rotations() {
        tracing::warn!("worlds: {problem}");
    }
    Ok(c)
}

/// Where each of the world's classes comes from, and its JSON: its own, `classes/<id>.json` in
/// order of path, then the other packages' that `listed` names, naming things as the World does and as the World changes them, in its order, once each. One it
/// names that no package has is left out, with a warning; one of its own it names is there
/// already.
pub(crate) fn class_sources(source: &Source, listed: &[String]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut own = Vec::new();
    // One bad class shouldn't keep everyone out of the world.
    for (id, v) in source.own_records("classes") {
        if !id.contains('/') {
            out.push((
                format!("classes/{id}"),
                serde_json::to_vec(&v).expect("JSON writes"),
            ));
            own.push(id);
        }
    }
    let others = source.others_changed_seen("classes");
    let mut seen = Vec::new();
    for id in listed {
        if own.contains(id) || seen.contains(&id) {
            continue;
        }
        let Some((_, v)) = others.iter().find(|(seen, _)| seen == id) else {
            tracing::warn!("worlds: the World lists a class no package has: {id}");
            continue;
        };
        seen.push(id);
        out.push((id.clone(), serde_json::to_vec(&v).expect("JSON writes")));
    }
    out
}

/// The world's classes, from `class_sources`, leaving out any that don't read.
pub(crate) fn read_classes(source: &Source, listed: &[String]) -> Vec<Arc<Class>> {
    let mut out = Vec::new();
    for (path, raw) in class_sources(source, listed) {
        match class_from(&raw) {
            Ok(c) => {
                // What it names that it doesn't have does nothing in play, but whoever made it
                // should hear. Another package's is its makers' to hear about.
                if !path.contains(':')
                    && let Ok(problems) = reference_problems(&String::from_utf8_lossy(&raw))
                {
                    for p in problems {
                        tracing::warn!("worlds: {path}: {p}");
                    }
                }
                out.push(Arc::new(c));
            }
            Err(e) => tracing::warn!("worlds: skipping a class: {path}: {e}"),
        }
    }
    out
}

/// Every origin there is, by id: the world's own, `origins/<id>.json`, and the other packages',
/// `<slug>:<id>`, naming things as the World does, leaving out any it can't read or that lack an id matching the file, a name or a
/// body.
pub(crate) fn read_origins(source: &Source) -> BTreeMap<String, Origin> {
    let mut out = BTreeMap::new();
    let others = source
        .others_records("origins")
        .into_iter()
        .map(|(slug, id, mut v)| {
            source.seen(slug, "origins", &mut v);
            let seen = source.as_seen(slug, &id);
            let matches = v["id"].as_str() == Some(id.as_str());
            if matches {
                v["id"] = Value::String(seen.clone());
            }
            (seen, v)
        });
    for (id, v) in source.own_records("origins").into_iter().chain(others) {
        match serde_json::from_value::<Origin>(v).map(Some) {
            Ok(Some(o)) if o.id == id && !o.name.is_empty() && !o.body.is_empty() => {
                out.insert(o.id.clone(), o);
            }
            Ok(_) => tracing::warn!("worlds: skipping origin {id}"),
            Err(e) => tracing::warn!("worlds: skipping origin {id}: {e}"),
        }
    }
    out
}

/// Every origin there is as JSON, by id, as `read_origins` reads them.
pub(crate) fn origin_jsons(source: &Source) -> BTreeMap<String, Value> {
    let origins = read_origins(source);
    let all = source
        .own_records("origins")
        .into_iter()
        .chain(source.others_changed_seen("origins"));
    all.filter(|(id, _)| origins.contains_key(id)).collect()
}

/// The class a character made as an origin plays: the class, with the origin's abilities, statuses
/// and passives after the class's own. An origin's ability or status with an id the class already
/// uses is left out, so each id is one thing.
pub fn class_as(class: &Arc<Class>, origin: Option<&Origin>) -> Arc<Class> {
    let Some(o) = origin.filter(|o| o.grants()) else {
        return class.clone();
    };
    let mut c = Class::clone(class);
    for a in &o.abilities {
        if class.ability(&a.id).is_none() {
            c.abilities.push(a.clone());
        }
    }
    for s in &o.statuses {
        if class.status(&s.id).is_none() {
            c.statuses.push(s.clone());
        }
    }
    c.passives.extend(o.passives.iter().cloned());
    Arc::new(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_packages_classes_and_origins_are_named_with_their_package() {
        let (_dir, source) = crate::testworld::TestWorld::new("{}", &[]).source();
        let listed = [
            "stock-gameplay:warrior".to_string(),
            "stock-gameplay:nope".to_string(),
        ];
        let classes = read_classes(&source, &listed);
        let ids: Vec<&str> = classes.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["stock-gameplay:warrior"]);
        let origins = read_origins(&source);
        assert_eq!(origins["stock-gameplay:human"].id, "stock-gameplay:human");
        assert_eq!(
            origin_jsons(&source)["stock-gameplay:human"]["id"],
            "stock-gameplay:human"
        );
        assert!(!origins.contains_key("human") && !origins.contains_key("stock-gameplay:orc"));
    }

    #[test]
    fn an_origin_adds_what_the_class_hasnt_got() {
        let class: Class =
            serde_json::from_str(r#"{"id": "c", "abilities": [{"id": "jab"}], "statuses": [{"id": "s1"}]}"#)
                .unwrap();
        let class = Arc::new(class);
        let o: Origin = serde_json::from_str(
            r#"{"id": "o", "abilities": [{"id": "jab", "name": "Theirs"}, {"id": "run"}],
                "statuses": [{"id": "s1"}, {"id": "s2"}], "passives": [{"status": "s2", "level": 1}]}"#,
        )
        .unwrap();
        let c = class_as(&class, Some(&o));
        let ids: Vec<&str> = c.abilities.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["jab", "run"]);
        assert_eq!(c.statuses.len(), 2);
        assert_eq!(c.passives.len(), 1);
        assert!(Arc::ptr_eq(&class_as(&class, None), &class));
    }
}
