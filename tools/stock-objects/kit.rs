//! The kit stock objects are built with, to the style guide (`.agents/style.md`): its colours by
//! name, pieces in feet that name their colours, shared materials, steady wobbles for hand-made
//! unevenness, tubes for crooked long things, and variant sets seeded by their names.

use serde_json::{Map, Value, json};
use wanderdelve_render::objects::tubes::Tube;

/// The most pieces an object may have.
pub const MOST_PIECES: usize = 32;
/// The thinnest a piece may be, in feet.
pub const THINNEST_FT: f64 = 0.1;

/// The guide's colours, by name, and fixed ones that are never a placement's to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    Wood,
    LightWood,
    PaleWood,
    Weathered,
    RedWood,
    DarkWood,
    Iron,
    Rusty,
    Worn,
    Steel,
    Bronze,
    Stone,
    LightStone,
    Canvas,
    Straw,
    OldStraw,
    Cloth,
    Blue,
    Gold,
    /// Red paint, an accent.
    Red,
    Rope,
    Leather,
    Bark,
    Ore,
    Coals,
    Glow,
    Water,
    Brew,
    Clay,
    RoofRed,
    Gourd,
    Food,
    Patch,
    Stitching,
    Leaves,
    PaleLeaves,
    Soil,
    Limestone,
    WetStone,
    Rock,
    Fabric,
    Fur,
    Glass,
    ClearWater,
    Ash,
    Bone,
    Antler,
    Silk,
    Char,
    Blood,
    Meat,
    Shell,
    Sac,
    Fish,
    Violet,
    Berry,
    Copper,
    Brick,
    Slate,
    Marble,
    Moss,
    Plum,
    Teal,
    Coral,
    /// Molten rock, bright where it flows.
    Lava,
    /// Lava's cooling skin, and rock still dark from the heat.
    Crust,
    /// Dark volcanic rock, lit.
    Basalt,
    /// Volcanic glass.
    Obsidian,
    /// Sulphur's yellow crust round a vent.
    Sulfur,
    /// A giant mushroom's cap, a saturated cave teal.
    CapTeal,
    /// A giant mushroom's cap, a pale cave blue.
    CapBlue,
    /// Molten metal, hotter and yellower than lava.
    Molten,
    /// An insect hive's resin, honey-gold and glossy.
    Resin,
    /// An insect's shell, a dark ochre-brown.
    Chitin,
    /// The lighter rims and ridges of an insect's shell.
    ChitinRim,
    /// Insect ichor, a glowing yellow-green.
    Ichor,
    /// Plague slime, a bright sick green that glows.
    Slime,
    /// Grime: slime's dark scum, and the filth on a plague cellar's things.
    Grime,
    /// Jungle temple stone, weathered a green-grey.
    MossyStone,
    /// A jungle flower's red-orange.
    Bloom,
    /// A dragon's scales and eggs, a deep red.
    Scale,
    /// The lighter edges and keels of a dragon's scales.
    ScaleLight,
    /// A colour of its own, never a parameter: fire's, or one the guide doesn't name.
    Fixed(&'static str),
    /// A colour of its own that shines by itself, by its share in hundredths: ley light, a lit
    /// lantern's glass, a glowing cap's gills.
    Shining(&'static str, u8),
}

impl Paint {
    /// Its colour, and its name as a parameter, or None for a fixed one.
    pub fn swatch(self) -> (&'static str, Option<&'static str>) {
        use Paint::*;
        let (hex, name) = match self {
            Wood => ("#b8742f", "wood"),
            LightWood => ("#d88a36", "light wood"),
            PaleWood => ("#c9ad78", "pale wood"),
            Weathered => ("#b49a68", "weathered wood"),
            RedWood => ("#9a4a1e", "red wood"),
            DarkWood => ("#6b4220", "dark wood"),
            Iron => ("#4a4648", "iron"),
            Rusty => ("#5a4438", "rusty iron"),
            Worn => ("#aaa49c", "worn iron"),
            Steel => ("#b8bcc4", "steel"),
            Bronze => ("#b07a30", "bronze"),
            Stone => ("#7c8794", "stone"),
            LightStone => ("#8e98a2", "light stone"),
            Canvas => ("#dcb474", "canvas"),
            Straw => ("#b8963c", "straw"),
            OldStraw => ("#8c6c24", "old straw"),
            Cloth => ("#ddd6ae", "cloth"),
            Blue => ("#3a5aa8", "blue"),
            Gold => ("#d8a830", "gold"),
            Red => ("#a83228", "red paint"),
            Rope => ("#c8a860", "rope"),
            Leather => ("#8a5530", "leather"),
            Bark => ("#7a5430", "bark"),
            Ore => ("#6e6258", "ore"),
            Coals => ("#d8461a", "coals"),
            Glow => ("#ffe070", "glow"),
            Water => ("#24414f", "water"),
            Brew => ("#5a8a3a", "brew"),
            Clay => ("#b0603a", "clay"),
            RoofRed => ("#9a3e26", "roof red"),
            Gourd => ("#d8862a", "gourd"),
            Food => ("#c88a48", "food"),
            Patch => ("#a07a48", "patch"),
            Stitching => ("#2a2a36", "stitching"),
            Leaves => ("#5f8a3a", "leaves"),
            PaleLeaves => ("#a8c46a", "pale leaves"),
            Soil => ("#7a5a3a", "soil"),
            Limestone => ("#a89c88", "limestone"),
            WetStone => ("#d8ccb0", "wet stone"),
            Rock => ("#7a828c", "rock"),
            Fabric => ("#b04a38", "fabric"),
            Fur => ("#a08060", "fur"),
            Glass => ("#bcd0d8", "glass"),
            ClearWater => ("#7fa8b8", "clear water"),
            Ash => ("#9a948c", "ash"),
            Bone => ("#e0d8c0", "bone"),
            Antler => ("#cdb894", "antler"),
            Silk => ("#dcd8cc", "silk"),
            Char => ("#4a3c32", "char"),
            Blood => ("#7a2222", "blood"),
            Meat => ("#b05a48", "meat"),
            Shell => ("#e2d8b8", "shell"),
            Sac => ("#bcc48e", "sac"),
            Fish => ("#9aa8b0", "fish"),
            Violet => ("#9a5ab8", "violet"),
            Berry => ("#b02448", "berry"),
            Copper => ("#c07a48", "copper"),
            Brick => ("#b0684a", "brick"),
            Slate => ("#4e545c", "slate"),
            Marble => ("#dcd6c8", "marble"),
            Moss => ("#6a7e34", "moss"),
            Plum => ("#7a2e52", "plum"),
            Teal => ("#3e6a5c", "teal"),
            Coral => ("#d4846e", "coral"),
            Lava => ("#ff7a1e", "lava"),
            Crust => ("#4a3430", "crust"),
            Basalt => ("#6a6466", "basalt"),
            Obsidian => ("#463e52", "obsidian"),
            Sulfur => ("#d8c050", "sulfur"),
            CapTeal => ("#3aa39a", "cap teal"),
            CapBlue => ("#6f9fd8", "cap blue"),
            Molten => ("#ffb030", "molten"),
            Resin => ("#e0a030", "resin"),
            Chitin => ("#8a5e2c", "chitin"),
            ChitinRim => ("#c49650", "chitin rim"),
            Ichor => ("#c4e050", "ichor"),
            Slime => ("#8ee03a", "slime"),
            Grime => ("#4c5432", "grime"),
            MossyStone => ("#818c7a", "mossy stone"),
            Bloom => ("#e05a2c", "bloom"),
            Scale => ("#a8402c", "scale"),
            ScaleLight => ("#d88048", "scale light"),
            Fixed(hex) | Shining(hex, _) => return (hex, None),
        };
        (hex, Some(name))
    }

    /// How much a piece of it shines by itself, 0 to 1: what the guide says glows does, hot
    /// coals bright enough to see by day, slime and ichor dimly, and a shining colour by its own
    /// share.
    pub fn glow(self) -> f64 {
        use Paint::*;
        match self {
            Glow | Molten => 0.85,
            Lava => 0.8,
            Coals => 0.95,
            Slime | Ichor => 0.3,
            Shining(_, share) => f64::from(share) / 100.,
            _ => 0.,
        }
    }
}

/// The shared tiling materials, each a tiled image in stock-objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Grain,
    Across,
    Boards,
    Planks,
    Blocks,
    Stone,
    Rock,
    Burlap,
    Thatch,
    Shingles,
    Bricks,
    Cobbles,
}

