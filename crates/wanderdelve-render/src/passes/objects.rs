//! Placed objects (`objects/`, `objects.wgsl`): the tiles within reach read on a thread of their
//! own, each kind's mesh built the first time a tile has one, and drawn once for each of its copies
//! the camera sees (`objects/seen.rs`), picked each frame from the tiles drawn. Small objects are drawn to SMALL_FT from the camera and those 10 ft or taller, as
//! placed, to LARGE_FT, as the old client draws them (`render/sight.js`). A large one marked lofi
//! is drawn whole to LOFI_FT and as its lo-fi rendition past it, over FADE_FT: each stays its full
//! size, and the rendition takes just the samples of each pixel the whole one gives up
//! (`fades.wgsl`). The copies fading are drawn by pipelines of their own, so the rest, which are
//! nearly all of them, stay as cheap as they can be.
//!
//! Barked tubes and leaf cards are drawn apart, a mesh a picture (`objects/pictures.rs`), with a
//! pipeline of their own that wears the picture, its see-through parts cut away.

use std::collections::BTreeMap;

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use wanderdelve_ground::Looks;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::ground::cdlod::Frustum;
use crate::ground::loader::Shared;
use crate::ground::tiles::within;
use crate::lighting::caves::{CaveAir, CaveLit};
use crate::lighting::window::CaveShine;
use crate::objects::build::{Lying, NO_RANGE, ObjectMesh, copy_tint, ground_mesh, object_mesh};
use crate::objects::decals::{DecalSet, decal_sets, sign_sets};
use crate::objects::lofi::lofi_recipe;
use crate::objects::pictures::{Picture, PictureSet, bare_where_missing, picture_sets};
use crate::objects::recipe::Recipe;
use crate::objects::seen::{Extent, Showing, shows};
use crate::objects::tiled::{TiledSet, tiled_sets};
use crate::passes::ground_bake::SharedBake;
use crate::passes::ground_paint::SharedPaint;
use crate::passes::moving::{Moving, MovingPart, SharedMoving, moving_parts};
use crate::passes::{Context, Pass, Prepare, halved, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use wanderdelve_ground::own::own_roll;

/// How far from the camera small objects are drawn, and large ones.
pub const SMALL_FT: f32 = 500.0;
pub const LARGE_FT: f32 = 1600.0;
/// Where lo-fi renditions take over.
pub const LOFI_FT: f32 = 500.0;
/// How far a copy takes to fade away or in, as the shader has it.
pub const FADE_FT: f32 = 40.0;
/// What's added to a kind for its lo-fi rendition's mesh.
const LOFI: &str = "#lofi";
/// An object this tall or taller, as placed, is large.
pub const LARGE_HEIGHT_FT: f64 = 10.0;
/// The most feet over an object's foot its light in a cave is taken at.
const CAVE_LIGHT_UP_FT: f64 = 6.0;
/// How much further than they're drawn tiles' objects are kept once made.
const KEEP_FT: f32 = 400.0;
/// What the objects' thread is asked for to make the ghosts, which are no tile's.
const GHOSTS: (i64, i64) = (i64::MIN, i64::MIN);

/// One corner of a kind's mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct ObjectVertex {
    pub at: [f32; 3],
    pub color: [f32; 3],
    /// How much it shines by itself, 0 to 1, read with its colour.
    pub glow: f32,
    pub normal: [f32; 3],
    pub edge_dist: [f32; 4],
    /// How far it's edged; on an overlay, how much lighter or darker each copy of its image may
    /// be, its jitter.
    pub edge_on: f32,
    /// Where it is on its picture, for a pictured part or an overlay.
    pub uv: [f32; 2],
    /// For a colour each copy picks from a range: its palette colour, and where its ranges start in
    /// the pass's table and how many; how many is 0 for a colour of its own.
    pub swatch: [u32; 3],
}

/// A colour range as the shader picks from it: hue in degrees, saturation and lightness 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct GpuRange {
    pub hue: [f32; 2],
    pub sat: [f32; 2],
    pub light: [f32; 2],
}

/// A kind's colour ranges, each palette colour's in turn, and where each colour's start among them
/// and how many it has.
pub(crate) fn range_table(recipe: &Recipe, params: &[String]) -> (Vec<GpuRange>, Vec<[u32; 2]>) {
    let mut table = Vec::new();
    let mut slots = Vec::new();
    for ranges in recipe.ranges(params) {
        slots.push([table.len() as u32, ranges.len() as u32]);
        table.extend(ranges.iter().map(|r| GpuRange {
            hue: r.hue.map(|v| v as f32),
            sat: r.sat.map(|v| (v / 100.0) as f32),
            light: r.light.map(|v| (v / 100.0) as f32),
        }));
    }
    (table, slots)
}

/// A corner's swatch: its palette colour and where its ranges are in `slots`, or none.
pub(crate) fn swatch(palette: u32, slots: &[[u32; 2]]) -> [u32; 3] {
    match slots.get(palette as usize) {
        Some(&[first, count]) if palette != NO_RANGE => [palette, first, count],
        _ => [0; 3],
    }
}

/// One placed copy of a kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
pub struct Copy {
    pub foot: [f32; 3],
    pub yaw: f32,
    /// Its tilt, leaning forward about its own x, and its spin about its own up, radians: read
    /// with its yaw as one attribute.
    pub lean: [f32; 2],
    pub tint: [f32; 3],
    pub scale: f32,
    /// How far from the camera it's drawn: it fades in over the FADE_FT before `from`, where
    /// that's more than 0, and away from `out_from` to `out_to`.
    pub from: f32,
    pub out_from: f32,
    pub out_to: f32,
    /// For one in a cave, the light through the cave's air where it is, by channel, and the way it
    /// comes from, with how far over its foot that's taken; that's 0 for one out of caves, which
    /// takes the air's light over the ground.
    pub cave: CaveLit,
    /// Its own number, which picks its colours from their ranges.
    pub own: u32,
    /// What's beneath it, for its ground pieces and marks, which read it from the copies as a
    /// table, not as attributes: the surface's colour, linear, and what it is (`Under`).
    pub under: [f32; 4],
    /// How the surface beneath rises, feet a foot east and south, so ground pieces and marks lie
    /// along it.
    pub slope: [f32; 2],
    /// A floor's picture beneath it: its layer of the pass's floors, -1 for none, the feet it
    /// spans, and where its floor's picture starts, x and z. On a cave's floor, -1 then the look
    /// whose texture it wears, -1 for none.
    pub floor: [f32; 4],
    /// How far the surface beneath rises over the plane `slope` lays it along, at most, round the
    /// foot: how far its marks lie over that plane, so a bumpy floor doesn't poke through them.
    pub rough: f32,
}

/// How many floors' pictures the pass keeps for ground pieces; floors past these are drawn in
/// their colour.
const FLOOR_LAYERS: u32 = 32;

/// What's beneath a copy, as `Copy::under` says it, for the ground pieces' shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// Nothing found: they're drawn in their own colours.
    Own = 0,
    /// The ground, read from its baked images where it's baked, else in the colour given.
    Ground = 1,
    /// A slab's floor, in the colour given, or its picture where the copy has it.
    Floor = 2,
    /// A cave's floor: its theme's floor colour as sRGB, wearing the look the copy's floor names.
    Cave = 3,
}

