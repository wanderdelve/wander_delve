//! Structure themes, from packages' `themes` assets: the surfaces a structure's walls outside and
//! in, floors, roofs, stairs, ramps and foundations wear. The structure's theme is its outside's,
//! and a floor's is its inside's. A structure with no theme, or one its looks haven't got, wears
//! the plain theme the format gives, and an opening style they haven't got is a plain gap.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use wanderdelve_ground::StructureLooks;

use serde::Deserialize;
use serde_json::Value;

const PLAIN: &str = "plain";

/// The plain theme: plaster walls, floorboards, slate roof, and plain gaps for doors and windows.
const PLAIN_THEME: &str = r#"{"id": "plain", "walls": {"outside": "plaster", "inside": "plaster"},
    "floor": "floorboards", "roof": "slateTiles", "stairs": "woodgrain", "ramp": "stone",
    "foundation": "stoneBlocks", "door": "plain", "window": "plain"}"#;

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
    /// What the undersides of its floors and flat roofs wear: when none, a floor's own and a roof's.
    pub ceiling: Option<Value>,
    /// What its rails wear: wood when none.
    pub rail: Option<Value>,
    pub trim: Trim,
    /// The styles its doorways and archways, and its windows and slits, wear.
    pub door: String,
    pub window: String,
    pub scatter: Scatter,
    /// The colour its light fixtures burn, "#rrggbb", or None for ordinary flame.
    pub fire: Option<String>,
    /// The looks a World's theme came from, whose opening styles its openings wear.
    #[serde(skip)]
    pub looks: Option<&'static StructureLooks>,
}

impl Theme {
    /// What the undersides of its floors and flat roofs wear.
    pub fn ceiling(&self) -> &Value {
        self.ceiling.as_ref().unwrap_or(&self.floor)
    }
}

/// The marks a theme scatters on each surface it's worn on: each kind's density, marks per 100 sq
/// ft, in the order the theme gives them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Scatter {
    pub walls: Densities,
    pub floors: Densities,
    pub ceilings: Densities,
    /// How the kinds it scatters glow, in place of each kind's own, by kind.
    pub glow: std::collections::BTreeMap<String, MarkGlow>,
}

/// How a kind of mark glows: the colour it shines, "#rrggbb", and how much of it shines by itself
/// rather than taking the light, 0 to 1.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MarkGlow {
    pub color: String,
    pub share: f64,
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
/// how proud its corner posts stand; its timber frame; and its inside trim.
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
    pub frame: Option<Frame>,
    pub inside: Option<InsideTrim>,
}

/// A timber frame on the outside walls and gables: posts about `spacing` ft apart, each timber
/// `width` ft wide standing `proud` ft out, braces across panels where it has them, rails across
/// at `rails` ft over each floor besides its foot and top, in its own surface or else the trim's.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub spacing: f64,
    pub width: f64,
    pub proud: f64,
    pub braces: bool,
    pub rails: Vec<f64>,
    pub surface: Option<Value>,
}

impl Default for Frame {
    fn default() -> Frame {
        Frame {
            spacing: 6.0,
            width: 1.0,
            proud: 0.25,
            braces: false,
            rails: Vec::new(),
            surface: None,
        }
    }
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

/// The plain theme the format gives.
pub fn plain_theme() -> &'static Theme {
    static PLAIN_ONE: LazyLock<Theme> =
        LazyLock::new(|| serde_json::from_str(PLAIN_THEME).expect("the plain theme reads"));
    &PLAIN_ONE
}

/// The plain gap, the style the format gives.
pub fn plain_style() -> &'static Style {
    static PLAIN_ONE: LazyLock<Style> = LazyLock::new(|| Style {
        id: PLAIN.into(),
        frame: "none".into(),
        ..Default::default()
    });
    &PLAIN_ONE
}

/// The looks of the test package set's stock structures, each by bare id as stock-objects has
/// it.
#[cfg(test)]
fn stock_looks() -> &'static wanderdelve_ground::StructureLooks {
    static LOOKS: LazyLock<&'static wanderdelve_ground::StructureLooks> =
        LazyLock::new(|| wanderdelve_ground::StructureLooks::of(&crate::testworld::set(), "stock-objects"));
    &LOOKS
}

/// The test package set's stock theme `id`.
#[cfg(test)]
pub fn stock_theme(id: &str) -> &'static Theme {
    theme_in(Some(stock_looks()), id)
}

/// Structure `s` wearing the looks of the test package set's stock structures.
#[cfg(test)]
pub fn stock_worn(mut s: wanderdelve_ground::Structure) -> wanderdelve_ground::Structure {
    s.wear(Some(stock_looks()));
    s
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
        return plain_style();
    }
    let known = theme
        .looks
        .is_some_and(|looks| looks.openings.contains_key(&o.style));
    if !o.style.is_empty() && known {
        return style_in(theme.looks, &o.style);
    }
    style_in(
        theme.looks,
        if is_door(&o.kind) {
            &theme.door
        } else {
            &theme.window
        },
    )
}

/// Looks `looks`' theme `id`, or plain for one there isn't. A door or window style it names bare
/// is its own package's. Each is read once and kept for as long as the program runs.
pub fn theme_in(looks: Option<&'static StructureLooks>, id: &str) -> &'static Theme {
    let Some(v) = looks.and_then(|looks| looks.themes.get(id)) else {
        return plain_theme();
    };
    let looks = looks.expect("it has the theme");
    static KEPT: LazyLock<Mutex<HashMap<(usize, String), &'static Theme>>> = LazyLock::new(Default::default);
    let key = (std::ptr::from_ref(looks) as usize, id.to_string());
    let mut kept = KEPT.lock().expect("no one panics holding it");
    kept.entry(key).or_insert_with(|| {
        let mut theme: Theme = serde_json::from_value(v.clone()).unwrap_or_else(|e| {
            eprintln!("structure theme {id}: {e}");
            plain_theme().clone()
        });
        theme.looks = Some(looks);
        if let Some(slug) = wanderdelve_source::names::package_of(id) {
            for style in [&mut theme.door, &mut theme.window] {
                if !style.is_empty() {
                    *style = wanderdelve_source::names::qualify(slug, style);
                }
            }
        }
        Box::leak(Box::new(theme))
    })
}

/// Looks `looks`' opening style `id`, or the plain gap for one there isn't.
pub fn style_in(looks: Option<&'static StructureLooks>, id: &str) -> &'static Style {
    let Some(v) = looks.and_then(|looks| looks.openings.get(id)) else {
        return plain_style();
    };
    let looks = looks.expect("it has the style");
    static KEPT: LazyLock<Mutex<HashMap<(usize, String), &'static Style>>> = LazyLock::new(Default::default);
    let key = (std::ptr::from_ref(looks) as usize, id.to_string());
    let mut kept = KEPT.lock().expect("no one panics holding it");
    kept.entry(key).or_insert_with(|| {
        let style = serde_json::from_value(v.clone()).unwrap_or_else(|e| {
            eprintln!("opening style {id}: {e}");
            plain_style().clone()
        });
        Box::leak(Box::new(style))
    })
}
