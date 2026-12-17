//! The scores that play in zones and locations, by the names packages have them by.

use serde_json::{Map, Value, json};

use crate::Editing;

/// Somewhere that names a score, by the id of its zone or location. A cave's is set with its
/// theme (`cave_ops`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place<'a> {
    Zone(&'a str),
    /// Inside a location's own outline.
    Location(&'a str),
    /// In the rest of a location's region, round it.
    Region(&'a str),
}

impl Place<'_> {
    /// The field its record names its score in.
    pub fn field(self) -> &'static str {
        match self {
            Place::Zone(_) | Place::Location(_) => "score",
            Place::Region(_) => "regionScore",
        }
    }
}

/// The name that means silence.
pub const SILENCE: &str = "none";

/// Whether `name` could be a score's: `<package>:<name>`, or a name alone for the package's own.
fn could_name(name: &str) -> bool {
    let slug = |s: &str| {
        s.split('-').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    };
    match name.split_once(':') {
        Some((package, name)) => slug(package) && slug(name),
        None => slug(name),
    }
}

fn put(rest: &mut Map<String, Value>, field: &str, score: Option<&str>) {
    match score {
        Some(s) => rest.insert(field.into(), json!(s)),
        None => rest.remove(field),
    };
}

impl Editing {
    /// Has `score` play in `place`, SILENCE for silence, or None for whatever plays round it.
    pub fn set_music(&mut self, place: Place, score: Option<&str>) -> Result<(), String> {
        if let Some(s) = score
            && !could_name(s)
        {
            return Err(format!(
                "{s} isn't a score's name: give <package>:<name>, or {SILENCE}"
            ));
        }
        match place {
            Place::Zone(id) => {
                let mut zone = self.zone(id)?;
                put(&mut zone.rest, place.field(), score);
                self.put_rows(crate::zones::KIND, &[zone], &[])
            }
            Place::Location(id) | Place::Region(id) => {
                let mut location = self.location(id)?;
                put(&mut location.rest, place.field(), score);
                self.put_rows(crate::locations::KIND, &[location], &[])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{open, square};

    #[test]
    fn a_zone_a_location_and_its_region_each_name_a_score_or_silence() {
        let (dir, mut editing) = open();
        let glen = editing.add_zone("Glen", &square(0.0, 0.0, 1200.0)).unwrap().zone;
        let inn = editing.add_location("Inn", &square(150.0, 550.0, 100.0)).unwrap();
        let region = editing.location(&inn.id).unwrap().region;
        editing
            .set_music(Place::Zone(&glen.id), Some("stock-music:green-vale"))
            .unwrap();
        editing
            .set_music(Place::Location(&inn.id), Some("quiet-inn"))
            .unwrap();
        editing.set_music(Place::Region(&inn.id), Some(SILENCE)).unwrap();
        editing.end_stroke();
        editing.save().unwrap();
        let saved = wanderdelve_source::Package::read(dir.path()).unwrap();
        let records = &saved.lands["main"].records;
        assert_eq!(
            records.get("zones", &glen.id).unwrap()["score"],
            "stock-music:green-vale"
        );
        let l = records.get("locations", &inn.id).unwrap();
        assert_eq!(
            (&l["score"], &l["regionScore"]),
            (&json!("quiet-inn"), &json!("none"))
        );
        assert_eq!(
            editing.location(&inn.id).unwrap().region,
            region,
            "its region stays"
        );

        editing.set_music(Place::Location(&inn.id), None).unwrap();
        let rest = editing.location(&inn.id).unwrap().rest;
        assert!(!rest.contains_key("score") && rest.contains_key("regionScore"));
        for bad in ["", "Quiet Inn", "a:b:c", "stock-music:"] {
            assert!(
                editing.set_music(Place::Zone(&glen.id), Some(bad)).is_err(),
                "{bad}"
            );
        }
        assert!(editing.set_music(Place::Zone("gone"), None).is_err());
    }
}
