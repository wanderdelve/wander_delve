//! What dresses a fen where lizardfolk live round a hydra's wallow: tall reed beds and reed edges,
//! stilt huts and bare stilt platforms, causeways of planks, of split logs and of duckboards, a
//! fishing weir, wicker fish traps, drying and smoking racks, dugout canoes and a bundled reed
//! boat, half-sunk idols, carved shrine stones, trophy poles, the hydra's mud wallow, its nests,
//! shed skins and bones, black bog oak snags, egg mounds, a peat stack, a spear rack, a hide drum,
//! a sacred pool, bone chimes, net poles, a spit fire, a reed fence, reed bundles, mooring posts,
//! stepping stones, bog oak logs and reed torches. Smaller things set the time: bones sunk in mud,
//! dead fish, reed mats, baskets, pots and gourds, shell piles, scum and frog spawn, washed-up
//! reed wrack, broken eggshell, gnawed antlers, mud fetishes, fetish sticks, a rotten net, loose
//! scales, bog gas, the hydra's trail and teeth, a clutch of eggs, strung fish, hung gourds, a
//! scale shield, turtle shells, paddles and handprints daubed on a wall.
//!
//! Every object with water in it puts its water first and scum second, and its flowing surfaces
//! name the scum by its place. A wall thing's back is on a wall at x = 0 and it reaches out along
//! +x. A hanging thing hangs down from its origin.

use crate::furniture::yawed;
use crate::harbour::{coil, ring};
use crate::kit::*;
use crate::remains::{bone, skull};
use crate::volcanic::plume;
use serde_json::{Value, json};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "fen";

/// Where scum sits in the palette of an object that puts its water and scum first.
const SCUM_AT: u32 = 1;

/// Reed bundles, mats and cut reeds, dried pale.
const DRY_REED: Paint = Paint::Fixed("#c4ad62");
/// A common reed's feathery head.
const PLUME: Paint = Paint::Fixed("#a08868");
/// A cattail's brown head.
const CATTAIL: Paint = Paint::Fixed("#6e4a2c");
/// Wet mud, heaped.
const MUD: Paint = Paint::Fixed("#5e4a34");
/// Ground soaked dark by water, lying as a stain.
const WET: Paint = Paint::Fixed("#4a3e2e");
/// Mud dried pale.
const DRY_MUD: Paint = Paint::Fixed("#8a7458");
/// Cut peat, and the paler dried face of it.
const PEAT: Paint = Paint::Fixed("#5a4634");
const DRY_PEAT: Paint = Paint::Fixed("#7e6a52");
/// Still bog water, and the scum on it.
const BOG: Paint = Paint::Fixed("#3e4c2e");
const SCUM: Paint = Paint::Fixed("#8a9a50");
/// A darker scum, and duckweed.
const OLD_SCUM: Paint = Paint::Fixed("#6a7a3a");
/// The hydra's wallow, more mud than water.
const MUD_POOL: Paint = Paint::Fixed("#5e4c34");
/// A sacred pool's clearer green water.
const POOL: Paint = Paint::Fixed("#3e5a4a");
/// Lizardfolk ochre dye.
const OCHRE: Paint = Paint::Fixed("#c08a2e");
/// Scaled lizard hide, tanned.
const HIDE: Paint = Paint::Fixed("#7a8a5a");
/// The hydra's scales, a lighter edge to them, and its belly.
const SCALE: Paint = Paint::Fixed("#5e7458");
const SCALE_LIGHT: Paint = Paint::Fixed("#8aa07a");
const BELLY: Paint = Paint::Fixed("#b0aa78");
/// A shed skin, dried papery, and its scale ridges.
const SLOUGH: Paint = Paint::Fixed("#bcb894");
const SLOUGH_RIDGE: Paint = Paint::Fixed("#949270");
/// Bog oak, blackened in the peat, and the paler wood where it broke.
const BOG_OAK: Paint = Paint::Fixed("#4e443a");
const OAK_BREAK: Paint = Paint::Fixed("#8a7a62");
/// Woven willow.
const WICKER: Paint = Paint::Fixed("#b08848");
/// Knapped stone spear tips.
const FLINT: Paint = Paint::Fixed("#7e8078");
/// Gas bubbling up through mud.
const GAS: Paint = Paint::Fixed("#c8d0a0");
const SMOKE: Paint = Paint::Fixed("#77706a");
/// Speckles on a hydra's egg.
const EGG_SPOT: Paint = Paint::Fixed("#7e8a5e");
/// A giant egg's inner skin.
const MEMBRANE: Paint = Paint::Fixed("#e8dcc0");
/// A fish's pale belly.
const FISH_BELLY: Paint = Paint::Fixed("#d0d4c8");
/// A freshwater mussel's blue-black shell, and its nacre.
const MUSSEL: Paint = Paint::Fixed("#4a5060");
const NACRE: Paint = Paint::Fixed("#c4c4cc");
/// Rotting net.
const ROT_NET: Paint = Paint::Fixed("#7a6e50");
/// A heron's grey feathers, and a dark one.
const FEATHER: Paint = Paint::Fixed("#b8bcc0");
const DARK_FEATHER: Paint = Paint::Fixed("#4a4a50");
/// Frog spawn's jelly.
const SPAWN: Paint = Paint::Fixed("#c8ccb4");
/// A turtle's shell and the paler plates on it.
const TURTLE: Paint = Paint::Fixed("#6a6a44");
const SCUTE: Paint = Paint::Fixed("#8a8456");
/// A carving's cut lines in mossy stone.
const CARVED: Paint = Paint::Fixed("#5e6a5a");
/// Flies over something dead.
const FLY: Paint = Paint::Fixed("#2e2a26");
const FIRE: &str = "#ff8a2a";

const THEME: &str = "fen";
const MARSH: &str = "marsh";
const LIZARD: &str = "lizardfolk";
const HYDRA: &str = "hydra";

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    plants_and_water(&mut all);
    dwellings(&mut all);
    crossings(&mut all);
    fishing(&mut all);
    boats(&mut all);
    holy(&mut all);
    hydra(&mut all);
    camp(&mut all);
    small(&mut all);
    // Small bits are drawn no thinner than a piece may be.
    for m in &mut all {
        for p in &mut m.pieces {
            p.size = p.size.map(|v| v.max(THINNEST_FT));
        }
    }
    all
}

fn plants_and_water(all: &mut Vec<Made>) {
    for m in set(NAME, "reed bed", 4, reed_bed) {
        all.push(
            m.first(&[Paint::Moss, Paint::Straw, CATTAIL])
                .walk_through()
                .see_through()
                .tagged(&["reeds", "plant", "cattails", THEME, MARSH, "water"]),
        );
    }
    for m in set(NAME, "reed edge", 2, reed_edge) {
        all.push(
            m.first(&[Paint::Moss, Paint::Straw, CATTAIL])
                .walk_through()
                .see_through()
                .tagged(&["reeds", "plant", "edge", "shore", THEME, MARSH, "water"]),
        );
    }
    for m in set(NAME, "bog snag", 2, bog_snag) {
        all.push(
            wet(m, &[BOG_OAK, Paint::Moss])
                .tagged(&["tree", "dead", "stump", "bog oak", THEME, MARSH, "water"]),
        );
    }
    for m in set(NAME, "bog oak log", 2, bog_oak_log) {
        all.push(
            m.first(&[BOG_OAK, Paint::Moss, OAK_BREAK])
                .low_blocking()
                .tagged(&["log", "dead", "bog oak", THEME, MARSH]),
        );
    }
}

fn dwellings(all: &mut Vec<Made>) {
    for m in set(NAME, "stilt hut", 2, stilt_hut) {
        let floor = HUTS[if m.name.ends_with('1') { 0 } else { 1 }].floor;
        let top = top_of(&m.pieces);
        let reach = HUTS[if m.name.ends_with('1') { 0 } else { 1 }].ladder;
        all.push(
            m.first(&[Paint::Straw, Paint::Weathered, Paint::Teal])
                .ladder([0., 0., reach + 1.5], [0., floor - top, 0.])
                .tagged(&["hut", "house", "stilts", "reeds", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "stilt platform", 2, stilt_platform) {
        let k = if m.name.ends_with('1') { 0 } else { 1 };
        let (w, floor) = PLATFORMS[k];
        let top = top_of(&m.pieces);
        all.push(
            m.first(&[Paint::Weathered, Paint::Bark, Paint::PaleWood])
                .ladder([0., 0., w / 2. + 3.], [0., floor - top, 0.])
                .see_through()
                .tagged(&["platform", "stilts", "deck", LIZARD, THEME, MARSH]),
        );
    }
    all.push(
        reed_fence()
            .first(&[Paint::Straw, Paint::Bark, Paint::Rope])
            .repeating([FENCE_FT, 0., 0.])
            .tagged(&["fence", "screen", "reeds", LIZARD, THEME, MARSH]),
    );
    for m in set(NAME, "reed bundles", 2, reed_bundles) {
        all.push(
            m.first(&[Paint::Straw, Paint::Rope, DRY_REED])
                .tagged(&["reeds", "bundle", "building", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "hatchery mound", 2, hatchery_mound) {
        all.push(
            m.first(&[MUD, DRY_REED, Paint::Shell])
                .low_blocking()
                .tagged(&["eggs", "mound", "hatchery", "nest", LIZARD, THEME, MARSH]),
        );
    }
}

fn crossings(all: &mut Vec<Made>) {
    all.push(
        causeway()
            .first(&[Paint::Weathered, Paint::PaleWood, Paint::Bark])
            .repeating([CAUSEWAY_FT, 0., 0.])
            .see_through()
            .tagged(&["causeway", "bridge", "walkway", "planks", THEME, MARSH, "water"]),
    );
    all.push(
        log_causeway()
            .first(&[Paint::Bark, Paint::PaleWood, Paint::Rope])
            .repeating([LOG_CAUSEWAY_FT, 0., 0.])
            .see_through()
            .tagged(&["causeway", "bridge", "walkway", "logs", THEME, MARSH, "water"]),
    );
    all.push(
        duckboards()
            .first(&[Paint::Weathered, Paint::PaleWood])
            .repeating([DUCKBOARD_FT, 0., 0.])
            .walk_through()
            .see_through()
            .tagged(&["duckboards", "walkway", "boards", "mud", THEME, MARSH]),
    );
    all.push(
        stepping_stones()
            .first(&[Paint::MossyStone, Paint::Moss])
            .repeating([STEPPING_FT, 0., 0.])
            .low_blocking()
            .see_through()
            .tagged(&["stepping stones", "stone", "walkway", THEME, MARSH, "water"]),
    );
    for m in set(NAME, "mooring post", 2, mooring_post) {
        all.push(
            m.first(&[Paint::Weathered, Paint::Rope, MUD])
                .see_through()
                .tagged(&["post", "mooring", "rope", THEME, MARSH, "water"]),
        );
    }
}

fn fishing(all: &mut Vec<Made>) {
    all.push(
        wet(fishing_weir(), &[Paint::Bark, WICKER])
            .repeating([WEIR_FT, 0., 0.])
            .see_through()
            .tagged(&[
                "weir", "fence", "stakes", "fishing", LIZARD, THEME, MARSH, "water",
            ]),
    );
    for m in set(NAME, "fish trap", 2, fish_trap) {
        all.push(
            m.first(&[WICKER, Paint::Rope, Paint::OldStraw])
                .low_blocking()
                .see_through()
                .tagged(&["fish trap", "wicker", "fishing", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "drying rack", 2, drying_rack) {
        all.push(
            m.first(&[Paint::Bark, Paint::Fish, HIDE])
                .see_through()
                .tagged(&["rack", "drying", "fish", "hides", LIZARD, THEME, MARSH]),
        );
    }
    all.push(
        smoking_rack()
            .first(&[Paint::Bark, Paint::Fish, Paint::MossyStone])
            .with("light", fire_light(22., 1.0, [0., 0.8, 0.]))
            .see_through()
            .tagged(&["rack", "smoking", "fish", "fire", LIZARD, THEME, MARSH, "light"]),
    );
    all.push(
        net_poles()
            .first(&[Paint::Bark, Paint::Rope, Paint::Gourd])
            .see_through()
            .tagged(&["net", "poles", "fishing", LIZARD, THEME, MARSH]),
    );
}

fn boats(all: &mut Vec<Made>) {
    for m in set(NAME, "dugout canoe", 2, dugout_canoe) {
        let m = if m.name.ends_with('2') {
            wet(m, &[Paint::Bark, Paint::Wood, Paint::Moss]).tagged(&[
                "boat", "canoe", "dugout", "wreck", "rotten", LIZARD, THEME, MARSH, "water",
            ])
        } else {
            m.first(&[Paint::Bark, Paint::Wood, Paint::Teal])
                .tagged(&["boat", "canoe", "dugout", LIZARD, THEME, MARSH])
        };
        all.push(m.low_blocking());
    }
    all.push(
        reed_boat()
            .first(&[Paint::Straw, Paint::Rope, DRY_REED])
            .low_blocking()
            .tagged(&["boat", "reeds", LIZARD, THEME, MARSH]),
    );
}

fn holy(all: &mut Vec<Made>) {
    for m in set(NAME, "sunken idol", 2, sunken_idol) {
        all.push(
            wet(m, &[Paint::MossyStone, Paint::Moss, Paint::Teal])
                .low_blocking()
                .tagged(&["idol", "statue", "shrine", "ruin", LIZARD, THEME, MARSH, "water"]),
        );
    }
    for m in set(NAME, "shrine stones", 2, shrine_stones) {
        all.push(m.first(&[Paint::MossyStone, Paint::Moss, OCHRE]).tagged(&[
            "standing stone",
            "shrine",
            "carved",
            "stone",
            LIZARD,
            THEME,
            MARSH,
        ]));
    }
    for m in set(NAME, "trophy pole", 2, trophy_pole) {
        all.push(
            m.first(&[Paint::Bark, Paint::Bone, Paint::Teal])
                .see_through()
                .tagged(&["trophy", "pole", "skulls", "totem", LIZARD, THEME, MARSH]),
        );
    }
    all.push(
        sacred_pool()
            .first(&[POOL, SCUM, Paint::MossyStone, Paint::Moss])
            .walk_through()
            .low_blocking()
            .tagged(&[
                "pool", "shrine", "stone", "water", "built-in", LIZARD, THEME, MARSH,
            ]),
    );
    all.push(
        bone_chimes()
            .first(&[Paint::Bone, Paint::Rope, OCHRE])
            .walk_through()
            .see_through()
            .tagged(&["chimes", "bones", "charm", "hanging", LIZARD, THEME, MARSH]),
    );
}

fn hydra(all: &mut Vec<Made>) {
    all.push(
        hydra_wallow()
            .first(&[MUD_POOL, SCUM, MUD, Paint::Straw, Paint::Bone])
            .walk_through()
            .low_blocking()
            .tagged(&["wallow", "mud", "pool", "bones", HYDRA, THEME, MARSH, "water"]),
    );
    for m in set(NAME, "hydra nest", 2, hydra_nest) {
        all.push(
            m.first(&[Paint::Shell, MUD, Paint::Straw])
                .low_blocking()
                .tagged(&["nest", "eggs", HYDRA, THEME, MARSH]),
        );
    }
    for m in set(NAME, "shed skin", 2, shed_skin) {
        all.push(
            m.first(&[SLOUGH, SLOUGH_RIDGE])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["skin", "shed", "scales", HYDRA, THEME, MARSH]),
        );
    }
    for m in set(NAME, "hydra bones", 2, hydra_bones) {
        let what = if m.name.ends_with('1') { "ribcage" } else { "jaws" };
        all.push(
            m.first(&[Paint::Bone, MUD, Paint::Antler])
                .see_through()
                .tagged(&["bones", what, "giant", "remains", HYDRA, THEME, MARSH]),
        );
    }
    for m in set(NAME, "hydra trail", 2, hydra_trail) {
        all.push(
            m.first(&[WET, Paint::Straw, Paint::Moss])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["trail", "tracks", "footprints", "mud", HYDRA, THEME, MARSH]),
        );
    }
}

fn camp(all: &mut Vec<Made>) {
    all.push(
        peat_stack()
            .first(&[PEAT, DRY_PEAT, Paint::Wood])
            .tagged(&["peat", "stack", "fuel", LIZARD, THEME, MARSH]),
    );
    all.push(
        spear_rack()
            .first(&[Paint::Bark, Paint::Wood, Paint::Bone])
            .see_through()
            .tagged(&["spears", "rack", "weapons", LIZARD, THEME, MARSH]),
    );
    all.push(
        hide_drum()
            .first(&[Paint::Wood, HIDE, Paint::Teal])
            .tagged(&["drum", "hide", "music", LIZARD, THEME, MARSH]),
    );
    all.push(
        spit_fire()
            .first(&[MUD, Paint::MossyStone, Paint::Bark])
            .with("light", fire_light(28., 1.2, [0., 1.2, 0.]))
            .low_blocking()
            .tagged(&[
                "campfire", "fire", "spit", "cooking", LIZARD, THEME, MARSH, "light",
            ]),
    );
    for m in set(NAME, "reed torch", 2, reed_torch) {
        let h = if m.name.ends_with('1') { 5.2 } else { 6.2 };
        all.push(
            m.first(&[Paint::Straw, Paint::Rope, Paint::Char])
                .with("light", fire_light(24., 1.0, [0., h + 0.6, 0.]))
                .see_through()
                .tagged(&["torch", "fire", "reeds", LIZARD, THEME, MARSH, "light"]),
        );
    }
    all.push(
        scale_shield()
            .first(&[HIDE, WICKER, Paint::Teal])
            .low_blocking()
            .tagged(&["shield", "hide", "weapons", LIZARD, THEME, MARSH]),
    );
}

/// The small things: scatter on the ground, strips along a bank or a wall, and things hanging.
fn small(all: &mut Vec<Made>) {
    let scatter = |m: Made, first: &[Paint], tags: &[&'static str]| {
        m.first(first)
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(tags)
    };
    for m in set(NAME, "bones in mud", 3, bones_in_mud) {
        all.push(scatter(
            m,
            &[Paint::Bone, WET],
            &["bones", "mud", "scatter", "remains", THEME, MARSH],
        ));
    }
    for m in set(NAME, "dead fish", 2, dead_fish) {
        all.push(scatter(
            m,
            &[Paint::Fish, FISH_BELLY],
            &["fish", "dead", "scatter", THEME, MARSH],
        ));
    }
    for m in set(NAME, "reed mats", 2, reed_mats) {
        all.push(scatter(
            m,
            &[DRY_REED, Paint::OldStraw, Paint::Teal],
            &["mat", "reeds", "woven", LIZARD, THEME, MARSH],
        ));
    }
    for m in set(NAME, "baskets", 3, baskets) {
        all.push(
            m.first(&[WICKER, Paint::OldStraw, Paint::Fish])
                .low_blocking()
                .see_through()
                .tagged(&["basket", "wicker", "woven", "container", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "pots and gourds", 3, pots_and_gourds) {
        all.push(
            m.first(&[Paint::Clay, Paint::Gourd, OCHRE])
                .low_blocking()
                .see_through()
                .tagged(&["pots", "gourds", "container", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "shell pile", 2, shell_pile) {
        all.push(scatter(
            m,
            &[MUSSEL, Paint::Shell, NACRE],
            &["shells", "mussels", "midden", "scatter", LIZARD, THEME, MARSH],
        ));
    }
    for m in set(NAME, "scum", 2, scum) {
        all.push(scatter(
            m,
            &[SCUM, OLD_SCUM],
            &["scum", "frog spawn", "water", "scatter", THEME, MARSH],
        ));
    }
    for m in set(NAME, "reed wrack", 2, reed_wrack) {
        all.push(scatter(
            m,
            &[Paint::Straw, Paint::OldStraw, WET],
            &["reeds", "wrack", "edge", "shore", "drift", THEME, MARSH],
        ));
    }
    all.push(scatter(
        eggshell(),
        &[Paint::Shell, EGG_SPOT, MEMBRANE],
        &["eggshell", "egg", "broken", "scatter", HYDRA, THEME, MARSH],
    ));
    all.push(scatter(
        gnawed_antlers(),
        &[Paint::Antler, Paint::Bone],
        &["antlers", "bones", "gnawed", "scatter", "remains", THEME, MARSH],
    ));
    for m in set(NAME, "mud totems", 2, mud_totems) {
        all.push(
            m.first(&[MUD, OCHRE, Paint::Bone])
                .walk_through()
                .see_through()
                .tagged(&["totem", "fetish", "mud", "charm", LIZARD, THEME, MARSH]),
        );
    }
    for m in set(NAME, "fetish stick", 2, fetish_stick) {
        all.push(
            m.first(&[Paint::Bark, OCHRE, Paint::Teal])
                .walk_through()
                .see_through()
                .tagged(&["fetish", "stick", "feathers", "charm", LIZARD, THEME, MARSH]),
        );
    }
    all.push(scatter(
        rotten_net(),
        &[ROT_NET, Paint::Rope, Paint::Moss],
        &["net", "rope", "rotten", "scatter", "fishing", THEME, MARSH],
    ));
    all.push(scatter(
        shed_scales(),
        &[SCALE, SCALE_LIGHT, BELLY],
        &["scales", "shed", "scatter", HYDRA, THEME, MARSH],
    ));
    for m in set(NAME, "bog bubbles", 2, bog_bubbles) {
        all.push(
            m.first(&[BOG, SCUM, WET])
                .walk_through()
                .see_through()
                .tagged(&["bubbles", "gas", "mud", "water", THEME, MARSH]),
        );
    }
    all.push(scatter(
        hydra_teeth(),
        &[Paint::Antler, Paint::Bone],
        &["teeth", "scatter", "remains", HYDRA, THEME, MARSH],
    ));
    all.push(scatter(
        lizard_eggs(),
        &[Paint::Shell, DRY_REED],
        &["eggs", "clutch", "nest", "scatter", LIZARD, THEME, MARSH],
    ));
    all.push(
        fish_string()
            .first(&[Paint::Fish, Paint::Rope])
            .walk_through()
            .see_through()
            .tagged(&["fish", "string", "hanging", "food", LIZARD, THEME, MARSH]),
    );
    all.push(
        hanging_gourds()
            .first(&[Paint::Gourd, Paint::Rope])
            .walk_through()
            .see_through()
            .tagged(&["gourds", "hanging", "container", LIZARD, THEME, MARSH]),
    );
    for m in set(NAME, "turtle shells", 2, turtle_shells) {
        all.push(scatter(
            m,
            &[TURTLE, SCUTE, OCHRE],
            &["turtle", "shell", "bowl", "scatter", LIZARD, THEME, MARSH],
        ));
    }
    for m in set(NAME, "paddles", 2, paddles) {
        all.push(scatter(
            m,
            &[Paint::Wood, Paint::Bark, Paint::Teal],
            &["paddle", "pole", "boat", "tool", LIZARD, THEME, MARSH],
        ));
    }
    for m in set(NAME, "painted marks", 2, painted_marks) {
        all.push(
            m.first(&[DRY_MUD, OCHRE, Paint::Teal])
                .walk_through()
                .see_through()
                .tagged(&["handprints", "paint", "wall", "built-in", LIZARD, THEME, MARSH]),
        );
    }
}

// Helpers.

/// An object with water in it: its water and scum first, then `rest`.
fn wet(m: Made, rest: &[Paint]) -> Made {
    let mut first = vec![BOG, SCUM];
    first.extend_from_slice(rest);
    m.first(&first)
}

fn fire_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ff9a40", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

/// A point `r` from the middle at bearing `a` degrees (0 along +x, 90 along +z).
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// The highest any piece reaches, roughly, in feet.
fn top_of(pieces: &[Piece]) -> f64 {
    pieces
        .iter()
        .filter(|p| p.kind != "cloud")
        .map(|p| p.at[1] + p.size[1] / 2.)
        .fold(0., f64::max)
}

/// Where a bit of a clump lies, in a patch `w` by `d`: bunched toward its -x side when `side`,
/// or toward its middle, thinning out.
fn spot(s: &mut Steady, [w, d]: [f64; 2], side: bool) -> [f64; 2] {
    let u = s.next(0., 1.);
    if side {
        let x = (u.powf(1.8) - 0.5) * w;
        let z = s.next(-0.5, 0.5) * d * (1. - 0.5 * u);
        [x, z]
    } else {
        let [x, z] = round(u.powf(1.6) * 0.5, s.next(0., 360.));
        [x * w, z * d]
    }
}

/// A flat ragged patch `w` by `d` at `at`.
fn patch(s: &mut Steady, w: f64, d: f64, at: [f64; 3], paint: Paint) -> Piece {
    let n = 9;
    let outline: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64 * 360. + s.next(-12., 12.)).to_radians();
            let r = 0.5 * s.next(0.55, 1.0);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    Piece::new("polygon", [w, 0.1, d], at, paint)
        .with("outline", json!(outline))
        .turned([s.next(0., 360.), 0., 0.])
}

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
}

/// A bowl `size`, a dome turned over, its flat rim at height `rim`.
fn bowl(size: [f64; 3], [x, rim, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, rim - size[1] / 2., z], paint).turned([0., 0., 180.])
}

/// A lump `w` across and `h` high sitting at (x, z), a little sunk in the ground.
fn lump(w: f64, h: f64, [x, z]: [f64; 2], paint: Paint, s: &mut Steady) -> Piece {
    let d = w * s.next(0.7, 1.0);
    dodecahedron([w, h, d], [x, h * 0.38, z], paint).turned([
        s.next(0., 360.),
        s.next(-15., 15.),
        s.next(-15., 15.),
    ])
}

/// A leafset of flat strips, each its points [x, y, z, width, twist] in the object's feet.
fn leafset(strips: &[Vec<[f64; 5]>], paint: Paint) -> Piece {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for p in strips.iter().flatten() {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a] - p[3] / 2.);
            hi[a] = hi[a].max(p[a] + p[3] / 2.);
        }
    }
    let at = [0, 1, 2].map(|a| (lo[a] + hi[a]) / 2.);
    let size = [0, 1, 2].map(|a| (hi[a] - lo[a]).max(0.12));
    let t = |v: f64| (v * 1000.).round() / 1000.;
    let rel: Vec<Vec<[f64; 5]>> = strips
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| {
                    [
                        t(p[0] - at[0]),
                        t(p[1] - at[1]),
                        t(p[2] - at[2]),
                        t(p[3]),
                        t(p[4]),
                    ]
                })
                .collect()
        })
        .collect();
    Piece::new("leafset", size, at, paint).with("strips", json!(rel))
}

/// Leafsets of `strips`, no more than a leafset holds in each.
fn leafsets(strips: &[Vec<[f64; 5]>], paint: Paint) -> Vec<Piece> {
    strips.chunks(200).map(|c| leafset(c, paint)).collect()
}

/// A reed's blade from `foot`, rising `h`, leaning out toward bearing `a` degrees by `lean` feet
/// at its tip, `w` wide at its foot, its tip bowing over by `droop`, twisting `twist` degrees.
fn blade(foot: [f64; 3], a: f64, h: f64, lean: f64, w: f64, droop: f64, twist: f64) -> Vec<[f64; 5]> {
    let [c, sn] = round(1., a);
    (0..=4)
        .map(|i| {
            let f = i as f64 / 4.;
            let out = lean * f * f + droop * f.powi(3);
            let y = h * f - droop * 0.6 * f.powi(3);
            [
                foot[0] + c * out,
                foot[1] + y,
                foot[2] + sn * out,
                (w * (1. - 0.85 * f)).max(0.03),
                twist * f,
            ]
        })
        .collect()
}

/// A reed lying flat on the ground from `from` toward bearing `a`, `long` feet, kinked partway.
fn lying_reed([x, y, z]: [f64; 3], a: f64, long: f64, w: f64, s: &mut Steady) -> Vec<[f64; 5]> {
    let kink = s.next(-25., 25.);
    let mid = 0.4 + s.next(0., 0.3);
    let [c0, s0] = round(1., a);
    let [c1, s1] = round(1., a + kink);
    let m = [x + c0 * long * mid, z + s0 * long * mid];
    let rest = long * (1. - mid);
    vec![
        [x, y, z, w, 0.],
        [m[0], y + 0.04, m[1], w * 0.85, 0.],
        [
            m[0] + c1 * rest * 0.5,
            y + 0.06,
            m[1] + s1 * rest * 0.5,
            w * 0.6,
            0.,
        ],
        [m[0] + c1 * rest, y + 0.03, m[1] + s1 * rest, w * 0.25, 0.],
    ]
}

/// What a stand of reeds is drawn from: green and dry blades, cattail stalks and heads, and
/// the feathery heads of common reed.
#[derive(Default)]
struct Reeds {
    green: Vec<Vec<[f64; 5]>>,
    dry: Vec<Vec<[f64; 5]>>,
    plumes: Vec<Vec<[f64; 5]>>,
    stalks: Vec<Tube>,
    heads: Vec<Tube>,
}

impl Reeds {
    /// A clump `r` across round (cx, cz), `h` tall at its middle and shorter toward its edge: `n`
    /// blades, `cats` cattails and `plumes` reeds in head.
    #[allow(clippy::too_many_arguments)]
    fn clump(
        &mut self,
        [cx, cz]: [f64; 2],
        r: f64,
        h: f64,
        n: usize,
        cats: usize,
        plumes: usize,
        s: &mut Steady,
    ) {
        for i in 0..n {
            let a = s.next(0., 360.);
            let d = r * s.next(0., 1.).powf(0.8);
            let f = d / r;
            let [x, z] = round(d, a);
            let hh = h * (1. - 0.45 * f) * s.next(0.55, 1.0);
            let lean = hh * (0.05 + 0.16 * f) * s.next(0.5, 1.2);
            let droop = if i % 5 == 0 { hh * 0.12 } else { 0. };
            let strip = blade(
                [cx + x, 0., cz + z],
                a + s.next(-30., 30.),
                hh,
                lean,
                s.next(0.16, 0.26),
                droop,
                s.next(-40., 40.),
            );
            if i % 10 < 3 {
                self.dry.push(strip)
            } else {
                self.green.push(strip)
            }
        }
        for _ in 0..cats {
            let [x, z] = round(r * s.next(0., 0.8), s.next(0., 360.));
            self.cattail(
                [cx + x, cz + z],
                h * s.next(0.85, 1.05),
                s.next(0., 360.),
                s.next(0.03, 0.1),
            );
        }
        for _ in 0..plumes {
            let [x, z] = round(r * s.next(0., 0.7), s.next(0., 360.));
            self.plume([cx + x, cz + z], h * s.next(1.0, 1.15), s);
        }
    }

    /// A cattail at (x, z), `h` tall, leaning toward bearing `a` by `lean` of its height.
    fn cattail(&mut self, [x, z]: [f64; 2], h: f64, a: f64, lean: f64) {
        let [c, sn] = round(h * lean, a);
        let p = |f: f64, r: f64| [x + c * f * f, h * f, z + sn * f * f, r];
        self.stalks
            .push(tube(vec![p(0., 0.06), p(0.5, 0.05), p(1., 0.04)]));
        self.heads.push(tube(vec![
            p(0.74, 0.1),
            p(0.77, 0.14),
            p(0.9, 0.14),
            p(0.93, 0.1),
        ]));
    }

    /// A common reed in head at (x, z), `h` tall: a stalk with a drooping feathery plume.
    fn plume(&mut self, [x, z]: [f64; 2], h: f64, s: &mut Steady) {
        let a = s.next(0., 360.);
        let [c, sn] = round(h * 0.08, a);
        let top = [x + c, h, z + sn];
        self.stalks.push(tube(vec![
            [x, 0., z, 0.05],
            [x + c * 0.3, h * 0.5, z + sn * 0.3, 0.05],
            [top[0], top[1], top[2], 0.04],
        ]));
        for j in 0..4 {
            let b = a + j as f64 * 40. - 60.;
            let [dc, ds] = round(1., b);
            let long = s.next(0.8, 1.2);
            self.plumes.push(
                (0..4)
                    .map(|i| {
                        let f = i as f64 / 3.;
                        [
                            top[0] + dc * long * 0.5 * f,
                            top[1] + 0.15 * f - long * 0.6 * f * f,
                            top[2] + ds * long * 0.5 * f,
                            0.1 + 0.22 * (1. - (f - 0.5).abs() * 2.),
                            0.,
                        ]
                    })
                    .collect(),
            );
        }
    }

    fn pieces(&self) -> Vec<Piece> {
        let mut out = leafsets(&self.green, Paint::Moss);
        out.extend(leafsets(&self.dry, Paint::Straw));
        if !self.stalks.is_empty() {
            out.push(tubes(&self.stalks, Paint::Moss, Section::POLE));
        }
        if !self.heads.is_empty() {
            out.push(tubes(&self.heads, CATTAIL, Section::POLE));
        }
        if !self.plumes.is_empty() {
            out.extend(leafsets(&self.plumes, PLUME));
        }
        out
    }
}

/// A still patch of `paint` water `radius` across at `at`, scum drifting on it.
fn bog_water(paint: Paint, radius: f64, at: [f64; 3]) -> Piece {
    Piece::new("flowingSurface", [radius * 2., 0.1, radius * 2.], at, paint)
        .with("surface", json!("water"))
        .with("patch", json!({"radius": radius, "out": 0.01, "swirl": 0.03}))
        .with(
            "over",
            json!({"surface": "foam", "color": SCUM_AT, "cover": 0.2, "edges": 0.5, "slow": 0.05, "sharp": 0.5}),
        )
}

/// A straight ribbon of still bog water along x from `x0` to `x1`, `width` across, at height `y`.
fn water_strip(x0: f64, x1: f64, y: f64, z: f64, width: f64) -> Piece {
    let mid = (x0 + x1) / 2.;
    let half = (x1 - x0) / 2.;
    Piece::new("flowingSurface", [x1 - x0, 0.1, width], [mid, y, z], BOG)
        .with("surface", json!("water"))
        .with("strips", json!([[[-half, 0., 0., width], [0., 0., 0., width], [half, 0., 0., width]]]))
        .with("speed", json!(0.15))
        .with(
            "over",
            json!({"surface": "foam", "color": SCUM_AT, "cover": 0.15, "edges": 0.4, "slow": 0.05, "sharp": 0.5}),
        )
}

/// A ring of rope `r` round the x axis at `at`, as a binding round a bundle.
fn hoop_x([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=12)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 12.).sin_cos();
                [x, y + s * r, z + c * r, t]
            })
            .collect(),
    )
}

