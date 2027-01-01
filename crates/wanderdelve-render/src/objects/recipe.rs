//! A built object's definition, as the stock packages and a world's objects keep it
//! (`schema/object.schema.json`): its palette and its pieces. What drawing doesn't use yet stays in
//! the JSON.

use serde::Deserialize;

use super::cards::CardKind;

/// One colour of an object's palette; a placement may set the `param` ones. Each copy's is picked
/// from one of its `ranges`, where it has them, by the copy's own number.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Swatch {
    pub color: String,
    #[serde(default)]
    pub param: bool,
    #[serde(default)]
    pub ranges: Vec<HslRange>,
}

/// A range of colours: hue in degrees, wrapping round, so [350, 10] is reds; saturation and
/// lightness in percent, as CSS's hsl() has them.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct HslRange {
    pub hue: [f64; 2],
    pub sat: [f64; 2],
    pub light: [f64; 2],
}

/// One piece of an object, in its own feet.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Piece {
    #[serde(rename = "type")]
    pub kind: String,
    /// Its box's size, centre, and turn in degrees: yaw, pitch, roll.
    pub size: [f64; 3],
    pub at: [f64; 3],
    #[serde(default)]
    pub turn: [f64; 3],
    /// Its colour, by its place in the palette.
    #[serde(default)]
    pub color: usize,
    /// A cylinder's top, as a share of its bottom.
    pub taper: Option<f64>,
    /// A rounded box's edges' and corners' radius, feet.
    pub radius: Option<f64>,
    /// A polygon's corners in order round, each [x, z] a share of its box's width and depth.
    pub outline: Option<Vec<[f64; 2]>>,
    /// A hole taken out of the other pieces.
    #[serde(default)]
    pub cut: bool,
    /// Drawn as the surface beneath wherever it's placed, in place of its own colour.
    #[serde(default)]
    pub ground: bool,
    /// A mark on the surface beneath: its colour in its middle, fading into the surface toward
    /// its outline.
    #[serde(default)]
    pub mark: bool,
    /// How high above where it meets the surface beneath it fades into it, feet, keeping its own
    /// colour above.
    #[serde(default)]
    pub blend: Option<f64>,
    /// A tube set's bark picture.
    pub bark: Option<String>,
    /// A tube set's tubes, packed, as `objects/tubes.rs` reads them.
    pub tubes: Option<Vec<String>>,
    /// A tube set's flat sides, or None for round, and how wide its section is for its height.
    pub sides: Option<usize>,
    pub aspect: Option<f64>,
    /// A card set's or leafset's sheet picture, a card set's kinds of card, the point its cards face out from, and its
    /// cards, packed, as `objects/cards.rs` reads them.
    pub sheet: Option<String>,
    pub kinds: Option<Vec<CardKind>>,
    pub crown: Option<[f64; 3]>,
    pub cards: Option<Vec<String>>,
    /// Strips of points: a leafset's, each point [x, y, z, width, twist], as `objects/leafsets.rs`
    /// reads them (`leafset_strips`), or a flowing surface's, of four numbers a point.
    pub strips: Option<Vec<Vec<Vec<f64>>>>,
    /// The cell of its sheet a pictured leafset's strips each show, counted across then down.
    pub cell: Option<usize>,
    /// A repeating image laid over it.
    pub tile: Option<Tile>,
    /// Images laid on its faces.
    #[serde(default)]
    pub decals: Vec<super::decals::Decal>,
    /// Words written on its faces.
    #[serde(default)]
    pub texts: Vec<super::decals::Text>,
    /// How a flowing surface looks and moves, as `objects/flowing.rs` reads it, in the piece's own
    /// fields.
    #[serde(flatten)]
    pub flow: super::flowing::Flow,
    /// How a cloud looks and moves, as `objects/clouds.rs` reads it, in the piece's own fields.
    #[serde(flatten)]
    pub cloud: super::clouds::Cloud,
    /// In a repeating object, whether it's put once a segment or once past the last; None for one
    /// that stays where it is.
    pub repeat: Option<Repeat>,
    /// Built crude, with fewer sides round, as in a lo-fi rendition.
    #[serde(skip)]
    pub crude: bool,
}

/// How a repeating object's piece is put for its segments.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    /// Once a segment, a step further each time.
    Each,
    /// Once, past the last segment: where it is for one, a step further for each more.
    End,
}

