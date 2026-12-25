//! An object's pictured pieces: tube sets wearing a bark, and card sets and leafsets cut from a
//! sheet, each of a leafset's strips showing one cell from its foot to its tip, drawn apart from
//! the rest with their pictures, one set of triangles a picture, as the old client's
//! `pictureSets` makes them. The pictures are assets packages such as stock-objects keep: a bark,
//! `assets/barks/<name>.json`, says how many feet round and along its picture covers, `size`; a
//! sheet, `assets/sheets/<name>.json`, how many cells it's cut into, `columns` and `rows`.

use std::borrow::Cow;
use std::collections::HashMap;

use glam::DVec3;
use serde::Deserialize;
use wanderdelve_source::package::Package;

use super::build::{GROUND_SHADE_FT, NO_RANGE, linear, turn_of};
use super::cards::{cards_geometry, cell_uvs};
use super::leafsets::leafset_geometry;
use super::recipe::{Piece, Recipe};
use super::tubes::{Section, tubes_geometry};

/// What a picture is for: a bark wrapped round tubes, or a sheet cut into cells for cards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Use {
    Bark { size: [f64; 2] },
    Sheet { columns: usize, rows: usize },
}

/// A picture: what it's for, and its file's bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub use_: Use,
    pub bytes: Vec<u8>,
}

#[derive(Deserialize)]
struct BarkMeta {
    size: [f64; 2],
}

#[derive(Deserialize)]
struct SheetMeta {
    columns: usize,
    rows: usize,
}

/// The pictures a package has, by key: `bark:<name>` and `sheet:<name>`.
pub fn pictures(package: &Package) -> anyhow::Result<HashMap<String, Picture>> {
    let slug = &package.manifest.slug;
    let mut out = HashMap::new();
    for (id, asset) in package.assets.of("barks") {
        let m: BarkMeta = serde_json::from_value(serde_json::Value::Object(asset.meta.clone()))
            .map_err(|e| anyhow::anyhow!("{slug}: bark {id}: {e}"))?;
        out.insert(
            format!("bark:{id}"),
            Picture {
                use_: Use::Bark { size: m.size },
                bytes: asset.bytes.clone(),
            },
        );
    }
    for (id, asset) in package.assets.of("sheets") {
        let m: SheetMeta = serde_json::from_value(serde_json::Value::Object(asset.meta.clone()))
            .map_err(|e| anyhow::anyhow!("{slug}: sheet {id}: {e}"))?;
        out.insert(
            format!("sheet:{id}"),
            Picture {
                use_: Use::Sheet {
                    columns: m.columns,
                    rows: m.rows,
                },
                bytes: asset.bytes.clone(),
            },
        );
    }
    Ok(out)
}

/// One picture's triangles in an object, three corners each, in place: where each corner is,
/// which way it faces, where it is on the picture (v down from its top) and its colour, its shade
/// times its palette colour.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureSet {
    pub picture: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 3]>,
    /// Each corner's palette colour where it's picked from a range, its colour then its shade
    /// alone, or NO_RANGE.
    pub swatches: Vec<u32>,
    /// How much each corner's piece shines by itself, 0 to 1.
    pub glow: Vec<f32>,
}

/// The key of the picture a piece says it wears.
fn wears(piece: &Piece) -> Option<String> {
    match piece.kind.as_str() {
        "cards" | "leafset" => Some(format!("sheet:{}", piece.sheet.as_deref()?)),
        "tubes" if !piece.cut => Some(format!("bark:{}", piece.bark.as_deref()?)),
        _ => None,
    }
}

/// The picture a piece is drawn with, by key, if it's one of `uses`.
pub fn picture_of(piece: &Piece, uses: &dyn Fn(&str) -> Option<Use>) -> Option<(String, Use)> {
    let key = wears(piece)?;
    let use_ = uses(&key)?;
    Some((key, use_))
}