impl Material {
    pub fn image(self) -> &'static str {
        match self {
            Material::Grain => "bigrain0",
            Material::Across => "biacros0",
            Material::Boards => "biboard0",
            Material::Planks => "biplank0",
            Material::Blocks => "biblock0",
            Material::Stone => "bistone0",
            Material::Rock => "birock00",
            Material::Burlap => "biburlp0",
            Material::Thatch => "bithtch0",
            Material::Shingles => "bishngl0",
            Material::Bricks => "bibrick0",
            Material::Cobbles => "bicobbl0",
        }
    }
}

/// One piece, in the object's own feet: its type, its box's size and middle, its turn in degrees
/// (yaw, pitch, roll), its paint, and the rest of its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub kind: &'static str,
    pub size: [f64; 3],
    pub at: [f64; 3],
    pub turn: [f64; 3],
    pub paint: Paint,
    pub cut: bool,
    pub fields: Map<String, Value>,
}

impl Piece {
    pub fn new(kind: &'static str, size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
        Piece {
            kind,
            size,
            at,
            turn: [0.; 3],
            paint,
            cut: false,
            fields: Map::new(),
        }
    }

    pub fn turned(mut self, turn: [f64; 3]) -> Piece {
        self.turn = turn;
        self
    }

    /// Wearing a shared material, a copy every `every` feet, each a little lighter or darker.
    pub fn wearing(self, material: Material, every: f64) -> Piece {
        self.with(
            "tile",
            json!({"image": material.image(), "every": every, "jitter": 0.12}),
        )
    }