/// How many words a copy is, as the ground pieces' shader reads the table of them.
pub const COPY_WORDS: usize = std::mem::size_of::<Copy>() / 4;

impl Copy {
    /// Where the shaders that draw copies read each of its fields.
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
        3 => Float32x3, 4 => Float32x3, 5 => Float32x3, 6 => Float32, 7 => Float32x3,
        11 => Float32x4, 12 => Float32x4, 13 => Float32x4, 15 => Uint32
    ];
}

/// The objects' shader.
pub(crate) const SHADER: &str = concat!(
    include_str!("fades.wgsl"),
    "\n",
    include_str!("placed.wgsl"),
    "\n",
    include_str!("objects.wgsl"),
    "\n",
    include_str!("ground_pieces.wgsl")
);

/// What a copy's own number is picked with, apart from its size and tint.
const OWN_SALT: u32 = 0x1f83d9ab;

/// What a part of a kind wears, by its picture's key.
#[derive(Debug, Clone, PartialEq)]
pub enum Wears {
    /// Nothing: its plain pieces, in their colours.
    Plain,
    /// A picture other kinds may wear too: a bark or a leaf sheet.
    Picture(String),
    /// An image in the kind's own colours laid over it, see-through: a tiled image.
    Overlay(String),
    /// Its ground pieces, drawn as the surface beneath.
    Ground,
    /// Its marks, see-through over the surface beneath.
    Marks,
    /// Its pieces fading into the surface beneath near their foot, see-through there.
    Blended,
    /// An image tiled over those, fading with them.
    BlendedOverlay(String),
}

impl Wears {
    /// Which of the pass's pipelines draws it, in the order they draw.
    fn layer(&self) -> usize {
        match self {
            Wears::Plain => 0,
            Wears::Picture(_) => 1,
            Wears::Overlay(_) => 2,
            Wears::Ground => 3,
            Wears::Marks => 4,
            Wears::Blended => 5,
            Wears::BlendedOverlay(_) => 6,
        }
    }
}

/// One mesh of a kind, and what it wears, and the colour ranges its corners pick from, which
/// their swatches count from the start of.
pub struct Part {
    pub wears: Wears,
    pub corners: Vec<ObjectVertex>,
    pub ranges: Vec<GpuRange>,
}

/// A picture decoded: its key, its size, its levels, each half the last, and whether its pixels
/// are drawn crisp, as an overlay's are, with no levels past the first.
pub struct Decoded {
    pub key: String,
    pub size: [u32; 2],
    pub levels: Vec<Vec<u8>>,
    pub crisp: bool,
}

/// A tile's objects, made: the meshes of the kinds first met in it and their moving parts, the
/// pictures first worn in it, and its copies by kind.
pub struct Made {
    pub tile: (i64, i64),
    pub meshes: Vec<(String, Vec<Part>)>,
    pub moving: Vec<(String, Vec<MovingPart>)>,
    pub pictures: Vec<Decoded>,
    pub copies: Vec<(String, Vec<Copy>)>,
    /// The floors' pictures first met in it, by their layer.
    pub floors: Vec<(u32, crate::slabs::pictures::Picture)>,
}

/// What the thread making tiles' objects has made already: whether each kind met has anything to
/// draw, and the pictures decoded.
#[derive(Default)]
pub struct Kept {
    built: HashMap<String, bool>,
    /// The kinds met that have ground pieces or marks, whose copies find what's beneath them.
    grounded: HashSet<String>,
    /// The floors' pictures given layers so far, by their surface's key.
    floors: HashMap<String, u32>,
    pictures: HashSet<String>,
    caves: CaveAir,
}

/// A mesh's corners, as the pass draws them, their ranges where `slots` says.
pub(crate) fn corners(mesh: &ObjectMesh, slots: &[[u32; 2]]) -> Vec<ObjectVertex> {
    (0..mesh.positions.len())
        .map(|i| ObjectVertex {
            at: mesh.positions[i],
            color: mesh.colors[i],
            glow: mesh.glow.get(i).copied().unwrap_or(0.0),
            normal: mesh.normals[i],
            edge_dist: mesh.edge_dist[i],
            edge_on: mesh.edge_on[i],
            // A blended piece's corners say how high it fades into the surface.
            uv: [mesh.blend.get(i).copied().unwrap_or(0.0), 0.0],
            swatch: swatch(mesh.swatches[i], slots),
        })
        .collect()
}

/// A pictured set's corners, as the pass draws them, their ranges where `slots` says.
pub(crate) fn set_corners(set: &PictureSet, slots: &[[u32; 2]]) -> Vec<ObjectVertex> {
    (0..set.positions.len())
        .map(|i| ObjectVertex {
            at: set.positions[i],
            color: set.colors[i],
            normal: set.normals[i],
            uv: set.uvs[i],
            swatch: swatch(set.swatches[i], slots),
            glow: set.glow.get(i).copied().unwrap_or(0.0),
            ..Default::default()
        })
        .collect()
}

/// A tiled set's corners, as the pass draws them, each carrying its jitter, and how high its
/// pieces fade into the surface where they're blended.
fn tiled_corners(set: &TiledSet) -> Vec<ObjectVertex> {
    (0..set.positions.len())
        .map(|i| ObjectVertex {
            at: set.positions[i],
            color: [1.0; 3],
            normal: set.normals[i],
            edge_dist: [set.blend as f32, 0.0, 0.0, 0.0],
            edge_on: set.jitter[i],
            glow: set.glow.get(i).copied().unwrap_or(0.0),
            uv: set.uvs[i],
            ..Default::default()
        })
        .collect()
}

/// A decal set's corners, as the pass draws them, with no jitter.
fn decal_corners(set: &DecalSet) -> Vec<ObjectVertex> {
    (0..set.positions.len())
        .map(|i| ObjectVertex {
            at: set.positions[i],
            color: [1.0; 3],
            normal: set.normals[i],
            uv: set.uvs[i],
            ..Default::default()
        })
        .collect()
}