/// `recipe` with its tube sets and leafsets whose picture `uses` doesn't have left bare, so they're
/// drawn in their own colour. Cards stay as they are: without a sheet they have no shape to show.
pub fn bare_where_missing<'a>(recipe: &'a Recipe, uses: &dyn Fn(&str) -> Option<Use>) -> Cow<'a, Recipe> {
    let missing = |p: &Piece| p.kind != "cards" && !p.cut && wears(p).is_some_and(|key| uses(&key).is_none());
    if !recipe.pieces.iter().any(missing) {
        return Cow::Borrowed(recipe);
    }
    let mut bare = recipe.clone();
    for piece in bare.pieces.iter_mut().filter(|p| missing(p)) {
        piece.bark = None;
        piece.sheet = None;
    }
    Cow::Owned(bare)
}

/// The object's pictured pieces, a set a picture in the order they're first met, their colours
/// with `params` in place of its palette's parameters; `uses` says what each picture there is is
/// for.
pub fn picture_sets(
    recipe: &Recipe,
    params: &[String],
    uses: &dyn Fn(&str) -> Option<Use>,
) -> Vec<PictureSet> {
    let palette: Vec<DVec3> = recipe.colors(params).into_iter().map(linear).collect();
    let ranged = recipe.ranges(params);
    let mut sets: Vec<PictureSet> = Vec::new();
    for piece in &recipe.pieces {
        let Some((key, use_)) = picture_of(piece, uses) else {
            continue;
        };
        let swatch = if ranged.get(piece.color).is_some_and(|r| !r.is_empty()) {
            piece.color as u32
        } else {
            NO_RANGE
        };
        let tint = if swatch == NO_RANGE {
            palette
                .get(piece.color)
                .copied()
                .unwrap_or(DVec3::new(1.0, 0.0, 1.0))
        } else {
            DVec3::ONE
        };
        // Its corners in its own feet: where, facing, on the picture, shaded.
        let corners: Vec<(DVec3, DVec3, [f64; 2], DVec3)> = match use_ {
            Use::Bark { size } => {
                let section = Section {
                    sides: piece.sides,
                    aspect: piece.aspect.unwrap_or(1.0),
                    crude: piece.crude,
                    bark: size,
                };
                tubes_geometry(piece.tubes.as_deref().unwrap_or_default(), section)
                    .into_iter()
                    .map(|c| (c.at, c.out, c.uv, DVec3::ONE))
                    .collect()
            }
            Use::Sheet { columns, rows } if piece.kind == "leafset" => {
                let [u0, v0, u1, v1] = cell_uvs(columns, rows, piece.cell.unwrap_or(0));
                let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
                leafset_geometry(&piece.leafset_strips())
                    .into_iter()
                    .map(|c| {
                        // Darker toward the ground, as the plain pieces are.
                        let y = (q * c.at + at).y;
                        let shade = 0.55 + 0.45 * (y / GROUND_SHADE_FT).clamp(0.0, 1.0);
                        let uv = [u0 + (u1 - u0) * c.uv[0], v0 + (v1 - v0) * c.uv[1]];
                        (c.at, c.out, uv, DVec3::splat(shade))
                    })
                    .collect()
            }
            Use::Sheet { columns, rows } => cards_geometry(
                piece.kinds.as_deref().unwrap_or_default(),
                piece.crown.unwrap_or_default(),
                piece.cards.as_deref().unwrap_or_default(),
                Some([columns, rows]),
            )
            .into_iter()
            .map(|c| (c.at, c.out, c.uv, c.shade))
            .collect(),
        };
        let (at, q) = (DVec3::from_array(piece.at), turn_of(piece.turn));
        let set = match sets.iter().position(|s| s.picture == key) {
            Some(i) => &mut sets[i],
            None => {
                sets.push(PictureSet {
                    picture: key,
                    ..Default::default()
                });
                sets.last_mut().expect("just pushed")
            }
        };
        for (p, n, uv, shade) in corners {
            set.positions.push((q * p + at).as_vec3().to_array());
            set.normals.push((q * n).as_vec3().to_array());
            set.uvs.push([uv[0] as f32, 1.0 - uv[1] as f32]);
            set.colors.push((shade * tint).as_vec3().to_array());
            set.swatches.push(swatch);
            set.glow.push(piece.glow() as f32);
        }
    }
    sets
}