/// Flame tongues rising `h` from a bed `w` across at `at`.
fn tongues([x, y, z]: [f64; 3], n: usize, h: f64, w: f64) -> Vec<Tube> {
    (0..n)
        .map(|i| {
            let k = i as f64;
            let [c, sn] = round(w * 0.35, k / n as f64 * 360.);
            tube(vec![
                [x + c, y, z + sn, w * 0.3],
                [
                    x + c * 0.6 + wob(k) * w * 0.1,
                    y + h * 0.45,
                    z + sn * 0.6,
                    w * 0.22,
                ],
                [
                    x + wob(k + 3.) * w * 0.15,
                    y + h * (0.85 + 0.15 * wob(k + 7.)),
                    z,
                    0.03,
                ],
            ])
        })
        .collect()
}

/// Stock fire through `tongues`, each flickering on its own.
fn fire(tongues: &[Tube]) -> Piece {
    let (packed, size, at) = wanderdelve_edit::tube_set(tongues, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(FIRE))
        .with("surface", json!("flame"))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": 0.12, "speed": 1.5}))
        .with("speed", json!(2.))
        .with("tubes", json!(packed))
}

/// Bubbles rising through a box `size` at `at`.
fn bubbles(size: [f64; 3], at: [f64; 3], count: u32) -> Piece {
    Piece::new("cloud", size, at, GAS)
        .with("puff", json!("bubble"))
        .with("count", json!(count))
        .with("cycle", json!(2.5))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.15, 0.35]))
        .with("opacity", json!(0.75))
}

/// Flies wandering over something dead, through a box `size` at `at`.
fn flies(size: [f64; 3], at: [f64; 3], count: u32) -> Piece {
    Piece::new("cloud", size, at, FLY)
        .with("puff", json!("mote"))
        .with("count", json!(count))
        .with("cycle", json!(4.))
        .with("motion", json!("wander"))
        .with("sizes", json!([0.1, 0.1]))
        .with("opacity", json!(0.9))
}

/// A reptile's skull `len` long at `at`, its snout toward bearing `-yaw`, its jaw dropped `open`
/// (0 shut to 1 gaping): a long cranium, a narrow snout, dark sockets, horns swept back and
/// teeth down both sides.
fn reptile_skull(len: f64, [x, y, z]: [f64; 3], yaw: f64, open: f64) -> Vec<Piece> {
    let at = |lx: f64, ly: f64, lz: f64| {
        let [dx, dz] = yawed([lx, lz], yaw);
        [x + dx, y + ly, z + dz]
    };
    let t = [yaw, 0., 0.];
    let mut p = vec![
        sphere(
            [len * 0.42, len * 0.32, len * 0.4],
            at(-len * 0.22, 0., 0.),
            Paint::Bone,
        )
        .turned(t),
        cuboid(
            [len * 0.6, len * 0.16, len * 0.24],
            at(len * 0.2, -len * 0.03, 0.),
            Paint::Bone,
        )
        .turned(t),
        wedge(
            [len * 0.3, len * 0.1, len * 0.26],
            at(-len * 0.02, len * 0.09, 0.),
            Paint::Bone,
        )
        .turned([yaw - 90., 0., 0.]),
        cuboid(
            [len * 0.66, len * 0.07, len * 0.2],
            at(len * 0.12, -len * (0.15 + open * 0.12), 0.),
            Paint::Bone,
        )
        .turned([yaw, 0., -open * 22.]),
    ];
    for side in [-1., 1.] {
        p.push(
            sphere(
                [len * 0.12, len * 0.1, len * 0.08],
                at(-len * 0.12, len * 0.07, side * len * 0.15),
                Paint::Stitching,
            )
            .turned(t),
        );
        p.push(
            cone(
                [len * 0.09, len * 0.36, len * 0.09],
                at(-len * 0.45, len * 0.14, side * len * 0.12),
                Paint::Antler,
            )
            .turned([yaw, side * 20., 65.]),
        );
    }
    let mut teeth = vec![];
    for i in 0..5 {
        for side in [-1., 1.] {
            let [a, b, c] = at(len * (0.46 - i as f64 * 0.09), -len * 0.1, side * len * 0.1);
            teeth.push(tube(vec![
                [a, b, c, len * 0.025],
                [a, b - len * 0.08, c, len * 0.008],
            ]));
        }
    }
    p.push(tubes(&teeth, Paint::Antler, Section::POLE));
    p
}

// Plants and water.

/// The reed beds: how far each spreads, how tall, its blades, cattails and reeds in head.
const BEDS: [(f64, f64, usize, usize, usize); 4] = [
    (1.4, 6., 50, 3, 0),
    (2.2, 7., 80, 0, 4),
    (3.0, 8.5, 110, 6, 0),
    (4.2, 10., 150, 5, 5),
];

/// A clump of tall reeds standing out of wet ground, tallest in the middle and leaning out at
/// its edge, green with some gone straw, cattails and feathery reed heads standing over them.
/// The last is two clumps grown together.
fn reed_bed(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (r, h, n, cats, plumes) = BEDS[k - 1];
    let mut reeds = Reeds::default();
    if k == 4 {
        reeds.clump([-1.2, 0.], r * 0.7, h, n * 3 / 5, cats, plumes / 2, s);
        reeds.clump(
            [1.9, 0.7],
            r * 0.55,
            h * 0.85,
            n * 2 / 5,
            2,
            plumes - plumes / 2,
            s,
        );
    } else {
        reeds.clump([0., 0.], r, h, n, cats, plumes, s);
    }
    let mut pieces = vec![post(r * 2.6, 0.1, [0., 0., 0.], WET).mark()];
    pieces.extend(reeds.pieces());
    pieces
}

/// A strip of reeds along a water's edge, running along x: tallest at the back (-z), shorter
/// toward the water at +z, a band of soaked ground under them, cattails among them.
fn reed_edge(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [8., 14.][k - 1];
    let h = [5.5, 7.][k - 1];
    let n = (long * 12.) as usize;
    let mut reeds = Reeds::default();
    for i in 0..n {
        let x = s.next(-long / 2., long / 2.);
        let zf = s.next(0., 1.).powf(1.4);
        let z = -1.3 + zf * 2.8;
        let ends = 1. - ((x / (long / 2.)).abs().powi(4)) * 0.5;
        let hh = h * (1. - 0.55 * zf) * ends * s.next(0.6, 1.);
        let a = 90. + s.next(-60., 60.);
        let strip = blade(
            [x, 0., z],
            a,
            hh,
            hh * s.next(0.04, 0.16),
            s.next(0.16, 0.24),
            if i % 6 == 0 { hh * 0.1 } else { 0. },
            s.next(-40., 40.),
        );
        if i % 10 < 3 {
            reeds.dry.push(strip)
        } else {
            reeds.green.push(strip)
        }
    }
    for _ in 0..(2 + k * 2) {
        let x = s.next(-long * 0.45, long * 0.45);
        reeds.cattail(
            [x, s.next(-1.2, 0.3)],
            h * s.next(0.9, 1.1),
            90. + s.next(-40., 40.),
            s.next(0.03, 0.08),
        );
    }
    let mut pieces = vec![cuboid([long + 1.2, 0.1, 4.], [0., 0., 0.2], WET).mark()];
    pieces.extend(reeds.pieces());
    pieces
}

/// A dead black oak standing out of still water, preserved in the peat: a gnarled trunk with
/// its top snapped off in pale splinters, roots spread under the water, moss on its north side.
/// The second is a tall snag with its last dead limbs.
fn bog_snag(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = [5., 12.][k - 1];
    let d = [1.8, 2.2][k - 1];
    let pool = [3.2, 4.2][k - 1];
    let mut pieces = vec![
        bog_water(BOG, pool, [0., 0.04, 0.]),
        post(pool * 2. + 1.6, 0.1, [0., 0., 0.], WET).mark(),
    ];
    let lean = [s.next(-0.4, 0.4), s.next(-0.4, 0.4)];
    let trunk: Vec<[f64; 4]> = (0..=5)
        .map(|i| {
            let f = i as f64 / 5.;
            [
                lean[0] * f * h * 0.15 + wob(i as f64 + k as f64 * 9.) * 0.12,
                h * f,
                lean[1] * f * h * 0.15,
                d / 2. * (1. - 0.45 * f),
            ]
        })
        .collect();
    let top = trunk[5];
    pieces.push(tubes(&[tube(trunk)], BOG_OAK, Section::POLE).wearing(Material::Grain, 2.));
    let mut roots = vec![];
    for i in 0..6 {
        let a = i as f64 * 60. + s.next(-15., 15.);
        let [x0, z0] = round(d * 0.35, a);
        let [x1, z1] = round(d * 0.9, a);
        let [x2, z2] = round(d * s.next(1.4, 2.0), a + s.next(-10., 10.));
        roots.push(tube(vec![
            [x0, 0.6, z0, d * 0.22],
            [x1, 0.2, z1, d * 0.14],
            [x2, -0.1, z2, 0.08],
        ]));
    }
    pieces.push(tubes(&roots, BOG_OAK, Section::POLE));
    for i in 0..3 {
        let a = i as f64 * 120. + s.next(-20., 20.);
        let [x, z] = round(top[3] * 0.4, a);
        let tall = s.next(0.6, 1.3) * (1. + k as f64 * 0.3);
        pieces.push(
            pyramid(
                [top[3] * 0.9, tall, top[3] * 0.7],
                [top[0] + x, top[1] + tall * 0.35, top[2] + z],
                OAK_BREAK,
            )
            .turned([s.next(0., 90.), s.next(-12., 12.), s.next(-12., 12.)]),
        );
    }
    pieces.push(post(
        top[3] * 1.7,
        0.2,
        [top[0], top[1] - 0.05, top[2]],
        OAK_BREAK,
    ));
    pieces.push(cuboid([0.3, h * 0.35, d * 0.6], [-d * 0.36, h * 0.3, 0.], Paint::Moss).turned([0., 0., 3.]));
    if k == 2 {
        let limbs = vec![
            tube(vec![
                [0., h * 0.62, 0., 0.32],
                [1.4, h * 0.7, 0.4, 0.22],
                [2.6, h * 0.78, 0.3, 0.12],
                [3.3, h * 0.9, 0.6, 0.06],
            ]),
            tube(vec![
                [0., h * 0.45, 0., 0.3],
                [-1.2, h * 0.52, -0.6, 0.2],
                [-2.2, h * 0.5, -1.3, 0.1],
            ]),
            tube(vec![[1.4, h * 0.7, 0.4, 0.14], [1.8, h * 0.85, -0.3, 0.08]]),
        ];
        pieces.push(tubes(&limbs, BOG_OAK, Section::POLE));
    }
    pieces
}

/// A bog oak log lying along x half sunk in the mud: black, its broken end pale, moss along its
/// back, the mud heaped a little along it. The second is longer, a stub of a limb sticking up and
/// its root plate at one end.
fn bog_oak_log(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [9., 14.][k - 1];
    let r = [0.8, 1.1][k - 1];
    let log: Vec<[f64; 4]> = (0..=4)
        .map(|i| {
            let f = i as f64 / 4.;
            [
                -long / 2. + long * f,
                r * 0.45 + wob(i as f64 + k as f64) * 0.08,
                wob(i as f64 * 3. + k as f64) * 0.3,
                r * (1. - 0.25 * f),
            ]
        })
        .collect();
    let end = log[4];
    let mut pieces = vec![
        tubes(&[tube(log.clone())], BOG_OAK, Section::POLE).wearing(Material::Grain, 2.),
        post(long + 2., 0.1, [0., 0., 0.], WET)
            .mark()
            .turned([0., 0., 0.]),
        rod(
            end[3] * 1.9,
            0.2,
            [end[0] + 0.05, end[1], end[2]],
            OAK_BREAK,
            0.,
            0.,
        ),
        cuboid(
            [long * 0.6, 0.2, r * 0.8],
            [-long * 0.1, r * 1.38, log[2][2]],
            Paint::Moss,
        ),
    ];
    pieces[1].size = [long + 2.4, 0.1, r * 4.];
    for i in 0..4 {
        let x = -long / 2. + long * (i as f64 + 0.5) / 4.;
        let side = if i % 2 == 0 { 1. } else { -1. };
        pieces.push(dome([long / 3.5, r * 0.5, r * 1.2], [x, -0.1, side * r * 0.9], MUD).blend(0.3));
    }
    for _ in 0..2 {
        let x = s.next(-long * 0.3, long * 0.3);
        pieces.push(
            pyramid([0.5, 0.9, 0.4], [x + 0.6, r * 1.1, 0.2], OAK_BREAK).turned([s.next(0., 90.), 20., 0.]),
        );
    }
    if k == 2 {
        let x0 = -long / 2.;
        pieces.push(sphere([1.4, r * 3.2, r * 3.4], [x0 - 0.3, r * 0.9, 0.], BOG_OAK));
        let mut roots = vec![];
        for i in 0..6 {
            let a = i as f64 * 60. + s.next(-10., 10.);
            let (sa, ca) = a.to_radians().sin_cos();
            roots.push(tube(vec![
                [x0 - 0.4, r * 0.9 + sa * r, ca * r, 0.25],
                [x0 - 0.9, r * 0.9 + sa * r * 2.2, ca * r * 2.2, 0.14],
                [x0 - 1.1, (r * 0.9 + sa * r * 2.8).max(0.1), ca * r * 2.9, 0.06],
            ]));
        }
        pieces.push(tubes(&roots, BOG_OAK, Section::POLE));
        pieces.push(tubes(
            &[tube(vec![
                [1.5, r * 1.2, 0.2, 0.3],
                [1.9, r * 2.4, 0.4, 0.22],
                [2.1, r * 3.1, 0.3, 0.16],
            ])],
            BOG_OAK,
            Section::POLE,
        ));
        pieces.push(post(0.4, 0.15, [2.1, r * 3.2, 0.3], OAK_BREAK));
    }
    pieces
}

