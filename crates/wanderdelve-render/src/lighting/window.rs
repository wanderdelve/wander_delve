//! The placed lights round the camera, as the shaders take them: the lights within ACTIVE_FT,
//! worked out as the old client's `lighting/lighting.js` does (findSources, merge), each seen
//! spot's light added in its channel, the areas' channels in a grid, and the ground's light in a
//! window of texels CELL_FT apart, a texel a ground corner, and the slab faces' light in an atlas.
//! Records are kept by light, so a light that stays is worked out once.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use std::sync::Arc;

use wanderdelve_ground::{
    CELL_FT, PLATE_FT, PreparedStructure, SLAB_REACH_FT, Slab, TILE_FT, place, prepare,
};

use super::air::{AIR_FT, AirLight, add_air, air_window};
use super::atlas::{Atlas, FaceLight, face_key, structure_face_key};
use super::cave_field::{CaveField, light_seeds};
use super::caves::{
    CaveAir, DAYLIGHT_COLOR, DAYLIGHT_STRENGTH, LAVA_LIGHT_COLOR, LAVA_LIGHT_STRENGTH, Mouth,
};
use super::channels::{AREA_FT, CHANNELS, Lit, assign_channels};
use super::crowding::Owner;
use super::ground::{Shining, TILE_CORNERS, TILE_SPOTS, TileLight, add_ground, byte, face_adds};
use super::palette::{Entry, Palette};
use super::records::{
    AirRecord, Blocker, Clear, FaceRecord, GroundRecord, LitStructure, Reach, Shade, air_record, never,
    record,
};
use super::sight::Sight;
use super::sources::{Motion, Source, fixture_sources, sources_of};
use crate::ground::tiles::{TileSource, within};
use crate::structures::build;
use crate::structures::faces::LightFace;

/// Lights this near the camera are worked out and drawn.
pub const ACTIVE_FT: f64 = 1100.0;
/// How far the camera goes before the lights are looked at again.
pub const LOOK_EVERY_FT: f64 = 64.0;
/// The area grid's areas a side, and the ground window's texels a side.
pub const GRID_AREAS: usize = 96;
pub const WINDOW_TEXELS: usize = 256;

/// What the shaders take: the palette's entries, the area grid from area (ax0, az0), two images
/// of four channels' palette entries each, and the ground's light from corner (i0, j0), two images
/// of four channels' amounts each.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub entries: Vec<Entry>,
    pub grid_at: (i64, i64),
    pub grid: [Vec<super::palette::Index>; 2],
    pub window_at: (i64, i64),
    pub window: [Vec<u8>; 2],
    pub atlas: Atlas,
    /// The air's light over the ground window's corners (air.rs), layer by layer.
    pub air: Vec<Vec<u8>>,
    /// How many lights shine.
    pub lights: usize,
    /// The glows of the lights in sight, and what could hide the near ones.
    pub halos: Vec<Halo>,
    pub sight: Arc<Sight>,
    /// The light through caves' air, from the lights in them and the day at their mouths, and a
    /// key that changes when it does.
    pub caves: Arc<Vec<CaveShine>>,
    pub caves_key: u64,
}

/// Glows this near the camera are drawn over everything, as much as their light's seen from it.
pub const NEAR_HALO_FT: f64 = 240.0;

/// A light's glow: where, its palette entry, how big across, as bright as its light up to a
/// lamp's, and for one near the camera, whether its light's seen from there.
#[derive(Debug, Clone, PartialEq)]
pub struct Halo {
    pub id: String,
    pub at: [f64; 3],
    pub palette: super::palette::Index,
    pub size: f64,
    pub bright: f64,
    pub near: bool,
    pub seen: bool,
}

/// Works out the lights near a place, keeping what it can from last time.
#[derive(Default)]
pub struct LightWork {
    palette: Palette,
    records: HashMap<String, Kept>,
    /// Structures as they're walked, by their id, made the first time one's near a light.
    prepared: HashMap<String, (Arc<PreparedStructure>, Arc<Vec<LightFace>>)>,
    channels: HashMap<String, usize>,
    /// The caves as the lights see them.
    caves: CaveAir,
    /// The day's light through each cave mouth's air, by the mouth's id.
    mouths: HashMap<String, Arc<CaveField>>,
}

