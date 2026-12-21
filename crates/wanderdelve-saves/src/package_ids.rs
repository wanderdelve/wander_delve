//! What a save file's ids were before the stock items, classes, origins and professions came from
//! packages, and what they are now, for the migration that renames them: `stock/oat-cake` is
//! `stock-gameplay:oat-cake`, `stock/knight` is `stock-gameplay:knight`, `tailoring/linen-sash` is
//! `stock-gameplay:tailoring/linen-sash`, and an item's status `item:stock/x:s` is
//! `item:stock-gameplay:x#s`.

use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
use serde_json::Value;

/// The stock classes and origins, which went to stock-gameplay.
const PEOPLE: &[&str] = &[
    "cleric", "druid", "dwarf", "elf", "gnome", "halfling", "human", "knight", "monk",
];

/// The stock professions, whose items went to stock-gameplay with them.
const PROFESSIONS: &[&str] = &[
    "alchemy",
    "blacksmithing",
    "cooking",
    "enchanting",
    "engineering",
    "first-aid",
    "fishing",
    "herbalism",
    "leatherworking",
    "mining",
    "skinning",
    "tailoring",
];

/// What an item id was before is now. Ids that aren't the stock ones' stay.
fn item(id: &str) -> String {
    if let Some(name) = id.strip_prefix("stock/")
        && !name.contains('/')
    {
        return format!("stock-gameplay:{name}");
    }
    match id.split_once('/') {
        Some((profession, _)) if PROFESSIONS.contains(&profession) => format!("stock-gameplay:{id}"),
        _ => id.to_string(),
    }
}

/// What an id a save file keeps was before is now: a stock class's or origin's, an item's, an
/// item's ability or status, `item:<item>` and `item:<item>:<status>`, or an item's class,
/// `items/<item>`. Others stay.
pub(crate) fn package_id(id: &str) -> String {
    if let Some(name) = id.strip_prefix("stock/")
        && PEOPLE.contains(&name)
    {
        return format!("stock-gameplay:{name}");
    }
    if let Some(rest) = id.strip_prefix("item:") {
        // An item's id was always <collection>/<id> before, so a colon after a slash parted an
        // item from its status, and one before it is a package's, already renamed.
        return match rest.split_once(':') {
            Some((it, status)) if it.contains('/') => format!("item:{}#{status}", item(it)),
            Some(_) => id.to_string(),
            None => format!("item:{}", item(rest)),
        };
    }
    if let Some(rest) = id.strip_prefix("items/") {
        return format!("items/{}", item(rest));
    }
    item(id)
}

/// JSON with each string in it, and each key, renamed by `package_id`. Text that isn't JSON stays.
pub(crate) fn package_ids(text: &str) -> String {
    fn renamed(v: Value) -> Value {
        match v {
            Value::String(s) => Value::String(package_id(&s)),
            Value::Array(list) => Value::Array(list.into_iter().map(renamed).collect()),
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(k, v)| (package_id(&k), renamed(v)))
                    .collect(),
            ),
            v => v,
        }
    }
    match serde_json::from_str::<Value>(text) {
        Ok(v) => renamed(v).to_string(),
        Err(_) => text.to_string(),
    }
}

/// Gives connection `conn` the migration's functions, `package_id` and `package_ids`, each
/// leaving NULL as it is.
pub(crate) fn register(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    for (name, f) in [
        ("package_id", package_id as fn(&str) -> String),
        ("package_ids", package_ids),
    ] {
        conn.create_scalar_function(name, 1, flags, move |ctx| {
            Ok(ctx.get::<Option<String>>(0)?.map(|text| f(&text)))
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_the_stock_ids_and_leaves_the_rest() {
        for (before, after) in [
            ("stock/knight", "stock-gameplay:knight"),
            ("stock/human", "stock-gameplay:human"),
            ("stock/oat-cake", "stock-gameplay:oat-cake"),
            ("tailoring/linen-sash", "stock-gameplay:tailoring/linen-sash"),
            ("item:stock/oat-cake", "item:stock-gameplay:oat-cake"),
            ("item:stock/oat-cake:fed", "item:stock-gameplay:oat-cake#fed"),
            (
                "item:first-aid/linen-bandage:bandaged",
                "item:stock-gameplay:first-aid/linen-bandage#bandaged",
            ),
            ("items/stock/oat-cake", "items/stock-gameplay:oat-cake"),
            ("custom/iron-ring", "custom/iron-ring"),
            ("item:custom/ring:glow", "item:custom/ring#glow"),
            ("stock/kills/10", "stock/kills/10"),
            ("overcukn", "overcukn"),
        ] {
            assert_eq!(package_id(before), after, "{before}");
            assert_eq!(package_id(after), after, "{after} renamed again");
        }
    }

    #[test]
    fn renames_the_ids_in_json() {
        let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        assert_eq!(
            json(&package_ids(
                r#"{"item":"stock/sack","rolled":{"template":"stock/sword"},"enchant":"enchanting/scroll"}"#
            )),
            json(
                r#"{"item":"stock-gameplay:sack","rolled":{"template":"stock-gameplay:sword"},"enchant":"stock-gameplay:enchanting/scroll"}"#
            )
        );
        assert_eq!(
            package_ids(r#"{"item:stock/cake":3.5}"#),
            r#"{"item:stock-gameplay:cake":3.5}"#
        );
        assert_eq!(package_ids("not json"), "not json");
    }
}