    /// A cylinder's top, as a share of its bottom.
    pub fn tapered(self, taper: f64) -> Piece {
        self.with("taper", json!(taper))
    }

    /// A rounded box, its edges and corners rounded `radius` feet.
    pub fn rounded(mut self, radius: f64) -> Piece {
        self.kind = "roundedBox";
        self.with("radius", json!(radius))
    }

    /// Drawn as the ground or floor beneath wherever it's placed, in place of its paint.
    pub fn ground(self) -> Piece {
        self.with("ground", json!(true))
    }

    /// Lying on the ground or floor beneath as a stain, its paint fading into it toward its
    /// outline.
    pub fn mark(self) -> Piece {
        self.with("mark", json!(true))
    }

    /// Keeping its paint but fading into the ground or floor beneath over `feet` above where it
    /// meets it.
    pub fn blend(self, feet: f64) -> Piece {
        self.with("blend", json!(feet))
    }

    /// A hole carved out of every piece it overlaps, its faces taking the hole's paint.
    pub fn hole(mut self) -> Piece {
        self.cut = true;
        self
    }

    pub fn with(mut self, key: &str, value: Value) -> Piece {
        self.fields.insert(key.into(), value);
        self
    }

    /// In a repeating object, put once a segment, a step further each time.
    pub fn each(self) -> Piece {
        self.with("repeat", json!("each"))
    }

    /// In a repeating object, put once past the last segment: as it is for one segment.
    pub fn at_end(self) -> Piece {
        self.with("repeat", json!("end"))
    }