// Dwellings.

/// A stilt hut's sizes: its floor's height, its platform's and wall's widths, its wall's height,
/// and how far out its ladder's foot stands.
struct Hut {
    floor: f64,
    deck: f64,
    wall: f64,
    high: f64,
    ladder: f64,
}

const HUTS: [Hut; 2] = [
    Hut {
        floor: 3.6,
        deck: 9.6,
        wall: 7.,
        high: 4.4,
        ladder: 6.4,
    },
    Hut {
        floor: 4.2,
        deck: 11.6,
        wall: 8.4,
        high: 4.6,
        ladder: 7.6,
    },
];

/// A small round hut of reeds on stilts: leaning poles carrying a round deck of planks, a wall
/// of bound reeds with bundled ribs up it and a dyed hanging in its doorway, a ladder up to the
/// deck at its front (+z). The first is roofed with a thatched cone, the second with a domed
/// roof of reed arches, two tall reed bundles framing its door.
fn stilt_hut(s: &mut Steady, k: usize) -> Vec<Piece> {
    let Hut {
        floor,
        deck,
        wall,
        high,
        ladder,
    } = HUTS[k - 1];
    let mut pieces = vec![post(deck + 2., 0.1, [0., 0., 0.], WET).mark()];
    let mut posts = vec![];
    let n = 6 + k;
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + 15.;
        let [x0, z0] = round(deck / 2. - 0.4 + s.next(0.1, 0.4), a);
        let [x1, z1] = round(deck / 2. - 0.7, a + s.next(-3., 3.));
        posts.push(tube(vec![[x0, -0.4, z0, 0.32], [x1, floor - 0.1, z1, 0.28]]));
    }
    pieces.push(tubes(&posts, Paint::Bark, Section::POLE));
    let mut braces = vec![];
    for i in (0..n).step_by(2) {
        let a0 = i as f64 / n as f64 * 360. + 15.;
        let a1 = (i + 1) as f64 / n as f64 * 360. + 15.;
        let [x0, z0] = round(deck / 2. - 0.5, a0);
        let [x1, z1] = round(deck / 2. - 0.6, a1);
        braces.push(tube(vec![[x0, 0.4, z0, 0.12], [x1, floor - 0.6, z1, 0.12]]));
    }
    pieces.push(tubes(&braces, Paint::Rope, Section::POLE));
    pieces.push(post(deck, 0.4, [0., floor + 0.2, 0.], Paint::Weathered).wearing(Material::Planks, 1.2));
    let y0 = floor + 0.4;
    pieces.push(post(wall, high, [0., y0 + high / 2., 0.], Paint::Straw).wearing(Material::Thatch, 0.6));
    pieces.push(cuboid([1.8, 3.2, 1.2], [0., y0 + 1.6, wall / 2. - 0.1], Paint::Straw).hole());
    pieces.push(cuboid(
        [1.7, 3.0, 0.1],
        [0., y0 + 1.5, wall / 2. - 0.55],
        Paint::Teal,
    ));
    pieces.push(rod(
        0.45,
        2.2,
        [0., y0 + 3.35, wall / 2. + 0.15],
        DRY_REED,
        0.,
        0.,
    ));
    let mut ribs = vec![];
    for i in 0..8 {
        let a = i as f64 * 45. + 22.5;
        let [x, z] = round(wall / 2. + 0.05, a);
        ribs.push(tube(vec![
            [x, y0, z, 0.22],
            [x * 1.01, y0 + high * 0.5, z * 1.01, 0.24],
            [x, y0 + high, z, 0.22],
        ]));
    }
    pieces.push(tubes(&ribs, DRY_REED, Section::POLE));
    let bands = vec![
        ring([0., y0 + 0.9, 0.], wall / 2. + 0.12, 0.09, false),
        ring([0., y0 + high - 0.6, 0.], wall / 2. + 0.12, 0.09, false),
    ];
    pieces.push(tubes(&bands, Paint::Rope, Section::POLE));
    let roof_at = y0 + high;
    if k == 1 {
        pieces.push(
            cone(
                [wall + 2.6, 4., wall + 2.6],
                [0., roof_at + 1.9, 0.],
                Paint::Straw,
            )
            .wearing(Material::Thatch, 0.8),
        );
        pieces.push(sphere([0.9, 0.7, 0.9], [0., roof_at + 3.9, 0.], DRY_REED));
        pieces.push(tubes(
            &[ring([0., roof_at + 3.6, 0.], 0.45, 0.08, false)],
            Paint::Rope,
            Section::POLE,
        ));
    } else {
        pieces.push(
            dome(
                [wall + 1.6, 4.4, wall + 1.6],
                [0., roof_at - 0.3, 0.],
                Paint::Straw,
            )
            .wearing(Material::Thatch, 0.8),
        );
        let mut arches = vec![];
        for i in 0..4 {
            let a = i as f64 * 45.;
            let [c, sn] = round(1., a);
            let r = wall / 2. + 0.85;
            arches.push(tube(
                (0..=8)
                    .map(|j| {
                        let t = j as f64 / 8. * std::f64::consts::PI;
                        [
                            c * r * t.cos(),
                            roof_at - 0.3 + 4.4 * t.sin(),
                            sn * r * t.cos(),
                            0.2,
                        ]
                    })
                    .collect(),
            ));
        }
        pieces.push(tubes(&arches, DRY_REED, Section::POLE));
        let mut pillars = vec![];
        for side in [-1.4, 1.4] {
            pillars.push(tube(vec![
                [side, y0, wall / 2. + 0.6, 0.34],
                [side, y0 + high + 1.4, wall / 2. + 0.6, 0.28],
                [side * 1.05, y0 + high + 2.6, wall / 2. + 0.65, 0.12],
            ]));
        }
        pieces.push(tubes(&pillars, DRY_REED, Section::POLE));
        for side in [-1.4, 1.4] {
            pieces.push(sphere(
                [0.8, 0.9, 0.8],
                [side * 1.05, y0 + high + 2.6, wall / 2. + 0.65],
                PLUME,
            ));
        }
        pieces.push(
            cuboid([3.4, 0.2, 1.4], [0., y0 + 0.1, deck / 2. - 0.2], Paint::PaleWood)
                .wearing(Material::Planks, 1.),
        );
    }
    let mut steps = vec![
        tube(vec![
            [-0.6, 0., ladder, 0.1],
            [-0.6, floor + 0.6, deck / 2. - 0.2, 0.1],
        ]),
        tube(vec![
            [0.6, 0., ladder, 0.1],
            [0.6, floor + 0.6, deck / 2. - 0.2, 0.1],
        ]),
    ];
    for r in 1..5 {
        let t = r as f64 / 5.;
        let z = ladder + (deck / 2. - 0.2 - ladder) * t;
        steps.push(tube(vec![[-0.7, floor * t, z, 0.08], [0.7, floor * t, z, 0.08]]));
    }
    pieces.push(tubes(&steps, Paint::Weathered, Section::POLE));
    pieces.push(post(1.0, 0.9, [-wall / 2. - 0.3, y0 + 0.45, 1.6], Paint::Clay).tapered(0.7));
    pieces.push(post(0.9, 0.7, [wall / 2. + 0.2, y0 + 0.35, 2.0], WICKER).tapered(1.2));
    pieces
}

/// The stilt platforms: their widths and their decks' heights.
const PLATFORMS: [(f64, f64); 2] = [(8., 3.4), (11., 4.6)];

/// A platform of planks on stilts, with no hut: bark poles braced with lashed diagonals, two
/// joists, planks of uneven width and tone, a ladder up its front (+z). The second is wider,
/// with a reed screen along its back and baskets on it.
fn stilt_platform(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (w, floor) = PLATFORMS[k - 1];
    let half = w / 2. - 0.5;
    let mut pieces = vec![cuboid([w + 1.5, 0.1, w + 1.5], [0., 0., 0.], WET).mark()];
    let xs: Vec<f64> = if k == 1 {
        vec![-half, half]
    } else {
        vec![-half, 0., half]
    };
    let mut posts = vec![];
    let mut braces = vec![];
    for &x in &xs {
        for z in [-half, half] {
            posts.push(tube(vec![
                [x + s.next(-0.2, 0.2), -0.4, z * 1.03, 0.3],
                [x, floor + 0.3, z, 0.26],
            ]));
        }
        braces.push(tube(vec![[x, 0.5, -half, 0.12], [x, floor - 0.5, half, 0.12]]));
    }
    for pair in xs.windows(2) {
        braces.push(tube(vec![
            [pair[0], 0.6, -half, 0.12],
            [pair[1], floor - 0.6, -half, 0.12],
        ]));
    }
    pieces.push(tubes(&posts, Paint::Bark, Section::POLE));
    pieces.push(tubes(&braces, Paint::Rope, Section::POLE));
    for z in [-half, half] {
        pieces.push(cuboid([w, 0.4, 0.5], [0., floor - 0.25, z], Paint::Bark));
    }
    let mut z = -w / 2.;
    let mut i = 0;
    while z < w / 2. - 0.3 {
        let wide = (s.next(0.75, 1.1)).min(w / 2. - z);
        let paint = if i % 3 == 1 {
            Paint::PaleWood
        } else {
            Paint::Weathered
        };
        pieces.push(
            cuboid(
                [w + s.next(-0.3, 0.3), 0.3, wide - 0.06],
                [s.next(-0.15, 0.15), floor + 0.1, z + wide / 2.],
                paint,
            )
            .turned([s.next(-1.5, 1.5), 0., 0.]),
        );
        z += wide;
        i += 1;
    }
    let front = w / 2. + 2.2;
    let mut steps = vec![
        tube(vec![
            [-0.6, 0., front, 0.1],
            [-0.6, floor + 0.6, w / 2. - 0.1, 0.1],
        ]),
        tube(vec![[0.6, 0., front, 0.1], [0.6, floor + 0.6, w / 2. - 0.1, 0.1]]),
    ];
    for r in 1..5 {
        let t = r as f64 / 5.;
        let zz = front + (w / 2. - 0.1 - front) * t;
        steps.push(tube(vec![
            [-0.7, floor * t, zz, 0.08],
            [0.7, floor * t, zz, 0.08],
        ]));
    }
    pieces.push(tubes(&steps, Paint::Weathered, Section::POLE));
    if k == 2 {
        pieces.push(
            cuboid(
                [w - 0.6, 3.6, 0.4],
                [0., floor + 2.05, -w / 2. + 0.4],
                Paint::Straw,
            )
            .wearing(Material::Thatch, 0.6),
        );
        pieces.push(tubes(
            &[
                tube(wavering(
                    [-w / 2. + 0.3, floor + 1.2, -w / 2. + 0.7],
                    [w / 2. - 0.3, floor + 1.2, -w / 2. + 0.7],
                    4,
                    0.04,
                    0.08,
                    3.,
                )),
                tube(wavering(
                    [-w / 2. + 0.3, floor + 3.0, -w / 2. + 0.7],
                    [w / 2. - 0.3, floor + 3.0, -w / 2. + 0.7],
                    4,
                    0.04,
                    0.08,
                    7.,
                )),
            ],
            Paint::Rope,
            Section::POLE,
        ));
        pieces.push(post(1.2, 1.0, [-2.6, floor + 0.75, -2.4], WICKER).tapered(1.2));
        pieces.push(post(0.9, 0.8, [-1.4, floor + 0.65, -2.8], WICKER).tapered(1.2));
        pieces.push(sphere([0.9, 0.8, 0.9], [2.8, floor + 0.65, -2.6], Paint::Gourd));
    }
    pieces
}

/// How long a length of reed fence is.
const FENCE_FT: f64 = 5.;

/// A length of reed fence running east: a thick screen of upright reeds bound to bark posts by
/// wavering rope rails each side, the reed tops ragged over it.
fn reed_fence() -> Made {
    let mut s = Steady::named("fen/reed fence");
    let mut pieces = vec![
        tubes(
            &[tube(vec![
                [0., -0.3, 0., 0.3],
                [0.05, 4.6, 0.02, 0.26],
                [0.05, 5.0, 0.02, 0.1],
            ])],
            Paint::Bark,
            Section::POLE,
        )
        .each(),
        cuboid(
            [FENCE_FT - 0.2, 4.2, 0.45],
            [FENCE_FT / 2., 2.1, 0.],
            Paint::Straw,
        )
        .wearing(Material::Thatch, 0.6)
        .each(),
    ];
    let mut rails = vec![];
    for y in [1.2, 3.3] {
        for z in [-0.3, 0.3] {
            rails.push(tube(wavering(
                [0., y, z],
                [FENCE_FT, y, z],
                4,
                0.05,
                0.08,
                y * 3. + z,
            )));
        }
    }
    pieces.push(tubes(&rails, Paint::Rope, Section::POLE).each());
    let mut tops = vec![];
    for i in 0..18 {
        let x = 0.2 + (i as f64 + 0.5) / 18. * (FENCE_FT - 0.4) + s.next(-0.1, 0.1);
        let h = s.next(0.4, 1.1);
        tops.push(blade(
            [x, 4.1, s.next(-0.15, 0.15)],
            s.next(0., 360.),
            h,
            s.next(0.05, 0.25),
            0.18,
            0.,
            s.next(-30., 30.),
        ));
    }
    pieces.push(leafset(&tops, DRY_REED).each());
    pieces.push(
        tubes(
            &[tube(vec![
                [0., -0.3, 0., 0.3],
                [0.05, 4.6, 0.02, 0.26],
                [0.05, 5.0, 0.02, 0.1],
            ])],
            Paint::Bark,
            Section::POLE,
        )
        .at_end(),
    );
    made("reed fence", pieces)
}

/// Cut reeds bound into bundles for building, their cut ends paler. The first is a pile of them
/// lying stacked three, two and one; the second, tall bundles leaned together and tied at their
/// tops to dry.
fn reed_bundles(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut bodies = vec![];
    let mut ties = vec![];
    let mut ends = vec![];
    if k == 1 {
        let long = 8.;
        for (row, count) in [(0, 3), (1, 2), (2, 1)] {
            for j in 0..count {
                let z = (j as f64 - (count as f64 - 1.) / 2.) * 1.15;
                let y = 0.55 + row as f64 * 0.95;
                let dx = s.next(-0.4, 0.4);
                let r = s.next(0.5, 0.6);
                bodies.push(tube(vec![
                    [-long / 2. + dx, y, z, r * 0.85],
                    [dx, y, z, r],
                    [long / 2. + dx, y, z, r * 0.9],
                ]));
                for f in [-0.3, 0.3] {
                    ties.push(hoop_x([long * f + dx, y, z], r + 0.04, 0.07));
                }
                ends.push(rod(
                    r * 1.6,
                    0.12,
                    [long / 2. + dx + 0.05, y, z],
                    DRY_REED,
                    0.,
                    0.,
                ));
            }
        }
    } else {
        let h = 10.;
        let top = [0., h, 0.];
        for i in 0..6 {
            let a = i as f64 * 60. + s.next(-8., 8.);
            let [x, z] = round(2.6 + s.next(-0.2, 0.3), a);
            let r = s.next(0.38, 0.46);
            bodies.push(tube(vec![
                [x, 0., z, r],
                [x * 0.5, h * 0.5, z * 0.5, r * 0.9],
                [top[0] + x * 0.06, top[1] + 0.6, top[2] + z * 0.06, r * 0.5],
            ]));
            ties.push(ring([x * 0.75, h * 0.25, z * 0.75], r + 0.03, 0.06, false));
        }
        ties.push(ring([0., h - 0.2, 0.], 0.75, 0.1, false));
        ties.push(ring([0., h - 0.6, 0.], 0.85, 0.1, false));
        ends.push(post(4.2, 0.1, [0., 0., 0.], WET).mark());
    }
    let mut pieces = vec![
        tubes(&bodies, Paint::Straw, Section::POLE).wearing(Material::Thatch, 0.8),
        tubes(&ties, Paint::Rope, Section::POLE),
    ];
    pieces.extend(ends);
    pieces
}

/// An egg mound the lizardfolk heap of mud and rotting reed to keep their eggs warm: a low hump
/// of mud fading into the ground, thatched over with reeds laid down its sides, a hollow at its
/// crown with leathery eggs showing, a dyed stick marking it. The second is two mounds run
/// together behind a low reed windbreak.
fn hatchery_mound(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mounds: &[(f64, f64, f64, f64)] = if k == 1 {
        &[(0., 0., 4.6, 2.4)]
    } else {
        &[(-1.8, 0.2, 4.4, 2.2), (2.0, -0.3, 3.8, 1.9)]
    };
    let mut thatch = vec![];
    for &(cx, cz, w, h) in mounds {
        pieces.push(post(w * 1.7, 0.1, [cx, 0., cz], DRY_MUD).mark());
        pieces.push(dome([w, h + 0.4, w * 0.9], [cx, -0.4, cz], MUD).blend(0.4));
        let n = 26;
        for i in 0..n {
            let phi = i as f64 / n as f64 * 360. + s.next(-5., 5.);
            let [c, sn] = round(1., phi);
            let th0 = s.next(0.25, 0.45);
            let pts: Vec<[f64; 5]> = (0..4)
                .map(|j| {
                    let th = th0 + j as f64 * 0.32;
                    let r = th.sin();
                    [
                        cx + c * r * w * 0.52,
                        -0.4 + (h + 0.45) * th.cos() + 0.05,
                        cz + sn * r * w * 0.47,
                        0.32,
                        0.,
                    ]
                })
                .collect();
            thatch.push(pts);
        }
        let crown = -0.4 + h + 0.4;
        pieces.push(dome(
            [w * 0.32, 0.25, w * 0.3],
            [cx, crown - 0.22, cz],
            Paint::OldStraw,
        ));
        for e in 0..3 {
            let [ex, ez] = round(w * 0.07, e as f64 * 120. + s.next(-20., 20.));
            pieces.push(
                sphere([0.5, 0.42, 0.66], [cx + ex, crown + 0.05, cz + ez], Paint::Shell).turned([
                    s.next(0., 180.),
                    0.,
                    0.,
                ]),
            );
        }
    }
    pieces.extend(leafsets(&thatch, DRY_REED));
    let (mx, mz, mw, _) = mounds[0];
    pieces.push(tubes(
        &[tube(vec![
            [mx + mw * 0.45, 0., mz + 1., 0.08],
            [mx + mw * 0.5, 3., mz + 1.1, 0.06],
        ])],
        Paint::Bark,
        Section::POLE,
    ));
    pieces.push(tubes(
        &[tube(lashing(
            [mx + mw * 0.49, mz + 1.08],
            0.06,
            [2.3, 2.7],
            2.,
            0.05,
        ))],
        Paint::Teal,
        Section::POLE,
    ));
    if k == 2 {
        let mut screen = vec![];
        for i in 0..7 {
            let a = 200. + i as f64 * 22.;
            let [x, z] = round(4.8, a);
            screen.push(tube(vec![
                [x, -0.2, z * 0.7 - 0.5, 0.12],
                [x, 2.6 + s.next(-0.3, 0.3), z * 0.7 - 0.5, 0.1],
            ]));
        }
        pieces.push(tubes(&screen, Paint::Bark, Section::POLE));
        let pts: Vec<[f64; 3]> = (0..7)
            .map(|i| {
                let [x, z] = round(4.8, 200. + i as f64 * 22.);
                [x, 0., z * 0.7 - 0.5]
            })
            .collect();
        let mut weave = vec![];
        for y in [0.6, 1.3, 2.0] {
            weave.push(tube(pts.iter().map(|p| [p[0], y, p[2] + 0.05, 0.14]).collect()));
        }
        pieces.push(tubes(&weave, DRY_REED, Section::POLE));
    }
    pieces
}

// Crossings.

/// How long a length of plank causeway is.
const CAUSEWAY_FT: f64 = 6.;

/// A length of causeway running east over water: a pair of posts under a cap beam, two stringers
/// out to the next pair, and planks across them of uneven width and tone, one a little askew.
fn causeway() -> Made {
    let mut s = Steady::named("fen/causeway");
    let mut pieces = vec![];
    let pair = |at_end: bool| -> Vec<Piece> {
        let mut p = vec![];
        for z in [-2.1, 2.1] {
            let pc = post(0.6, 2.8, [0., 0.2, z], Paint::Bark).turned([0., 0., wob(z) * 2.]);
            p.push(if at_end { pc.at_end() } else { pc.each() });
        }
        let cap = cuboid([0.6, 0.4, 5.2], [0., 1.4, 0.], Paint::Weathered).wearing(Material::Grain, 1.5);
        p.push(if at_end { cap.at_end() } else { cap.each() });
        p
    };
    pieces.extend(pair(false));
    for z in [-1.4, 1.4] {
        pieces.push(
            cuboid(
                [CAUSEWAY_FT, 0.35, 0.45],
                [CAUSEWAY_FT / 2., 1.78, z],
                Paint::Weathered,
            )
            .wearing(Material::Grain, 1.5)
            .each(),
        );
    }
    let mut x = 0.;
    let mut i = 0;
    while x < CAUSEWAY_FT - 0.2 {
        let wide = s.next(0.8, 1.1).min(CAUSEWAY_FT - x);
        let paint = if i % 3 == 1 {
            Paint::PaleWood
        } else {
            Paint::Weathered
        };
        let askew = if i == 3 { 4. } else { s.next(-1.5, 1.5) };
        pieces.push(
            cuboid(
                [wide - 0.08, 0.3, 4.2 + s.next(-0.3, 0.3)],
                [x + wide / 2., 2.1, s.next(-0.15, 0.15)],
                paint,
            )
            .turned([askew, 0., s.next(-1., 1.)])
            .each(),
        );
        x += wide;
        i += 1;
    }
    pieces.extend(pair(true));
    made("causeway", pieces)
}

/// How long a length of log causeway is.
const LOG_CAUSEWAY_FT: f64 = 5.;

