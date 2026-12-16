//! Which caves are near a place, what a new one there's named, and the looks and music there are for
//! them.
use crate::Editing;
use crate::drawn_caves::DrawnCave;

/// How near a cave has to be for a new entrance or draft to be offered to join it, feet.
pub const JOIN_FT: f64 = 1000.;

/// A cave theme or score: the name a cave has it by, and what it's called.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub name: String,
    pub title: String,
}

/// How far a cave is from (x, z) across the ground: from its air's box, or an entrance's mouth.
fn away(cave: &DrawnCave, [x, z]: [f64; 2]) -> f64 {
    let b = cave.air.bounds.map(|v| v as f64);
    let off = |v: f64, lo: f64, hi: f64| (lo - v).max(v - hi).max(0.);
    let air = off(x, b[0], b[3]).hypot(off(z, b[2], b[5]));
    let mouths = cave.laid.iter().map(|l| l.entrance.mouth);
    mouths.map(|m| (m[0] - x).hypot(m[2] - z)).fold(air, f64::min)
}

/// `name` as a cave's: lowercase words joined by hyphens.
pub fn cave_slug(name: &str) -> String {
    let lower = name.to_lowercase();
    let words = lower.split(|c: char| !c.is_ascii_alphanumeric());
    words.filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

impl Editing {
    /// The caves within `JOIN_FT` of (x, z), nearest first.
    pub fn caves_near(&self, at: [f64; 2]) -> Vec<String> {
        let caves = self.terrain.caves();
        let mut near: Vec<_> = caves.iter().map(|c| (away(c, at), &c.slug)).collect();
        near.retain(|(d, _)| *d <= JOIN_FT);
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, slug)| slug.clone()).collect()
    }

    /// A name no cave has for a new one at (x, z): its zone's, then `cave` and a number.
    pub fn new_cave_name(&self, at: [f64; 2]) -> String {
        let zone = self.zone_of(&[at]).map(|z| z.name).unwrap_or_default();
        let base = cave_slug(&format!("{zone} cave"));
        let caves = self.terrain.caves();
        (1..)
            .map(|n| format!("{base}-{n}"))
            .find(|name| caves.iter().all(|c| c.slug != *name))
            .expect("there's always another number")
    }

    /// What its packages have of kind `kind`, `cave-themes` or `scores`, for a cave to name.
    pub fn cave_looks(&self, kind: &str) -> Vec<Look> {
        let set = self.surface.as_ref().and_then(|s| s.set.as_ref());
        let listed = set.and_then(|s| s.list(kind).ok()).unwrap_or_default();
        let look = |(member, asset): (
            &wanderdelve_source::set::Member,
            wanderdelve_source::assets::Listed,
        )| {
            let title = asset.meta.get("name").and_then(serde_json::Value::as_str);
            Look {
                title: title.unwrap_or(&asset.id).to_string(),
                name: match member.slug() == self.slug() {
                    true => asset.id.clone(),
                    false => format!("{}:{}", member.slug(), asset.id),
                },
            }
        };
        listed.into_iter().map(look).collect()
    }
}
