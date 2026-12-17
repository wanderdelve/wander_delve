//! The cursor over the world in play shows what a click on who's under it does: a sword over an
//! enemy, a speech bubble over an NPC, coins over a vendor, a sack over what you can loot, a
//! pinching hand over a node or body you can gather from, and a gear over anything else you can use
//! (clickables.rs). Each is dimmed grey while it's out of reach. Its drawings are in `cursors/`, and `cursors/bake.sh` makes the PNGs from them.

use std::sync::{Arc, LazyLock};

use wanderdelve_protocol::messages::Character;

use crate::loot::LOOT_REACH_FT;
use crate::professions::SKIN_REACH_FT;
use crate::talk::TALK_REACH_FT;

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Attack,
    Gather,
    Loot,
    Talk,
    Use,
    Vendor,
}

/// A cursor to show: what a click does, and whether what's under it is in reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub kind: Kind,
    pub near: bool,
}

/// What's known of a unit under the cursor, to say what a click on it does.
#[derive(Debug, Clone, Copy)]
pub struct Under<'a> {
    pub unit: &'a Character,
    /// How far it is from you, in feet.
    pub gap: f64,
    /// Whether it's a body that holds something for you.
    pub lootable: bool,
    /// Whether it's a body you can skin.
    pub skinnable: bool,
    /// Whether you can fight it.
    pub enemy: bool,
    /// How far your swing reaches it.
    pub melee_ft: f64,
}

/// The cursor over `under`, or None for the plain one.
pub fn pointer(under: Under) -> Option<Pointer> {
    let Under { unit, gap, .. } = under;
    let (kind, reach) = if under.lootable {
        (Kind::Loot, LOOT_REACH_FT)
    } else if under.skinnable {
        (Kind::Gather, SKIN_REACH_FT)
    } else if unit.npc && !unit.dead {
        let kind = if unit.vendor { Kind::Vendor } else { Kind::Talk };
        (kind, TALK_REACH_FT)
    } else if under.enemy {
        (Kind::Attack, under.melee_ft)
    } else {
        return None;
    };
    Some(Pointer {
        kind,
        near: gap <= reach,
    })
}

/// A cursor's image, its point at the top left.
pub fn image(pointer: Pointer) -> egui::CustomCursorImage {
    let k = KINDS
        .iter()
        .position(|kind| *kind == pointer.kind)
        .expect("every kind has images");
    IMAGES[k * 2 + usize::from(!pointer.near)].clone()
}

const KINDS: [Kind; 6] = [
    Kind::Attack,
    Kind::Gather,
    Kind::Loot,
    Kind::Talk,
    Kind::Use,
    Kind::Vendor,
];

/// Each kind's image in reach, then out of it, in KINDS' order. They're made once, so the window
/// knows them again by their bytes.
static IMAGES: LazyLock<Vec<egui::CustomCursorImage>> = LazyLock::new(|| {
    let pngs: [&[u8]; 12] = [
        include_bytes!("../cursors/attack.png"),
        include_bytes!("../cursors/attack-far.png"),
        include_bytes!("../cursors/gather.png"),
        include_bytes!("../cursors/gather-far.png"),
        include_bytes!("../cursors/loot.png"),
        include_bytes!("../cursors/loot-far.png"),
        include_bytes!("../cursors/talk.png"),
        include_bytes!("../cursors/talk-far.png"),
        include_bytes!("../cursors/use.png"),
        include_bytes!("../cursors/use-far.png"),
        include_bytes!("../cursors/vendor.png"),
        include_bytes!("../cursors/vendor-far.png"),
    ];
    pngs.iter()
        .map(|png| {
            let rgba = image::load_from_memory(png)
                .expect("a cursor PNG built into the game")
                .into_rgba8();
            let size = [rgba.width() as u16, rgba.height() as u16];
            egui::CustomCursorImage {
                rgba: Arc::from(rgba.into_raw()),
                size,
                hotspot: [2, 2],
            }
        })
        .collect()
});