/// A repeating image a piece wears over it: the image, how many feet a copy covers each way, and
/// how much lighter or darker each copy may be.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Tile {
    pub image: String,
    pub every: f64,
    #[serde(default)]
    pub jitter: f64,
}

/// A built object's definition.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub palette: Vec<Swatch>,
    pub pieces: Vec<Piece>,
    /// Each copy's brightness and hue stray by up to this, by where it stands.
    #[serde(default)]
    pub color_vary: f64,
    /// Rebuilt crude for far off.
    #[serde(default)]
    pub lofi: bool,
    /// How it shines, or None for an object that doesn't.
    #[serde(default)]
    pub light: Option<crate::lighting::sources::Light>,
    /// How its glowing pieces light what's round them, where it has no light (`glow_light`).
    #[serde(default)]
    pub glow_light: wanderdelve_ground::cave_pools::PoolLight,
    /// False for one you see through, which casts no shade.
    #[serde(default)]
    pub blocks_sight: Option<bool>,
    /// The least and most each copy's size is times its placement's, [min, max].
    #[serde(default)]
    pub size: Option<[f64; 2]>,
    /// Where it's grown as clutter, it lies along the ground's slope, not upright.
    #[serde(default)]
    pub lie: bool,
    /// For a repeating object, feet from one segment to the next.
    pub step: Option<[f64; 3]>,
}

impl Recipe {
    pub fn parse(bytes: &[u8]) -> Result<Recipe, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// It with `segments` segments: each piece marked to repeat each segment put that many times,
    /// a step further each time, and each marked for the end put a step further for each segment
    /// past the first. As it is without a step.
    pub fn repeated(&self, segments: u16) -> Recipe {
        let Some(step) = self.step else {
            return self.clone();
        };
        let n = usize::from(segments.max(1));
        let moved = |p: &Piece, k: usize| {
            let mut p = p.clone();
            for (at, by) in p.at.iter_mut().zip(step) {
                *at += by * k as f64;
            }
            p
        };
        let pieces = self
            .pieces
            .iter()
            .flat_map(|p| match p.repeat {
                None => vec![p.clone()],
                Some(Repeat::Each) => (0..n).map(|k| moved(p, k)).collect(),
                Some(Repeat::End) => vec![moved(p, n - 1)],
            })
            .collect();
        Recipe {
            pieces,
            ..self.clone()
        }
    }

    /// Its palette's colours, the `param` ones taken in turn from `params` where it has them.
    pub fn colors<'a>(&'a self, params: &'a [String]) -> Vec<&'a str> {
        let mut n = 0;
        self.palette
            .iter()
            .map(|s| {
                if s.param {
                    n += 1;
                    params.get(n - 1).map_or(s.color.as_str(), String::as_str)
                } else {
                    s.color.as_str()
                }
            })
            .collect()
    }
}

/// The least glow a piece casts light with, the least glowing area an object casts light with, sq
/// ft, and how far that light reaches by the area: GLOW_REACH times its root, within these.
pub const GLOW_CASTS: f64 = 0.5;
pub const GLOW_AREA_FT2: f64 = 16.0;
const GLOW_REACH: f64 = 3.0;
const GLOW_REACH_FT: [f64; 2] = [10.0, 60.0];