/// Kind `kind`'s parts, from its recipe: its plain mesh, if it has one, a mesh for each picture it
/// wears of the pictures `source` has, and one for each image tiled over it or laid on its faces
/// and each sign's words; and those images and its signs' lettering, in its colours, with `looks`'
/// colours and wording in place of its own where a placement gives them.
pub(crate) fn parts(
    source: &Shared,
    kind: &str,
    recipe: &Recipe,
    looks: Option<&Looks>,
) -> (Vec<Part>, Vec<Decoded>) {
    let none = BTreeMap::new();
    let (params, placed) = looks.map_or((&[][..], &none), |l| (&l.colors[..], &l.texts));
    let uses = |key: &str| source.object_picture(key).map(|p| p.use_);
    let recipe = &*bare_where_missing(recipe, &uses);
    let (table, slots) = range_table(recipe, params);
    let ranges = |corners: &[ObjectVertex]| {
        if corners.iter().any(|c| c.swatch[2] > 0) {
            table.clone()
        } else {
            Vec::new()
        }
    };
    let plain = object_mesh(recipe, params).map(|mesh| {
        let corners = corners(&mesh, &slots);
        Part {
            wears: Wears::Plain,
            ranges: ranges(&corners),
            corners,
        }
    });
    let lying = [
        (Lying::Ground, Wears::Ground),
        (Lying::Marks, Wears::Marks),
        (Lying::Blended, Wears::Blended),
    ];
    let ground = lying
        .into_iter()
        .filter_map(|(lying, wears)| {
            ground_mesh(recipe, params, lying).map(|mesh| Part {
                wears,
                corners: corners(&mesh, &slots),
                ranges: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    let pictured = picture_sets(recipe, params, &uses).into_iter().map(|set| {
        let corners = set_corners(&set, &slots);
        Part {
            ranges: ranges(&corners),
            corners,
            wears: Wears::Picture(set.picture),
        }
    });
    let colors = recipe.colors(params);
    let has = |id: &str| source.object_image(id).is_some();
    let tiled = tiled_sets(recipe, &has)
        .into_iter()
        .map(|s| (s.image.clone(), tiled_corners(&s), s.blend > 0.0));
    let decals = decal_sets(recipe, &has)
        .into_iter()
        .map(|s| (s.image.clone(), decal_corners(&s), false));
    let mut images: Vec<Decoded> = Vec::new();
    let mut overlays = Vec::new();
    for (id, corners, blended) in tiled.chain(decals) {
        let Some(image) = source.object_image(&id) else {
            continue;
        };
        let key = format!("{kind}@{id}");
        if !images.iter().any(|i| i.key == key) {
            let size = image.size() as u32;
            images.push(Decoded {
                key: key.clone(),
                size: [size, size],
                levels: vec![image.rgba(&colors)],
                crisp: true,
            });
        }
        overlays.push(Part {
            corners,
            wears: if blended {
                Wears::BlendedOverlay(key)
            } else {
                Wears::Overlay(key)
            },
            ranges: Vec::new(),
        });
    }
    for (n, sign) in sign_sets(recipe, &colors, placed).into_iter().enumerate() {
        let key = format!("{kind}#sign{n}");
        let set = DecalSet {
            image: key.clone(),
            positions: sign.positions,
            normals: sign.normals,
            uvs: sign.uvs,
        };
        images.push(Decoded {
            key: key.clone(),
            size: sign.size,
            levels: vec![sign.rgba],
            crisp: true,
        });
        overlays.push(Part {
            corners: decal_corners(&set),
            wears: Wears::Overlay(key),
            ranges: Vec::new(),
        });
    }
    (
        plain
            .into_iter()
            .chain(ground)
            .chain(pictured)
            .chain(overlays)
            .collect(),
        images,
    )
}

/// A picture's file decoded and halved down to a pixel, or None for one that won't decode.
pub(crate) fn decode(key: &str, picture: &Picture) -> Option<Decoded> {
    let rgba = match image::load_from_memory(&picture.bytes) {
        Ok(image) => image.to_rgba8(),
        Err(e) => {
            eprintln!("couldn't read picture {key}: {e}");
            return None;
        }
    };
    let (w, h) = rgba.dimensions();
    Some(Decoded {
        key: key.to_string(),
        size: [w, h],
        levels: halved(rgba.as_raw(), w as usize, h as usize),
        crisp: false,
    })
}

/// What a placed object is drawn as: its kind, or with colours or wording of its own, its kind and
/// those, so copies that look alike share a mesh.
pub fn drawn_kind(kind: &str, looks: Option<&Looks>) -> String {
    let Some(looks) = looks else {
        return kind.to_string();
    };
    let texts: Vec<String> = looks
        .texts
        .iter()
        .map(|(name, text)| format!("{name}={text}"))
        .collect();
    let segments = if looks.segments > 1 {
        format!("~{}", looks.segments)
    } else {
        String::new()
    };
    format!("{kind}~{}~{}{segments}", looks.colors.join(","), texts.join(";"))
}

/// What a tile's objects are: its copies of each kind there's anything to draw of, and the meshes
/// of those not yet in `kept`, and the pictures they wear not yet decoded, which it adds to it. A
/// placed object with colours or wording of its own is drawn as a kind of its own (drawn_kind),
/// and a kind's lo-fi rendition is a kind of its own, the kind with LOFI after it.
pub fn make(source: &Shared, tile: (i64, i64), kept: &mut Kept) -> Made {
    let mut made = Made {
        tile,
        meshes: Vec::new(),
        moving: Vec::new(),
        pictures: Vec::new(),
        copies: Vec::new(),
        floors: Vec::new(),
    };
    let Kept {
        built,
        grounded,
        floors,
        pictures,
        caves,
    } = kept;
    let mut by_kind: HashMap<String, Vec<Copy>> = HashMap::new();
    let placed = match tile {
        GHOSTS => source.ghost_objects(),
        (tx, tz) => source.placed_objects(tx, tz),
    };
    for placed in placed {
        let Some(recipe) = source.object_recipe(&placed.kind) else {
            continue;
        };
        let looks = placed.looks.as_deref();
        let recipe = match looks.map_or(1, |l| l.segments) {
            0 | 1 => recipe,
            n => std::sync::Arc::new(recipe.repeated(n)),
        };
        let mut drawn = |kind: String, recipe: Option<&Recipe>| {
            *built.entry(kind.clone()).or_insert_with(|| {
                let (parts, images) = recipe.map(|r| parts(source, &kind, r, looks)).unwrap_or_default();
                made.pictures.extend(images);
                for key in parts.iter().filter_map(|p| match &p.wears {
                    Wears::Picture(key) => Some(key),
                    _ => None,
                }) {
                    if pictures.insert(key.clone())
                        && let Some(decoded) = source.object_picture(key).and_then(|p| decode(key, &p))
                    {
                        made.pictures.push(decoded);
                    }
                }
                let params = looks.map_or(&[][..], |l| &l.colors);
                let moving = recipe.map(|r| moving_parts(r, params)).unwrap_or_default();
                if parts
                    .iter()
                    .any(|p| matches!(p.wears, Wears::Ground | Wears::Marks | Wears::Blended))
                {
                    grounded.insert(kind.clone());
                }
                let any = !parts.is_empty() || !moving.is_empty();
                if !moving.is_empty() {
                    made.moving.push((kind.clone(), moving));
                }
                if any {
                    made.meshes.push((kind, parts));
                }
                any
            })
        };
        let kind = drawn_kind(&placed.kind, looks);
        if !drawn(kind.clone(), Some(&recipe)) {
            continue;
        }
        let large = placed.height * placed.scale >= LARGE_HEIGHT_FT;
        let lofi = large && recipe.lofi && drawn(format!("{kind}{LOFI}"), lofi_recipe(&recipe).as_ref());
        let [x, y, z] = placed.at;
        // Lit in a cave from halfway up it, as far as the cave's air goes.
        let up = (placed.height * placed.scale / 2.0).clamp(0.5, CAVE_LIGHT_UP_FT);
        let in_cave = caves.in_cave(source.as_ref(), [x, y + 0.5, z]);
        let (under, slope, floor, rough) = if grounded.contains(&kind) {
            let (under, slope, floor, rough) = under_of(source.as_ref(), placed.at, in_cave);
            let floor = match floor {
                Floor::Picture((key, origin, picture)) => {
                    let next = floors.len() as u32;
                    let layer = *floors.entry(key).or_insert_with(|| {
                        if next < FLOOR_LAYERS {
                            made.floors.push((next, picture.clone()));
                        }
                        next
                    });
                    (layer < FLOOR_LAYERS).then(|| [layer as f32, picture.feet as f32, origin[0], origin[1]])
                }
                Floor::Cave(look) => Some([-1.0, look, 0.0, 0.0]),
                Floor::None => None,
            };
            (under, slope, floor.unwrap_or([-1.0, 1.0, 0.0, 0.0]), rough)
        } else {
            ([0.0; 4], [0.0; 2], [-1.0, 1.0, 0.0, 0.0], 0.0)
        };
        let copy = Copy {
            under,
            slope,
            floor,
            rough,
            foot: [x as f32, y as f32, z as f32],
            yaw: placed.yaw as f32,
            lean: [placed.tilt as f32, placed.spin as f32],
            tint: copy_tint(x, z, recipe.color_vary).as_vec3().to_array(),
            scale: placed.scale as f32,
            own: (own_roll(x, z, OWN_SALT) * 4294967296.0) as u32,
            cave: CaveLit {
                way: [0.0, 0.0, 0.0, if in_cave { up as f32 } else { 0.0 }],
                ..CaveLit::default()
            },
            ..Default::default()
        };
        let reach = if large { LARGE_FT } else { SMALL_FT };
        if lofi {
            by_kind.entry(format!("{kind}{LOFI}")).or_default().push(Copy {
                from: LOFI_FT + FADE_FT,
                out_from: LARGE_FT - FADE_FT,
                out_to: LARGE_FT,
                ..copy
            });
        }
        let (out_from, out_to) = if lofi {
            (LOFI_FT, LOFI_FT + FADE_FT)
        } else {
            (reach - FADE_FT, reach)
        };
        by_kind.entry(kind).or_default().push(Copy {
            out_from,
            out_to,
            ..copy
        });
    }
    made.copies = by_kind.into_iter().collect();
    made.copies.sort_by(|a, b| a.0.cmp(&b.0));
    made
}

/// How far above or below a copy's foot a surface may be and still be the one it stands on, feet.
const ON_SURFACE_FT: f64 = 0.75;
/// How far each way from a copy's foot the surface's slope is taken, feet.
const SLOPE_SPAN_FT: f64 = 1.5;
/// How far round a copy's foot the surface's bumps are looked for, feet.
const ROUGH_FT: f64 = 3.0;

/// A floor's picture as `under_of` finds it: its surface's key, where it starts, x and z, and the
/// picture.
type FloorPicture = (String, [f32; 2], crate::slabs::pictures::Picture);

/// What `under_of` finds of the floor beneath: a slab's picture, a cave's floor look, or neither.
enum Floor {
    None,
    Picture(FloorPicture),
    Cave(f32),
}

/// What's beneath a copy standing at `at`, as `Copy::under` and `Copy::slope` keep it, and its
/// floor: a slab's top there, else the ground, else a cave's floor in its theme; or nothing it's
/// standing on, off any surface, and level.
fn under_of(
    source: &dyn crate::ground::TileSource,
    at: [f64; 3],
    in_cave: bool,
) -> ([f32; 4], [f32; 2], Floor, f32) {
    use crate::slabs::surfaces::Surface;
    let [x, y, z] = at;
    let size = wanderdelve_ground::PLATE_FT;
    let plate = ((x / size).floor() as i64, (z / size).floor() as i64);
    let slabs = source.plate_slabs(plate.0, plate.1);
    // The slab top nearest the foot at (x, z), if one's near enough.
    let top = |x: f64, z: f64| -> Option<(f64, usize)> {
        slabs
            .iter()
            .enumerate()
            .flat_map(|(k, s)| s.footholds(x, z, 1.2).into_iter().map(move |h| (h, k)))
            .filter(|(h, _)| (h - y).abs() <= ON_SURFACE_FT)
            .min_by(|a, b| (a.0 - y).abs().total_cmp(&(b.0 - y).abs()))
    };
    let slope_of = |height: &dyn Fn(f64, f64) -> Option<f64>| {
        let d = SLOPE_SPAN_FT;
        let across = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => ((b - a) / (2.0 * d)) as f32,
            _ => 0.0,
        };
        [
            across(height(x - d, z), height(x + d, z)),
            across(height(x, z - d), height(x, z + d)),
        ]
    };
    // How far the surface rises over the plane along `slope` through the foot, at most, round it.
    let rough_of = |height: &dyn Fn(f64, f64) -> Option<f64>, slope: [f32; 2]| {
        let Some(at_foot) = height(x, z) else {
            return 0.0;
        };
        let mut most = 0.0f64;
        for k in 0..12 {
            let a = f64::from(k) * std::f64::consts::TAU / 12.0;
            for r in [ROUGH_FT / 2.0, ROUGH_FT] {
                let (dx, dz) = (a.cos() * r, a.sin() * r);
                if let Some(h) = height(x + dx, z + dz) {
                    let plane = at_foot + f64::from(slope[0]) * dx + f64::from(slope[1]) * dz;
                    most = most.max(h - plane);
                }
            }
        }
        most.min(1.0) as f32
    };
    if let Some((_, k)) = top(x, z) {
        let surface = Surface::read(&slabs[k].surface);
        let picture = surface.picture(&|id| source.object_image(id));
        let color = average(&picture.rgba).map(srgb_to_linear);
        let slope = slope_of(&|x, z| top(x, z).map(|(h, _)| h));
        // Unturned, a slab's picture starts at its place, as its top lays it.
        let origin = [slabs[k].at[0] as f32, slabs[k].at[2] as f32];
        let under = [color[0], color[1], color[2], Under::Floor as u8 as f32];
        return (
            under,
            slope,
            Floor::Picture((surface.key(), origin, picture)),
            0.0,
        );
    }
    if !in_cave
        && let Some(h) = source.ground_height(x, z)
        && (h - y).abs() <= ON_SURFACE_FT
    {
        let color = crate::ground::tiles::ground_color_at(source, x, z).unwrap_or([0.5; 3]);
        let color = color.map(srgb_to_linear);
        let height = |x, z| source.ground_height(x, z);
        let slope = slope_of(&height);
        return (
            [color[0], color[1], color[2], Under::Ground as u8 as f32],
            slope,
            Floor::None,
            rough_of(&height, slope),
        );
    }
    if in_cave {
        let theme = source
            .cave_theme_at(at)
            .unwrap_or_else(|| wanderdelve_ground::cave_themes::CaveTheme::plain(false));
        let [r, g, b] = theme.floor.map(|v| f32::from(v) / 255.0);
        let look = crate::ground::caves::looks_of(&theme)[1];
        // The cave's floor beneath (x, z): the bottom of the stretch of air nearest the foot.
        let floor = |x: f64, z: f64| {
            source
                .cave_air(x, z)
                .into_iter()
                .map(|[low, _]| low)
                .filter(|low| (low - y).abs() <= ON_SURFACE_FT)
                .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
        };
        let under = [r, g, b, Under::Cave as u8 as f32];
        let slope = slope_of(&floor);
        return (under, slope, Floor::Cave(look), rough_of(&floor, slope));
    }
    // Structures' floors aren't looked for: what stands on them is put there, and doesn't grow
    // out of them, so its pieces keep their own colours.
    (
        [0.0, 0.0, 0.0, Under::Own as u8 as f32],
        [0.0; 2],
        Floor::None,
        0.0,
    )
}

/// The average colour of sRGB pixels, four bytes each, 0 to 1.
fn average(rgba: &[u8]) -> [f32; 3] {
    let n = (rgba.len() / 4).max(1) as f32;
    let mut sum = [0.0f32; 3];
    for px in rgba.as_chunks::<4>().0 {
        for c in 0..3 {
            sum[c] += f32::from(px[c]) / 255.0;
        }
    }
    sum.map(|v| v / n)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// What the marks' pass draws: the pipelines of the marks and of the pieces fading into the
/// surface, steady and fading, what they read, and each kind's of either, with the copies they're
/// drawn for, steady or fading.
struct MarkDraws {
    pipelines: [[wgpu::RenderPipeline; 2]; 3],
    ground: wgpu::BindGroup,
    paint: wgpu::BindGroup,
    ranges: wgpu::BindGroup,
    slopes: wgpu::BindGroup,
    shown: wgpu::Buffer,
    items: Vec<MarkDraw>,
}

/// One kind's marks, its pieces fading into the surface, or an image tiled over those, drawn for
/// some copies: which of the three and whether they're fading, its mesh, how many corners, the
/// copies, and the image's picture.
type MarkDraw = (
    (usize, usize),
    wgpu::Buffer,
    u32,
    std::ops::Range<u32>,
    Option<wgpu::BindGroup>,
);

type SharedMarks = std::sync::Arc<std::sync::Mutex<Option<MarkDraws>>>;

/// Draws objects' marks, see-through, after the ground they're laid over, then their pieces fading
/// into the surface near their foot, over both, then the images tiled over those.
pub struct ObjectMarks {
    draws: SharedMarks,
}

impl Pass for ObjectMarks {
    fn name(&self) -> &'static str {
        "object marks"
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let draws = self.draws.lock().expect("the marks' lock");
        let Some(draws) = draws.as_ref() else {
            return;
        };
        pass.set_bind_group(2, &draws.ranges, &[]);
        pass.set_vertex_buffer(1, draws.shown.slice(..));
        for which in 0..3 {
            for fading in 0..2 {
                pass.set_pipeline(&draws.pipelines[which][fading]);
                for (_, mesh, corners, copies, picture) in
                    draws.items.iter().filter(|item| item.0 == (which, fading))
                {
                    match picture {
                        Some(picture) => {
                            pass.set_bind_group(1, picture, &[]);
                            pass.set_bind_group(3, &draws.slopes, &[]);
                        }
                        None => {
                            pass.set_bind_group(1, &draws.ground, &[]);
                            pass.set_bind_group(3, &draws.paint, &[]);
                        }
                    }
                    pass.set_vertex_buffer(0, mesh.slice(..));
                    pass.draw(0..*corners, copies.clone());
                }
            }
        }
    }
}

/// The thread making tiles' objects, for one source.
/// What puts a tile's objects on the GPU, on the thread that makes them, so no frame waits on it.
struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    crisp: wgpu::Sampler,
    /// How many colour ranges the kinds so far have, as the pass's table holds them.
    ranges: u32,
    /// The floors' pictures ground pieces read, a layer each.
    floors: wgpu::Texture,
}

/// A tile's objects, as `Made` has them, on the GPU: each kind's, with the ranges they add to the
/// table, and each picture's.
struct Uploaded {
    tile: (i64, i64),
    kinds: Vec<(String, GpuKind)>,
    ranges: Vec<GpuRange>,
    moving: Vec<(String, Vec<MovingPart>)>,
    pictures: Vec<(String, wgpu::BindGroup)>,
    copies: Vec<KindCopies>,
}

impl Uploader {
    fn upload(&mut self, made: Made) -> Uploaded {
        for (layer, picture) in &made.floors {
            self.floor(*layer, picture);
        }
        let pictures = made
            .pictures
            .iter()
            .map(|picture| (picture.key.clone(), self.picture(picture)))
            .collect();
        let mut ranges = Vec::new();
        let kinds = made
            .meshes
            .into_iter()
            .map(|(kind, parts)| (kind, self.kind(parts, &mut ranges)))
            .collect();
        Uploaded {
            tile: made.tile,
            kinds,
            ranges,
            moving: made.moving,
            pictures,
            copies: made.copies,
        }
    }

    /// A kind made of `parts`, their ranges added to `ranges`, its corners counting from where
    /// they start in the pass's table.
    fn kind(&mut self, parts: Vec<Part>, ranges: &mut Vec<GpuRange>) -> GpuKind {
        let extent = Extent::of(parts.iter().flat_map(|part| &part.corners).map(|c| c.at));
        let parts = parts
            .into_iter()
            .map(|mut part| {
                for c in part.corners.iter_mut().filter(|c| c.swatch[2] > 0) {
                    c.swatch[1] += self.ranges;
                }
                self.ranges += part.ranges.len() as u32;
                ranges.append(&mut part.ranges);
                let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("object"),
                    contents: bytemuck::cast_slice(&part.corners),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (part.wears, buffer, part.corners.len() as u32)
            })
            .collect();
        GpuKind { parts, extent }
    }

    /// A floor's picture written into layer `layer` of the floors, with its levels.
    fn floor(&self, layer: u32, picture: &crate::slabs::pictures::Picture) {
        let side = picture.size;
        if side != crate::slabs::surfaces::SIDE || picture.rgba.len() != side * side * 4 {
            return;
        }
        for (level, rgba) in halved(&picture.rgba, side, side).iter().enumerate() {
            let px = (side >> level).max(1) as u32;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.floors,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(px * 4),
                    rows_per_image: Some(px),
                },
                wgpu::Extent3d {
                    width: px,
                    height: px,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// A decoded picture on the GPU, ready to wear.
    fn picture(&self, picture: &Decoded) -> wgpu::BindGroup {
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("object picture"),
                size: wgpu::Extent3d {
                    width: picture.size[0],
                    height: picture.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: picture.levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::MipMajor,
            &picture.levels.concat(),
        );
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("object picture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(if picture.crisp {
                        &self.crisp
                    } else {
                        &self.sampler
                    }),
                },
            ],
        })
    }
}