/// What a light sees: on the ground, and on slab faces, by the faces' keys; and for one in a cave,
/// the light it spreads through the cave's air.
struct Kept {
    at: [f64; 3],
    radius: f64,
    ground: GroundRecord,
    air: AirRecord,
    faces: Vec<(u32, FaceRecord)>,
    field: Option<Arc<CaveField>>,
}

/// Light through a cave's air (cave_field.rs): its channel, how far and how strong.
#[derive(Debug, Clone)]
pub struct CaveShine {
    pub field: Arc<CaveField>,
    pub channel: usize,
    pub radius: f64,
    pub strength: f64,
}

/// A light's id: where it is, how far it reaches, its settings and its strength.
fn id_of(s: &Source) -> String {
    format!("{:?}:{}:{}:{}", s.at, s.radius, s.key(), s.strength)
}

impl LightWork {
    /// Forgets what the lights that reach any of `tiles`, or anything that could shade them there,
    /// shine on, since it's changed.
    pub fn forget(&mut self, tiles: &[(i64, i64)]) {
        self.caves.lakes.forget(tiles);
        let off = |v: f64, t: i64| {
            let low = t as f64 * TILE_FT;
            (low - v).max(v - low - TILE_FT).max(0.0)
        };
        self.records.retain(|_, k| {
            let reach = k.radius + SHADE_REACH_FT;
            !tiles
                .iter()
                .any(|&(tx, tz)| off(k.at[0], tx).hypot(off(k.at[2], tz)) <= reach)
        });
    }

