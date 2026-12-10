//! A built object's lo-fi rendition, its recipe made cruder to draw far off, where nothing smaller
//! than LOFI_DETAIL_FT shows, as the old client's `world/lofi.js` makes it. Tube and card sets are
//! kept as they are, until they're drawn.

use super::primitives::TYPES;
use super::recipe::{Piece, Recipe};

/// The smallest thing worth drawing in a lo-fi rendition: about 3 pixels at 500 ft.
pub const LOFI_DETAIL_FT: f64 = 2.0;

/// The recipe as its lo-fi rendition: a primitive smaller than half the detail across left out and
/// the rest built crude, a hole whose opening is smaller than the detail left out, so the solid's
/// whole there. None for one with nothing left to draw.
pub fn lofi_recipe(recipe: &Recipe) -> Option<Recipe> {
    let mut pieces = Vec::new();
    for piece in &recipe.pieces {
        if !TYPES.contains(&piece.kind.as_str()) {
            pieces.push(piece.clone());
            continue;
        }
        let kept = if piece.cut {
            opening(piece) >= LOFI_DETAIL_FT
        } else {
            piece.size.iter().copied().fold(f64::MIN, f64::max) >= LOFI_DETAIL_FT / 2.0
        };
        if kept {
            pieces.push(Piece {
                crude: true,
                ..piece.clone()
            });
        }
    }
    pieces.iter().any(|p| !p.cut).then(|| Recipe {
        pieces,
        ..recipe.clone()
    })
}

/// How wide a hole's opening is at its narrowest: its middle size, since one side of a hole may be
/// as long as the wall it goes through is thick.
fn opening(piece: &Piece) -> f64 {
    let mut size = piece.size;
    size.sort_by(f64::total_cmp);
    size[1]
}