/// A length of log causeway running east: three piles driven into the mud under a lashed cross
/// log, and split logs laid along it side by side, their flat faces up and pale.
fn log_causeway() -> Made {
    let mut s = Steady::named("fen/log causeway");
    let mut pieces = vec![];
    for z in [-1.8, 0., 1.8] {
        pieces.push(
            tubes(
                &[tube(vec![
                    [0., -0.6, z, 0.3],
                    [0.03, 1.0, z, 0.28],
                    [0.03, 1.2, z, 0.12],
                ])],
                Paint::Bark,
                Section::POLE,
            )
            .each(),
        );
    }
    pieces.push(zrod(0.6, 4.8, [0., 1.1, 0.], Paint::Bark).each());
    pieces.push(
        tubes(
            &[
                tube(lashing([0., 1.8], 0.3, [0.8, 1.3], 2., 0.05)),
                tube(lashing([0., -1.8], 0.3, [0.8, 1.3], 2., 0.05)),
            ],
            Paint::Rope,
            Section::POLE,
        )
        .each(),
    );
    for j in 0..5 {
        let z = -1.7 + j as f64 * 0.85 + s.next(-0.05, 0.05);
        let d = s.next(0.7, 0.85);
        let long = LOG_CAUSEWAY_FT + s.next(0.1, 0.5);
        let x = LOG_CAUSEWAY_FT / 2. + s.next(-0.15, 0.15);
        pieces.push(
            rod(
                d,
                long,
                [x, 1.4 + d / 2. - 0.4, z],
                Paint::Bark,
                s.next(-1., 1.),
                0.,
            )
            .each(),
        );
        pieces.push(
            cuboid(
                [long - 0.1, 0.1, d * 0.72],
                [x, 1.4 + d - 0.42, z],
                Paint::PaleWood,
            )
            .each(),
        );
    }
    for z in [-1.8, 0., 1.8] {
        pieces.push(
            tubes(
                &[tube(vec![
                    [0., -0.6, z, 0.3],
                    [0.03, 1.0, z, 0.28],
                    [0.03, 1.2, z, 0.12],
                ])],
                Paint::Bark,
                Section::POLE,
            )
            .at_end(),
        );
    }
    made("log causeway", pieces)
}

/// How long a length of duckboards is.
const DUCKBOARD_FT: f64 = 4.;

/// A length of duckboards running east over mud: two runners on the ground and slats across
/// them, in a wet stain.
fn duckboards() -> Made {
    let mut s = Steady::named("fen/duckboards");
    let mut pieces = vec![
        cuboid([DUCKBOARD_FT + 0.4, 0.1, 3.4], [DUCKBOARD_FT / 2., 0., 0.], WET)
            .mark()
            .each(),
    ];
    for z in [-0.85, 0.85] {
        pieces.push(
            cuboid(
                [DUCKBOARD_FT, 0.22, 0.32],
                [DUCKBOARD_FT / 2., 0.09, z],
                Paint::Weathered,
            )
            .each(),
        );
    }
    for j in 0..6 {
        let x = (j as f64 + 0.5) / 6. * DUCKBOARD_FT;
        let paint = if j % 2 == 1 {
            Paint::PaleWood
        } else {
            Paint::Weathered
        };
        pieces.push(
            cuboid(
                [0.5, 0.12, 2.4 + s.next(-0.2, 0.2)],
                [x + s.next(-0.05, 0.05), 0.26, s.next(-0.1, 0.1)],
                paint,
            )
            .turned([s.next(-4., 4.), 0., 0.])
            .each(),
        );
    }
    made("duckboards", pieces)
}

/// How far apart the stepping stones' pairs are.
const STEPPING_FT: f64 = 5.;

/// Stepping stones running east through shallows: two flat mossy stones a length, staggered
/// either side of the line, each in a wet stain with a cap of moss.
fn stepping_stones() -> Made {
    let mut pieces = vec![];
    for (x, z, w) in [(1.2, -0.4, 2.2), (3.7, 0.45, 1.9)] {
        pieces.push(post(w + 1.2, 0.1, [x, 0., z], WET).mark().each());
        pieces.push(
            dodecahedron([w, 0.7, w * 0.82], [x, 0.18, z], Paint::MossyStone)
                .turned([x * 40., 0., 4.])
                .wearing(Material::Rock, 2.)
                .each(),
        );
        pieces.push(
            sphere(
                [w * 0.5, 0.16, w * 0.4],
                [x - w * 0.12, 0.5, z + 0.1],
                Paint::Moss,
            )
            .each(),
        );
    }
    made("stepping stones", pieces)
}

/// A mooring post driven into the mud at the water's edge: a leaning weathered post with a
/// slanted top, a rope wound round it and trailing off, mud heaped at its foot. The second is a
/// pair of posts with a cross pole, a lizard skull set on one and a coil of rope at their feet.
fn mooring_post(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        post(3.4, 0.1, [0., 0., 0.], WET).mark(),
        dome([1.8, 0.5, 1.6], [0., -0.15, 0.], MUD).blend(0.3),
    ];
    let xs: &[f64] = if k == 1 { &[0.] } else { &[-1.6, 1.6] };
    let mut posts = vec![];
    for &x in xs {
        let lean = s.next(-0.25, 0.25);
        posts.push(tube(vec![
            [x, -0.4, 0., 0.36],
            [x + lean * 0.5, 2., 0.05, 0.34],
            [x + lean, 4.2, 0.1, 0.32],
        ]));
        pieces.push(
            wedge([0.7, 0.4, 0.7], [x + lean, 4.45, 0.1], Paint::PaleWood).turned([s.next(0., 90.), 0., 0.]),
        );
    }
    pieces.push(tubes(&posts, Paint::Weathered, Section::POLE).wearing(Material::Grain, 1.5));
    let x0 = xs[0];
    let mut rope = vec![tube(lashing([x0, 0.05], 0.34, [2.6, 3.1], 2.5, 0.07))];
    rope.push(tube(vec![
        [x0 + 0.42, 2.7, 0., 0.07],
        [x0 + 1.2, 1.4, 0.6, 0.07],
        [x0 + 1.8, 0.1, 1.4, 0.07],
        [x0 + 2.8, 0.05, 1.9, 0.07],
    ]));
    pieces.push(tubes(&rope, Paint::Rope, Section::POLE));
    if k == 2 {
        pieces.push(tubes(
            &[tube(wavering(
                [-1.9, 3.5, 0.05],
                [1.9, 3.6, 0.05],
                3,
                0.06,
                0.16,
                5.,
            ))],
            Paint::Bark,
            Section::POLE,
        ));
        pieces.push(tubes(
            &[tube(lashing([1.6, 0.05], 0.34, [3.3, 3.8], 1.5, 0.06))],
            Paint::Rope,
            Section::POLE,
        ));
        pieces.extend(reptile_skull(1.4, [1.65, 4.9, 0.1], -90., 0.3));
        pieces.push(coil(s, 3, 1.4, 0.08, [-0.4, 0., 1.4]));
    }
    pieces
}

// Fishing.

/// How long a length of fishing weir is.
const WEIR_FT: f64 = 4.;

/// A length of fishing weir running east through still water: a row of stakes driven in, their
/// tops pointed, wicker woven in and out between them, the water lying round their feet.
fn fishing_weir() -> Made {
    let mut s = Steady::named("fen/fishing weir");
    let n = 5;
    let mut stakes = vec![];
    let mut xs = vec![];
    for i in 0..n {
        let x = (i as f64 + 0.3) / n as f64 * WEIR_FT + s.next(-0.08, 0.08);
        let h = 3.3 + s.next(-0.3, 0.4);
        xs.push(x);
        stakes.push(tube(vec![
            [x, -0.5, 0., 0.16],
            [x + s.next(-0.08, 0.08), h - 0.3, s.next(-0.06, 0.06), 0.14],
            [x, h, 0., 0.05],
        ]));
    }
    let mut weave = vec![];
    for (j, y) in [0.5, 1.0, 1.5, 2.0, 2.5].into_iter().enumerate() {
        let pts: Vec<[f64; 4]> = (0..=n)
            .map(|i| {
                let x = if i < n { xs[i] } else { WEIR_FT + xs[0] };
                let z = if (i + j) % 2 == 0 { 0.17 } else { -0.17 };
                [x, y + wob(i as f64 + y) * 0.04, z, 0.08]
            })
            .collect();
        weave.push(tube(pts));
    }
    let pieces = vec![
        water_strip(0., WEIR_FT, 0.05, 0., 3.6).each(),
        tubes(&stakes, Paint::Bark, Section::POLE).each(),
        tubes(&weave, WICKER, Section::POLE).each(),
    ];
    made("fishing weir", pieces)
}

/// A wicker fish trap lying along its yaw at `at`: a long cone of willow ribs bound with hoops,
/// its mouth at the wide end with a darker throat inside, `long` long and `r` round its mouth.
fn trap(long: f64, r: f64, [x, y, z]: [f64; 3], yaw: f64) -> Vec<Piece> {
    let at = |lx: f64, ly: f64, lz: f64| {
        let [dx, dz] = yawed([lx, lz], yaw);
        [x + dx, y + ly, z + dz]
    };
    let mid = at(0., r, 0.);
    let mut pieces =
        vec![Piece::new("cone", [r * 1.85, long, r * 1.85], mid, Paint::OldStraw).turned([yaw, 0., 90.])];
    let mut ribs = vec![];
    for i in 0..8 {
        let a = i as f64 / 8. * TAU;
        let (sa, ca) = a.sin_cos();
        let m = at(long / 2., r + sa * r, ca * r);
        let t = at(-long / 2. - 0.1, r, 0.);
        let q = at(0., r + sa * r * 0.55, ca * r * 0.55);
        ribs.push(tube(vec![
            [m[0], m[1], m[2], 0.05],
            [q[0], q[1], q[2], 0.05],
            [t[0], t[1], t[2], 0.04],
        ]));
    }
    pieces.push(tubes(&ribs, WICKER, Section::POLE));
    let mut hoops = vec![];
    for f in [0.48, 0.15, -0.2] {
        let rr = r * (0.5 + f) + 0.05;
        let c = at(long * f, r, 0.);
        hoops.push(tube(
            (0..=12)
                .map(|i| {
                    let (sa, ca) = (i as f64 / 12. * TAU).sin_cos();
                    let [dx, dz] = yawed([0., ca * rr], yaw);
                    [c[0] + dx, c[1] + sa * rr, c[2] + dz, 0.06]
                })
                .collect(),
        ));
    }
    pieces.push(tubes(&hoops, Paint::Rope, Section::POLE));
    pieces.push(
        Piece::new(
            "cone",
            [r * 1.3, long * 0.4, r * 1.3],
            at(long * 0.32, r, 0.),
            Paint::Bark,
        )
        .turned([yaw, 0., -90.]),
    );
    pieces
}

/// Wicker fish traps. The first is one long cone lying on the bank by its marker stake; the
/// second is two, the smaller askew against the larger, a coil of rope by them.
fn fish_trap(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = trap(3.6, 0.85, [0., 0., 0.], s.next(-10., 10.));
    pieces.push(post(2., 0.1, [0., 0., 0.], WET).mark());
    if k == 1 {
        pieces.push(tubes(
            &[tube(vec![[1.8, -0.2, -1.2, 0.09], [1.85, 2.8, -1.25, 0.07]])],
            Paint::Bark,
            Section::POLE,
        ));
        pieces.push(tubes(
            &[tube(vec![
                [1.85, 2.4, -1.25, 0.05],
                [1.5, 1.2, -0.6, 0.04],
                [1.6, 0.5, -0.1, 0.04],
            ])],
            Paint::Rope,
            Section::POLE,
        ));
    } else {
        pieces.extend(trap(2.6, 0.62, [0.4, 0., 1.6], 35. + s.next(-5., 5.)));
        pieces.push(coil(s, 2, 1.2, 0.07, [-1.8, 0., 1.4]));
    }
    pieces
}

/// A drying rack: two forked poles and a cross pole lashed in their forks. The first hangs fish
/// by their tails; the second is longer and hangs scaled hides over it, a hydra's skin among
/// them, and a few fish.
fn drying_rack(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [6., 9.][k - 1];
    let h = 5.4;
    let half = w / 2.;
    let mut poles = vec![];
    for x in [-half, half] {
        poles.push(tube(vec![
            [x, -0.3, 0., 0.2],
            [x + s.next(-0.1, 0.1), h - 0.5, 0., 0.17],
        ]));
        poles.push(tube(vec![[x, h - 0.6, 0., 0.12], [x - 0.3, h + 0.3, 0., 0.08]]));
        poles.push(tube(vec![[x, h - 0.6, 0., 0.12], [x + 0.3, h + 0.3, 0., 0.08]]));
    }
    let mut pieces = vec![
        post(w + 2., 0.1, [0., 0., 0.], WET).mark(),
        tubes(&poles, Paint::Bark, Section::POLE),
        tubes(
            &[tube(wavering(
                [-half - 0.5, h - 0.35, 0.],
                [half + 0.5, h - 0.3, 0.],
                4,
                0.05,
                0.12,
                w,
            ))],
            Paint::Bark,
            Section::POLE,
        ),
    ];
    let mut cords = vec![
        tube(lashing([-half, 0.], 0.17, [h - 0.6, h - 0.15], 1.5, 0.05)),
        tube(lashing([half, 0.], 0.17, [h - 0.6, h - 0.15], 1.5, 0.05)),
    ];
    let fish_at: Vec<f64> = if k == 1 {
        (0..6).map(|i| -half + 0.7 + i as f64 * (w - 1.4) / 5.).collect()
    } else {
        vec![-half + 0.6, half - 1.2, half - 0.6]
    };
    for (i, &x) in fish_at.iter().enumerate() {
        let long = s.next(0.9, 1.3);
        let drop = 0.25 + (i % 2) as f64 * 0.2;
        let y = h - 0.35 - drop - long / 2.;
        cords.push(tube(vec![
            [x, h - 0.35, 0., 0.04],
            [x, y + long / 2. + 0.1, 0., 0.04],
        ]));
        pieces.push(sphere([0.32, long, 0.42], [x, y, 0.], Paint::Fish).turned([s.next(0., 180.), 0., 0.]));
        pieces.push(
            wedge([0.4, 0.3, 0.12], [x, y + long / 2. + 0.05, 0.], Paint::Fish).turned([
                s.next(0., 180.),
                0.,
                180.,
            ]),
        );
    }
    if k == 2 {
        let hides = [
            (-half + 2.2, 2.0, 3.2, HIDE),
            (0.2, 2.4, 4.6, SCALE),
            (half - 2.6, 1.6, 2.6, Paint::Leather),
        ];
        for (x, wide, long, paint) in hides {
            for side in [-1., 1.] {
                pieces.push(
                    cuboid(
                        [wide, long * 0.5, 0.12],
                        [x, h - 0.35 - long * 0.22, side * 0.2],
                        paint,
                    )
                    .turned([0., side * 10., 0.]),
                );
            }
        }
        pieces.push(cuboid(
            [0.3, 0.6, 0.14],
            [0.2, h - 0.3 - 4.6 * 0.47, 0.32],
            SCALE_LIGHT,
        ));
    }
    pieces.push(tubes(&cords, Paint::Rope, Section::POLE));
    pieces
}

/// A smoking rack: a low frame of four poles with a grid of green sticks across its top, split
/// fish laid on it, over a fire in a ring of mossy stones, smoke rising up through the fish.
fn smoking_rack() -> Made {
    let mut s = Steady::named("fen/smoking rack");
    let (w, d, h) = (4.4, 3.2, 3.2);
    let mut frame = vec![];
    for x in [-w / 2., w / 2.] {
        for z in [-d / 2., d / 2.] {
            frame.push(tube(vec![
                [x, -0.2, z, 0.16],
                [x + wob(x + z) * 0.08, h + 0.2, z, 0.14],
            ]));
        }
    }
    for z in [-d / 2., d / 2.] {
        frame.push(tube(wavering(
            [-w / 2. - 0.2, h, z],
            [w / 2. + 0.2, h, z],
            3,
            0.04,
            0.12,
            z,
        )));
    }
    let mut sticks = vec![];
    for i in 0..9 {
        let x = -w / 2. + 0.3 + i as f64 * (w - 0.6) / 8.;
        sticks.push(tube(vec![
            [x, h + 0.15, -d / 2. - 0.2, 0.06],
            [x + 0.05, h + 0.16, d / 2. + 0.2, 0.06],
        ]));
    }
    let mut pieces = vec![
        post(w + 1.2, 0.1, [0., 0., 0.], Paint::Ash).mark(),
        tubes(&frame, Paint::Bark, Section::POLE),
        tubes(&sticks, Paint::PaleWood, Section::POLE),
    ];
    for i in 0..6 {
        let x = -w / 2. + 0.7 + (i % 3) as f64 * 1.5 + s.next(-0.1, 0.1);
        let z = if i < 3 { -0.65 } else { 0.65 };
        pieces.push(sphere([1.2, 0.16, 0.6], [x, h + 0.28, z], Paint::Fish).turned([
            s.next(-10., 10.),
            0.,
            0.,
        ]));
        if i % 2 == 0 {
            pieces.push(cuboid([0.9, 0.1, 0.36], [x, h + 0.34, z], Paint::Meat).turned([
                s.next(-10., 10.),
                0.,
                0.,
            ]));
        }
    }
    for i in 0..7 {
        let [x, z] = round(1.25, i as f64 / 7. * 360. + s.next(-10., 10.));
        let size = s.next(0.55, 0.8);
        pieces.push(lump(size, size * 0.7, [x, z], Paint::MossyStone, &mut s));
    }
    pieces.push(tubes(
        &[
            tube(vec![[-0.8, 0.15, -0.3, 0.16], [0.8, 0.25, 0.3, 0.14]]),
            tube(vec![[-0.6, 0.2, 0.5, 0.15], [0.7, 0.15, -0.4, 0.14]]),
        ],
        Paint::Bark,
        Section::POLE,
    ));
    pieces.push(dome([1.6, 0.25, 1.4], [0., 0., 0.], Paint::Coals));
    pieces.push(dome([0.9, 0.2, 0.8], [0., 0.1, 0.], Paint::Glow));
    pieces.push(fire(&tongues([0., 0.2, 0.], 4, 1.4, 0.9)));
    pieces.push(plume([3.4, 6., 2.6], [0., 4.5, 0.], SMOKE, [0.8, 3.], 0.35));
    made("smoking rack", pieces)
}

/// Net poles: two leaning poles with a net hung between them, sagging, gourd floats along its
/// head rope and stones weighting its foot, a fish caught in it, guy ropes out to stakes.
fn net_poles() -> Made {
    let mut s = Steady::named("fen/net poles");
    let half = 3.6;
    let h = 7.;
    let poles = vec![
        tube(vec![[-half, -0.3, 0., 0.22], [-half - 0.3, h, 0.05, 0.18]]),
        tube(vec![[half, -0.3, 0., 0.22], [half + 0.25, h, -0.05, 0.18]]),
    ];
    let top = h - 0.8;
    let foot = 1.6;
    let mut net = vec![];
    let rows = 6;
    for j in 0..=rows {
        let y = top - (top - foot) * j as f64 / rows as f64;
        net.push(tube(
            (0..=8)
                .map(|i| {
                    let f = i as f64 / 8.;
                    let x = -half + 2. * half * f;
                    let sag = 0.5 * (1. - (2. * f - 1.).powi(2));
                    [
                        x,
                        y - sag,
                        0.05 * wob(i as f64 + y),
                        if j == 0 { 0.07 } else { 0.05 },
                    ]
                })
                .collect(),
        ));
    }
    for i in 1..10 {
        let f = i as f64 / 10.;
        let x = -half + 2. * half * f;
        let sag = 0.5 * (1. - (2. * f - 1.).powi(2));
        net.push(tube(vec![
            [x, top - sag, 0., 0.05],
            [x + 0.05, (top + foot) / 2. - sag, 0.06, 0.05],
            [x, foot - sag, 0., 0.05],
        ]));
    }
    let guys = vec![
        tube(vec![
            [-half - 0.3, h - 0.3, 0.05, 0.05],
            [-half - 2.4, 0.05, 0.4, 0.05],
        ]),
        tube(vec![
            [half + 0.25, h - 0.3, -0.05, 0.05],
            [half + 2.4, 0.05, -0.4, 0.05],
        ]),
    ];
    let mut pieces = vec![
        post(2. * half + 2., 0.1, [0., 0., 0.], WET).mark(),
        tubes(&poles, Paint::Bark, Section::POLE),
        tubes(&net, Paint::Rope, Section::POLE),
        tubes(&guys, Paint::Rope, Section::POLE),
    ];
    for i in 0..5 {
        let f = (i as f64 + 0.5) / 5.;
        let x = -half + 2. * half * f;
        let sag = 0.5 * (1. - (2. * f - 1.).powi(2));
        pieces.push(sphere([0.42, 0.34, 0.34], [x, top - sag, 0.08], Paint::Gourd));
        pieces.push(lump(0.32, 0.26, [x, 0.], Paint::Rock, &mut s));
        let last = pieces.len() - 1;
        pieces[last].at[1] = foot - sag - 0.1;
    }
    for x in [-half - 2.4, half + 2.4] {
        pieces.push(post(0.18, 0.8, [x, 0.3, x.signum() * 0.4], Paint::Bark));
    }
    pieces.push(sphere([0.3, 1.1, 0.42], [0.8, 3.6, 0.12], Paint::Fish).turned([0., 0., 70.]));
    made("net poles", pieces)
}

// Boats.

/// A dugout canoe hollowed from one log: a long bark-skinned hull with its inside carved out
/// honey-pale, two thwarts left standing, a paddle in it, a band of teal and an ochre eye
/// painted at its prow (+x). The second is the same left to rot half sunk in the bog: tipped and
/// settling, water lying in it and round it, moss over its sides, one gunwale broken away.
fn dugout_canoe(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = 13.;
    let (sink, roll, pitch) = if k == 1 { (0., 0., 0.) } else { (0.75, 9., -4.) };
    let turn = [0., roll, 180. + pitch];
    let hull = Piece::new("dome", [long, 1.6, 2.5], [0., 0.8 - sink, 0.], Paint::Bark)
        .turned(turn)
        .wearing(Material::Grain, 2.5);
    let hollow = Piece::new("dome", [long - 1.4, 1.3, 1.9], [0., 1.0 - sink, 0.], Paint::Wood)
        .turned(turn)
        .hole();
    let mut pieces = vec![hull, hollow];
    for x in [-2.8, 3.0] {
        pieces.push(cuboid([0.4, 0.9, 1.9], [x, 0.95 - sink, 0.], Paint::Wood));
    }
    if k == 1 {
        pieces.push(cuboid([long + 2., 0.1, 4.], [0., 0., 0.], WET).mark());
        pieces.push(tubes(
            &[tube(vec![[-4.5, 1.05, -0.3, 0.08], [0.5, 1.15, 0.25, 0.08]])],
            Paint::Wood,
            Section::POLE,
        ));
        pieces.push(cuboid([1.5, 0.12, 0.55], [1.2, 1.1, 0.3], Paint::Wood).turned([-6., 0., 1.]));
        for z in [-1.0, 1.0] {
            pieces.push(
                cuboid([0.5, 0.5, 0.14], [long / 2. - 1.6, 1.15, z * 1.0], Paint::Teal).turned([
                    z * 12.,
                    0.,
                    0.,
                ]),
            );
            pieces.push(
                sphere([0.32, 0.26, 0.14], [long / 2. - 1.0, 1.15, z * 0.82], OCHRE).turned([
                    z * 16.,
                    0.,
                    0.,
                ]),
            );
        }
        pieces.push(post(0.95, 0.7, [-3.9, 0.85, 0.], WICKER).tapered(1.2));
    } else {
        pieces.push(bog_water(BOG, 6.2, [0., 0.04, 0.]));
        pieces.push(water_strip(-long / 2. + 1.4, long / 2. - 1.6, 0.45, 0.1, 1.4));
        pieces.push(cuboid([4., 1.2, 1.4], [1.2, 1.15 - sink, 1.35], Paint::Bark).hole());
        for (x, z) in [(-3.6, -1.1), (2.6, -1.15), (-1.0, 1.2)] {
            pieces.push(
                sphere([1.8, 0.4, 0.5], [x, 0.75 - sink + 0.2, z], Paint::Moss).turned([
                    0.,
                    0.,
                    z.signum() * -20.,
                ]),
            );
        }
        for _ in 0..3 {
            let x = s.next(-4., 4.);
            pieces.push(lump(0.5, 0.25, [x, s.next(1.7, 2.6)], Paint::Bark, s));
        }
        pieces.push(post(1.6, 0.1, [long / 2. + 0.5, 0.05, 1.], OLD_SCUM).mark());
    }
    pieces
}