impl Recipe {
    /// The light its glowing pieces cast, where it has no light of its own and its `glow_light`
    /// doesn't switch it off: pieces glowing
    /// GLOW_CASTS or more, together GLOW_AREA_FT2 or more across their broadest sides, shining
    /// from their middle in their colours, by their area, as bright as they glow. Lava rolls
    /// (`shift`) and clouds, its flames, flicker. None where it has its own light, or too little
    /// glows.
    pub fn glow_light(&self) -> Option<crate::lighting::sources::Light> {
        use crate::lighting::sources::{Light, Motion};
        let setting = self.glow_light;
        if self.light.is_some() || !setting.on {
            return None;
        }
        let (mut area, mut at, mut color, mut glow) = (0.0, [0.0; 3], [0.0; 3], 0.0);
        let (mut lava, mut flames) = (0.0, 0.0);
        for p in &self.pieces {
            let (shine, surface) = match p.kind.as_str() {
                "flowingSurface" => {
                    let name = p.flow.surface.as_deref().unwrap_or_default();
                    (super::flowing::surface(name).glow, name)
                }
                _ => (p.glow(), ""),
            };
            if shine < GLOW_CASTS {
                continue;
            }
            let mut sides = p.size.map(f64::abs);
            sides.sort_by(f64::total_cmp);
            let a = sides[1] * sides[2];
            let Some(c) = self.palette.get(p.color).and_then(|s| hex_rgb(&s.color)) else {
                continue;
            };
            area += a;
            glow += shine * a;
            for k in 0..3 {
                at[k] += p.at[k] * a;
                color[k] += c[k] * a;
            }
            if surface == "lava" {
                lava += a;
            } else if p.kind == "cloud" {
                flames += a;
            }
        }
        if area < GLOW_AREA_FT2 {
            return None;
        }
        let [r, g, b] = color.map(|c| (c / area).round().clamp(0.0, 255.0) as u8);
        let motion = if setting.steady {
            Motion::Steady
        } else if lava * 2.0 >= area {
            Motion::Shift
        } else if flames * 2.0 >= area {
            Motion::Flicker
        } else {
            Motion::Steady
        };
        Some(Light {
            color: format!("#{r:02x}{g:02x}{b:02x}"),
            motion,
            night: false,
            radius: (GLOW_REACH * area.sqrt()).clamp(GLOW_REACH_FT[0], GLOW_REACH_FT[1]) * setting.reach,
            strength: glow / area * setting.strength,
            at: at.map(|v| v / area),
            also: Vec::new(),
        })
    }

    /// It with its light out: no light, none of its pieces that shine by themselves, such as
    /// flames and embers, and no glow on the rest, such as a lamp's glass.
    pub fn out(&self) -> Recipe {
        let dark = |p: &Piece| {
            let mut p = p.clone();
            if !matches!(p.kind.as_str(), "cloud" | "flowingSurface") {
                p.cloud.glow = None;
            }
            p
        };
        Recipe {
            light: None,
            pieces: self.pieces.iter().filter(|p| !p.shines()).map(dark).collect(),
            ..self.clone()
        }
    }

    /// Each palette colour's ranges, none for a `param` one `params` sets, as a placement's own
    /// colour is kept as it is.
    pub fn ranges(&self, params: &[String]) -> Vec<&[HslRange]> {
        let mut n = 0;
        self.palette
            .iter()
            .map(|s| {
                if s.param {
                    n += 1;
                    if params.len() >= n {
                        return &[][..];
                    }
                }
                &s.ranges[..]
            })
            .collect()
    }
}

impl Piece {
    /// A leafset's strips, each point [x, y, z, width, twist]; a point short of five numbers is
    /// left out.
    pub fn leafset_strips(&self) -> Vec<Vec<[f64; 5]>> {
        self.strips
            .iter()
            .flatten()
            .map(|points| {
                points
                    .iter()
                    .filter_map(|p| p.get(..5)?.try_into().ok())
                    .collect()
            })
            .collect()
    }

    /// How much it shines by itself, 0 to 1, whatever light it's in: its `glow`, read with a
    /// cloud's fields.
    pub fn glow(&self) -> f64 {
        self.cloud.glow.unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// Whether it shines by itself: a flowing surface or a cloud that's mostly glow.
    fn shines(&self) -> bool {
        let glow = match self.kind.as_str() {
            "flowingSurface" => {
                super::flowing::surface(self.flow.surface.as_deref().unwrap_or_default()).glow
            }
            "cloud" => self.cloud.glow.unwrap_or(0.0),
            _ => 0.0,
        };
        glow >= 0.5
    }

    /// Whether it's drawn apart from the plain pieces: with a picture, as leaf cards, a barked tube
    /// set and a leafset wearing a sheet are, or moving, as flowing surfaces and clouds are.
    pub fn pictured(&self) -> bool {
        matches!(self.kind.as_str(), "cards" | "flowingSurface" | "cloud")
            || (self.kind == "tubes" && self.bark.is_some())
            || (self.kind == "leafset" && self.sheet.is_some())
    }
}

/// A "#rrggbb" colour's red, green and blue, 0 to 255.
fn hex_rgb(hex: &str) -> Option<[f64; 3]> {
    let v = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?;
    Some([(v >> 16) & 255, (v >> 8) & 255, v & 255].map(f64::from))
}
