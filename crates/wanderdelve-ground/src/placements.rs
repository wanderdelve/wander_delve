//! Placements: the trees and objects that stand in a tile, each one stored where it is, in its
//! plate's `o` line, naming the plate's kinds from its `k` line, and those with settings of their
//! own with an id, their settings in the tile's `d` lines (client/src/v2/placements.js has the
//! format and writes it).

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

use crate::digits::read_digits;
use crate::plate::LEVEL_OFFSET;
use crate::solids::SolidRecipe;
use crate::things::Blocking;
use crate::{Result, bail};

const PLACED_HAND: i64 = 1;
const PLACED_ABSOLUTE: i64 = 2;
const PLACED_SETTINGS: i64 = 4;
const PLACED_ID_LENGTH: usize = 8;
const LIFT_OFFSET: i64 = 32;
const SCALE_ZERO: i64 = 30;
const SCALE_STEPS: f64 = 15.0; // a doubling
const TURN_STEPS: f64 = 64.0;
const PLACED_BLOCKING_SHIFT: i64 = 3;

/// One tree or object standing in a tile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placement {
    pub kind: String,
    /// Continent feet.
    pub x: f64,
    pub z: f64,
    /// Radians.
    pub yaw: f64,
    pub scale: f64,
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

/// A placement's own blocking, by the two bits over its flags' others.
const PLACEMENT_BLOCKINGS: [Option<Blocking>; 4] = [
    None,
    Some(Blocking::None),
    Some(Blocking::Low),
    Some(Blocking::Full),
];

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

/// Reads a plate's `k` line: the kinds its placements name, each by its place there.
pub fn read_kinds(line: &str) -> Vec<String> {
    line.strip_prefix("k ")
        .unwrap_or(line)
        .split_whitespace()
        .map(String::from)
        .collect()
}

/// How a placement's settings say it looks beyond its kind: its palette parameters' colours,
/// "#rrggbb" each in order, and its signs' wording, by each sign's name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Looks {
    pub colors: Vec<String>,
    pub texts: BTreeMap<String, String>,
}

impl Placement {
    /// Whether its settings say its light shines only at night, in place of what its kind says;
    /// None where they say nothing of it.
    pub fn night_light(&self) -> Option<bool> {
        let settings: serde_json::Value = serde_json::from_str(self.settings.as_deref()?).ok()?;
        settings["light"]["night"].as_bool()
    }

    /// How its settings say it looks, or None where they say nothing of it. What isn't a string
    /// is left out.
    pub fn looks(&self) -> Option<Looks> {
        let settings: serde_json::Value = serde_json::from_str(self.settings.as_deref()?).ok()?;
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
        (!colors.is_empty() || !texts.is_empty()).then_some(Looks { colors, texts })
    }
}