/// A reed boat of the marsh, built of three great bundles of reeds lashed side by side, rising
/// to upturned ends that curl in at their tips, a reed mat laid in it, a punt pole across it.
fn reed_boat() -> Made {
    let long = 13.;
    let half = long / 2.;
    let line = |z0: f64, r: f64, lift: f64| -> Vec<[f64; 4]> {
        (0..=12)
            .map(|i| {
                let f = i as f64 / 12. * 2. - 1.;
                let e = f.abs().powi(3);
                let curl = if f.abs() > 0.92 {
                    -f.signum() * (f.abs() - 0.92) * 6.
                } else {
                    0.
                };
                [
                    f * half + curl,
                    r + lift + 2.6 * e,
                    z0 * (1. - 0.75 * e),
                    r * (1. - 0.6 * e),
                ]
            })
            .collect()
    };
    let bundles = vec![
        tube(line(0., 0.55, 0.)),
        tube(line(-0.78, 0.46, 0.15)),
        tube(line(0.78, 0.46, 0.15)),
    ];
    let mut ties = vec![];
    for f in [-0.85_f64, -0.6, -0.3, 0., 0.3, 0.6, 0.85] {
        let e: f64 = f.abs().powi(3);
        let y = 0.55 + 2.6 * e;
        ties.push(hoop_x([f * half, y, 0.], 1.25 * (1. - 0.6 * e), 0.07));
    }
    let pieces = vec![
        post(long + 1., 0.1, [0., 0., 0.], WET)
            .mark()
            .turned([0., 0., 0.]),
        tubes(&bundles, Paint::Straw, Section::POLE).wearing(Material::Thatch, 0.8),
        tubes(&ties, Paint::Rope, Section::POLE),
        cuboid([6., 0.12, 1.3], [0., 1.08, 0.], DRY_REED).turned([2., 0., 0.]),
        tubes(
            &[tube(vec![[-5.5, 1.3, 1.1, 0.08], [5.8, 1.6, -0.9, 0.08]])],
            Paint::Bark,
            Section::POLE,
        ),
    ];
    let mut m = made("reed boat", pieces);
    m.pieces[0].size = [long + 1., 0.1, 3.6];
    m
}

// Holy places.

/// An idol of the lizardfolk's god, sunk in still water and moss. The first is its great head,
/// sunk to the jaw and tipped: a domed skull with a crest of three ridges, a long snout, deep
/// eyes once inlaid with teal stone, moss on its crown. The second is a seated figure sunk to
/// its chest, a bowl held in its hands, its head tipped back.
fn sunken_idol(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        bog_water(BOG, 5., [0., 0.04, 0.]),
        post(12., 0.1, [0., 0., 0.], WET).mark(),
    ];
    let tilt = s.next(8., 14.);
    if k == 1 {
        let t = [20., 0., tilt];
        pieces.extend([
            sphere([3.8, 3.4, 3.4], [0., 1.0, 0.], Paint::MossyStone)
                .turned(t)
                .wearing(Material::Rock, 2.),
            cuboid([2.4, 1.3, 1.9], [1.9, 0.7, -0.6], Paint::MossyStone)
                .turned(t)
                .wearing(Material::Rock, 2.),
            wedge([1.0, 0.6, 2.0], [1.5, 1.5, -0.5], Paint::MossyStone).turned([110., 0., tilt]),
            cuboid([0.3, 0.3, 2.4], [1.2, 1.9, -0.4], CARVED).turned(t),
        ]);
        for z in [-1.0, 0.9] {
            pieces.push(sphere([0.6, 0.5, 0.45], [1.35, 1.55, z - 0.4], CARVED).turned(t));
            pieces.push(sphere([0.32, 0.3, 0.28], [1.5, 1.55, z - 0.4], Paint::Teal).turned(t));
        }
        for (i, x) in [-1.0, -0.2, 0.6].into_iter().enumerate() {
            let h = [0.9, 1.2, 0.8][i];
            pieces.push(
                wedge([0.9, h, 0.4], [x, 2.6 + h * 0.3 - x * 0.1, 0.], Paint::MossyStone)
                    .turned([0., 0., tilt]),
            );
        }
        pieces.push(dome([2.6, 0.5, 2.2], [-0.5, 2.3, 0.2], Paint::Moss).turned([0., 0., tilt]));
        pieces.push(sphere([2.0, 0.4, 1.0], [0.6, 0.3, 1.4], Paint::Moss));
    } else {
        let t = [0., 0., -tilt];
        pieces.extend([
            post(2.6, 3.2, [0., 1.2, 0.], Paint::MossyStone)
                .tapered(0.75)
                .turned(t)
                .wearing(Material::Rock, 2.),
            cuboid([3.4, 0.9, 1.9], [-0.3, 2.9, 0.], Paint::MossyStone).turned(t),
            sphere([1.5, 1.6, 1.5], [-0.6, 4.0, 0.], Paint::MossyStone).turned(t),
            cuboid([1.6, 0.6, 0.8], [0.3, 3.85, 0.], Paint::MossyStone).turned([0., 0., -tilt - 18.]),
            wedge([0.4, 0.7, 1.2], [-0.9, 4.75, 0.], Paint::MossyStone).turned([90., 0., -tilt]),
        ]);
        for z in [-0.5, 0.5] {
            pieces.push(sphere([0.3, 0.26, 0.24], [0.0, 4.25, z * 0.85], CARVED));
            pieces.push(
                cuboid([0.7, 1.9, 0.6], [0.55, 1.7, z * 2.0], Paint::MossyStone).turned([0., z * 20., 25.]),
            );
        }
        pieces.push(dome([1.6, 0.55, 1.6], [1.1, 1.6, 0.], Paint::MossyStone));
        pieces.push(bowl([1.2, 0.35, 1.2], [1.1, 2.18, 0.], Paint::Teal).hole());
        pieces.push(dome([1.8, 0.4, 1.4], [-0.8, 3.2, 0.], Paint::Moss).turned(t));
        pieces.push(sphere([1.0, 0.3, 0.8], [-0.7, 4.7, 0.], Paint::Moss).turned(t));
    }
    for _ in 0..3 {
        let [x, z] = round(s.next(2.8, 4.), s.next(0., 360.));
        pieces.push(patch(s, 1.6, 1.0, [x, 0.07, z], SCUM).mark());
    }
    pieces
}

/// A carved standing stone `h` tall and `w` wide at (x, z), turned `yaw`: a leaning slab with a
/// pointed top, glyphs cut in its face, moss on its head and up one side, its foot sunk in a
/// swell of ground.
fn standing_stone(s: &mut Steady, h: f64, w: f64, [x, z]: [f64; 2], yaw: f64, dyed: bool) -> Vec<Piece> {
    let lean = s.next(-4., 4.);
    let t = [yaw, 0., lean];
    let d = w * 0.55;
    let at = |ly: f64, lz: f64| {
        let [dx, dz] = yawed([0., lz], yaw);
        [x + dx, ly, z + dz]
    };
    let mut p = vec![
        sphere([w * 1.5, 0.8, d * 1.8], [x, -0.25, z], Paint::MossyStone)
            .turned([yaw, 0., 0.])
            .ground(),
        cuboid([w, h * 0.82, d], [x, h * 0.41, z], Paint::MossyStone)
            .turned(t)
            .wearing(Material::Rock, 2.5),
        wedge([w, h * 0.2, d], [x, h * 0.9, z], Paint::MossyStone).turned([yaw + 90., 0., lean]),
    ];
    let glyph = if dyed { OCHRE } else { CARVED };
    for i in 0..3 {
        let y = h * (0.25 + i as f64 * 0.18);
        let size = [w * [0.6, 0.35, 0.5][i], 0.18 + (i % 2) as f64 * 0.2, 0.1];
        p.push(cuboid(size, at(y, d / 2. + 0.02), glyph).turned(t));
    }
    p.push(sphere([w * 0.4, w * 0.4, 0.12], at(h * 0.68, d / 2. + 0.02), glyph).turned(t));
    p.push(sphere([w * 0.9, 0.3, d * 1.1], [x, h * 0.95, z], Paint::Moss).turned(t));
    p.push(
        cuboid(
            [w * 0.4, h * 0.4, d * 1.05],
            [x - w * 0.32, h * 0.22, z],
            Paint::Moss,
        )
        .turned(t),
    );
    p
}

/// Carved standing stones, mossy. The first is a pair, the taller beside a shorter; the second
/// a trio in an arc round a flat offering stone, its glyphs rubbed with ochre, a bowl and bones
/// laid on it.
fn shrine_stones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(standing_stone(s, 7., 2.2, [-1.4, 0.], 10., false));
        pieces.extend(standing_stone(s, 5., 1.8, [1.6, 0.4], -15., false));
    } else {
        for (i, (h, a)) in [(8., 130.), (6., 90.), (5.4, 50.)].into_iter().enumerate() {
            let [x, z] = round(3.4, a + 180.);
            pieces.extend(standing_stone(
                s,
                h,
                1.9 + (i % 2) as f64 * 0.3,
                [x, z],
                -a + 90.,
                true,
            ));
        }
        pieces.push(cuboid([2.6, 0.6, 1.8], [0., 0.3, 0.4], Paint::MossyStone).wearing(Material::Rock, 2.));
        pieces.push(bowl([0.9, 0.35, 0.9], [-0.5, 0.95, 0.4], Paint::Clay));
        pieces.extend(bone(0.9, 0.12, [0.5, 0.68, 0.3], 30.));
    }
    pieces
}

/// A trophy pole: a tall bark pole with a cross pole near its top, skulls set up it and hung
/// from the cross pole, dyed cloth strips and feathers tied on. The second is crowned with a
/// hydra's skull, its jaws open.
fn trophy_pole(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = [9., 11.][k - 1];
    let mut pieces = vec![
        post(2.4, 0.1, [0., 0., 0.], WET).mark(),
        dome([1.4, 0.5, 1.3], [0., -0.15, 0.], MUD).blend(0.3),
        tubes(
            &[tube(wavering([0., -0.3, 0.], [0.15, h, 0.05], 4, 0.06, 0.22, h))],
            Paint::Bark,
            Section::POLE,
        ),
        tubes(
            &[tube(wavering(
                [-1.8, h - 1.6, 0.],
                [1.8, h - 1.5, 0.],
                3,
                0.05,
                0.13,
                3.,
            ))],
            Paint::Bark,
            Section::POLE,
        ),
        tubes(
            &[tube(lashing([0.1, 0.03], 0.22, [h - 1.9, h - 1.2], 2., 0.05))],
            Paint::Rope,
            Section::POLE,
        ),
    ];
    let mut cords = vec![];
    let mut cloth = vec![];
    for (i, x) in [-1.5, 1.5].into_iter().enumerate() {
        let drop = 1.0 + i as f64 * 0.5;
        cords.push(tube(vec![
            [x, h - 1.55, 0., 0.04],
            [x, h - 1.55 - drop, 0., 0.04],
        ]));
        pieces.extend(skull(
            0.6,
            [x, h - 1.55 - drop - 0.3, 0.],
            90. + s.next(-30., 30.),
        ));
    }
    for x in [-0.9, 0.8] {
        cloth.push(vec![
            [x, h - 1.6, 0.1, 0.3, 0.],
            [x + 0.1, h - 2.4, 0.15, 0.28, 10.],
            [x + 0.05, h - 3.2, 0.12, 0.24, 20.],
        ]);
    }
    pieces.push(tubes(&cords, Paint::Rope, Section::POLE));
    pieces.push(leafset(&cloth, Paint::Teal));
    let mut feathers = vec![];
    for i in 0..6 {
        let a = i as f64 * 60.;
        let [c, sn] = round(1., a);
        let y = h - 2.6 - (i % 2) as f64 * 0.3;
        feathers.push(vec![
            [c * 0.2, y, sn * 0.2, 0.2, 0.],
            [c * 0.5, y - 0.4, sn * 0.5, 0.24, 0.],
            [c * 0.6, y - 0.9, sn * 0.6, 0.1, 0.],
        ]);
    }
    pieces.push(leafset(&feathers, FEATHER));
    pieces.push(tubes(
        &[tube(lashing([0.12, 0.04], 0.2, [h - 2.7, h - 2.3], 2., 0.06))],
        OCHRE,
        Section::POLE,
    ));
    if k == 1 {
        for (y, yaw) in [(h - 0.3, 90.), (h - 3.6, 60.), (h - 4.6, 120.)] {
            pieces.extend(skull(0.75, [0.12, y, 0.32], yaw));
        }
    } else {
        pieces.extend(reptile_skull(3.4, [0.3, h + 0.6, 0.2], -90., 0.6));
        pieces.extend(skull(0.7, [0.1, h - 3.8, 0.3], 90.));
    }
    pieces
}

/// A sacred pool: still green water in a ring of carved stones set in the ground, every other
/// stone carved with a knob on its head, moss in the joints and stains round its foot.
fn sacred_pool() -> Made {
    let mut s = Steady::named("fen/sacred pool");
    let r = 3.4;
    let n = 11;
    let mut pieces = vec![
        post(2. * r + 4., 0.1, [0., 0., 0.], WET).mark(),
        bog_water(POOL, r, [0., 0.08, 0.]),
    ];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360.;
        let [x, z] = round(r + 0.6, a);
        let h = s.next(0.9, 1.3);
        let w = 2. * std::f64::consts::PI * (r + 0.6) / n as f64 - 0.15;
        pieces.push(
            cuboid([1.2, h, w], [x, h / 2. - 0.1, z], Paint::MossyStone)
                .turned([-a, 0., 0.])
                .wearing(Material::Blocks, 2.),
        );
        if i % 2 == 0 {
            let [kx, kz] = round(r + 0.6, a);
            pieces.push(sphere([0.7, 0.55, 0.7], [kx, h - 0.05, kz], Paint::MossyStone).turned([-a, 0., 0.]));
            let [gx, gz] = round(r - 0.02, a);
            pieces.push(cuboid([0.1, 0.4, 0.5], [gx, h * 0.55, gz], CARVED).turned([-a, 0., 0.]));
        }
    }
    for _ in 0..3 {
        let [x, z] = round(r + s.next(1.2, 1.8), s.next(0., 360.));
        pieces.push(patch(&mut s, 1.8, 1.0, [x, 0.05, z], Paint::Moss).mark());
    }
    made("sacred pool", pieces)
}

/// Bone chimes hanging from their origin: a hoop of bent reed hung on three cords, and from it
/// cords of different lengths with finger bones, a bird's skull and dyed beads on them.
fn bone_chimes() -> Made {
    let mut s = Steady::named("fen/bone chimes");
    let hoop_y = -0.9;
    let mut cords = vec![];
    for i in 0..3 {
        let [x, z] = round(0.75, i as f64 * 120.);
        cords.push(tube(vec![[0., -0.06, 0., 0.04], [x, hoop_y, z, 0.04]]));
    }
    let mut pieces = vec![tubes(
        &[ring([0., hoop_y, 0.], 0.8, 0.07, false)],
        Paint::Bark,
        Section::POLE,
    )];
    for i in 0..8 {
        let a = i as f64 * 45. + s.next(-8., 8.);
        let [x, z] = round(0.8, a);
        let drop = s.next(0.6, 1.6);
        let y = hoop_y - drop;
        cords.push(tube(vec![[x, hoop_y, z, 0.03], [x, y, z, 0.03]]));
        match i % 4 {
            0 | 2 => pieces.push(cuboid([0.12, 0.6, 0.12], [x, y - 0.3, z], Paint::Bone).turned([
                s.next(0., 90.),
                0.,
                s.next(-8., 8.),
            ])),
            1 => {
                pieces.push(sphere([0.3, 0.26, 0.26], [x, y - 0.13, z], Paint::Bone));
                pieces.push(
                    cone([0.12, 0.3, 0.12], [x + 0.18, y - 0.18, z], Paint::Bone).turned([0., 0., -100.]),
                );
            }
            _ => pieces.push(cuboid([0.16, 0.45, 0.1], [x, y - 0.22, z], Paint::Antler)),
        }
        let bead = if i % 2 == 0 { OCHRE } else { Paint::Teal };
        pieces.push(sphere([0.16, 0.16, 0.16], [x, y + drop * 0.45, z], bead));
    }
    pieces.insert(1, tubes(&cords, Paint::Rope, Section::POLE));
    made("bone chimes", pieces)
}

// The hydra.

/// The hydra's wallow: a broad pool of churned mud with scum on it, mud heaped round its edge,
/// the reeds about it flattened outward, ribs and a skull of something it ate sticking out of
/// the mud, gas bubbling up.
fn hydra_wallow() -> Made {
    let mut s = Steady::named("fen/hydra wallow");
    let r = 9.;
    let mut pieces = vec![
        post(2. * r + 9., 0.1, [0., 0., 0.], WET).mark(),
        bog_water(MUD_POOL, r, [0., 0.06, 0.]),
    ];
    for i in 0..7 {
        let a = i as f64 / 7. * 360. + s.next(-15., 15.);
        let [x, z] = round(r + 0.4, a);
        let w = s.next(3., 4.5);
        pieces.push(
            dome([w, s.next(0.5, 0.9), w * 0.6], [x, -0.15, z], MUD)
                .turned([-a + 90., 0., 0.])
                .blend(0.35),
        );
    }
    let mut dry = vec![];
    let mut green = vec![];
    for i in 0..150 {
        let a = s.next(0., 360.);
        let r0 = r + s.next(0.8, 2.6);
        let [x, z] = round(r0, a);
        let strip = lying_reed(
            [x, 0.06, z],
            a + s.next(-25., 25.),
            s.next(2., 4.5),
            s.next(0.16, 0.24),
            &mut s,
        );
        if i % 3 == 0 {
            green.push(strip)
        } else {
            dry.push(strip)
        }
    }
    pieces.extend(leafsets(&dry, Paint::Straw));
    pieces.extend(leafsets(&green, Paint::Moss));
    let mut ribs = vec![];
    for i in 0..5 {
        let x = 2.4 + i as f64 * 0.9;
        ribs.push(tube(vec![
            [x, -0.2, 1.4, 0.2],
            [x + 0.1, 1.6, 2.4, 0.16],
            [x + 0.25, 2.6, 3.8, 0.1],
        ]));
    }
    ribs.push(tube(vec![[2., 0.15, 1.2, 0.26], [6.6, 0.2, 1.5, 0.24]]));
    pieces.push(tubes(&ribs, Paint::Bone, Section::POLE));
    pieces.extend(reptile_skull(2.4, [-3.5, 0.35, -2.5], 30., 0.5));
    pieces.extend(bone(2.4, 0.3, [-1.5, 0.12, 4.], 70.));
    pieces.push(bubbles([2., 2., 2.], [-1., 1., -0.5], 8));
    pieces.push(bubbles([1.4, 1.6, 1.4], [3.5, 0.9, -4.], 5));
    made("hydra wallow", pieces)
}

/// A hydra's egg `h` tall at (x, z), mottled with dark patches, tipped a little.
fn hydra_egg(h: f64, [x, z]: [f64; 2], s: &mut Steady) -> Vec<Piece> {
    let t = [s.next(0., 360.), s.next(-10., 10.), s.next(-10., 10.)];
    let w = h * 0.72;
    let mut p = vec![sphere([w, h, w], [x, h * 0.45, z], Paint::Shell).turned(t)];
    for _ in 0..2 {
        let a = s.next(0., 360.);
        let [dx, dz] = round(w * 0.42, a);
        p.push(
            sphere(
                [w * 0.3, h * 0.25, w * 0.3],
                [x + dx, h * s.next(0.4, 0.65), z + dz],
                EGG_SPOT,
            )
            .turned([-a, 0., 0.]),
        );
    }
    p
}

/// A hydra's nest: a trampled hollow in the reeds, mud shoved up round it, its floor lined with
/// flattened reed, giant mottled eggs in it. The second holds more eggs, one broken open.
fn hydra_nest(s: &mut Steady, k: usize) -> Vec<Piece> {
    let r = [4.2, 5.4][k - 1];
    let mut pieces = vec![post(2. * r + 3., 0.1, [0., 0., 0.], WET).mark()];
    let humps = [6, 8][k - 1];
    for i in 0..humps {
        let a = i as f64 / humps as f64 * 360. + s.next(-15., 15.);
        let [x, z] = round(r, a);
        let w = s.next(2.2, 3.2);
        pieces.push(
            dome([w, s.next(0.6, 1.0), w * 0.55], [x, -0.15, z], MUD)
                .turned([-a + 90., 0., 0.])
                .blend(0.35),
        );
    }
    let mut lining = vec![];
    for _ in 0..70 {
        let a = s.next(0., 360.);
        let [x, z] = round(s.next(0., r * 0.8), a);
        lining.push(lying_reed(
            [x, 0.05, z],
            s.next(0., 360.),
            s.next(1.5, 3.),
            0.22,
            s,
        ));
    }
    let mut rim = vec![];
    for _ in 0..40 {
        let a = s.next(0., 360.);
        let [x, z] = round(r + s.next(0.4, 1.4), a);
        rim.push(lying_reed(
            [x, 0.08, z],
            a + s.next(-30., 30.),
            s.next(1.5, 3.),
            0.2,
            s,
        ));
    }
    pieces.extend(leafsets(&lining, Paint::Straw));
    pieces.extend(leafsets(&rim, Paint::OldStraw));
    let eggs: &[(f64, f64)] = if k == 1 {
        &[(-0.6, -0.4), (0.9, 0.2), (-0.1, 1.1)]
    } else {
        &[(-1.2, -0.6), (0.4, -1.0), (1.4, 0.4), (-0.6, 0.9), (0.6, 1.5)]
    };
    for &(x, z) in eggs {
        pieces.extend(hydra_egg(s.next(2.0, 2.4), [x, z], s));
    }
    if k == 2 {
        pieces.push(bowl([1.8, 0.9, 1.6], [-2.6, 0.9, 1.6], Paint::Shell));
        pieces.push(bowl([1.5, 0.7, 1.3], [-2.6, 0.92, 1.6], MEMBRANE).hole());
        for (dx, dz, yaw) in [(0.9, 0.9, 30.), (1.6, 0.0, 100.)] {
            pieces
                .push(dome([0.9, 0.3, 0.7], [-2.6 + dx, 0., 1.6 + dz], Paint::Shell).turned([yaw, 0., 160.]));
        }
        pieces.push(patch(s, 1.8, 1.4, [-2.2, 0.06, 2.1], Paint::Sac).mark());
    }
    pieces
}