    /// The placed lights near (x, z) from `source`, all that shine, as the shaders take them.
    pub fn work(&mut self, source: &dyn TileSource, x: f64, z: f64) -> Shown {
        let mut sources = sources_within(source, x, z, ACTIVE_FT, &mut self.caves, true);
        // Where lights of more kinds meet than can be kept apart, the nearest keep theirs.
        let away = |s: &Source| (s.at[0] - x).hypot(s.at[2] - z);
        sources.sort_by(|a, b| away(a).total_cmp(&away(b)));
        let plates = plates_round(&sources);
        let slabs = slabs_on(source, &plates);
        let structures = self.structures_on(source, &plates);
        let shades = shades_round(source, &sources);
        let blockers: Vec<&dyn Blocker> = slabs
            .iter()
            .map(|(_, _, s)| s as &dyn Blocker)
            .chain(structures.iter().map(|s| s as &dyn Blocker))
            .chain(shades.iter().map(|s| s as &dyn Blocker))
            .collect();
        let height_at = |x: f64, z: f64| source.ground_height(x, z);
        let ids: Vec<String> = sources.iter().map(id_of).collect();
        let keep: HashSet<&String> = ids.iter().collect();
        self.records.retain(|id, _| keep.contains(id));
        let caves = RefCell::new(std::mem::take(&mut self.caves));
        let in_cave = |x: f64, y: f64, z: f64| caves.borrow_mut().in_cave(source, [x, y, z]);
        let mut air_of = |ci: i64, cj: i64, c: i64| caves.borrow_mut().air(source, ci, cj, c);
        for (s, id) in sources.iter().zip(&ids) {
            if self.records.contains_key(id) {
                continue;
            }
            let reach = Reach {
                at: s.at,
                radius: s.radius,
            };
            // A light in a cave spreads through its air, and reaches the surface only out of a
            // mouth, by lines that may pass through cave air under the ground.
            let field = in_cave(s.at[0], s.at[1], s.at[2])
                .then(|| Arc::new(CaveField::new(&light_seeds(s.at), s.radius, &mut air_of)));
            let clear: Clear<'_> = if field.is_some() { &in_cave } else { &never };
            if field.as_ref().is_some_and(|f| !f.reaches_open) {
                self.records.insert(
                    id.clone(),
                    Kept {
                        at: s.at,
                        radius: s.radius,
                        ground: GroundRecord::none(),
                        air: AirRecord::none(),
                        faces: Vec::new(),
                        field,
                    },
                );
                continue;
            }
            self.records.insert(id.clone(), {
                let seen = record(reach, &blockers, &height_at, clear);
                let faces = seen
                    .faces
                    .into_iter()
                    .map(|f| {
                        let key = match slabs.get(f.blocker) {
                            Some((plate, index, _)) => face_key(*plate, *index, f.face.id),
                            None => {
                                structure_face_key(&structures[f.blocker - slabs.len()].placed.id, f.face.id)
                            }
                        };
                        (key, f)
                    })
                    .collect();
                Kept {
                    at: s.at,
                    radius: s.radius,
                    ground: seen.ground,
                    air: air_record(reach, &blockers, &height_at, clear, &AIR_FT),
                    faces,
                    field,
                }
            });
        }
        // The day through each cave mouth near, shining with the day, and each lava pool's glow.
        let (mouths, days) = spreads(&mut caves.borrow_mut(), source, x, z, ACTIVE_FT);
        let mouth_ids: Vec<String> = mouths.iter().zip(&days).map(|(m, s)| spread_id(m, s)).collect();
        self.mouths.retain(|id, _| mouth_ids.contains(id));
        for (m, id) in mouths.iter().zip(&mouth_ids) {
            if !self.mouths.contains_key(id) {
                let field = CaveField::new(&m.seeds, m.radius, &mut air_of);
                self.mouths.insert(id.clone(), Arc::new(field));
            }
        }
        self.caves = caves.into_inner();
        let reaches = sources
            .iter()
            .map(|_| None)
            .chain(mouths.iter().map(|m| Some(m.reach)));
        let lits: Vec<Lit> = sources
            .iter()
            .chain(&days)
            .zip(ids.iter().chain(&mouth_ids))
            .zip(reaches)
            .map(|((s, id), reach)| {
                let entry = self.palette.entry_of(s);
                Lit {
                    id: id.clone(),
                    at: s.at,
                    radius: s.radius,
                    reach,
                    strength: s.strength,
                    palette: entry.index,
                    color: entry.color,
                }
            })
            .collect();
        let colors: HashMap<super::palette::Index, [f64; 3]> =
            self.palette.entries().map(|e| (e.index, e.color)).collect();
        let channels = assign_channels(&lits, &|p| colors.get(&p).copied(), &self.channels);
        // The light through caves' air, and a key that changes with which lights and channels.
        let mut cave_shine = Vec::new();
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for (k, id) in ids.iter().chain(&mouth_ids).enumerate() {
            let (field, s) = match k.checked_sub(ids.len()) {
                None => (self.records[id].field.clone(), &sources[k]),
                Some(m) => (self.mouths.get(id).cloned(), &days[m]),
            };
            if let Some(field) = field {
                (id, channels.channel[k]).hash(&mut hash);
                cave_shine.push(CaveShine {
                    field,
                    channel: channels.channel[k],
                    radius: s.radius,
                    strength: s.strength,
                });
            }
        }
        let caves_key = hash.finish();
        self.channels = ids
            .iter()
            .chain(&mouth_ids)
            .zip(channels.channel.iter().zip(&channels.borrowed))
            .filter(|(_, (_, borrowed))| !**borrowed)
            .map(|(id, (c, _))| (id.clone(), *c))
            .collect();
        let mut tiles = TileLight::new();
        let mut faces: HashMap<u32, FaceLight> = HashMap::new();
        let mut air = AirLight::new();
        for ((s, id), &channel) in sources.iter().zip(&ids).zip(&channels.channel) {
            let light = Shining {
                at: s.at,
                radius: s.radius,
                strength: s.strength,
                channel,
            };
            let kept = &self.records[id];
            add_ground(light, &kept.ground, &height_at, &mut tiles);
            add_air(light, &kept.air, &height_at, &mut air);
            for (key, face) in &kept.faces {
                let (nu, nv) = (face.face.nu, face.face.nv);
                let lit = faces.entry(*key).or_insert_with(|| FaceLight {
                    key: *key,
                    nu,
                    nv,
                    values: vec![[0.0; CHANNELS]; nu * nv],
                });
                for (spot, add) in face_adds(s.at, s.radius, s.strength, face) {
                    lit.values[spot][channel] += add;
                }
            }
        }
        let grid_at = (
            ((x - GRID_AREAS as f64 * AREA_FT / 2.0) / AREA_FT).floor() as i64,
            ((z - GRID_AREAS as f64 * AREA_FT / 2.0) / AREA_FT).floor() as i64,
        );
        let mut grid = [
            vec![0; GRID_AREAS * GRID_AREAS * 4],
            vec![0; GRID_AREAS * GRID_AREAS * 4],
        ];
        for (&(ax, az), entries) in &channels.areas {
            let (gx, gz) = (ax - grid_at.0, az - grid_at.1);
            if !(0..GRID_AREAS as i64).contains(&gx) || !(0..GRID_AREAS as i64).contains(&gz) {
                continue;
            }
            let at = (gz as usize * GRID_AREAS + gx as usize) * 4;
            grid[0][at..at + 4].copy_from_slice(&entries[..4]);
            grid[1][at..at + 4].copy_from_slice(&entries[4..]);
        }
        let half = (WINDOW_TEXELS / 2) as f64 * CELL_FT;
        let snap = LOOK_EVERY_FT / CELL_FT;
        let window_at = (
            (((x - half) / CELL_FT / snap).floor() * snap) as i64,
            (((z - half) / CELL_FT / snap).floor() * snap) as i64,
        );
        Shown {
            entries: self.palette.entries().cloned().collect(),
            grid_at,
            grid,
            window_at,
            window: window_of(&tiles, window_at),
            atlas: Atlas::pack(faces.into_values().collect()),
            air: air_window(&air, window_at, WINDOW_TEXELS),
            lights: sources.len(),
            halos: Vec::new(),
            sight: Arc::default(),
            caves: Arc::new(cave_shine),
            caves_key,
        }
    }
}

