//! An item you can use carries its own ability, its `use`, and the statuses that ability puts on.
//! Every class gets a copy of each, under ids that can't clash with its own: the ability is
//! item:<item id>, and a status is item:<item id>:<its id>. Messages about them name the class
//! items/<item id>, which the client makes from the item's file (client/src/play/itemClass.js does
//! the same).

use std::collections::BTreeSet;

use super::{Ability, Class, Status};
use crate::{Error, Result};

const ITEM_ABILITY_PREFIX: &str = "item:";
pub const ITEM_CLASS_PREFIX: &str = "items/";

/// The id an item's ability goes by in play.
pub fn item_ability_id(item: &str) -> String {
    format!("{ITEM_ABILITY_PREFIX}{item}")
}

/// What sets an item's statuses' own ids off from the item's id, which may have a `:` in it.
const STATUS_MARK: char = '#';

/// The id an item's status goes by in play.
pub fn item_status_id(item: &str, status: &str) -> String {
    format!("{ITEM_ABILITY_PREFIX}{item}{STATUS_MARK}{status}")
}

/// Whether an ability or status id is one an item carries.
pub fn from_item(id: &str) -> bool {
    id.starts_with(ITEM_ABILITY_PREFIX)
}

/// The class id messages name for an ability or status of a class: items/<item id> for one an item
/// carries, and the class's own otherwise.
pub fn class_for(class: &str, id: &str) -> String {
    let Some(rest) = id.strip_prefix(ITEM_ABILITY_PREFIX) else {
        return class.to_string();
    };
    let item = rest.split_once(STATUS_MARK).map_or(rest, |(item, _)| item);
    format!("{ITEM_CLASS_PREFIX}{item}")
}

/// Reads what an item carries, its `use` and `statuses` as JSON, as a class of its own, with the
/// ids it goes by in play. Empty statuses are none.
pub fn item_class(item: &str, r#use: &str, statuses: &str) -> Result<Class> {
    let mut c = Class {
        id: format!("{ITEM_CLASS_PREFIX}{item}"),
        ..Class::default()
    };
    let a: Option<Ability> = serde_json::from_str(r#use).map_err(|e| Error::new(format!("its use: {e}")))?;
    let mut a = a.unwrap_or_default();
    if !statuses.is_empty() {
        let list: Option<Vec<Status>> =
            serde_json::from_str(statuses).map_err(|e| Error::new(format!("its statuses: {e}")))?;
        c.statuses = list.unwrap_or_default();
    }
    let mut own = BTreeSet::new();
    for s in &mut c.statuses {
        own.insert(s.id.clone());
        s.id = item_status_id(item, &s.id);
    }
    a.id = item_ability_id(item);
    for e in &mut a.effects {
        if own.contains(&e.status) {
            e.status = item_status_id(item, &e.status);
        }
    }
    // A status's own effects can name the item's other statuses too: a trigger's, and those it
    // watches.
    for s in &mut c.statuses {
        for se in &mut s.effects {
            let se = std::sync::Arc::make_mut(se);
            if let Some(e) = &mut se.effect
                && own.contains(&e.status)
            {
                e.status = item_status_id(item, &e.status);
            }
            for id in &mut se.statuses {
                if own.contains(id) {
                    *id = item_status_id(item, id);
                }
            }
        }
    }
    c.abilities = vec![a];
    Ok(c)
}

impl Class {
    /// Gives a class what the items carry, after its own.
    pub fn with_items(&mut self, carried: &[&Class]) {
        for from in carried {
            self.abilities.extend(from.abilities.iter().cloned());
            self.statuses.extend(from.statuses.iter().cloned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn an_item_carries_its_ability_and_statuses_under_its_own_ids() {
        let r#use = r#"{"name":"Eat","target":"self","effects":[{"type":"status","affects":"self","status":"eating"},{"type":"status","affects":"self","status":"chil0001"}]}"#;
        let statuses = r#"[{"id":"eating","name":"Eating","kind":"buff","duration":20}]"#;
        let c = item_class("stock-gameplay:oat-cake", r#use, statuses).unwrap();
        let a = c.ability("item:stock-gameplay:oat-cake");
        assert!(
            c.id == "items/stock-gameplay:oat-cake"
                && a.is_some()
                && c.status("item:stock-gameplay:oat-cake#eating").is_some(),
            "got {c:?}"
        );
        let a = a.unwrap();
        assert!(
            a.effects[0].status == "item:stock-gameplay:oat-cake#eating" && a.effects[1].status == "chil0001",
            "effects name {:?} and {:?}",
            a.effects[0].status,
            a.effects[1].status
        );

        let mut mage = Class {
            id: "frst0001".into(),
            abilities: vec![Ability {
                id: "bolt".into(),
                ..Ability::default()
            }],
            ..Class::default()
        };
        mage.with_items(&[&c]);
        assert!(
            mage.ability("item:stock-gameplay:oat-cake").is_some()
                && mage.status("item:stock-gameplay:oat-cake#eating").is_some(),
            "the class didn't get what the item carries"
        );
        for (id, want) in [
            ("bolt", "frst0001"),
            ("item:stock-gameplay:oat-cake", "items/stock-gameplay:oat-cake"),
            (
                "item:stock-gameplay:oat-cake#eating",
                "items/stock-gameplay:oat-cake",
            ),
        ] {
            assert_eq!(class_for("frst0001", id), want, "class_for({id})");
        }
        assert!(
            item_class("x", r#""eat1""#, "").is_err(),
            "an id for a use read as an ability"
        );
    }
}
