//! Structure themes (`data/stock/themes.json`): the surfaces a structure's walls outside and in,
//! floors, roofs, stairs, ramps and foundations wear. The structure's theme is its outside's, and a
//! floor's is its inside's. A structure with no theme, or one this game hasn't got, wears plain.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

const STOCK: &str = include_str!("../../../../data/stock/themes.json");
const PLAIN: &str = "plain";

/// A theme's surfaces, each as a slab's surface is written.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub id: String,
    pub walls: Walls,
    pub floor: Value,
    pub roof: Value,
    pub stairs: Value,
    pub ramp: Value,
    pub foundation: Value,
    pub trim: Trim,
    /// The styles its doorways and archways, and its windows and slits, wear.
    pub door: String,
    pub window: String,
    pub scatter: Scatter,
}

/// The marks a theme scatters on each surface it's worn on: each kind's density, marks per 100 sq
/// ft, in the order the theme gives them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Scatter {
    pub walls: Densities,
    pub floors: Densities,
    pub ceilings: Densities,
}

impl Scatter {
    /// The densities on `surface`: "walls", "floors" or "ceilings".
    pub fn on(&self, surface: &str) -> &Densities {
        match surface {
            "walls" => &self.walls,
            "floors" => &self.floors,
            _ => &self.ceilings,
        }
    }
}

/// Kinds and their densities, in the order they're written.
#[derive(Debug, Clone, Default)]
pub struct Densities(pub Vec<(String, f64)>);

impl Densities {
    pub fn of(&self, kind: &str) -> f64 {
        self.0.iter().find(|(k, _)| k == kind).map_or(0.0, |(_, d)| *d)
    }
}

impl<'de> Deserialize<'de> for Densities {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Densities, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Densities;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("kinds' densities")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Densities, A::Error> {
                let mut out = Vec::new();
                while let Some((k, v)) = map.next_entry::<String, f64>()? {
                    out.push((k, v));
                }
                Ok(Densities(out))
            }
        }
        d.deserialize_map(Visitor)
    }
}

/// A theme's trim: what it and rails wear; whether it has posts up outside corners, beams along the
/// tops of outside faces and sills under windows; the surface of a base course along the ground
/// floor's outside, and how high and proud it stands (a height of "floor" is the whole floor's);
/// how proud its corner posts stand; and its inside trim.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trim {
    pub surface: Option<Value>,
    pub corners: bool,
    pub beams: bool,
    pub sills: bool,
    pub base: Option<Value>,
    pub base_height: Option<Value>,
    pub base_proud: Option<f64>,
    pub corner_proud: Option<f64>,
    pub inside: Option<InsideTrim>,
}

/// Inside trim along a wall's sides facing into its floor: a baseboard, a chair rail and a crown
/// moulding, in its own surface or else its theme's trim's.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InsideTrim {
    pub baseboard: bool,
    pub chair_rail: bool,
    pub crown: bool,
    pub surface: Option<Value>,
}

/// An opening's style: its frame (none, square, broken or columns), its head (flat, round or
/// pointed), its door (plank, double or iron), whether it has a raised portcullis, its glass, its
/// mullions, lattice or shutters, and what its frame and bars wear over its theme's trim.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Style {
    pub id: String,
    pub frame: String,
    pub head: String,
    pub door: String,
    pub portcullis: bool,
    pub glass: String,
    pub mullions: bool,
    pub lattice: bool,
    pub shutters: bool,
    pub surface: Option<Value>,
}

/// What a theme's walls wear outside and in.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Walls {
    pub outside: Value,
    pub inside: Value,
}

struct Stock {
    themes: HashMap<String, Theme>,
    styles: HashMap<String, Style>,
}

fn stock() -> &'static Stock {
    static STOCK_THEMES: OnceLock<Stock> = OnceLock::new();
    STOCK_THEMES.get_or_init(|| {
        #[derive(Deserialize)]
        struct File {
            themes: Vec<Theme>,
            styles: Vec<Style>,
        }
        let file: File = serde_json::from_str(STOCK).expect("the stock themes read");
        Stock {
            themes: file.themes.into_iter().map(|t| (t.id.clone(), t)).collect(),
            styles: file.styles.into_iter().map(|s| (s.id.clone(), s)).collect(),
        }
    })
}

fn themes() -> &'static HashMap<String, Theme> {
    &stock().themes
}

/// The style with the id, or the plain gap's for one this game hasn't got.
pub fn style_of(id: &str) -> &'static Style {
    let styles = &stock().styles;
    styles.get(id).unwrap_or_else(|| &styles[PLAIN])
}

/// Whether an opening of the kind is a door's, a doorway or an archway.
pub fn is_door(kind: &str) -> bool {
    kind == "doorway" || kind == "archway"
}

/// Whether an opening of the kind is a window or a slit.
pub fn is_window(kind: &str) -> bool {
    kind == "window" || kind == "slit"
}

/// The style opening `o` wears in a wall whose theme is `theme`: a gap's always plain, its own
/// over its theme's door or window style.
pub fn opening_style(o: &wanderdelve_ground::StructureOpening, theme: &Theme) -> &'static Style {
    if o.kind == "gap" {
        return style_of(PLAIN);
    }
    if !o.style.is_empty() && stock().styles.contains_key(&o.style) {
        return style_of(&o.style);
    }
    style_of(if is_door(&o.kind) {
        &theme.door
    } else {
        &theme.window
    })
}

/// The theme with the id, or plain for one this game hasn't got.
pub fn theme_of(id: &str) -> &'static Theme {
    themes().get(id).unwrap_or_else(|| &themes()[PLAIN])
}