struct Worker {
    source: Shared,
    ask: Sender<(i64, i64)>,
    done: Receiver<Uploaded>,
}

impl Worker {
    fn new(source: Shared, mut uploader: Uploader) -> Worker {
        let (ask, asked) = channel::<(i64, i64)>();
        let (send, done) = channel();
        let theirs = source.clone();
        std::thread::Builder::new()
            .name("objects".into())
            .spawn(move || {
                let mut kept = Kept::default();
                for tile in asked {
                    if send
                        .send(uploader.upload(make(&theirs, tile, &mut kept)))
                        .is_err()
                    {
                        return;
                    }
                }
            })
            .expect("the objects' thread starts");
        Worker { source, ask, done }
    }
}

/// A tile's copies of one kind.
type KindCopies = (String, Vec<Copy>);

/// A kind's copies in every tile drawn, for the moving pass: the kind, their buffer, and how many.
pub(crate) type Batch = (String, wgpu::Buffer, u32);

/// A part of a kind on the GPU: what it wears, its mesh and how many corners.
type GpuPart = (Wears, wgpu::Buffer, u32);

pub struct ObjectPass {
    /// What draws each layer (`Wears::layer`): the copies that are steady, and those fading.
    layers: [[wgpu::RenderPipeline; 2]; 7],
    /// What the marks' pass draws, as this one leaves it each frame.
    marks: SharedMarks,
    /// What ground pieces read: the baked ground and the copies shown, and those bound, made
    /// again as either's made anew.
    ground_layout: wgpu::BindGroupLayout,
    ground_group: Option<wgpu::BindGroup>,
    /// What the rest of a copy's pieces read to stand along the surface beneath, as its ground
    /// pieces lie: the copies shown, bound, made again as they're made anew.
    slopes_layout: wgpu::BindGroupLayout,
    slopes_group: Option<wgpu::BindGroup>,
    bake: SharedBake,
    /// The ground's textures, which ground pieces in a cave wear as its floor does, and those bound.
    paint: SharedPaint,
    paint_group: Option<wgpu::BindGroup>,
    /// The floors' pictures ground pieces read, a layer each, as the objects' thread writes them.
    floors: wgpu::Texture,
    picture_layout: wgpu::BindGroupLayout,
    ranges_layout: wgpu::BindGroupLayout,
    /// The colour ranges of every kind on the GPU, in one table, and the table bound.
    ranges: Vec<GpuRange>,
    ranges_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    /// For overlays: their pixels crisp, as the old client draws them.
    crisp: wgpu::Sampler,
    worker: Option<Worker>,
    kinds: HashMap<String, GpuKind>,
    /// Each picture decoded, ready to wear.
    pictures: HashMap<String, wgpu::BindGroup>,
    asked: HashSet<(i64, i64)>,
    /// Each tile made: its copies of each kind.
    tiles: HashMap<(i64, i64), Vec<KindCopies>>,
    drawn: Vec<(i64, i64)>,
    /// Each kind's copies in every tile drawn.
    placed: Vec<KindCopies>,
    /// The ghosts' copies of each kind, apart from the tiles' so they're quick to make again as
    /// they move.
    ghosts: Vec<KindCopies>,
    /// The copies this frame shows, a kind's together, and where each kind's are among them, the
    /// steady ones and those fading.
    shown: wgpu::Buffer,
    shown_kinds: Vec<(String, [std::ops::Range<u32>; 2])>,
    /// How many tiles, the ghosts among them, are asked for and not yet made.
    coming: usize,
    /// The key of the light through the caves the batches hold.
    caves_key: u64,
    /// What the moving pass draws of the same objects.
    moving: SharedMoving,
}