/// A heap of the hydra's shed skin, dried papery and pale, its scale ridges showing, lying
/// flattened on the ground. The first is coiled on itself in a heap; the second trails out
/// long, folded over once, torn at its end.
fn shed_skin(s: &mut Steady, k: usize) -> Vec<Piece> {
    let path: Vec<[f64; 4]> = if k == 1 {
        // Folded back and forth on itself, each fold lying a little higher.
        let mut pts = vec![];
        for j in 0..4 {
            let dir = if j % 2 == 0 { 1. } else { -1. };
            let z = -2.2 + j as f64 * 1.5;
            let y = 0.24 + j as f64 * 0.2;
            let r = 0.26 - j as f64 * 0.02;
            for i in 0..4 {
                let f = i as f64 / 3.;
                let x = dir * (-2.2 + f * 4.4);
                pts.push([
                    x,
                    y + wob(j as f64 * 5. + f) * 0.05,
                    z + wob(j as f64 + f * 3.) * 0.2 + f * 0.3 * dir,
                    r,
                ]);
            }
        }
        pts
    } else {
        (0..=16)
            .map(|i| {
                let f = i as f64 / 16.;
                let x = -8. + f * 15.;
                let fold = if (0.45..0.62).contains(&f) { 0.45 } else { 0. };
                [
                    x,
                    0.24 + fold,
                    (f * 5.).sin() * 1.3 + wob(i as f64 * 2.) * 0.2,
                    0.28 - f * 0.12,
                ]
            })
            .collect()
    };
    let mut ridges = vec![];
    for side in [-0.35, 0., 0.35] {
        ridges.push(tube(
            path.windows(2)
                .map(|w| {
                    let [x0, y0, z0, r] = w[0];
                    let [x1, _, z1, _] = w[1];
                    let (dx, dz) = (x1 - x0, z1 - z0);
                    let l = dx.hypot(dz).max(0.01);
                    let (nx, nz) = (-dz / l, dx / l);
                    [
                        x0 + nx * side * r * 3.,
                        y0 + r * 0.9,
                        z0 + nz * side * r * 3.,
                        0.06,
                    ]
                })
                .collect(),
        ));
    }
    let mut pieces = vec![
        post(
            if k == 1 { 8. } else { 6. },
            0.1,
            [if k == 1 { 0. } else { -1. }, 0., 0.],
            WET,
        )
        .mark(),
        tubes(&[tube(path.clone())], SLOUGH, Section::plank(4.)),
        tubes(&ridges, SLOUGH_RIDGE, Section::POLE),
    ];
    pieces[0].size[2] = if k == 1 { 8. } else { 4.5 };
    if k == 2 {
        pieces[0].size[0] = 17.;
    }
    let tail = path[path.len() - 1];
    for i in 0..3 {
        pieces.push(
            wedge(
                [0.9, 0.1, 0.6],
                [
                    tail[0] + 0.3 + i as f64 * 0.3,
                    0.1,
                    tail[2] + (i as f64 - 1.) * 0.4,
                ],
                SLOUGH,
            )
            .turned([s.next(-40., 40.), 0., s.next(-8., 8.)]),
        );
    }
    let head = path[0];
    pieces.push(sphere([1.6, 0.5, 1.3], [head[0], 0.25, head[2]], SLOUGH).turned([s.next(0., 360.), 0., 0.]));
    pieces.push(sphere(
        [0.3, 0.12, 0.2],
        [head[0] + 0.5, 0.42, head[2] + 0.25],
        SLOUGH_RIDGE,
    ));
    pieces.push(sphere(
        [0.3, 0.12, 0.2],
        [head[0] + 0.5, 0.42, head[2] - 0.25],
        SLOUGH_RIDGE,
    ));
    pieces
}

/// The hydra's bones. The first is a giant ribcage half sunk in mud: its spine buried along x,
/// great ribs arching up out of the ground and curving in, mud heaped where they come out,
/// reeds poking through. The second is a giant pair of jaws lying open, the lower flat on the
/// ground, the upper propped up behind it, rows of teeth in both.
fn hydra_bones(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.push(post(18., 0.1, [0., 0., 0.], WET).mark());
        pieces[0].size[2] = 10.;
        let spine: Vec<[f64; 4]> = (0..=6)
            .map(|i| [-7. + i as f64 * 14. / 6., 0.15 + wob(i as f64) * 0.1, 0., 0.42])
            .collect();
        let mut ribs = vec![tube(spine)];
        for i in 0..7 {
            let x = -5.4 + i as f64 * 1.8;
            let tall = 6.8 * (1. - ((i as f64 - 3.) / 4.5).powi(2));
            for side in [-1., 1.] {
                let lean = s.next(-0.2, 0.2);
                ribs.push(tube(vec![
                    [x, 0.1, side * 0.5, 0.32],
                    [x + 0.15, tall * 0.35, side * 2.4, 0.3],
                    [x + 0.3 + lean, tall * 0.8, side * 2.5, 0.24],
                    [x + 0.45 + lean, tall, side * 1.6, 0.14],
                ]));
            }
        }
        pieces.push(tubes(&ribs, Paint::Bone, Section::POLE));
        for i in 0..4 {
            pieces.push(sphere(
                [0.9, 0.6, 0.9],
                [-5.4 + i as f64 * 3.6, 0.3, 0.],
                Paint::Bone,
            ));
        }
        for i in 0..6 {
            let x = -5.4 + i as f64 * 2.2;
            let side = if i % 2 == 0 { 1. } else { -1. };
            pieces.push(dome([2.4, 0.6, 1.4], [x, -0.12, side * 1.0], MUD).blend(0.3));
        }
        let mut reeds = Reeds::default();
        reeds.clump([-6.5, 2.6], 1.0, 4., 24, 1, 0, s);
        reeds.clump([5.8, -2.4], 0.9, 3.5, 18, 0, 0, s);
        pieces.extend(reeds.pieces());
    } else {
        pieces.push(post(13., 0.1, [0., 0., 0.], WET).mark());
        let hinge = [-3.6, 0.45];
        let lift = 32_f64.to_radians();
        let up = |x: f64, y: f64| {
            let (dx, dy) = (x - hinge[0], y - hinge[1]);
            [
                hinge[0] + dx * lift.cos() - dy * lift.sin(),
                hinge[1] + dx * lift.sin() + dy * lift.cos(),
            ]
        };
        let mut jaws = vec![];
        let mut teeth = vec![];
        for side in [-1., 1.] {
            jaws.push(tube(vec![
                [-3.6, 0.4, side * 2.0, 0.42],
                [0.5, 0.38, side * 1.3, 0.38],
                [4.0, 0.32, side * 0.25, 0.3],
            ]));
            let a = up(-3.6, 0.9);
            let b = up(0.5, 0.9);
            let c = up(4.2, 0.9);
            jaws.push(tube(vec![
                [a[0], a[1], side * 2.0, 0.42],
                [b[0], b[1], side * 1.4, 0.4],
                [c[0], c[1], side * 0.3, 0.32],
            ]));
            for i in 0..7 {
                let f = i as f64 / 7.;
                let x = -2.2 + f * 5.6;
                let z = side * (1.7 - f * 1.35);
                teeth.push(tube(vec![
                    [x, 0.6, z, 0.16],
                    [x + 0.05, 1.25 - f * 0.15, z * 0.95, 0.04],
                ]));
                let [ux, uy] = up(x, 0.75);
                let [tx, ty] = up(x + 0.05, 0.1 + f * 0.15);
                teeth.push(tube(vec![[ux, uy, z, 0.16], [tx, ty, z * 0.95, 0.04]]));
            }
        }
        pieces.push(tubes(&jaws, Paint::Bone, Section::POLE));
        pieces.push(tubes(&teeth, Paint::Antler, Section::POLE));
        let [sx, sy] = up(-3.0, 1.6);
        pieces.push(sphere([3.0, 2.2, 4.0], [sx - 0.6, sy, 0.], Paint::Bone).turned([0., 0., 32.]));
        let [mx, my] = up(2.2, 1.2);
        pieces.push(cuboid([4.4, 0.7, 1.8], [mx, my, 0.], Paint::Bone).turned([0., 0., 32.]));
        for z in [-1.0, 1.0] {
            let [ex, ey] = up(-2.4, 2.2);
            pieces.push(sphere([0.8, 0.6, 0.6], [ex, ey, z], Paint::Stitching));
        }
        for (x, z) in [(-3.4, 2.4), (-3.4, -2.4), (1.0, 2.0)] {
            pieces.push(dome([2.2, 0.55, 1.5], [x, -0.12, z], MUD).blend(0.3));
        }
        pieces.push(dome([1.6, 0.5, 2.6], [4.4, -0.15, 0.], MUD).blend(0.3));
    }
    pieces
}

/// The hydra's trail through the fen: a broad trough dragged through the mud along x, the reeds
/// either side crushed flat along it, great three-toed prints pressed in the mud. The second is
/// longer, with more prints.
fn hydra_trail(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [12., 18.][k - 1];
    let mut pieces = vec![];
    let n = 4 + k;
    for i in 0..n {
        let x0 = -long / 2. + i as f64 * long / n as f64;
        let x1 = x0 + long / n as f64;
        let z0 = (x0 * 0.3).sin() * 0.8;
        let z1 = (x1 * 0.3).sin() * 0.8;
        let len = (x1 - x0).hypot(z1 - z0);
        pieces.push(
            cuboid(
                [len + 1.2, 0.1, 3.4 + s.next(-0.3, 0.3)],
                [(x0 + x1) / 2., 0., (z0 + z1) / 2.],
                WET,
            )
            .turned([-(z1 - z0).atan2(x1 - x0).to_degrees(), 0., 0.])
            .mark(),
        );
    }
    let mut dry = vec![];
    let mut green = vec![];
    for i in 0..(60 + k * 30) {
        let x = s.next(-long / 2., long / 2.);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let z = (x * 0.3).sin() * 0.8 + side * s.next(1.8, 3.2);
        let strip = lying_reed(
            [x, 0.06, z],
            s.next(-20., 20.) + if s.next(0., 1.) > 0.5 { 0. } else { 180. },
            s.next(2., 3.5),
            0.2,
            s,
        );
        if i % 3 == 0 {
            green.push(strip)
        } else {
            dry.push(strip)
        }
    }
    pieces.extend(leafsets(&dry, Paint::Straw));
    pieces.extend(leafsets(&green, Paint::Moss));
    let prints = 2 + k;
    for i in 0..prints {
        let x = -long / 2. + (i as f64 + 0.5) * long / prints as f64;
        let side = if i % 2 == 0 { 1.3 } else { -1.3 };
        let z = (x * 0.3).sin() * 0.8 + side;
        pieces.push(sphere([1.4, 0.1, 1.2], [x, 0.02, z], MUD).mark());
        for t in [-30., 0., 30.] {
            let [dx, dz] = round(1.1, t);
            pieces.push(
                cuboid([0.9, 0.1, 0.35], [x + dx, 0.025, z + dz], MUD)
                    .turned([-t, 0., 0.])
                    .mark(),
            );
        }
    }
    pieces
}

// The camp.

/// A stack of cut peat drying: bricks of dark peat laid crosswise in layers narrowing upward,
/// the drier ones paler, a few fallen at its foot, a peat spade leaning on it, crumbs of peat
/// stained into the ground round it.
fn peat_stack() -> Made {
    let mut s = Steady::named("fen/peat stack");
    let mut pieces = vec![post(5.2, 0.1, [0., 0., 0.], PEAT).mark()];
    for layer in 0..6 {
        let y = 0.22 + layer as f64 * 0.44;
        let shrink = 1. - layer as f64 * 0.1;
        for j in 0..3 {
            let off = (j as f64 - 1.) * 0.62 * shrink;
            let long = 1.9 * shrink + s.next(-0.1, 0.1);
            let paint = if (layer + j) % 3 == 0 { DRY_PEAT } else { PEAT };
            let (size, at) = if layer % 2 == 0 {
                ([long, 0.42, 0.55], [s.next(-0.05, 0.05), y, off])
            } else {
                ([0.55, 0.42, long], [off, y, s.next(-0.05, 0.05)])
            };
            pieces.push(cuboid(size, at, paint).turned([s.next(-4., 4.), 0., 0.]));
        }
    }
    for (x, z, yaw, tip) in [(1.6, 0.6, 20., 8.), (1.3, -0.9, 70., -6.), (-1.5, 1.1, 40., 12.)] {
        pieces.push(cuboid([1.2, 0.42, 0.55], [x, 0.2, z], PEAT).turned([yaw, 0., tip]));
    }
    pieces.push(tubes(
        &[tube(vec![[-1.4, 0., -1.2, 0.08], [-0.9, 3.4, -0.9, 0.07]])],
        Paint::Wood,
        Section::POLE,
    ));
    pieces.push(cuboid([0.45, 0.9, 0.12], [-1.45, 0.4, -1.23], Paint::Worn).turned([30., 0., -8.]));
    made("peat stack", pieces)
}

/// A spear rack: two forked uprights with a cross pole lashed in them on a ground log, spears
/// leaning against it with bone and knapped stone heads bound on with dyed thread, one spear
/// lying fallen.
fn spear_rack() -> Made {
    let mut s = Steady::named("fen/spear rack");
    let half = 2.4;
    let mut frame = vec![];
    for x in [-half, half] {
        frame.push(tube(vec![[x, -0.3, 0., 0.17], [x, 3.8, 0., 0.15]]));
        frame.push(tube(vec![[x, 3.6, 0., 0.1], [x - 0.25, 4.3, 0., 0.07]]));
        frame.push(tube(vec![[x, 3.6, 0., 0.1], [x + 0.25, 4.3, 0., 0.07]]));
    }
    frame.push(tube(wavering(
        [-half - 0.4, 3.75, 0.],
        [half + 0.4, 3.8, 0.],
        3,
        0.04,
        0.13,
        2.,
    )));
    let mut shafts = vec![];
    let mut bone_tips = vec![];
    let mut flint_tips = vec![];
    let mut binds = vec![];
    for i in 0..6 {
        let x = -half + 0.5 + i as f64 * (2. * half - 1.) / 5. + s.next(-0.1, 0.1);
        let foot = [x + s.next(-0.2, 0.2), 0., 1.3];
        let top = [x, 6.6 + s.next(-0.4, 0.3), -0.55];
        let d = [top[0] - foot[0], top[1] - foot[1], top[2] - foot[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let u = d.map(|v| v / l);
        shafts.push(tube(vec![
            [foot[0], foot[1], foot[2], 0.07],
            [top[0], top[1], top[2], 0.07],
        ]));
        let tip = |f: f64| [top[0] + u[0] * f, top[1] + u[1] * f, top[2] + u[2] * f];
        let [a, b, c] = tip(0.);
        let [e, f, g] = tip(0.8);
        let head = tube(vec![[a, b, c, 0.12], [e, f, g, 0.02]]);
        if i % 2 == 0 {
            bone_tips.push(head)
        } else {
            flint_tips.push(head)
        }
        let [p, q, r] = tip(-0.3);
        binds.push(tube(vec![[p, q, r, 0.1], [a, b, c, 0.1]]));
    }
    shafts.push(tube(vec![[-2.6, 0.08, 2.2, 0.07], [2.4, 0.08, 2.7, 0.07]]));
    flint_tips.push(tube(vec![[2.4, 0.08, 2.7, 0.12], [3.2, 0.08, 2.78, 0.02]]));
    let pieces = vec![
        rod(0.6, 2. * half + 1.2, [0., 0.25, 0.9], Paint::Bark, 0., 0.),
        tubes(&frame, Paint::Bark, Section::POLE),
        tubes(&shafts, Paint::Wood, Section::POLE),
        tubes(&bone_tips, Paint::Bone, Section::POLE),
        tubes(&flint_tips, FLINT, Section::POLE),
        tubes(&binds, OCHRE, Section::POLE),
        tubes(
            &[
                tube(lashing([-half, 0.], 0.15, [3.5, 3.95], 1.5, 0.05)),
                tube(lashing([half, 0.], 0.15, [3.5, 3.95], 1.5, 0.05)),
            ],
            Paint::Rope,
            Section::POLE,
        ),
    ];
    made("spear rack", pieces)
}

/// A hide drum: a drum hollowed from a log on a carved stepped base, its head of scaled hide
/// laced down its sides, painted teal and ochre bands round it, a beater leaning on it and a
/// bone charm hung from its rim.
fn hide_drum() -> Made {
    let h = 2.4;
    let mut lace = vec![];
    for i in 0..=24 {
        let a = i as f64 / 24. * TAU;
        let y = if i % 2 == 0 { 3.25 } else { 1.85 };
        let r = if i % 2 == 0 { 1.14 } else { 1.0 };
        lace.push([a.cos() * r, y, a.sin() * r, 0.04]);
    }
    let mut pieces = vec![
        post(2.8, 0.4, [0., 0.2, 0.], Paint::Wood).wearing(Material::Grain, 1.5),
        post(2.4, 0.3, [0., 0.55, 0.], Paint::DarkWood),
        post(2.0, h, [0., 0.7 + h / 2., 0.], Paint::Wood)
            .tapered(1.12)
            .wearing(Material::Grain, 1.5),
        post(2.4, 0.18, [0., 0.7 + h + 0.05, 0.], HIDE),
        post(2.32, 0.2, [0., 0.7 + h - 0.12, 0.], Paint::Leather),
        tubes(&[tube(lace)], Paint::Rope, Section::POLE),
        post(2.12, 0.2, [0., 1.4, 0.], Paint::Teal).tapered(1.03),
        post(2.18, 0.16, [0., 1.75, 0.], OCHRE).tapered(1.03),
    ];
    for i in 0..4 {
        let [x, z] = round(1.25, i as f64 * 90. + 45.);
        pieces.push(wedge([0.6, 0.4, 0.5], [x, 0.2, z], Paint::DarkWood).turned([
            -(i as f64 * 90. + 45.),
            0.,
            0.,
        ]));
    }
    pieces.push(tubes(
        &[tube(vec![[1.3, 0., 0.6, 0.06], [1.15, 2.9, 0.6, 0.06]])],
        Paint::Bark,
        Section::POLE,
    ));
    pieces.push(sphere([0.32, 0.32, 0.32], [1.13, 3.05, 0.6], Paint::Leather));
    pieces.push(tubes(
        &[tube(vec![[-0.9, 3.05, -0.6, 0.03], [-1.05, 2.5, -0.68, 0.03]])],
        Paint::Rope,
        Section::POLE,
    ));
    pieces.push(cuboid([0.12, 0.5, 0.12], [-1.05, 2.25, -0.68], Paint::Bone));
    made("hide drum", pieces)
}

/// A cookfire on a pad of mud: a ring of mossy stones round crossed logs burning on coals, two
/// forked sticks carrying a spit with fish roasting on it, the mud pad fading into the ground
/// with dried mud round it, a thread of smoke.
fn spit_fire() -> Made {
    let mut s = Steady::named("fen/spit fire");
    let mut pieces = vec![
        post(6.6, 0.1, [0., 0., 0.], DRY_MUD).mark(),
        dome([5.2, 0.55, 4.6], [0., -0.3, 0.], MUD).blend(0.3),
    ];
    for i in 0..8 {
        let [x, z] = round(1.4, i as f64 / 8. * 360. + s.next(-10., 10.));
        let w = s.next(0.55, 0.8);
        pieces.push(lump(w, w * 0.7, [x, z], Paint::MossyStone, &mut s));
        let last = pieces.len() - 1;
        pieces[last].at[1] += 0.18;
    }
    pieces.push(tubes(
        &[
            tube(vec![[-0.9, 0.35, -0.4, 0.16], [0.9, 0.45, 0.3, 0.14]]),
            tube(vec![[-0.7, 0.4, 0.6, 0.15], [0.8, 0.35, -0.5, 0.14]]),
            tube(vec![[0., 0.35, -0.9, 0.14], [0.1, 0.5, 0.8, 0.13]]),
        ],
        Paint::Bark,
        Section::POLE,
    ));
    pieces.push(dome([1.6, 0.25, 1.4], [0., 0.22, 0.], Paint::Coals));
    pieces.push(dome([0.9, 0.2, 0.8], [0., 0.32, 0.], Paint::Glow));
    pieces.push(fire(&tongues([0., 0.4, 0.], 5, 1.6, 1.0)));
    let mut sticks = vec![];
    for x in [-1.9, 1.9] {
        sticks.push(tube(vec![[x, 0., 0., 0.09], [x, 2.4, 0., 0.08]]));
        sticks.push(tube(vec![[x, 2.2, 0., 0.06], [x - 0.2, 2.75, 0., 0.05]]));
        sticks.push(tube(vec![[x, 2.2, 0., 0.06], [x + 0.2, 2.75, 0., 0.05]]));
    }
    pieces.push(tubes(&sticks, Paint::Bark, Section::POLE));
    pieces.push(tubes(
        &[tube(vec![[-2.3, 2.45, 0., 0.05], [2.3, 2.45, 0., 0.05]])],
        Paint::PaleWood,
        Section::POLE,
    ));
    for x in [-0.6, 0.6] {
        pieces.push(sphere([1.2, 0.5, 0.4], [x, 2.3, 0.], Paint::Fish).turned([0., 0., 0.]));
        pieces.push(cuboid([0.9, 0.3, 0.3], [x, 2.3, 0.], Paint::Food));
    }
    pieces.push(plume([1.6, 6., 1.6], [0., 5., 0.], SMOKE, [0.5, 2.4], 0.3));
    made("spit fire", pieces)
}

/// A reed torch: a long bundle of reeds bound at three places and staked in the ground, its head
/// charred and burning. The second stands taller in a mud cone stuck with bones.
fn reed_torch(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = [5.2, 6.2][k - 1];
    let lean = s.next(-0.2, 0.2);
    let mut pieces = vec![
        tubes(
            &[tube(vec![
                [0., -0.3, 0., 0.2],
                [lean * 0.5, h * 0.5, 0., 0.22],
                [lean, h, 0., 0.26],
            ])],
            Paint::Straw,
            Section::POLE,
        ),
        tubes(
            &[0.25, 0.5, 0.78].map(|f| ring([lean * f, h * f, 0.], 0.24, 0.05, false)),
            Paint::Rope,
            Section::POLE,
        ),
        sphere([0.62, 0.6, 0.62], [lean, h + 0.1, 0.], Paint::Char),
        sphere([0.46, 0.2, 0.46], [lean, h + 0.38, 0.], Paint::Coals),
        fire(&tongues([lean, h + 0.4, 0.], 4, 1.2, 0.5)),
    ];
    if k == 2 {
        pieces.push(post(2.4, 0.1, [0., 0., 0.], DRY_MUD).mark());
        pieces.push(cone([1.4, 1.2, 1.4], [0., 0.45, 0.], MUD).blend(0.3));
        let mut bones = vec![];
        for i in 0..5 {
            let [x, z] = round(0.45, i as f64 * 72.);
            let [ox, oz] = round(0.95, i as f64 * 72. + 10.);
            bones.push(tube(vec![
                [x, 0.5, z, 0.08],
                [ox, 1.4 + (i % 2) as f64 * 0.3, oz, 0.07],
            ]));
        }
        pieces.push(tubes(&bones, Paint::Bone, Section::POLE));
    }
    pieces
}

/// A lizardfolk shield leaning against a short stake: an oval of wicker faced with scaled hide,
/// a wicker rim round it, teal and ochre bands painted across it and a bone boss.
fn scale_shield() -> Made {
    let (w, h) = (2.4, 3.4);
    let roll = 68_f64;
    let (sr, cr) = roll.to_radians().sin_cos();
    // Along the shield's long axis, and out of its face.
    let u = [cr, sr];
    let n = [-sr, cr];
    let mid = [0., h / 2. * sr + 0.05];
    let on = |along: f64, out: f64, z: f64| {
        [
            mid[0] + u[0] * along + n[0] * out,
            mid[1] + u[1] * along + n[1] * out,
            z,
        ]
    };
    let rim: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let a = i as f64 / 16. * TAU;
            let [x, y, z] = on(a.cos() * h / 2., 0., a.sin() * w / 2.);
            [x, y, z, 0.1]
        })
        .collect();
    let t = [0., 0., roll];
    let pieces = vec![
        Piece::new("cylinder", [h, 0.25, w], on(0., 0., 0.), HIDE).turned(t),
        tubes(&[tube(rim)], WICKER, Section::POLE),
        cuboid([0.45, 0.1, w * 0.8], on(h * 0.15, 0.14, 0.), Paint::Teal).turned(t),
        cuboid([0.3, 0.1, w * 0.86], on(-h * 0.15, 0.14, 0.), OCHRE).turned(t),
        sphere([0.7, 0.4, 0.7], on(0., 0.18, 0.), Paint::Bone).turned(t),
        tubes(
            &[tube(vec![[0.9, -0.2, 0., 0.1], [0.3, 1.9, 0., 0.08]])],
            Paint::Bark,
            Section::POLE,
        ),
    ];
    made("scale shield", pieces)
}