    /// Swung `deg` degrees about the z axis through (px, py), as a tipped tub's parts are.
    pub fn tipped(mut self, deg: f64, [px, py]: [f64; 2]) -> Piece {
        let (s, c) = deg.to_radians().sin_cos();
        let [x, y] = [self.at[0] - px, self.at[1] - py];
        self.at = [px + x * c - y * s, py + x * s + y * c, self.at[2]];
        self.turn[2] += deg;
        self
    }
}

pub fn cuboid(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("box", size, at, paint)
}

pub fn wedge(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("wedge", size, at, paint)
}

pub fn sphere(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("sphere", size, at, paint)
}

pub fn cone(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("cone", size, at, paint)
}

pub fn dodecahedron(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dodecahedron", size, at, paint)
}

pub fn pyramid(size: [f64; 3], at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("pyramid", size, at, paint)
}

/// An upright cylinder `d` across and `h` tall, its middle at `at`.
pub fn post(d: f64, h: f64, at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("cylinder", [d, h, d], at, paint)
}

/// A cylinder `d` across and `long` long lying along x, turned `yaw` degrees about up and tipped
/// `tip` degrees up at its east end.
pub fn rod(d: f64, long: f64, at: [f64; 3], paint: Paint, yaw: f64, tip: f64) -> Piece {
    Piece::new("cylinder", [d, long, d], at, paint).turned([yaw, 0., 90. + tip])
}

/// A cylinder `d` across and `long` long lying along z.
pub fn zrod(d: f64, long: f64, at: [f64; 3], paint: Paint) -> Piece {
    Piece::new("cylinder", [d, long, d], at, paint).turned([0., 90., 0.])
}

/// A wheel `d` across and `wide` thick, its axle along z.
pub fn wheel(d: f64, wide: f64, at: [f64; 3], paint: Paint) -> Piece {
    zrod(d, wide, at, paint)
}

/// The shape of a tube set's section: round, or flat-sided, and how wide it is for its depth.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Section {
    pub sides: Option<usize>,
    pub aspect: Option<f64>,
}

impl Section {
    /// A round pole, 8-sided as round pieces are.
    pub const POLE: Section = Section {
        sides: Some(8),
        aspect: None,
    };

    /// A plank or a board on edge: 4-sided, `aspect` times as wide as it's deep.
    pub fn plank(aspect: f64) -> Section {
        Section {
            sides: Some(4),
            aspect: Some(aspect),
        }
    }
}

/// A tube set: tubes in the object's own feet, swept through their points, [x, y, z, radius].
pub fn tubes(all: &[Tube], paint: Paint, section: Section) -> Piece {
    let (packed, size, at) = wanderdelve_edit::tube_set(all, section.sides, section.aspect);
    let mut piece = Piece::new("tubes", size, at, paint).with("tubes", json!(packed));
    if let Some(sides) = section.sides {
        piece = piece.with("sides", json!(sides));
    }
    if let Some(aspect) = section.aspect {
        piece = piece.with("aspect", json!(aspect));
    }
    piece
}

/// Stock fire: a flowing `flame` surface of tongues, its tubes packed as the fires collection
/// has them, each tongue flickering on its own.
pub fn flame(
    size: [f64; 3],
    at: [f64; 3],
    hex: &'static str,
    ramp: u32,
    sway: f64,
    speed: f64,
    tongues: &[&str],
) -> Piece {
    Piece::new("flowingSurface", size, at, Paint::Fixed(hex))
        .with("surface", json!("flame"))
        .with("ramp", json!(ramp))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": sway}))
        .with("speed", json!(speed))
        .with("tubes", json!(tongues))
}

/// One tube through `points`, growing from none.
pub fn tube(points: Vec<[f64; 4]>) -> Tube {
    Tube { parent: None, points }
}

/// A steady wobble, -1 to 1, for leans and unevenness that look the same every time.
pub fn wob(n: f64) -> f64 {
    let x = (n * 91.7 + 13.1).sin() * 43758.5453;
    2. * (x - x.floor()) - 1.
}