/// Reads a tile's `o` line, the tile's corner at (x0, z0), with the settings its `d` lines,
/// `details`, give those that have them.
pub fn read_placements(
    line: &str,
    x0: f64,
    z0: f64,
    kinds: &[String],
    details: &[&str],
) -> Result<Vec<Placement>> {
    let mut settings = HashMap::new();
    for d in details {
        let rest = d.strip_prefix("d ").unwrap_or(d);
        match rest.split_once(' ') {
            Some((id, raw)) if serde_json::from_str::<serde::de::IgnoredAny>(raw).is_ok() => {
                settings.insert(id, raw);
            }
            _ => bail!("a d line that isn't an id and JSON: {:?}", &d[..d.len().min(40)]),
        }
    }
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut p = 2;
    while p < b.len() {
        let mut v = [0i64; 7];
        for (n, (width, off)) in [(2, 0), (2, 2), (2, 4), (1, 6), (1, 7), (1, 8), (1, 9)]
            .into_iter()
            .enumerate()
        {
            v[n] = read_digits(b, p + off, width).map_err(|e| e.context(format!("placement at {p}")))?;
        }
        let Some(kind) = kinds.get(v[2] as usize) else {
            bail!("placement kind {} isn't in the plate's {}", v[2], kinds.len());
        };
        let mut pl = Placement {
            kind: kind.clone(),
            x: x0 + v[0] as f64 / 4.0,
            z: z0 + v[1] as f64 / 4.0,
            yaw: v[3] as f64 * 2.0 * PI / TURN_STEPS,
            scale: 2f64.powf((v[4] - SCALE_ZERO) as f64 / SCALE_STEPS),
            hand: v[5] & PLACED_HAND != 0,
            blocking: PLACEMENT_BLOCKINGS[((v[5] >> PLACED_BLOCKING_SHIFT) & 3) as usize],
            ..Default::default()
        };
        if v[5] & PLACED_ABSOLUTE != 0 {
            let y = read_digits(b, p + 9, 3).map_err(|e| e.context(format!("placement at {p}")))?;
            pl.absolute = true;
            pl.y = (y - LEVEL_OFFSET) as f64 / 4.0;
            p += 12;
        } else {
            pl.y = (v[6] - LIFT_OFFSET) as f64 / 4.0;
            p += 10;
        }
        if v[5] & PLACED_SETTINGS != 0 {
            if p + PLACED_ID_LENGTH > b.len() {
                bail!("placement id at {p} cut short");
            }
            pl.id = line[p..p + PLACED_ID_LENGTH].to_string();
            let Some(raw) = settings.get(pl.id.as_str()) else {
                bail!("placement {} has no d line", pl.id);
            };
            pl.settings = Some(raw.to_string());
            p += PLACED_ID_LENGTH;
        }
        out.push(pl);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placements_refused() {
        let rock = vec!["rock".to_string()];
        for line in [
            "o AAAAAAAYA",
            "o AAAAAAAYCAA",
            "o AAAAABAYAg",
            "o AAAAAAAYEgobjx000",
        ] {
            assert!(read_placements(line, 0.0, 0.0, &rock, &[]).is_err(), "{line}");
        }
        // With settings, its d line has to be there, and JSON.
        for details in [vec![], vec!["d objx0001 {bad"], vec!["d objx0002 {}"]] {
            assert!(
                read_placements("o AAAAAAAYEgobjx0001", 0.0, 0.0, &rock, &details).is_err(),
                "{details:?}"
            );
        }
        let got = read_placements(
            "o AAAAAAAYEgobjx0001",
            0.0,
            0.0,
            &rock,
            &[r#"d objx0001 {"label":"x"}"#],
        )
        .unwrap();
        assert_eq!(got[0].id, "objx0001");
        assert_eq!(got[0].settings.as_deref(), Some(r#"{"label":"x"}"#));
        assert_eq!(got[0].looks(), None, "a label says nothing of how it looks");
    }

    #[test]
    fn a_placements_colours_and_wording_come_from_its_settings() {
        let rock = vec!["rock".to_string()];
        let got = read_placements(
            "o AAAAAAAYEgobjx0001AAAAAAAYAg",
            0.0,
            0.0,
            &rock,
            &[r##"d objx0001 {"colors":["#aa0000",7,"#00bb00"],"texts":{"east":"Oakby","west":3}}"##],
        )
        .unwrap();
        let looks = got[0].looks().unwrap();
        assert_eq!(looks.colors, ["#aa0000", "#00bb00"]);
        assert_eq!(
            looks.texts.into_iter().collect::<Vec<_>>(),
            [("east".to_string(), "Oakby".to_string())]
        );
        assert_eq!(
            got[1].looks(),
            None,
            "one with no settings looks as its kind does"
        );
    }

    #[test]
    fn a_placements_own_night_setting_comes_from_its_settings() {
        let rock = vec!["rock".to_string()];
        let got = read_placements(
            "o AAAAAAAYEgobjx0001AAAAAAAYEgobjx0002AAAAAAAYAg",
            0.0,
            0.0,
            &rock,
            &[
                r#"d objx0001 {"light":{"night":false}}"#,
                r#"d objx0002 {"label":"x"}"#,
            ],
        )
        .unwrap();
        assert_eq!(got[0].night_light(), Some(false));
        assert_eq!(got[1].night_light(), None);
        assert_eq!(got[2].night_light(), None, "one with no settings");
    }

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
}