// The small things.

/// Bones sunk in mud: dark wet mud lying in patches, bones half sunk in it, one end of each
/// diving under. The second adds ribs curving up out of it; the third a skull sunk to its eyes.
fn bones_in_mud(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [2.4, 3.2, 4.][k - 1];
    let mut pieces = vec![
        patch(s, w, w * 0.8, [0., 0.02, 0.], WET).mark(),
        patch(s, w * 0.6, w * 0.5, [w * 0.15, 0.03, 0.], MUD).mark(),
    ];
    let n = [4, 6, 7][k - 1];
    let mut shafts = vec![];
    for _ in 0..n {
        let [x, z] = spot(s, [w * 0.8, w * 0.6], false);
        let a = s.next(0., 360.);
        let long = s.next(0.6, 1.4);
        let [dx, dz] = round(long / 2., a);
        shafts.push(tube(vec![
            [x - dx, -0.05, z - dz, 0.07],
            [x + dx, 0.1, z + dz, 0.07],
        ]));
        pieces.push(sphere([0.2, 0.16, 0.2], [x + dx, 0.1, z + dz], Paint::Bone));
    }
    if k >= 2 {
        for i in 0..4 {
            let x = -0.6 + i as f64 * 0.35;
            shafts.push(tube(vec![
                [x, -0.05, -0.2, 0.06],
                [x + 0.1, 0.3, 0.2, 0.05],
                [x + 0.2, 0.25, 0.6, 0.04],
            ]));
        }
    }
    pieces.push(tubes(&shafts, Paint::Bone, Section::POLE));
    if k == 3 {
        pieces.extend(skull(0.55, [0.9, 0.08, -0.6], s.next(0., 360.)));
    }
    pieces
}

/// A fish lying on its side at (x, z), `long` long, its head toward bearing `-yaw`: a flat body,
/// a pale belly, a tail fin and an eye.
fn fish(long: f64, [x, z]: [f64; 2], yaw: f64, y: f64) -> Vec<Piece> {
    let at = |lx: f64, lz: f64| {
        let [dx, dz] = yawed([lx, lz], yaw);
        [x + dx, y, z + dz]
    };
    let t = [yaw, 0., 0.];
    let mut p = vec![
        sphere([long, long * 0.16, long * 0.32], at(0., 0.), Paint::Fish).turned(t),
        sphere(
            [long * 0.7, long * 0.14, long * 0.14],
            {
                let mut a = at(0.02 * long, long * 0.1);
                a[1] += 0.01;
                a
            },
            FISH_BELLY,
        )
        .turned(t),
        wedge([long * 0.28, 0.1, long * 0.3], at(-long * 0.6, 0.), Paint::Fish).turned([yaw + 90., 0., 0.]),
    ];
    let mut eye = at(long * 0.36, -long * 0.04);
    eye[1] += long * 0.06;
    p.push(sphere([0.1, 0.1, 0.1], eye, Paint::Stitching));
    p
}

/// Dead fish washed up and rotting: a few lying on their sides at odd angles. The second is a
/// heap of them, one picked to its bones, flies over them.
fn dead_fish(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let w = [1.8, 2.6][k - 1];
    let mut pieces = vec![patch(s, w * 1.2, w, [0., 0.02, 0.], WET).mark()];
    for i in 0..n {
        let at = spot(s, [w, w * 0.7], true);
        let y = if k == 2 && i % 2 == 1 { 0.18 } else { 0.08 };
        pieces.extend(fish(s.next(0.8, 1.3), at, s.next(0., 360.), y));
    }
    if k == 2 {
        let mut skel = vec![tube(vec![[0.4, 0.06, 0.7, 0.04], [1.4, 0.06, 0.8, 0.04]])];
        for i in 0..5 {
            let x = 0.6 + i as f64 * 0.17;
            skel.push(tube(vec![[x, 0.06, 0.5, 0.03], [x + 0.04, 0.06, 1.0, 0.03]]));
        }
        pieces.push(tubes(&skel, Paint::Bone, Section::POLE));
        pieces.push(sphere([0.3, 0.14, 0.22], [1.5, 0.08, 0.8], Paint::Bone));
        pieces.push(flies([1.6, 1.2, 1.4], [0., 0.9, 0.], 9));
    }
    pieces
}

/// Woven reed mats. The first lies flat, its edge bound and its weave showing in bands, a second
/// rolled up by it and tied; the second is a large mat with bands of teal and ochre woven in, its
/// end fraying.
fn reed_mats(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (w, d) = [(3.2, 5.), (5., 7.)][k - 1];
    let yaw = s.next(-8., 8.);
    let mut pieces = vec![cuboid([w, 0.1, d], [0., 0.05, 0.], DRY_REED).turned([yaw, 0., 0.])];
    let band = |z: f64, paint: Paint, wide: f64| {
        let [x, zz] = yawed([0., z], yaw);
        cuboid([w - 0.1, 0.1, wide], [x, 0.07, zz], paint).turned([yaw, 0., 0.])
    };
    let border: Vec<[f64; 4]> = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.], [-1., -1.]]
        .iter()
        .map(|[a, b]| {
            let [x, z] = yawed([a * w / 2., b * d / 2.], yaw);
            [x, 0.1, z, 0.06]
        })
        .collect();
    pieces.push(tubes(&[tube(border)], Paint::OldStraw, Section::POLE));
    if k == 1 {
        for i in 0..4 {
            pieces.push(band(-d / 2. + 0.8 + i as f64 * 1.15, Paint::OldStraw, 0.3));
        }
        pieces.push(rod(0.7, w, [w * 0.2, 0.35, d / 2. + 0.9], DRY_REED, yaw, 0.));
        pieces.push(tubes(
            &[-0.3, 0.3].map(|f| hoop_x([w * 0.2 + f * w, 0.35, d / 2. + 0.9], 0.38, 0.05)),
            Paint::Rope,
            Section::POLE,
        ));
        let last = pieces.len() - 1;
        pieces[last] = pieces[last].clone().turned([yaw, 0., 0.]);
    } else {
        for (i, paint) in [Paint::Teal, OCHRE, Paint::Teal, OCHRE, Paint::Teal]
            .into_iter()
            .enumerate()
        {
            pieces.push(band(
                -d / 2. + 1.2 + i as f64 * 1.15,
                paint,
                if i % 2 == 0 { 0.4 } else { 0.25 },
            ));
        }
        let mut fray = vec![];
        for i in 0..14 {
            let [x, z] = yawed([-w / 2. + 0.2 + i as f64 * (w - 0.4) / 13., d / 2.], yaw);
            fray.push(lying_reed(
                [x, 0.06, z],
                90. - yaw + s.next(-25., 25.),
                s.next(0.3, 0.8),
                0.12,
                s,
            ));
        }
        pieces.push(leafset(&fray, DRY_REED));
    }
    pieces
}

/// A woven basket `d` across and `h` tall at `at`: a body widening up to a bound rim, a weave
/// band round it.
fn basket(d: f64, h: f64, [x, y, z]: [f64; 3]) -> Vec<Piece> {
    vec![
        post(d, h, [x, y + h / 2., z], WICKER).tapered(1.18),
        post(d * 1.08, 0.1, [x, y + h, z], Paint::OldStraw),
        tubes(
            &[ring([x, y + h, z], d * 0.59, 0.07, false)],
            Paint::OldStraw,
            Section::POLE,
        ),
        post(d * 1.05, 0.14, [x, y + h * 0.45, z], Paint::OldStraw).tapered(1.05),
    ]
}

/// Woven reed baskets. The first is one, full of fish; the second a tall lidded creel beside a
/// shallow tray of cut reed; the third three, one stacked on another and one tipped over
/// spilling shells.
fn baskets(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    match k {
        1 => {
            pieces.extend(basket(1.4, 1.0, [0., 0., 0.]));
            for i in 0..3 {
                let [x, z] = round(0.3, i as f64 * 120.);
                pieces.push(sphere([0.8, 0.22, 0.3], [x, 1.1, z], Paint::Fish).turned([
                    s.next(0., 180.),
                    0.,
                    s.next(-15., 15.),
                ]));
            }
        }
        2 => {
            pieces.extend(basket(1.2, 2.0, [-0.6, 0., 0.]));
            pieces.push(dome([1.5, 0.35, 1.5], [-0.6, 2.0, 0.], Paint::OldStraw));
            pieces.push(tubes(
                &[tube(vec![
                    [-1.25, 1.6, -0.3, 0.05],
                    [-1.45, 1.0, 0., 0.05],
                    [-1.25, 0.4, 0.3, 0.05],
                ])],
                Paint::Leather,
                Section::POLE,
            ));
            pieces.push(post(2.0, 0.35, [1.1, 0.17, 0.3], WICKER).tapered(1.1));
            pieces.push(tubes(
                &[ring([1.1, 0.35, 0.3], 1.05, 0.07, false)],
                Paint::OldStraw,
                Section::POLE,
            ));
            let cut: Vec<Tube> = (0..10)
                .map(|i| {
                    let z = 0.3 + (i as f64 - 4.5) * 0.12;
                    let y = 0.42 + (i % 3) as f64 * 0.05;
                    tube(vec![
                        [0.5, y, z, 0.05],
                        [1.1, y + 0.02, z + 0.02, 0.05],
                        [1.7, y, z, 0.04],
                    ])
                })
                .collect();
            pieces.push(tubes(&cut, DRY_REED, Section::POLE));
        }
        _ => {
            pieces.extend(basket(1.3, 0.9, [-0.8, 0., -0.3]));
            pieces.extend(basket(1.1, 0.8, [-0.8, 0.9, -0.3]));
            // Tipped on its side, its mouth toward the shells it spilled.
            for p in basket(1.0, 0.9, [0., 0., 0.]) {
                let mut q = p.tipped(-85., [0., 0.]);
                q.at[0] += 0.45;
                q.at[1] += 0.6;
                q.at[2] += 0.5;
                pieces.push(q);
            }
            for _ in 0..6 {
                let [x, z] = spot(s, [1.4, 1.0], false);
                pieces.push(
                    dome(
                        [0.3, 0.12, 0.2],
                        [2.0 + x, 0., 0.4 + z],
                        if s.next(0., 1.) > 0.5 {
                            MUSSEL
                        } else {
                            Paint::Shell
                        },
                    )
                    .turned([s.next(0., 360.), 0., 0.]),
                );
            }
        }
    }
    pieces
}

/// A clay pot `d` across at `at`: a round belly, a neck, a lighter rim and a dyed band.
fn pot(d: f64, [x, y, z]: [f64; 3], band: Paint) -> Vec<Piece> {
    vec![
        sphere([d, d * 0.9, d], [x, y + d * 0.45, z], Paint::Clay),
        post(d * 0.5, d * 0.25, [x, y + d * 0.92, z], Paint::Clay),
        post(d * 0.62, 0.12, [x, y + d * 1.05, z], Paint::Fixed("#c87a50")),
        post(d * 0.98, 0.14, [x, y + d * 0.55, z], band),
    ]
}

/// A gourd `d` across at `at`: a round body, a narrow neck and a stalk.
fn gourd(d: f64, [x, y, z]: [f64; 3], tip: f64) -> Vec<Piece> {
    let t = [0., 0., tip];
    let neck = [x - tip.to_radians().sin() * d * 0.6, y + d * 0.85, z];
    vec![
        sphere([d, d * 0.9, d], [x, y + d * 0.45, z], Paint::Gourd).turned(t),
        sphere([d * 0.5, d * 0.55, d * 0.5], neck, Paint::Gourd).turned(t),
        post(0.1, 0.25, [neck[0], neck[1] + d * 0.3, neck[2]], Paint::Bark).turned(t),
    ]
}

/// Clay pots and dried gourds. The first is two pots and a gourd; the second a pot among gourds
/// used as water bottles, one lying down; the third a pot tipped over and broken, its shards by
/// it, two gourds and a half-gourd bowl of ochre paste.
fn pots_and_gourds(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    match k {
        1 => {
            pieces.extend(pot(1.3, [-0.5, 0., 0.], OCHRE));
            pieces.extend(pot(0.9, [0.6, 0., 0.4], Paint::Teal));
            pieces.extend(gourd(0.8, [0.5, 0., -0.7], 8.));
        }
        2 => {
            pieces.extend(pot(1.4, [0., 0., 0.], Paint::Teal));
            pieces.extend(gourd(0.9, [1.1, 0., 0.3], -10.));
            pieces.extend(gourd(0.7, [-1.0, 0., 0.5], 12.));
            pieces.extend(gourd(0.8, [0.3, 0.4, -1.1], 85.));
            pieces.push(tubes(
                &[
                    ring([1.1, 0.4, 0.3], 0.47, 0.04, false),
                    ring([-1.0, 0.32, 0.5], 0.37, 0.04, false),
                ],
                Paint::Rope,
                Section::POLE,
            ));
        }
        _ => {
            for p in pot(1.2, [0.6, 0., 0.], OCHRE) {
                pieces.push(p.tipped(-80., [0., 0.]));
            }
            for _ in 0..4 {
                let [x, z] = spot(s, [1.2, 1.0], false);
                pieces.push(
                    wedge([0.4, 0.1, 0.3], [-0.9 + x, 0.06, 0.6 + z], Paint::Clay).turned([
                        s.next(0., 360.),
                        0.,
                        s.next(-15., 15.),
                    ]),
                );
            }
            pieces.extend(gourd(0.8, [1.0, 0., -1.0], 6.));
            pieces.extend(gourd(0.7, [1.7, 0., -0.5], -12.));
            pieces.push(bowl([0.9, 0.35, 0.9], [-0.6, 0.35, -0.9], Paint::Gourd));
            pieces.push(post(0.72, 0.1, [-0.6, 0.3, -0.9], OCHRE));
        }
    }
    pieces
}

/// A pile of mussel shells the lizardfolk ate from: a low heap of broken shell fading into the
/// ground, whole shells and halves lying on it and spilled round it, blue-black outside and
/// pearly inside. The second is bigger.
fn shell_pile(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [2., 3.][k - 1];
    let n = [16, 26][k - 1];
    let mut pieces = vec![
        patch(s, w * 1.5, w * 1.2, [0., 0.02, 0.], Paint::Fixed("#8a8478")).mark(),
        dome(
            [w, 0.35 + k as f64 * 0.05, w * 0.8],
            [0., -0.12, 0.],
            Paint::Fixed("#8a8478"),
        )
        .blend(0.2),
    ];
    for i in 0..n {
        let [x, z] = spot(s, [w * 1.2, w], false);
        let r = (x / w).hypot(z / w);
        let y = (0.25 - r * 0.35).max(0.03);
        let size = s.next(0.22, 0.34);
        let paint = match i % 4 {
            0 => NACRE,
            1 => Paint::Shell,
            _ => MUSSEL,
        };
        pieces.push(dome([size, 0.1, size * 0.55], [x, y, z], paint).turned([
            s.next(0., 360.),
            s.next(-20., 20.),
            s.next(-20., 20.),
        ]));
    }
    pieces
}

/// Scum lying on still water or wet ground as stains. The first is green scum drifted in
/// patches with duckweed dotted over it; the second is frog spawn, clumps of jelly flecked with
/// dark eggs, in a skin of scum.
fn scum(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![
        patch(s, 3.4, 2.6, [0., 0.02, 0.], SCUM).mark(),
        patch(s, 2.0, 1.6, [0.6, 0.03, -0.3], OLD_SCUM).mark(),
        patch(s, 1.4, 1.0, [-1.0, 0.025, 0.6], SCUM).mark(),
    ];
    if k == 1 {
        for _ in 0..12 {
            let [x, z] = spot(s, [3., 2.2], false);
            pieces.push(sphere([0.18, 0.1, 0.16], [x, 0.04, z], Paint::PaleLeaves).mark());
        }
    } else {
        for (cx, cz) in [(-0.4, 0.2), (0.7, -0.4), (0.3, 0.7)] {
            pieces.push(dome([0.9, 0.14, 0.7], [cx, 0., cz], SPAWN).turned([s.next(0., 360.), 0., 0.]));
            for _ in 0..4 {
                let [x, z] = round(s.next(0., 0.3), s.next(0., 360.));
                pieces.push(sphere([0.1, 0.1, 0.1], [cx + x, 0.12, cz + z], Paint::Stitching));
            }
        }
    }
    pieces
}

/// Reed wrack washed against a bank: broken reeds and stalks lying tangled along its foot, the
/// bank at x = 0 and the wrack reaching out along +x, running along z, soaked ground under it and
/// a line of scum at its outer edge. The second is longer, with a stick of bog oak in it.
fn reed_wrack(s: &mut Steady, k: usize) -> Vec<Piece> {
    let long = [5., 9.][k - 1];
    let mut pieces = vec![
        cuboid([2.0, 0.1, long + 0.6], [1.0, 0., 0.], WET).mark(),
        cuboid([0.5, 0.1, long], [2.1, 0.01, 0.], SCUM).mark(),
    ];
    let mut dry = vec![];
    let mut old = vec![];
    for i in 0..(long * 9.) as usize {
        let z = s.next(-long / 2. + 0.3, long / 2. - 0.3);
        let x = s.next(0.15, 1.6).powf(1.3).min(1.6);
        let a = 90. + s.next(-40., 40.) + if i % 2 == 0 { 0. } else { 180. };
        let mut strip = lying_reed(
            [x, 0.05 + s.next(0., 0.12), z],
            a,
            s.next(0.8, 2.),
            s.next(0.14, 0.22),
            s,
        );
        for p in &mut strip {
            p[0] = p[0].clamp(0.1, 2.0);
        }
        if i % 3 == 0 {
            old.push(strip)
        } else {
            dry.push(strip)
        }
    }
    pieces.extend(leafsets(&dry, Paint::Straw));
    pieces.extend(leafsets(&old, Paint::OldStraw));
    let mut stalks = vec![];
    for _ in 0..(3 + k * 2) {
        let z = s.next(-long / 2. + 0.5, long / 2. - 0.5);
        let x = s.next(0.3, 1.2);
        stalks.push(tube(vec![
            [x, 0.1, z, 0.05],
            [x + s.next(-0.2, 0.3), 0.12, z + s.next(0.8, 1.4), 0.05],
        ]));
    }
    pieces.push(tubes(&stalks, Paint::OldStraw, Section::POLE));
    if k == 2 {
        pieces.push(tubes(
            &[tube(vec![
                [0.4, 0.15, -2.5, 0.15],
                [1.2, 0.18, -0.6, 0.13],
                [1.0, 0.15, 0.4, 0.1],
            ])],
            BOG_OAK,
            Section::POLE,
        ));
    }
    pieces
}

/// Broken giant eggshell: the bottom of a hatched egg left standing as a cup with a jagged rim,
/// its inner skin showing, curved shards of it lying round, mottled outside, and the dried
/// slick of what came out.
fn eggshell() -> Made {
    let mut s = Steady::named("fen/eggshell");
    let mut pieces = vec![
        patch(&mut s, 2.8, 2.2, [0.4, 0.02, 0.2], Paint::Sac).mark(),
        bowl([1.7, 1.0, 1.5], [0., 1.0, 0.], Paint::Shell),
        bowl([1.4, 0.85, 1.2], [0., 1.05, 0.], MEMBRANE).hole(),
    ];
    for i in 0..6 {
        let a = i as f64 * 60. + s.next(-10., 10.);
        let [x, z] = round(0.72, a);
        pieces.push(
            pyramid([0.3, s.next(0.2, 0.35), 0.1], [x, 1.05, z * 0.88], Paint::Shell).turned([
                -a + 90.,
                0.,
                0.,
            ]),
        );
    }
    for i in 0..5 {
        let [x, z] = round(s.next(1.2, 1.9), i as f64 * 72. + s.next(-20., 20.));
        let w = s.next(0.6, 0.95);
        let up = i % 2 == 0;
        pieces.push(
            dome(
                [w, 0.25, w * 0.75],
                [x, 0., z],
                if up { Paint::Shell } else { MEMBRANE },
            )
            .turned([s.next(0., 360.), 0., if up { s.next(-10., 10.) } else { 170. }]),
        );
        if up {
            pieces.push(sphere([w * 0.3, 0.1, w * 0.25], [x, 0.24, z], EGG_SPOT));
        }
    }
    pieces.push(sphere([0.4, 0.3, 0.4], [0.3, 0.55, 0.62], EGG_SPOT));
    made("eggshell", pieces)
}

/// Gnawed antlers: a shed antler with its tines chewed short and tooth-scored, a broken one by
/// it, a gnawed long bone with its end split, chips of bone round them.
fn gnawed_antlers() -> Made {
    let mut s = Steady::named("fen/gnawed antlers");
    let beam = vec![
        [-1.2, 0.15, 0., 0.12],
        [-0.4, 0.2, 0.3, 0.11],
        [0.4, 0.25, 0.4, 0.1],
        [1.1, 0.3, 0.2, 0.08],
    ];
    let tines = vec![
        tube(beam.clone()),
        tube(vec![
            [-0.6, 0.2, 0.25, 0.08],
            [-0.6, 0.45, 0.6, 0.06],
            [-0.5, 0.55, 0.8, 0.05],
        ]),
        tube(vec![[0.1, 0.23, 0.38, 0.08], [0.2, 0.5, 0.7, 0.06]]),
        tube(vec![[0.7, 0.27, 0.35, 0.07], [0.9, 0.5, 0.6, 0.05]]),
        tube(vec![
            [-0.3, 0.12, -1.2, 0.1],
            [0.3, 0.14, -1.0, 0.09],
            [0.6, 0.25, -0.8, 0.07],
        ]),
        tube(vec![[0.1, 0.14, -1.05, 0.06], [0.2, 0.35, -1.4, 0.05]]),
    ];
    let mut pieces = vec![
        tubes(&tines, Paint::Antler, Section::POLE),
        sphere([0.32, 0.3, 0.32], [-1.25, 0.15, 0.], Paint::Antler),
    ];
    for (x, y, z) in [
        (-0.5, 0.55, 0.8),
        (0.2, 0.5, 0.7),
        (0.9, 0.5, 0.6),
        (1.1, 0.3, 0.2),
        (0.6, 0.25, -0.8),
    ] {
        pieces.push(sphere([0.12, 0.1, 0.12], [x, y, z], Paint::Bone));
    }
    pieces.extend(bone(1.3, 0.13, [0.4, 0.1, 1.4], 15.));
    pieces.push(pyramid([0.2, 0.3, 0.12], [1.05, 0.14, 1.25], Paint::Bone).turned([15., 0., -80.]));
    for _ in 0..6 {
        let [x, z] = spot(&mut s, [2.6, 2.4], false);
        pieces.push(cuboid([0.14, 0.1, 0.1], [x, 0.05, z], Paint::Bone).turned([s.next(0., 360.), 0., 0.]));
    }
    for (x, z) in [(-0.2, 0.33), (0.5, 0.42), (0.0, -1.05)] {
        pieces.push(cuboid([0.12, 0.1, 0.1], [x, 0.3, z], Paint::Stitching));
    }
    made("gnawed antlers", pieces)
}