/// The day through cave mouth `m`, as a light.
pub(super) fn daylight(m: &Mouth) -> Source {
    Source {
        at: m.at,
        radius: m.radius,
        strength: DAYLIGHT_STRENGTH,
        color: DAYLIGHT_COLOR.into(),
        motion: Motion::Day,
        night: false,
        variant: 0,
    }
}

/// A lava pool's glow (`glow`, from `caves.glows`) as a light, lighting as `light` says.
pub(super) fn lava_light(glow: &Mouth, light: &wanderdelve_ground::cave_pools::PoolLight) -> Source {
    Source {
        at: glow.at,
        radius: glow.radius,
        strength: LAVA_LIGHT_STRENGTH * light.strength,
        color: LAVA_LIGHT_COLOR.into(),
        motion: if light.steady {
            Motion::Steady
        } else {
            Motion::Shift
        },
        night: false,
        variant: 0,
    }
}

/// The lights that spread through cave air from many seeds, within `reach` of (x, z): the day at
/// each cave mouth and each lava pool's glow, and each as a light.
pub(super) fn spreads(
    caves: &mut CaveAir,
    source: &dyn TileSource,
    x: f64,
    z: f64,
    reach: f64,
) -> (Vec<Mouth>, Vec<Source>) {
    let mouths = caves.mouths(source, x, z, reach);
    let glows = caves.glows(source, x, z, reach);
    let lights = mouths
        .iter()
        .map(daylight)
        .chain(glows.iter().map(|(g, l)| lava_light(g, l)))
        .collect();
    (
        mouths
            .into_iter()
            .chain(glows.into_iter().map(|(g, _)| g))
            .collect(),
        lights,
    )
}

/// A spread's id, by its first column, its size and its light.
fn spread_id(m: &Mouth, s: &Source) -> String {
    let kind = if s.motion == Motion::Day { "mouth" } else { "glow" };
    format!("{kind}:{},{}:{}", m.first.0, m.first.1, m.columns)
}

/// The placed lights within `reach` of (x, z), with the light glowing pieces cast where `glows`.
fn sources_within(
    source: &dyn TileSource,
    x: f64,
    z: f64,
    reach: f64,
    caves: &mut CaveAir,
    glows: bool,
) -> Vec<Source> {
    let mut sources = Vec::new();
    each_source(source, x, z, reach, caves, &mut |s, owner| {
        if glows || !matches!(owner, Owner::Glow(_)) {
            sources.push(s);
        }
    });
    sources
}