/// A wavering line from `from` to `to` in `n` steps, each inner point pushed off the straight by
/// up to `wander` feet: tube points of radius `r` throughout.
pub fn wavering(from: [f64; 3], to: [f64; 3], n: usize, wander: f64, r: f64, seed: f64) -> Vec<[f64; 4]> {
    (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let off = if i == 0 || i == n { 0. } else { 1. };
            let k = seed + i as f64;
            let along = |a: usize| from[a] + (to[a] - from[a]) * f;
            [
                along(0),
                along(1) + off * wob(k) * wander,
                along(2) + off * wob(k + 50.) * wander * 0.6,
                r,
            ]
        })
        .collect()
}

/// A rope wound round an upright post of half-width `half` at (x, z), from y0 to y1, `turns` times.
pub fn lashing([x, z]: [f64; 2], half: f64, [y0, y1]: [f64; 2], turns: f64, r: f64) -> Vec<[f64; 4]> {
    let n = (turns * 8.).round() as usize;
    let reach = half * 1.12 + r;
    (0..=n)
        .map(|i| {
            let a = i as f64 / 8. * std::f64::consts::TAU;
            [
                x + a.cos() * reach,
                y0 + (y1 - y0) * i as f64 / n as f64,
                z + a.sin() * reach,
                r,
            ]
        })
        .collect()
}

/// A seeded stream of numbers, the same every build for the same seed.
#[derive(Debug, Clone)]
pub struct Steady(u32);

impl Steady {
    /// Seeded by a name, such as a variant's `<collection>/<set>/<k>`.
    pub fn named(name: &str) -> Steady {
        Steady(fnv(name))
    }

    /// The next number, `lo` to `hi`.
    pub fn next(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        lo + f64::from(t ^ (t >> 14)) / 4_294_967_296. * (hi - lo)
    }
}

fn fnv(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    })
}

/// An object as its recipe makes it: its name, its pieces, and its other fields (how it blocks,
/// its light, its lo-fi rendition, how its copies vary).
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub name: String,
    pub pieces: Vec<Piece>,
    /// Paints to put first in the palette, so they're its parameters.
    pub first: Vec<Paint>,
    pub fields: Map<String, Value>,
    /// Tags for its metadata, written only when it's added as a new object.
    pub tags: Vec<&'static str>,
}

/// An object whose pieces name their paints.
pub fn made(name: &str, pieces: Vec<Piece>) -> Made {
    Made {
        name: name.into(),
        pieces,
        first: vec![],
        fields: Map::new(),
        tags: vec![],
    }
}

impl Made {
    /// Its palette starts with these, in order, so the first three are a placement's to change.
    pub fn first(mut self, paints: &[Paint]) -> Made {
        self.first = paints.to_vec();
        self
    }

    pub fn with(mut self, key: &str, value: Value) -> Made {
        self.fields.insert(key.into(), value);
        self
    }