/// A kind on the GPU: its parts, and how far they go from a copy's foot.
struct GpuKind {
    parts: Vec<GpuPart>,
    extent: Extent,
}

/// The objects' pipeline: with `layouts` the frame's, a picture's where it wears one, and the
/// colour ranges', drawn by the shader's fragment entry point `fs`.
/// `cull` leaves out the faces turned away. Leaf cards and leafsets have a face each way and tubes
/// are closed, so pictured parts leave theirs out; the rest are seen from both sides, as the old
/// client draws them.
fn pipeline(
    context: &Context<'_>,
    module: &wgpu::ShaderModule,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    [vs, fs]: [&str; 2],
    overlay: bool,
    cull: Option<wgpu::Face>,
) -> wgpu::RenderPipeline {
    // Ground pieces and marks lie on the surface beneath, or just in it, and win where they meet.
    let on_surface = vs == "vs_ground";
    let device = context.device;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("objects"),
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("objects"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ObjectVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x4, 2 => Float32x3, 8 => Float32x4, 9 => Float32, 10 => Float32x2,
                        14 => Uint32x3
                    ],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Copy>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &Copy::ATTRIBUTES,
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: overlay.then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // An overlay lies just off what it's over, toward the camera, which reversed depth
            // makes greater, and leaves the depth to it.
            depth_write_enabled: Some(!overlay),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: if overlay || on_surface {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                }
            } else {
                Default::default()
            },
        }),
        multisample: wgpu::MultisampleState {
            count: context.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: context.cache,
    })
}