/// Gives `each` the placed lights within `reach` of (x, z), and what each belongs to: lit objects',
/// and structures' light fixtures. Those in caves, which the day never reaches, shine by day too.
pub(super) fn each_source(
    source: &dyn TileSource,
    x: f64,
    z: f64,
    reach: f64,
    caves: &mut CaveAir,
    each: &mut dyn FnMut(Source, Owner),
) {
    let lakes = caves.lakes.lights(source, x, z, reach);
    let mut give = |mut s: Source, owner: Owner| {
        if (s.at[0] - x).hypot(s.at[2] - z) >= reach {
            return;
        }
        if s.night && caves.in_cave(source, s.at) {
            s.night = false;
        }
        each(s, owner);
    };
    for (tx, tz) in within(x as f32, z as f32, reach as f32) {
        for object in source.placed_objects(tx, tz) {
            let Some(recipe) = source.object_recipe(&object.kind) else {
                continue;
            };
            if let Some(light) = &recipe.light {
                for s in sources_of(&object, light, 1.0) {
                    give(s, Owner::Object(&object.kind));
                }
            } else if let Some(glow) = recipe.glow_light() {
                for s in sources_of(&object, &glow, 1.0) {
                    give(s, Owner::Glow(&object.kind));
                }
            }
        }
    }
    for s in lakes {
        give(s, Owner::Glow("lava"));
    }
    let plate = |v: f64| (v / PLATE_FT).floor() as i64;
    let mut seen = HashSet::new();
    for pz in plate(z - reach)..=plate(z + reach) {
        for px in plate(x - reach)..=plate(x + reach) {
            // Each placement once.
            for (placement, structure) in source.plate_structures(px, pz) {
                if seen.insert(placement.id.clone()) {
                    for s in fixture_sources(&placement, &structure, 1.0) {
                        give(s, Owner::Structure(&placement.id));
                    }
                }
            }
        }
    }
}

impl LightWork {
    /// The structures placed on `plates`, each once, as they stand.
    fn structures_on(&mut self, source: &dyn TileSource, plates: &[(i64, i64)]) -> Vec<LitStructure> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for &(px, pz) in plates {
            for (placement, structure) in source.plate_structures(px, pz) {
                if !seen.insert(placement.id.clone()) {
                    continue;
                }
                let (prepared, faces) = self
                    .prepared
                    .entry(placement.structure.clone())
                    .or_insert_with(|| {
                        (
                            Arc::new(prepare(&structure)),
                            Arc::new(build(&structure, &|kind| source.object_recipe(kind)).lights),
                        )
                    })
                    .clone();
                let mut placed = place(prepared, placement.at, placement.turn);
                placed.id = placement.id.clone();
                out.push(LitStructure {
                    placed,
                    at: placement.at,
                    turn: placement.turn,
                    faces,
                });
            }
        }
        out
    }
}

/// How far past a light's reach trees and objects are looked for, to find any that could stand in
/// its way.
const SHADE_REACH_FT: f64 = 32.0;

/// The trees and objects that cast shade near the lights, each once: within a light's reach of it
/// but for their own footprint's.
fn shades_round(source: &dyn TileSource, sources: &[Source]) -> Vec<Shade> {
    let mut tiles = HashSet::new();
    for s in sources {
        tiles.extend(within(
            s.at[0] as f32,
            s.at[2] as f32,
            (s.radius + SHADE_REACH_FT) as f32,
        ));
    }
    let mut tiles: Vec<_> = tiles.into_iter().collect();
    tiles.sort_unstable();
    let mut out = Vec::new();
    for (tx, tz) in tiles {
        for thing in source.tile_things(tx, tz) {
            if source
                .object_recipe(&thing.kind)
                .is_some_and(|r| r.blocks_sight == Some(false))
            {
                continue;
            }
            let Some(shade) = Shade::of(thing) else { continue };
            let (x, z) = (shade.0.thing.x, shade.0.thing.z);
            if sources
                .iter()
                .any(|s| (s.at[0] - x).hypot(s.at[2] - z) < s.radius + shade.reach())
            {
                out.push(shade);
            }
        }
    }
    out
}

