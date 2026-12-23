use super::trades::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 57] = [
    ("anvil", 2.6),
    ("apothecary shelf", 7.0),
    ("armor stand", 6.05),
    ("bakery oven", 6.6),
    ("bar counter", 3.4),
    ("beehive skep", 3.7),
    ("beer barrels", 3.06),
    ("bellows", 1.5),
    ("bolts of cloth", 1.7),
    ("boots", 1.2),
    ("bottle shelf", 7.2),
    ("butcher's block", 3.25),
    ("card table", 2.97),
    ("carpenter's bench", 3.5),
    ("cobbler's bench", 3.0),
    ("corner bar", 3.4),
    ("dartboard", 5.9),
    ("dice table", 3.05),
    ("distillery", 5.56),
    ("drying herbs", 7.15),
    ("drying hides", 7.0),
    ("flour sacks", 2.55),
    ("grindstone", 3.4),
    ("horseshoes", 0.1),
    ("iron ingots 1", 0.9),
    ("iron ingots 2", 0.9),
    ("iron ingots 3", 0.9),
    ("keg on a stand", 2.41),
    ("keg rack", 4.0),
    ("kiln", 6.8),
    ("lumber stack", 1.6),
    ("market scales", 3.05),
    ("meat hooks", 7.3),
    ("menu board", 7.0),
    ("mortar and pestle", 1.29),
    ("nail barrel", 2.4),
    ("ore cart", 2.7),
    ("pie on a sill", 0.37),
    ("potion bottles 1", 0.87),
    ("potion bottles 2", 0.77),
    ("potion bottles 3", 0.84),
    ("potion bottles 4", 0.85),
    ("potion bottles 5", 0.86),
    ("potter's wheel", 2.25),
    ("printing press", 7.5),
    ("quench tub", 1.85),
    ("scribe's desk", 3.51),
    ("sewing table", 3.1),
    ("shield on the wall", 6.3),
    ("stone forge", 9.0),
    ("sword on a rack", 4.5),
    ("tailor's dummy", 5.5),
    ("tanning vat", 2.6),
    ("tongs and hammer", 0.3),
    ("tool rack", 5.9),
    ("wax vats", 1.45),
    ("wood shavings", 0.2),
];

#[test]
fn trades_keep_their_old_heights() {
    let heights: BTreeMap<String, f64> = build()
        .into_iter()
        .map(|m| {
            let mut d = m.definition().unwrap_or_else(|e| panic!("{e}"));
            wanderdelve_edit::catalog_objects::prepare_object(&mut d, None)
                .unwrap_or_else(|e| panic!("{}: {e}", m.name));
            (m.name, d["height"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(heights.len(), OLD.len());
    let off: Vec<String> = OLD
        .iter()
        .filter(|(name, high)| (heights[*name] - high).abs() > (high * 0.12).max(0.1))
        .map(|(name, high)| format!("{name}: {} for {high}", heights[*name]))
        .collect();
    assert!(off.is_empty(), "{off:#?}");
}