impl ObjectPass {
    pub fn new(context: &Context<'_>, bake: SharedBake, paint: SharedPaint) -> ObjectPass {
        let device = context.device;
        let module = shader(context, "objects", SHADER);
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let ranges_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object colour ranges"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        // Barks repeat round and along their tubes.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("object picture"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let ground_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("objects' ground pieces"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let side = crate::slabs::surfaces::SIDE as u32;
        let floors = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("objects' floors"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: FLOOR_LAYERS,
            },
            mip_level_count: side.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let slopes_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("objects' slopes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let plain = [
            Some(context.frame_layout),
            None,
            Some(&ranges_layout),
            Some(&slopes_layout),
        ];
        let paint_layout = paint.lock().expect("the ground paint's lock").layout.clone();
        let grounded = [
            Some(context.frame_layout),
            Some(&ground_layout),
            Some(&ranges_layout),
            Some(&paint_layout),
        ];
        let pictured = [
            Some(context.frame_layout),
            Some(&picture_layout),
            Some(&ranges_layout),
            Some(&slopes_layout),
        ];
        ObjectPass {
            layers: [
                ["fs", "fs_fading"].map(|fs| pipeline(context, &module, &plain, ["vs", fs], false, None)),
                ["fs_pictured", "fs_pictured_fading"].map(|fs| {
                    pipeline(
                        context,
                        &module,
                        &pictured,
                        ["vs", fs],
                        false,
                        Some(wgpu::Face::Back),
                    )
                }),
                ["fs_overlay", "fs_overlay_fading"]
                    .map(|fs| pipeline(context, &module, &pictured, ["vs", fs], true, None)),
                ["fs_ground", "fs_ground_fading"]
                    .map(|fs| pipeline(context, &module, &grounded, ["vs_ground", fs], false, None)),
                ["fs_mark", "fs_mark_fading"]
                    .map(|fs| pipeline(context, &module, &grounded, ["vs_ground", fs], true, None)),
                ["fs_blend", "fs_blend_fading"].map(|fs| {
                    pipeline(
                        context,
                        &module,
                        &grounded,
                        ["vs_ground", fs],
                        true,
                        Some(wgpu::Face::Back),
                    )
                }),
                ["fs_blended_overlay", "fs_blended_overlay_fading"].map(|fs| {
                    pipeline(
                        context,
                        &module,
                        &pictured,
                        ["vs_blended_overlay", fs],
                        true,
                        Some(wgpu::Face::Back),
                    )
                }),
            ],
            ground_layout,
            ground_group: None,
            slopes_layout,
            slopes_group: None,
            bake,
            paint,
            paint_group: None,
            floors,
            ranges_group: ranges_group(device, &ranges_layout, &[]),
            ranges: Vec::new(),
            ranges_layout,
            crisp: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("object overlay"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                ..Default::default()
            }),
            picture_layout,
            sampler,
            worker: None,
            kinds: HashMap::new(),
            pictures: HashMap::new(),
            asked: HashSet::new(),
            tiles: HashMap::new(),
            drawn: Vec::new(),
            placed: Vec::new(),
            ghosts: Vec::new(),
            shown: shown_buffer(device, 1024),
            shown_kinds: Vec::new(),
            coming: 0,
            caves_key: 0,
            moving: SharedMoving::default(),
            marks: SharedMarks::default(),
        }
    }

    /// What it shares with the moving pass.
    /// The pass drawing its copies' marks, which goes after the ground's so they're laid over it.
    pub fn marks_pass(&self) -> ObjectMarks {
        ObjectMarks {
            draws: self.marks.clone(),
        }
    }

    /// Leaves what the marks' pass is to draw this frame.
    fn leave_marks(&self) {
        let layers = [
            Wears::Marks.layer(),
            Wears::Blended.layer(),
            Wears::BlendedOverlay(String::new()).layer(),
        ];
        let mut items = Vec::new();
        for (kind, copies) in &self.shown_kinds {
            for (fading, copies) in copies.iter().enumerate() {
                if copies.is_empty() {
                    continue;
                }
                for (wears, mesh, corners) in &self.kinds[kind].parts {
                    let Some(which) = layers.iter().position(|&l| l == wears.layer()) else {
                        continue;
                    };
                    let picture = match wears {
                        Wears::BlendedOverlay(key) => match self.pictures.get(key) {
                            Some(group) => Some(group.clone()),
                            None => continue,
                        },
                        _ => None,
                    };
                    items.push(((which, fading), mesh.clone(), *corners, copies.clone(), picture));
                }
            }
        }
        let mut marks = self.marks.lock().expect("the marks' lock");
        *marks = match (
            &self.ground_group,
            &self.paint_group,
            &self.slopes_group,
            items.is_empty(),
        ) {
            (Some(group), Some(paint), Some(slopes), false) => Some(MarkDraws {
                pipelines: layers.map(|l| self.layers[l].clone()),
                ground: group.clone(),
                paint: paint.clone(),
                ranges: self.ranges_group.clone(),
                slopes: slopes.clone(),
                shown: self.shown.clone(),
                items,
            }),
            _ => None,
        };
    }

    pub fn moving(&self) -> SharedMoving {
        self.moving.clone()
    }
}