/// A little lizardfolk figure of mud at (x, z), `h` tall: a lumpy body, a snouted head, stick
/// arms, shell eyes, an ochre daub down its front and a bone pinned through it.
fn mud_figure(s: &mut Steady, h: f64, [x, z]: [f64; 2]) -> Vec<Piece> {
    let yaw = s.next(-20., 20.);
    let at = |lx: f64, ly: f64, lz: f64| {
        let [dx, dz] = yawed([lx, lz], yaw);
        [x + dx, ly, z + dz]
    };
    let t = [yaw, 0., 0.];
    let mut p = vec![
        dodecahedron([h * 0.5, h * 0.62, h * 0.42], at(0., h * 0.3, 0.), MUD)
            .turned(t)
            .blend(0.1),
        sphere([h * 0.32, h * 0.3, h * 0.3], at(0.02, h * 0.74, 0.), MUD).turned(t),
        cuboid([h * 0.22, h * 0.14, h * 0.18], at(h * 0.2, h * 0.72, 0.), MUD).turned(t),
        cuboid([h * 0.08, h * 0.4, h * 0.2], at(h * 0.24, h * 0.36, 0.), OCHRE).turned(t),
        tubes(
            &[tube({
                let a = at(0., h * 0.5, -h * 0.4);
                let b = at(0., h * 0.48, h * 0.4);
                vec![[a[0], a[1], a[2], 0.05], [b[0], b[1], b[2], 0.05]]
            })],
            Paint::Bark,
            Section::POLE,
        ),
        cuboid(
            [h * 0.06, h * 0.5, h * 0.06],
            at(-0.02, h * 0.55, 0.05),
            Paint::Bone,
        )
        .turned([yaw, 0., 30.]),
    ];
    for side in [-1., 1.] {
        p.push(sphere(
            [0.1, 0.1, 0.1],
            at(h * 0.15, h * 0.8, side * h * 0.1),
            Paint::Shell,
        ));
    }
    p
}

/// Small mud fetishes. The first is one figure on a cake of mud with a feather stuck in it; the
/// second three smaller ones in a row with a mussel shell set before them.
fn mud_totems(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![post(2.4, 0.1, [0., 0., 0.], WET).mark()];
    if k == 1 {
        pieces.push(dome([1.4, 0.3, 1.2], [0., -0.08, 0.], MUD).blend(0.15));
        pieces.extend(mud_figure(s, 1.6, [0., 0.]));
        for p in pieces.iter_mut().skip(2) {
            p.at[1] += 0.15;
        }
        pieces.push(leafset(
            &[vec![
                [-0.2, 1.6, -0.1, 0.12, 0.],
                [-0.35, 2.1, -0.15, 0.2, 0.],
                [-0.4, 2.5, -0.2, 0.06, 0.],
            ]],
            DARK_FEATHER,
        ));
    } else {
        for (i, x) in [-0.7, 0., 0.7].into_iter().enumerate() {
            pieces.extend(mud_figure(s, [1.0, 1.4, 1.1][i], [x, 0.]));
        }
        pieces.push(dome([0.4, 0.12, 0.28], [0.2, 0., 0.6], MUSSEL));
        pieces.push(dome([0.34, 0.1, 0.24], [0.2, 0.08, 0.6], NACRE));
    }
    pieces
}

/// A fetish stick: a crooked stick pushed into the ground, forked at its top, bound with ochre
/// and teal thread, heron feathers tied on, small bones dangling from cords. The second is taller
/// with a small skull set in its fork.
fn fetish_stick(s: &mut Steady, k: usize) -> Vec<Piece> {
    let h = [3.8, 4.8][k - 1];
    let stick = wavering([0., -0.2, 0.], [0.2, h, 0.1], 4, 0.08, 0.08, h);
    let top = stick[stick.len() - 1];
    let mut pieces = vec![
        post(1.4, 0.1, [0., 0., 0.], WET).mark(),
        tubes(
            &[
                tube(stick.clone()),
                tube(vec![
                    [top[0], top[1] - 0.2, top[2], 0.06],
                    [top[0] - 0.3, top[1] + 0.4, top[2], 0.05],
                ]),
                tube(vec![
                    [top[0], top[1] - 0.2, top[2], 0.06],
                    [top[0] + 0.3, top[1] + 0.45, top[2], 0.05],
                ]),
            ],
            Paint::Bark,
            Section::POLE,
        ),
        tubes(
            &[tube(lashing([0.15, 0.08], 0.08, [h * 0.7, h * 0.8], 2.5, 0.04))],
            OCHRE,
            Section::POLE,
        ),
        tubes(
            &[tube(lashing([0.12, 0.06], 0.08, [h * 0.55, h * 0.62], 2., 0.04))],
            Paint::Teal,
            Section::POLE,
        ),
    ];
    let mut light = vec![];
    let mut dark = vec![];
    for i in 0..5 {
        let a = i as f64 * 72. + s.next(-15., 15.);
        let [c, sn] = round(1., a);
        let y = h * 0.75;
        let f = vec![
            [0.15 + c * 0.05, y, 0.08 + sn * 0.05, 0.1, 0.],
            [0.15 + c * 0.3, y - 0.3, 0.08 + sn * 0.3, 0.2, 0.],
            [0.15 + c * 0.4, y - 0.8, 0.08 + sn * 0.4, 0.06, 0.],
        ];
        if i % 2 == 0 { light.push(f) } else { dark.push(f) }
    }
    pieces.push(leafset(&light, FEATHER));
    pieces.push(leafset(&dark, DARK_FEATHER));
    let mut cords = vec![];
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        let x = 0.15 + side * 0.2;
        let y = h * 0.6 - i as f64 * 0.2;
        cords.push(tube(vec![
            [0.15, h * 0.6 + 0.1, 0.08, 0.03],
            [x, y - 0.4, 0.08, 0.03],
        ]));
        pieces.push(cuboid([0.1, 0.35, 0.1], [x, y - 0.55, 0.08], Paint::Bone));
    }
    pieces.push(tubes(&cords, Paint::Rope, Section::POLE));
    if k == 2 {
        pieces.extend(skull(0.4, [top[0], top[1] + 0.25, top[2]], s.next(60., 120.)));
    }
    pieces
}

/// A heap of rotting net and rope: a slumped heap of net gone grey-brown fading into the ground,
/// loose meshes and a rope trailing from it, gourd floats and sinker stones caught in it, weed
/// tangled through it.
fn rotten_net() -> Made {
    let mut s = Steady::named("fen/rotten net");
    let mut pieces = vec![
        patch(&mut s, 3.6, 3., [0., 0.02, 0.], WET).mark(),
        dome([2.8, 0.6, 2.2], [0., -0.15, 0.], ROT_NET).blend(0.2),
    ];
    let mut mesh = vec![];
    for i in 0..5 {
        let z = -1.0 + i as f64 * 0.5;
        mesh.push(tube(wavering(
            [-1.6, 0.08, z],
            [1.7, 0.1, z + 0.3],
            5,
            0.12,
            0.04,
            i as f64,
        )));
    }
    for i in 0..5 {
        let x = -1.0 + i as f64 * 0.5;
        mesh.push(tube(wavering(
            [x, 0.08, -1.3],
            [x + 0.2, 0.1, 1.2],
            5,
            0.12,
            0.04,
            i as f64 + 20.,
        )));
    }
    pieces.push(tubes(&mesh, ROT_NET, Section::POLE));
    pieces.push(tubes(
        &[tube(vec![
            [0.5, 0.35, 0.2, 0.07],
            [1.4, 0.1, 0.9, 0.07],
            [2.4, 0.06, 1.2, 0.07],
            [3.0, 0.06, 0.6, 0.07],
        ])],
        Paint::Rope,
        Section::POLE,
    ));
    for (x, z) in [(-0.6, 0.6), (0.8, -0.5)] {
        pieces.push(sphere([0.4, 0.32, 0.32], [x, 0.4, z], Paint::Gourd));
    }
    for _ in 0..3 {
        let at = spot(&mut s, [2.4, 2.], false);
        pieces.push(lump(0.3, 0.22, at, Paint::Rock, &mut s));
    }
    let mut weed = vec![];
    for _ in 0..12 {
        let [x, z] = spot(&mut s, [2.6, 2.], false);
        weed.push(lying_reed(
            [x, 0.3, z],
            s.next(0., 360.),
            s.next(0.6, 1.2),
            0.14,
            &mut s,
        ));
    }
    pieces.push(leafset(&weed, Paint::Moss));
    made("rotten net", pieces)
}

/// The outline of a scale: rounded at its root, pointed at its tip.
const SCALE_OUTLINE: [[f64; 2]; 7] = [
    [-0.5, 0.],
    [-0.4, -0.35],
    [0., -0.5],
    [0.5, 0.],
    [0., 0.5],
    [-0.4, 0.35],
    [-0.5, 0.],
];

/// Loose scales shed by the hydra: flat scales lying scattered, bunched to one side, green with
/// lighter edges and a few pale belly plates, one propped on edge.
fn shed_scales() -> Made {
    let mut s = Steady::named("fen/shed scales");
    let mut pieces = vec![];
    for i in 0..18 {
        let [x, z] = spot(&mut s, [3., 2.2], true);
        let size = s.next(0.35, 0.6) * if i % 6 == 0 { 1.4 } else { 1. };
        let paint = match i % 5 {
            0 => BELLY,
            1 | 3 => SCALE_LIGHT,
            _ => SCALE,
        };
        let outline: Vec<[f64; 2]> = SCALE_OUTLINE[..6].to_vec();
        pieces.push(
            Piece::new(
                "polygon",
                [size, 0.1, size * 0.8],
                [x, 0.04 + (i % 3) as f64 * 0.02, z],
                paint,
            )
            .with("outline", json!(outline))
            .turned([s.next(0., 360.), 0., s.next(-6., 6.)]),
        );
    }
    pieces.push(cuboid([0.6, 0.45, 0.1], [0.6, 0.2, 0.3], SCALE).turned([30., 0., 15.]));
    made("shed scales", pieces)
}

/// Bog gas bubbling up through mud: a dark wet patch with a pool of bog water in it, bubbles
/// rising and a faint haze of gas, ripples ringing where they break. The second has two vents.
fn bog_bubbles(s: &mut Steady, k: usize) -> Vec<Piece> {
    let r = [0.9, 1.4][k - 1];
    let mut pieces = vec![
        bog_water(BOG, r, [0., 0.04, 0.]),
        patch(s, r * 3.6, r * 3., [0., 0.02, 0.], WET).mark(),
    ];
    let vents: &[[f64; 2]] = if k == 1 {
        &[[0.1, 0.]]
    } else {
        &[[-0.4, 0.2], [0.5, -0.3]]
    };
    let mut ripples = vec![];
    for &[x, z] in vents {
        pieces.push(bubbles([0.8, 1.6, 0.8], [x, 0.8, z], 6));
        ripples.push(ring([x, 0.08, z], 0.3, 0.04, false));
        ripples.push(ring([x, 0.08, z], 0.55, 0.04, false));
    }
    pieces.push(tubes(&ripples, SCUM, Section::POLE));
    pieces.push(
        Piece::new("cloud", [r * 2., 3., r * 2.], [0., 1.6, 0.], GAS)
            .with("puff", json!("soft"))
            .with("count", json!(6))
            .with("cycle", json!(6.))
            .with("motion", json!("rise"))
            .with("sizes", json!([0.6, 2.]))
            .with("opacity", json!(0.15)),
    );
    pieces
}

/// The hydra's teeth: great curved teeth shed or knocked out, lying scattered, a few broken
/// tips among them, bunched where they fell.
fn hydra_teeth() -> Made {
    let mut s = Steady::named("fen/hydra teeth");
    let mut teeth = vec![];
    let mut roots = vec![];
    for i in 0..8 {
        let [x, z] = spot(&mut s, [3., 2.4], true);
        let a = s.next(0., 360.);
        let long = s.next(0.6, 1.1) * if i < 2 { 1.3 } else { 1. };
        let [c, sn] = round(1., a);
        let [pc, ps] = round(1., a + 90.);
        let curl = long * 0.25;
        let r = long * 0.14;
        if i % 4 == 3 {
            teeth.push(tube(vec![
                [x, r, z, r * 0.8],
                [x + c * long * 0.35, r * 0.6, z + sn * long * 0.35, 0.04],
            ]));
        } else {
            teeth.push(tube(vec![
                [x, r, z, r],
                [
                    x + c * long * 0.5 + pc * curl * 0.4,
                    r * 0.8,
                    z + sn * long * 0.5 + ps * curl * 0.4,
                    r * 0.6,
                ],
                [x + c * long + pc * curl, r * 0.5, z + sn * long + ps * curl, 0.03],
            ]));
            roots.push(sphere([r * 2.2, r * 1.8, r * 2.2], [x, r, z], Paint::Bone));
        }
    }
    let mut pieces = vec![
        patch(&mut s, 3.4, 2.6, [0., 0.02, 0.], WET).mark(),
        tubes(&teeth, Paint::Antler, Section::POLE),
    ];
    pieces.extend(roots);
    made("hydra teeth", pieces)
}

/// A clutch of lizardfolk eggs: a ring of reed laid flat in a scrape, leathery eggs lying in it
/// on their sides, one split and empty.
fn lizard_eggs() -> Made {
    let mut s = Steady::named("fen/lizard eggs");
    let mut lining = vec![];
    for i in 0..30 {
        let a = i as f64 * 12. + s.next(-5., 5.);
        let [x, z] = round(s.next(0.5, 1.1), a);
        lining.push(lying_reed(
            [x, 0.04, z],
            a + 90. + s.next(-20., 20.),
            s.next(0.6, 1.0),
            0.16,
            &mut s,
        ));
    }
    let mut pieces = vec![
        patch(&mut s, 2.8, 2.4, [0., 0.02, 0.], WET).mark(),
        leafset(&lining, DRY_REED),
    ];
    for i in 0..7 {
        let [x, z] = round(if i == 0 { 0. } else { 0.5 }, i as f64 * 60.);
        pieces.push(sphere([0.42, 0.36, 0.62], [x, 0.2, z], Paint::Shell).turned([
            s.next(0., 180.),
            0.,
            s.next(-10., 10.),
        ]));
    }
    pieces.push(bowl([0.42, 0.18, 0.5], [1.2, 0.2, 0.5], Paint::Shell));
    pieces.push(dome([0.3, 0.12, 0.36], [1.5, 0., 0.85], Paint::Shell).turned([40., 0., 150.]));
    made("lizard eggs", pieces)
}

/// A string of fish hanging from its origin: a cord from a peg with fish strung on it by their
/// gills, at different heights.
fn fish_string() -> Made {
    let mut s = Steady::named("fen/fish string");
    let mut pieces = vec![
        cuboid([0.3, 0.2, 0.3], [0., -0.12, 0.], Paint::Bark),
        tubes(
            &[tube(vec![
                [0., -0.2, 0., 0.04],
                [0.05, -1.5, 0.02, 0.04],
                [0., -3.2, 0., 0.04],
            ])],
            Paint::Rope,
            Section::POLE,
        ),
    ];
    for i in 0..5 {
        let y = -0.7 - i as f64 * 0.55;
        let a = s.next(0., 360.);
        let [x, z] = round(0.18, a);
        let long = s.next(0.8, 1.1);
        pieces.push(
            sphere([0.3, long, 0.4], [x, y - long / 2., z], Paint::Fish).turned([-a, 0., s.next(-8., 8.)]),
        );
        pieces
            .push(wedge([0.35, 0.28, 0.12], [x, y - long - 0.08, z], Paint::Fish).turned([-a + 90., 0., 0.]));
    }
    made("fish string", pieces)
}

/// Gourds hanging from their origin in rope slings, on cords of different lengths.
fn hanging_gourds() -> Made {
    let mut cords = vec![];
    let mut pieces = vec![];
    for (i, (x, drop, d)) in [(-0.4, 1.2, 0.8), (0.3, 1.8, 0.95), (0.0, 2.6, 0.7)]
        .into_iter()
        .enumerate()
    {
        let z = (i as f64 - 1.) * 0.3;
        cords.push(tube(vec![[0., -0.06, 0., 0.04], [x, -drop, z, 0.04]]));
        let y = -drop - d * 0.95;
        pieces.push(sphere([d, d * 0.9, d], [x, y, z], Paint::Gourd));
        pieces.push(sphere(
            [d * 0.5, d * 0.5, d * 0.5],
            [x, y + d * 0.55, z],
            Paint::Gourd,
        ));
        cords.push(ring([x, y, z], d * 0.5, 0.035, false));
        cords.push(tube(vec![
            [x - d * 0.5, y, z, 0.035],
            [x, -drop, z, 0.035],
            [x + d * 0.5, y, z, 0.035],
        ]));
    }
    pieces.insert(0, tubes(&cords, Paint::Rope, Section::POLE));
    made("hanging gourds", pieces)
}

/// A turtle's shell at `at`: a domed shell with paler plates on it and a rim, right way up or
/// turned over as a bowl.
fn turtle(w: f64, [x, z]: [f64; 2], yaw: f64, over: bool) -> Vec<Piece> {
    if over {
        vec![
            bowl([w, w * 0.35, w * 0.8], [x, w * 0.35, z], TURTLE).turned([yaw, 0., 180.]),
            post(w * 0.7, 0.1, [x, w * 0.28, z], OCHRE),
            tubes(
                &[ring([x, w * 0.36, z], w * 0.46, 0.05, false)],
                SCUTE,
                Section::POLE,
            ),
        ]
    } else {
        let mut p = vec![dome([w, w * 0.35, w * 0.8], [x, 0., z], TURTLE).turned([yaw, 0., 0.])];
        for (dx, dz) in [(0., 0.), (w * 0.22, 0.), (-w * 0.22, 0.)] {
            let [ox, oz] = yawed([dx, dz], yaw);
            p.push(
                dome([w * 0.22, w * 0.08, w * 0.2], [x + ox, w * 0.29, z + oz], SCUTE).turned([yaw, 0., 0.]),
            );
        }
        p
    }
}

/// Turtle shells. The first is one turned over as a bowl of ochre paste beside one right way
/// up; the second three lying about with a bone scraper.
fn turtle_shells(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(turtle(1.5, [-0.6, 0.], s.next(0., 90.), true));
        pieces.extend(turtle(1.3, [0.9, 0.3], s.next(0., 90.), false));
    } else {
        pieces.extend(turtle(1.4, [-0.9, 0.], s.next(0., 90.), false));
        pieces.extend(turtle(1.1, [0.7, 0.6], s.next(0., 90.), false));
        pieces.extend(turtle(1.2, [0.6, -0.8], s.next(0., 90.), true));
        pieces.extend(bone(0.7, 0.1, [-0.2, 0.06, 1.0], 25.));
    }
    pieces
}

/// Paddles. The first is one lying on the ground, its blade's tip painted teal; the second a long
/// punt pole with a paddle across it and the broken blade of another.
fn paddles(s: &mut Steady, k: usize) -> Vec<Piece> {
    let paddle = |x: f64, z: f64, yaw: f64| -> Vec<Piece> {
        let at = |lx: f64| {
            let [dx, dz] = yawed([lx, 0.], yaw);
            [x + dx, z + dz]
        };
        let [a0, a1] = at(-2.6);
        let [b0, b1] = at(0.);
        let [c0, c1] = at(0.85);
        let [d0, d1] = at(1.45);
        vec![
            tubes(
                &[tube(vec![[a0, 0.07, a1, 0.07], [b0, 0.1, b1, 0.07]])],
                Paint::Wood,
                Section::POLE,
            ),
            cuboid([1.6, 0.12, 0.6], [c0, 0.1, c1], Paint::Wood).turned([yaw, 0., 0.]),
            cuboid([0.3, 0.12, 0.62], [d0, 0.12, d1], Paint::Teal).turned([yaw, 0., 0.]),
        ]
    };
    let mut pieces = paddle(0., 0., s.next(-15., 15.));
    if k == 2 {
        pieces.push(tubes(
            &[tube(vec![
                [-5., 0.08, -0.8, 0.09],
                [0., 0.1, -0.6, 0.09],
                [5., 0.09, -0.3, 0.08],
            ])],
            Paint::Bark,
            Section::POLE,
        ));
        pieces.push(cuboid([1.0, 0.12, 0.6], [1.5, 0.08, 1.2], Paint::Wood).turned([40., 0., 0.]));
        pieces.push(pyramid([0.4, 0.12, 0.6], [2.1, 0.08, 1.7], Paint::Wood).turned([40., 0., 90.]));
    }
    pieces
}

/// A handprint at (y, z) on a wall at x = 0: a palm and four fingers and a thumb, in `paint`.
fn handprint(y: f64, z: f64, s: f64, paint: Paint) -> Vec<Piece> {
    let mut p = vec![cuboid([0.1, 0.38 * s, 0.34 * s], [0.12, y, z], paint)];
    for i in 0..4 {
        let dz = (i as f64 - 1.5) * 0.09 * s;
        p.push(
            cuboid([0.1, 0.3 * s, 0.1], [0.12, y + 0.32 * s, z + dz * 1.1], paint)
                .turned([0., 0., 0.])
                .turned([0., (i as f64 - 1.5) * 6., 0.]),
        );
    }
    p.push(cuboid([0.1, 0.24 * s, 0.1], [0.12, y + 0.02, z - 0.24 * s], paint).turned([0., -40., 0.]));
    p
}

/// Marks daubed on a wall by the lizardfolk: a patch of pale mud plastered on the wall, the wall
/// at x = 0 and the marks reaching out a hand's breadth along +x. The first has handprints in
/// ochre and teal over a zigzag band; the second a stick figure of a lizard among dots.
fn painted_marks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![cuboid([0.1, 3.2, 4.4], [0.05, 2.9, 0.], DRY_MUD)];
    if k == 1 {
        for (i, (y, z)) in [(3.4, -1.2), (3.6, 0.1), (3.3, 1.3)].into_iter().enumerate() {
            let paint = if i % 2 == 0 { OCHRE } else { Paint::Teal };
            pieces.extend(handprint(y, z, 1.6, paint));
        }
        for i in 0..7 {
            let z = -1.8 + i as f64 * 0.6;
            let up = if i % 2 == 0 { 30. } else { -30. };
            pieces.push(cuboid([0.1, 0.12, 0.7], [0.12, 2.1, z], OCHRE).turned([0., up, 0.]));
        }
    } else {
        pieces.push(cuboid([0.1, 0.22, 2.2], [0.12, 3.0, 0.], Paint::Teal));
        pieces.push(sphere([0.1, 0.4, 0.5], [0.12, 3.0, 1.3], Paint::Teal));
        pieces.push(cuboid([0.1, 0.16, 1.0], [0.12, 3.05, -1.5], Paint::Teal).turned([0., -20., 0.]));
        for (z, up) in [(-0.6, 1.), (0.6, 1.), (-0.6, -1.), (0.6, -1.)] {
            pieces.push(
                cuboid([0.1, 0.6, 0.14], [0.12, 3.0 + up * 0.35, z], Paint::Teal).turned([
                    0.,
                    z.signum() * up * 25.,
                    0.,
                ]),
            );
        }
        for _ in 0..9 {
            let y = s.next(1.6, 4.2);
            let z = s.next(-2., 2.);
            if (y - 3.).abs() < 0.8 && z.abs() < 1.6 {
                continue;
            }
            pieces.push(sphere([0.1, 0.2, 0.2], [0.12, y, z], OCHRE));
        }
        pieces.extend(handprint(1.9, 1.5, 1.5, OCHRE));
    }
    pieces
}
