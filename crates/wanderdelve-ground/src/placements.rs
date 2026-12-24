//! Placements: the trees and objects that stand in a tile, each one stored where it is, in its
//! plate's `o` line, naming the plate's kinds from its `k` line, and those with settings of their
//! own with an id, their settings in the tile's `d` lines (client/src/v2/placements.js has the
//! format and writes it).

use std::collections::BTreeMap;

use wanderdelve_source::placements::Present;

use crate::solids::SolidRecipe;
use crate::things::Blocking;

// a doubling

/// One tree or object standing in a tile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placement {
    pub kind: String,
    /// Continent feet.
    pub x: f64,
    pub z: f64,
    /// Its facing, radians about the world's vertical.
    pub yaw: f64,
    /// Radians it leans forward about its own side-to-side axis, after its spin, before its yaw.
    pub tilt: f64,
    /// Radians about its own upright axis, as built.
    pub spin: f64,
    pub scale: f64,
    /// How many segments of a repeating kind it has; 0 is taken as 1.
    pub segments: u16,
    /// For a ladder, where it puts you at each end, in place of its kind's spots.
    pub spots: Option<wanderdelve_source::placements::Spots>,
    /// Placed by hand, so tools that fill an area leave it alone.
    pub hand: bool,
    /// y is its height, not how far it stands over the ground.
    pub absolute: bool,
    /// Feet: its height when absolute, else its lift over the ground.
    pub y: f64,
    /// With settings of its own, its id, and its settings as its `d` line keeps them.
    pub id: String,
    pub settings: Option<String>,
    /// Its own blocking, or None for its kind's (placement_blocking).
    pub blocking: Option<Blocking>,
}

/// How a placement of a kind with recipe `kind` stands in the way, as client/src/v2/placements.js
/// blockingOf: its own, or else none for a kind walked through, low for a lowBlocking one, full for
/// the rest.
pub fn placement_blocking(p: &Placement, kind: Option<&SolidRecipe>) -> Blocking {
    match (p.blocking, kind) {
        (Some(b), _) => b,
        (None, Some(k)) if k.walk_through => Blocking::None,
        (None, Some(k)) if k.low_blocking => Blocking::Low,
        _ => Blocking::Full,
    }
}

/// How a placement says it looks beyond its kind: its palette parameters' colours, "#rrggbb" each
/// in order, and its signs' wording, by each sign's name, as its settings say; and how many
/// segments of a repeating kind it has, 0 or 1 for one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Looks {
    pub colors: Vec<String>,
    pub texts: BTreeMap<String, String>,
    pub segments: u16,
}

impl Placement {
    /// Whether its settings say its light shines only at night, in place of what its kind says;
    /// None where they say nothing of it.
    pub fn night_light(&self) -> Option<bool> {
        let settings: serde_json::Value = serde_json::from_str(self.settings.as_deref()?).ok()?;
        settings["light"]["night"].as_bool()
    }

    /// Which characters its settings say it's there for, or None for everyone. One whose settings
    /// make no sense of it is there for everyone too: a package with one isn't made into a release.
    pub fn present(&self) -> Option<Present> {
        let settings: serde_json::Value = serde_json::from_str(self.settings.as_deref()?).ok()?;
        Present::of(settings.as_object()?)?.ok()
    }

    /// How its settings say it looks, or None where they say nothing of it. What isn't a string
    /// is left out.
    pub fn looks(&self) -> Option<Looks> {
        let segments = self.segments;
        let settings: serde_json::Value = self
            .settings
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let colors: Vec<String> = settings["colors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_str().map(String::from))
            .collect();
        let texts: BTreeMap<String, String> = settings["texts"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, text)| Some((name.clone(), text.as_str()?.to_string())))
            .collect();
        (!colors.is_empty() || !texts.is_empty() || segments > 1).then_some(Looks {
            colors,
            texts,
            segments,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_blocking_goes_over_its_kinds() {
        let recipe = |walk_through, low_blocking| SolidRecipe {
            walk_through,
            low_blocking,
            ..Default::default()
        };
        let own = |b| Placement {
            blocking: b,
            ..Default::default()
        };
        assert_eq!(placement_blocking(&own(None), None), Blocking::Full);
        assert_eq!(
            placement_blocking(&own(None), Some(&recipe(false, false))),
            Blocking::Full
        );
        assert_eq!(
            placement_blocking(&own(None), Some(&recipe(true, false))),
            Blocking::None
        );
        assert_eq!(
            placement_blocking(&own(None), Some(&recipe(false, true))),
            Blocking::Low
        );
        assert_eq!(
            placement_blocking(&own(Some(Blocking::Full)), Some(&recipe(false, true))),
            Blocking::Full
        );
        assert_eq!(
            placement_blocking(&own(Some(Blocking::None)), Some(&recipe(false, false))),
            Blocking::None
        );
    }

    #[test]
    fn a_placement_of_more_than_one_segment_looks_its_own() {
        let segments = |n, settings: Option<&str>| Placement {
            segments: n,
            settings: settings.map(String::from),
            ..Default::default()
        };
        assert_eq!(segments(1, None).looks(), None);
        assert_eq!(segments(3, None).looks().unwrap().segments, 3);
        let red = segments(4, Some(r##"{"colors": ["#aa2020"]}"##)).looks().unwrap();
        assert_eq!((red.colors, red.segments), (vec!["#aa2020".to_string()], 4));
        assert_eq!(segments(1, Some("not json")).looks(), None);
    }
}
