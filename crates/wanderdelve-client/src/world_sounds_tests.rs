//! The sounds a World names for footsteps and plain swings.

use std::sync::Arc;

use serde_json::json;
use wanderdelve_source::{Manifest, Package};
use wanderdelve_world::source::Source;

use crate::world_sounds::WorldSounds;

/// A World whose settings are `settings`, read as play reads it.
fn world_with(dir: &std::path::Path, settings: serde_json::Value) -> Source {
    let mut package = Package::new(Manifest::new("small", "Small"));
    let serde_json::Value::Object(settings) = settings else {
        unreachable!()
    };
    package.records.insert("world", "settings", settings).unwrap();
    let src = dir.join("small");
    package.write(&src).unwrap();
    let set = wanderdelve_source::PackageSet::open(&[src]).unwrap();
    Source::package(Arc::new(set), "small").unwrap()
}

#[test]
fn a_world_names_its_footstep_and_swing_or_plays_stock_sounds() {
    let stock = WorldSounds::default();
    assert_eq!(stock.footstep, "stock-audio:footstep");
    assert_eq!(stock.splash, "stock-audio:splash");
    assert_eq!(stock.swing, "stock-audio:whoosh");
    assert_eq!(WorldSounds::of(None), stock);

    let dir = tempfile::tempdir().unwrap();
    let plain = world_with(dir.path(), json!({"name": "Plain"}));
    assert_eq!(WorldSounds::of(Some(&plain)), stock);

    let dir = tempfile::tempdir().unwrap();
    let own = world_with(
        dir.path(),
        json!({"name": "Own", "sounds": {"footstep": "crunch", "splash": "slosh", "swing": "my-sounds:swish"}}),
    );
    assert_eq!(
        WorldSounds::of(Some(&own)),
        WorldSounds {
            footstep: "crunch".into(),
            splash: "slosh".into(),
            swing: "my-sounds:swish".into()
        }
    );

    let dir = tempfile::tempdir().unwrap();
    let half = world_with(
        dir.path(),
        json!({"name": "Half", "sounds": {"footstep": "crunch"}}),
    );
    assert_eq!(WorldSounds::of(Some(&half)).swing, stock.swing);
    assert_eq!(WorldSounds::of(Some(&half)).splash, stock.splash);
}