impl LightWork {
    /// The glows of the lights within `sight` of the camera at `eye`, as the old client's
    /// `lighting/lighting.js` has them (splitHalos): those within NEAR_HALO_FT seen or not by a
    /// line from their light, past slabs, structures and the ground. And the near lights and what
    /// could hide them, to look again as the camera moves.
    pub fn halos(&mut self, source: &dyn TileSource, eye: [f64; 3], sight: f64) -> (Vec<Halo>, Sight) {
        // Glowing pieces show already, with no glow of a lamp round them.
        let sources = sources_within(source, eye[0], eye[2], sight, &mut self.caves, false);
        let near = |s: &Source| distance3(s.at, eye) < NEAR_HALO_FT;
        let plates = if sources.iter().any(near) {
            plates_round(&[Source {
                at: eye,
                radius: NEAR_HALO_FT,
                strength: 0.0,
                color: String::new(),
                motion: Default::default(),
                night: false,
                variant: 0,
            }])
        } else {
            Vec::new()
        };
        let hiding = Sight {
            lights: sources
                .iter()
                .enumerate()
                .filter(|(_, s)| near(s))
                .map(|(k, s)| (k, s.at))
                .collect(),
            slabs: slabs_on(source, &plates).into_iter().map(|(_, _, s)| s).collect(),
            structures: self.structures_on(source, &plates),
        };
        let mut halos: Vec<Halo> = sources
            .iter()
            .map(|s| Halo {
                id: id_of(s),
                at: s.at,
                palette: self.palette.entry_of(s).index,
                size: (s.radius * 0.28).max(5.0),
                bright: s.strength.min(1.0),
                near: near(s),
                seen: false,
            })
            .collect();
        hiding.mark(&hiding.seen(source, eye), &mut halos);
        (halos, hiding)
    }

    /// The palette's entries as they are.
    pub fn entries(&self) -> Vec<Entry> {
        self.palette.entries().cloned().collect()
    }
}

fn distance3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The plates the lights can reach, with slabs' own reach.
fn plates_round(sources: &[Source]) -> Vec<(i64, i64)> {
    let mut plates = HashSet::new();
    for s in sources {
        let reach = s.radius + SLAB_REACH_FT;
        let plate = |v: f64| (v / PLATE_FT).floor() as i64;
        for pz in plate(s.at[2] - reach)..=plate(s.at[2] + reach) {
            for px in plate(s.at[0] - reach)..=plate(s.at[0] + reach) {
                plates.insert((px, pz));
            }
        }
    }
    let mut plates: Vec<_> = plates.into_iter().collect();
    plates.sort_unstable();
    plates
}

/// The slabs on `plates`, each with its plate and its place among the plate's.
fn slabs_on(source: &dyn TileSource, plates: &[(i64, i64)]) -> Vec<((i64, i64), usize, Slab)> {
    plates
        .iter()
        .copied()
        .flat_map(|(px, pz)| {
            source
                .plate_slabs(px, pz)
                .into_iter()
                .enumerate()
                .map(move |(index, slab)| ((px, pz), index, slab))
        })
        .collect()
}

/// The ground's light in the window from corner `at`, as two images of four channels each.
fn window_of(tiles: &TileLight, at: (i64, i64)) -> [Vec<u8>; 2] {
    let n = WINDOW_TEXELS;
    let mut out = [vec![0u8; n * n * 4], vec![0u8; n * n * 4]];
    for (&(tx, tz), values) in tiles {
        for cj in 0..TILE_CORNERS {
            for ci in 0..TILE_CORNERS {
                let (gi, gj) = (tx * TILE_SPOTS + ci as i64, tz * TILE_SPOTS + cj as i64);
                let (wi, wj) = (gi - at.0, gj - at.1);
                if !(0..n as i64).contains(&wi) || !(0..n as i64).contains(&wj) {
                    continue;
                }
                let from = (cj * TILE_CORNERS + ci) * CHANNELS;
                let to = (wj as usize * n + wi as usize) * 4;
                for c in 0..CHANNELS {
                    // A corner on a tile's edge is in both tiles, the same.
                    out[c >> 2][to + (c & 3)] = byte(values[from + c]);
                }
            }
        }
    }
    out
}