    /// The tags a new object's metadata gets, for finding it in the editor.
    pub fn tagged(mut self, tags: &[&'static str]) -> Made {
        self.tags = tags.to_vec();
        self
    }

    /// It's a ladder, putting climbers `foot` from its foot and `top` from its top, in its own
    /// axes: its front, where they stand, is +z.
    pub fn ladder(self, foot: [f64; 3], top: [f64; 3]) -> Made {
        self.with("ladder", json!({"foot": foot, "top": top}))
    }

    /// It repeats, its segments `step` feet apart, as many as a placement says.
    pub fn repeating(self, step: [f64; 3]) -> Made {
        self.with("step", json!(step))
    }

    /// Characters walk through it.
    pub fn walk_through(self) -> Made {
        self.with("walkThrough", json!(true))
    }

    /// It doesn't block sight, nor cast shade.
    pub fn see_through(self) -> Made {
        self.with("blocksSight", json!(false))
    }

    /// It blocks only low down, so it's stepped over or seen past.
    pub fn low_blocking(self) -> Made {
        self.with("lowBlocking", json!(true))
    }

    /// The same with each `from` paint swapped for its `to`, all at once.
    pub fn recoloured(mut self, swaps: &[(Paint, Paint)]) -> Made {
        let swap = |p: Paint| swaps.iter().find(|(from, _)| *from == p).map_or(p, |&(_, to)| to);
        for piece in &mut self.pieces {
            piece.paint = swap(piece.paint);
        }
        self.first = self.first.iter().map(|&p| swap(p)).collect();
        self
    }

    /// The same under another name.
    pub fn named(mut self, name: &str) -> Made {
        self.name = name.into();
        self
    }

    /// It's rebuilt crude from afar.
    pub fn lofi(self) -> Made {
        self.with("lofi", json!(true))
    }

    /// Each copy is `lo` to `hi` times its placement's size, and strays up to `vary` in colour.
    pub fn varying(self, [lo, hi]: [f64; 2], vary: f64) -> Made {
        self.with("size", json!([lo, hi])).with("colorVary", json!(vary))
    }

    /// Its definition's fields, before its footprint, height and solid are worked out: the
    /// palette is its paints in order of first use, `first` before them, and each piece names its
    /// colour by its place there.
    pub fn definition(&self) -> Result<Map<String, Value>, String> {
        let name = &self.name;
        if self.pieces.len() > MOST_PIECES {
            return Err(format!(
                "{name} has {} pieces, more than {MOST_PIECES}",
                self.pieces.len()
            ));
        }
        let mut paints = self.first.clone();
        for p in self.pieces.iter().filter(|p| !p.cut) {
            if !paints.contains(&p.paint) {
                paints.push(p.paint);
            }
        }
        let mut params = 0;
        let palette: Vec<Value> = paints
            .iter()
            .map(|paint| match paint.swatch() {
                (hex, Some(called)) if params < 3 => {
                    params += 1;
                    json!({"color": hex, "param": true, "name": called})
                }
                (hex, _) => json!({"color": hex, "param": false}),
            })
            .collect();
        let pieces = self
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if p.size.iter().any(|&v| tidy(v) < THINNEST_FT) {
                    return Err(format!("{name}'s piece {i} is thinner than {THINNEST_FT} ft"));
                }
                let color = if p.cut {
                    0
                } else {
                    paints.iter().position(|&c| c == p.paint).unwrap_or(0)
                };
                let mut fields = Map::new();
                fields.insert("type".into(), json!(p.kind));
                fields.insert("size".into(), json!(p.size.map(tidy)));
                fields.insert("at".into(), json!(p.at.map(tidy)));
                fields.insert("turn".into(), json!(p.turn.map(tidy)));
                fields.insert("color".into(), json!(color));
                if p.cut {
                    fields.insert("cut".into(), json!(true));
                }
                // A piece shines as its paint does, unless it says otherwise. Flowing surfaces
                // and clouds shine by their own fields, and the surface beneath never does.
                let glow = p.paint.glow();
                let lit = !matches!(p.kind, "flowingSurface" | "cloud") && !p.fields.contains_key("ground");
                if glow > 0. && !p.cut && lit {
                    fields.insert("glow".into(), json!(glow));
                }
                fields.extend(p.fields.clone());
                Ok(Value::Object(fields))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut out = Map::new();
        out.insert("palette".into(), json!(palette));
        out.insert("pieces".into(), json!(pieces));
        out.extend(self.fields.clone());
        Ok(out)
    }
}

/// A number to the thousandth, with no negative zero.
fn tidy(v: f64) -> f64 {
    (v * 1000.).round() / 1000. + 0.
}

/// A variant set of `count`, named `<set> 1` and on, each made by `make` from a stream seeded by
/// its collection, set and number, and that number.
pub fn set(
    collection: &str,
    name: &str,
    count: usize,
    make: impl Fn(&mut Steady, usize) -> Vec<Piece>,
) -> Vec<Made> {
    (1..=count)
        .map(|k| {
            let mut steady = Steady::named(&format!("{collection}/{name}/{k}"));
            made(&format!("{name} {k}"), make(&mut steady, k))
        })
        .collect()
}
