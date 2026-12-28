use serde_json::json;
use wanderdelve_world::atmospheres::Atmosphere;

use crate::atmospheres::{Place, land_atmosphere, set_land_atmosphere};
use crate::testing::{open, square};

fn atmosphere(v: serde_json::Value) -> Atmosphere {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_zone_a_location_and_its_region_each_name_an_atmosphere() {
    let (dir, mut editing) = open();
    let glen = editing.add_zone("Glen", &square(0.0, 0.0, 1200.0)).unwrap().zone;
    let inn = editing.add_location("Inn", &square(150.0, 550.0, 100.0)).unwrap();
    let misty = atmosphere(json!({"fog": "#c0c8d0", "fogFt": [40, 400]}));
    let warm = atmosphere(json!({"light": "#ffc080", "share": 0.3}));
    let zone = Place::Zone(glen.id.clone());
    editing.set_atmosphere(&zone, Some(&misty)).unwrap();
    editing
        .set_atmosphere(&Place::Location(inn.id.clone()), Some(&warm))
        .unwrap();
    editing
        .set_atmosphere(&Place::Region(inn.id.clone()), Some(&misty))
        .unwrap();
    editing.end_stroke();
    editing.save().unwrap();
    let saved = wanderdelve_source::Package::read(dir.path()).unwrap();
    let records = &saved.lands["main"].records;
    assert_eq!(
        records.get("zones", &glen.id).unwrap()["atmosphere"],
        json!({"fog": "#c0c8d0", "fogFt": [40.0, 400.0]})
    );
    let l = records.get("locations", &inn.id).unwrap();
    assert_eq!(l["atmosphere"]["share"], json!(0.3));
    assert!(l.contains_key("regionAtmosphere"));
    assert_eq!(editing.atmosphere(&zone).unwrap(), Some(misty));

    editing
        .set_atmosphere(&Place::Location(inn.id.clone()), None)
        .unwrap();
    assert_eq!(
        editing.atmosphere(&Place::Location(inn.id.clone())).unwrap(),
        None
    );
    let backwards = atmosphere(json!({"fogFt": [100, 10]}));
    let wrong = editing.set_atmosphere(&zone, Some(&backwards)).unwrap_err();
    assert!(wrong.contains("end further off"), "{wrong}");
    assert!(Place::read("zone:").is_err() && Place::read("biome:x").is_err());
    assert_eq!(Place::read("region:inn"), Ok(Place::Region("inn".into())));
}

#[test]
fn a_land_names_its_own_atmosphere_in_its_settings() {
    let (dir, _editing) = open();
    let dark = atmosphere(json!({"light": "#203040", "strength": 0.5}));
    set_land_atmosphere(dir.path(), "main", Some(&dark)).unwrap();
    assert_eq!(land_atmosphere(dir.path(), "main").unwrap(), Some(dark));
    let saved = wanderdelve_source::Package::read(dir.path()).unwrap();
    assert_eq!(saved.lands["main"].settings["atmosphere"]["strength"], json!(0.5));
    set_land_atmosphere(dir.path(), "main", None).unwrap();
    assert_eq!(land_atmosphere(dir.path(), "main").unwrap(), None);
    assert!(set_land_atmosphere(dir.path(), "nowhere", None).is_err());
}