/// The colour ranges `ranges` on the GPU, bound as the shader reads them.
fn ranges_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    ranges: &[GpuRange],
) -> wgpu::BindGroup {
    let one = [GpuRange::default()];
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("object colour ranges"),
        contents: bytemuck::cast_slice(if ranges.is_empty() { &one } else { ranges }),
        usage: wgpu::BufferUsages::STORAGE,
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("object colour ranges"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

impl ObjectPass {
    /// Draws the parts of layer `layer` of every copy that's steady, or with `fading` 1, that's
    /// fading.
    fn draw_layer(&self, layer: usize, fading: usize, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.layers[layer][fading]);
        pass.set_bind_group(2, &self.ranges_group, &[]);
        if layer < Wears::Ground.layer() {
            let Some(slopes) = &self.slopes_group else {
                return;
            };
            pass.set_bind_group(3, slopes, &[]);
        }
        pass.set_vertex_buffer(1, self.shown.slice(..));
        for (kind, copies) in &self.shown_kinds {
            let copies = &copies[fading];
            if copies.is_empty() {
                continue;
            }
            for (wears, mesh, corners) in &self.kinds[kind].parts {
                if wears.layer() != layer {
                    continue;
                }
                match wears {
                    Wears::Picture(key) | Wears::Overlay(key) | Wears::BlendedOverlay(key) => {
                        let Some(group) = self.pictures.get(key) else {
                            continue;
                        };
                        pass.set_bind_group(1, group, &[]);
                    }
                    Wears::Ground | Wears::Marks | Wears::Blended => {
                        let (Some(group), Some(paint)) = (&self.ground_group, &self.paint_group) else {
                            continue;
                        };
                        pass.set_bind_group(1, group, &[]);
                        pass.set_bind_group(3, paint, &[]);
                    }
                    Wears::Plain => {}
                }
                pass.set_vertex_buffer(0, mesh.slice(..));
                pass.draw(0..*corners, copies.clone());
            }
        }
    }

    /// Gathers each kind's copies in every tile drawn, those in caves lit by `caves`.
    fn gather(&mut self, caves: &[CaveShine]) {
        let mut all: std::collections::BTreeMap<&str, Vec<Copy>> = Default::default();
        for tile in &self.drawn {
            for (kind, copies) in self.tiles.get(tile).into_iter().flatten() {
                all.entry(kind)
                    .or_default()
                    .extend(copies.iter().map(|&copy| cave_lit(copy, caves)));
            }
        }
        self.placed = all
            .into_iter()
            .map(|(kind, copies)| (kind.to_string(), copies))
            .collect();
    }

    /// Puts the copies `camera` sees on the GPU. Most placed within reach are behind it, or are a
    /// whole tree or a lo-fi one where the other's drawn, and every one sent costs its corners.
    fn show(&mut self, gpu: &crate::Gpu, camera: &crate::Camera, reach_ft: f32) {
        let frustum = Frustum::of(camera.view_projection());
        let mut shown: Vec<Copy> = Vec::new();
        self.shown_kinds.clear();
        for (kind, copies) in self.placed.iter().chain(&self.ghosts) {
            let Some(GpuKind { extent, .. }) = self.kinds.get(kind) else {
                continue;
            };
            let start = shown.len() as u32;
            let mut going = Vec::new();
            for copy in copies {
                match shows(copy, extent, camera.at, &frustum, reach_ft) {
                    Some(Showing::Steady) => shown.push(*copy),
                    Some(Showing::Fading) => going.push(*copy),
                    None => {}
                }
            }
            let steady = shown.len() as u32;
            shown.append(&mut going);
            let end = shown.len() as u32;
            if end > start {
                self.shown_kinds
                    .push((kind.clone(), [start..steady, steady..end]));
            }
        }
        let bytes: &[u8] = bytemuck::cast_slice(&shown);
        if bytes.len() as u64 > self.shown.size() {
            self.shown = shown_buffer(&gpu.device, shown.len().next_power_of_two());
            self.ground_group = None;
            self.slopes_group = None;
        }
        if self.slopes_group.is_none() {
            self.slopes_group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("objects' slopes"),
                layout: &self.slopes_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.shown.as_entire_binding(),
                }],
            }));
        }
        gpu.queue.write_buffer(&self.shown, 0, bytes);
        if self.ground_group.is_none() {
            self.ground_group = self.ground_group(&gpu.device);
        }
    }

    /// What ground pieces read, bound, once the ground's pass has made its baked images.
    fn ground_group(&self, device: &wgpu::Device) -> Option<wgpu::BindGroup> {
        let bake = self.bake.lock().expect("the baked ground's lock").clone()?;
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("objects' ground pieces"),
            layout: &self.ground_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&bake.images),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&bake.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: bake.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.shown.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.floors.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..Default::default()
                        },
                    )),
                },
            ],
        }))
    }
}

