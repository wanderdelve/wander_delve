use super::harbour::build;
use std::collections::BTreeMap;

/// Every object in the collection, and its old height.
const OLD: [(&str, f64); 48] = [
    ("anchor", 7.8),
    ("bollard", 2.3),
    ("bowsprit", 10.89),
    ("buoy", 3.75),
    ("buoys 1", 4.0),
    ("buoys 2", 4.0),
    ("buoys 3", 4.0),
    ("capstan", 4.2),
    ("clam totem", 10.1),
    ("coiled rope 1", 1.35),
    ("coiled rope 2", 1.35),
    ("coiled rope 3", 0.69),
    ("dock crane", 16.46),
    ("fish barrels 1", 2.75),
    ("fish barrels 2", 2.75),
    ("fish barrels 3", 2.75),
    ("fishing boat", 17.0),
    ("gangplank", 4.84),
    ("giant conch", 3.3),
    ("glass floats", 0.96),
    ("great lighthouse lamp", 11.0),
    ("gutting table", 3.07),
    ("hammock", 5.51),
    ("hanging net", 8.0),
    ("lighthouse lamp", 5.5),
    ("lobster pot", 1.45),
    ("lobster pot stack", 4.0),
    ("mast section", 1.0),
    ("mast top", 3.0),
    ("mooring post", 6.0),
    ("net pile", 1.0),
    ("pair of oars", 0.28),
    ("pier section", 7.0),
    ("rope coil", 0.84),
    ("rowboat", 2.41),
    ("shell piles 1", 0.4),
    ("shell piles 2", 0.36),
    ("shell piles 3", 0.4),
    ("ship's figurehead", 5.0),
    ("ship's mast", 30.0),
    ("ship's wheel", 6.0),
    ("shrouds", 22.08),
    ("square sail", 19.95),
    ("steering oar", 5.8),
    ("thwart", 1.55),
    ("treasure map table", 2.92),
    ("upturned boat", 2.0),
    ("wrecked hull", 5.61),
];

#[test]
fn harbour_keep_their_old_heights() {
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
