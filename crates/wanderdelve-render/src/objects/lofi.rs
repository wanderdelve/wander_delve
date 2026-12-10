//! A built object's lo-fi rendition, its recipe made cruder to draw far off, where nothing smaller
//! than LOFI_DETAIL_FT shows, as the old client's `world/lofi.js` makes it.

use super::cards::{Card, pack_card, unpack_cards};
use super::primitives::TYPES;
use super::recipe::{Piece, Recipe};
use super::tubes::{Tube, pack_tube, simplified, unpack_tube};

/// The smallest thing worth drawing in a lo-fi rendition: about 3 pixels at 500 ft.
pub const LOFI_DETAIL_FT: f64 = 2.0;
/// A lo-fi card set keeps one card in this many, each grown to cover as much.
const CARDS_EVERY: usize = 3;
/// Card sets' strings hold this many cards each, as the old client packs them.
const PER_STRING: usize = 32;

/// The recipe as its lo-fi rendition: a primitive smaller than half the detail across left out and
/// the rest built crude, a hole whose opening is smaller than the detail left out, so the solid's
/// whole there. A tube thinner than a quarter of the detail is left out, with those growing from
/// it, and the rest keep only the points that bend them by more than that, built crude; a card set
/// keeps one card in CARDS_EVERY, each grown by its square root. None for one with nothing left
/// to draw.
pub fn lofi_recipe(recipe: &Recipe) -> Option<Recipe> {
    let mut pieces = Vec::new();
    for piece in &recipe.pieces {
        if piece.kind == "tubes" {
            let tubes = lofi_tubes(piece.tubes.as_deref().unwrap_or_default());
            if !tubes.is_empty() {
                pieces.push(Piece {
                    tubes: Some(tubes),
                    crude: true,
                    ..piece.clone()
                });
            }
            continue;
        }
        if piece.kind == "cards" {
            pieces.push(Piece {
                cards: Some(thin_cards(piece.cards.as_deref().unwrap_or_default())),
                ..piece.clone()
            });
            continue;
        }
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

/// A tube set's tubes with those thinner than a quarter of the detail across left out, and any
/// growing from them, and the rest's points thinned to a quarter of the detail.
fn lofi_tubes(texts: &[String]) -> Vec<String> {
    let mut kept = std::collections::HashMap::new();
    let mut out = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        let tube = unpack_tube(text);
        let widest = tube.points.iter().map(|p| p[3]).fold(f64::NEG_INFINITY, f64::max);
        if 2.0 * widest < LOFI_DETAIL_FT / 4.0 {
            continue;
        }
        let parent = match tube.parent {
            None => None,
            Some(p) => match kept.get(&p) {
                Some(&k) => Some(k),
                None => continue,
            },
        };
        kept.insert(i, out.len());
        out.push(pack_tube(&Tube {
            parent,
            points: simplified(&tube.points, LOFI_DETAIL_FT / 4.0),
        }));
    }
    out
}

/// A card set's strings with one card in CARDS_EVERY kept, each grown by its square root so the
/// set covers about as much.
fn thin_cards(texts: &[String]) -> Vec<String> {
    let kept: Vec<String> = unpack_cards(texts)
        .iter()
        .step_by(CARDS_EVERY)
        .map(|c| {
            pack_card(&Card {
                scale: c.scale * (CARDS_EVERY as f64).sqrt(),
                ..*c
            })
        })
        .collect();
    kept.chunks(PER_STRING).map(|c| c.concat()).collect()
}