/// A buffer with room for `copies` copies to show.
fn shown_buffer(device: &wgpu::Device, copies: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("objects shown"),
        size: (copies * std::mem::size_of::<Copy>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Each kind's copies on the GPU.
fn batches<'a>(device: &wgpu::Device, all: impl IntoIterator<Item = &'a KindCopies>) -> Vec<Batch> {
    all.into_iter()
        .map(|(kind, copies)| {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object copies"),
                contents: bytemuck::cast_slice(copies),
                usage: wgpu::BufferUsages::VERTEX,
            });
            (kind.to_string(), buffer, copies.len() as u32)
        })
        .collect()
}

/// `copy`, lit by `caves` if it's in one.
fn cave_lit(mut copy: Copy, caves: &[CaveShine]) -> Copy {
    let up = copy.cave.way[3];
    if up > 0.0 {
        let [x, y, z] = copy.foot.map(f64::from);
        copy.cave = CaveLit::at([x, y + f64::from(up), z], caves, up);
    }
    copy
}

/// How far (x, z) is from tile `tile`'s nearest edge, 0 inside it.
fn gap(tile: (i64, i64), x: f32, z: f32) -> f32 {
    let size = wanderdelve_ground::TILE_FT as f32;
    let (x0, z0) = (tile.0 as f32 * size, tile.1 as f32 * size);
    let near_x = x.clamp(x0, x0 + size);
    let near_z = z.clamp(z0, z0 + size);
    (near_x - x).hypot(near_z - z)
}

impl Pass for ObjectPass {
    fn name(&self) -> &'static str {
        "objects"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.coming = 0;
            self.drawn.clear();
            self.placed.clear();
            self.ghosts.clear();
            self.shown_kinds.clear();
            self.moving
                .lock()
                .expect("the moving pieces' lock")
                .batches
                .clear();
            return;
        };
        let fresh = !self
            .worker
            .as_ref()
            .is_some_and(|w| std::sync::Arc::ptr_eq(&w.source, source));
        if fresh {
            self.ranges.clear();
            let uploader = Uploader {
                device: prepare.gpu.device.clone(),
                queue: prepare.gpu.queue.clone(),
                layout: self.picture_layout.clone(),
                sampler: self.sampler.clone(),
                crisp: self.crisp.clone(),
                ranges: 0,
                floors: self.floors.clone(),
            };
            self.worker = Some(Worker::new(source.clone(), uploader));
            self.coming = 0;
            self.kinds.clear();
            self.pictures.clear();
            self.asked.clear();
            self.tiles.clear();
            self.placed.clear();
            self.ghosts.clear();
        }
        let worker = self.worker.as_ref().expect("just made");
        let device = &prepare.gpu.device;
        let mut changed = false;
        let mut ghosts_changed = fresh;
        let made: Vec<Uploaded> = worker.done.try_iter().collect();
        if fresh {
            *self.moving.lock().expect("the moving pieces' lock") = Moving {
                fresh: true,
                ..Default::default()
            };
        }
        let had_ranges = self.ranges.len();
        self.coming -= made.len();
        let timed = crate::timing::part("taking objects in");
        for mut made in made {
            self.moving
                .lock()
                .expect("the moving pieces' lock")
                .made
                .append(&mut made.moving);
            self.pictures.extend(made.pictures);
            self.ranges.append(&mut made.ranges);
            self.kinds.extend(made.kinds);
            if made.tile == GHOSTS {
                ghosts_changed = true;
                self.ghosts = made.copies;
                continue;
            }
            changed |= self.drawn.contains(&made.tile);
            self.tiles.insert(made.tile, made.copies);
        }
        if self.ranges.len() != had_ranges {
            self.ranges_group = ranges_group(device, &self.ranges_layout, &self.ranges);
        }
        drop(timed);
        let at = prepare.camera.at;
        self.tiles
            .retain(|&t, _| gap(t, at.x, at.z) <= LARGE_FT + KEEP_FT);
        self.asked.retain(|&t| gap(t, at.x, at.z) <= LARGE_FT + KEEP_FT);
        // Tiles changed beside one moves what stands on its edge, so they're made again too.
        for (tx, tz) in source.objects_changed() {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    self.asked.remove(&(tx + dx, tz + dz));
                }
            }
        }
        // A new source's ghosts are asked for once, as are any changed since.
        if source.ghosts_changed() || fresh {
            self.coming += usize::from(worker.ask.send(GHOSTS).is_ok());
        }
        let drawn = within(at.x, at.z, LARGE_FT);
        changed |= drawn != self.drawn;
        self.drawn = drawn;
        for &tile in &self.drawn {
            if self.asked.insert(tile) {
                self.coming += usize::from(worker.ask.send(tile).is_ok());
            }
        }
        // Copies in caves are lit again as the light through them changes.
        let (caves, caves_key) = prepare.caves_light;
        if caves_key != self.caves_key {
            self.caves_key = caves_key;
            changed |= self.drawn.iter().any(|t| {
                self.tiles
                    .get(t)
                    .into_iter()
                    .flatten()
                    .any(|(_, copies)| copies.iter().any(|c| c.cave.way[3] > 0.0))
            });
        }
        let timed = crate::timing::part("gathering objects");
        if changed {
            self.gather(caves);
        }
        if changed || ghosts_changed {
            self.moving.lock().expect("the moving pieces' lock").batches =
                batches(device, self.placed.iter().chain(&self.ghosts));
        }
        drop(timed);
        let _timed = crate::timing::part("choosing objects");
        self.show(prepare.gpu, prepare.camera, prepare.object_reach_ft);
        let mut paint = self.paint.lock().expect("the ground paint's lock");
        self.paint_group = paint.take(prepare.gpu, source.ground_textures(), prepare.behind);
        drop(paint);
        self.leave_marks();
    }

    fn busy(&self) -> bool {
        self.coming > 0
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        // The plain parts first, then those wearing pictures, then the see-through overlays over
        // them, so each pipeline is set once.
        for part in 0..self.parts().len() {
            self.draw_part(part, pass);
        }
        // The marks are drawn by their own pass, over the ground.
    }

    fn parts(&self) -> Vec<&'static str> {
        vec![
            "plain objects",
            "pictured objects",
            "object overlays",
            "objects' ground pieces",
        ]
    }

    fn draw_part(&self, part: usize, pass: &mut wgpu::RenderPass<'_>) {
        for fading in 0..2 {
            self.draw_layer(part, fading, pass);
        }
    }
}

#[cfg(test)]
#[path = "objects_ground_tests.rs"]
mod ground_tests;
