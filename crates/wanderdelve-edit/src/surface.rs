//! The Land's biomes as the editor changes them: painting biomes on squares, its climates and
//! their picks, and working its cells' terrain out again from them, each with undo.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Value, json};
use wanderdelve_ground::biome_assets::{BiomeAsset, biome_assets};
use wanderdelve_source::PackageSet;
use wanderdelve_source::edit::{SQUARE_CELLS, Square};
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::{Land, UNPAINTED};

use crate::Editing;
use crate::biomes::bake::{Automatic, bake};
use crate::biomes::climate::{Area, Climate};
use crate::biomes::kinds::Kind;
use crate::biomes::land as kept;
use crate::biomes::paint::{Only, Shape};
use crate::biomes::seeds::{BY_GROUND, PAINTED, SeedMap};

/// What the editor knows of the Land's biomes.
#[derive(Debug, Default)]
pub struct Surface {
    /// The Land's `biomes.json`: the biomes its cells keep, by place.
    pub(crate) list: Vec<Option<String>>,
    /// Every biome its packages have.
    pub(crate) assets: Vec<BiomeAsset>,
    /// Whether the list's changed since it was read or saved.
    listed: bool,
    /// The tiles whose cells the stroke being made has to work out again when it ends.
    pending: Option<(Tile, Tile)>,
    /// The biomes the cells' terrains name, as drawing takes them, while the list's unchanged.
    table: Option<std::sync::Arc<wanderdelve_ground::Biomes>>,
    /// The packages read, and their objects as filling with scatters knows them, once read.
    pub(crate) set: Option<PackageSet>,
    pub(crate) objects: Option<std::sync::Arc<crate::growing::Objects>>,
}

/// A tile, (tx, tz).
type Tile = (i64, i64);

impl Surface {
    /// What checking a copy of the Land asks of it.
    pub(crate) fn for_checks(&self) -> Surface {
        Surface {
            list: self.list.clone(),
            assets: self.assets.clone(),
            set: self.set.clone(),
            objects: self.objects.clone(),
            ..Surface::default()
        }
    }
}

impl Editing {
    /// Reads the biomes the package is played among, from the installed packages in folders
    /// `packages`, and its Land's list, and picks a biome for each climate and kind of ground
    /// that has none. A Land listing no biomes has its cells worked out.
    pub fn read_biomes(&mut self, packages: &[PathBuf]) -> Result<(), String> {
        let set = PackageSet::among(&self.folder, packages).map_err(|e| e.to_string())?;
        let assets = biome_assets(&set)?;
        let folder = Folder::open(&self.folder).map_err(|e| e.to_string())?;
        let path = format!("lands/{}/biomes.json", self.land);
        let list = match folder.read(&path).map_err(|e| e.to_string())? {
            Some(bytes) => {
                let value: Value = serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?;
                serde_json::from_value(value["biomes"].clone()).map_err(|e| format!("{path}: {e}"))?
            }
            None => Vec::new(),
        };
        let key = self.land.clone();
        kept::pick_missing(&mut self.land_mut().settings, &key, &assets);
        let unlisted = list.is_empty();
        self.surface = Some(Surface {
            list,
            assets,
            listed: false,
            pending: None,
            table: None,
            set: Some(set),
            objects: None,
        });
        // A Land listing no biomes has cells that name none, so they're worked out from the start,
        // outside undo.
        if unlisted {
            self.end_stroke();
            self.bake_biomes()?;
            self.stroke = None;
        }
        // Other packages' structures can be read now, and wear their looks.
        self.plans = crate::building::Plans::default();
        self.show_structures();
        // And other packages' cave themes.
        self.show_caves();
        Ok(())
    }

    fn land_mut(&mut self) -> &mut Land {
        self.package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited")
    }

    pub(crate) fn land_ref(&self) -> &Land {
        &self.package.lands[&self.land]
    }

    pub(crate) fn surface(&mut self) -> Result<&mut Surface, String> {
        self.surface
            .as_mut()
            .ok_or_else(|| "the biomes haven't been read".to_string())
    }

    /// The biomes the package is played among, by name.
    pub fn biome_names(&self) -> Vec<String> {
        let assets = self.surface.as_ref().map(|s| &s.assets[..]).unwrap_or_default();
        assets.iter().map(|a| a.name.clone()).collect()
    }

    /// The table of the Land's biomes, as drawing takes it, and how many it lists, which grows as
    /// biomes are painted that it hadn't; None till the biomes are read.
    pub fn biome_table(&self) -> Option<(wanderdelve_ground::Biomes, usize)> {
        let surface = self.surface.as_ref()?;
        let table =
            wanderdelve_ground::biome_assets::palette_biomes(&surface.list, self.slug(), &surface.assets).0;
        Some((table, surface.list.len()))
    }

    /// The biomes the cells' terrains name, as drawing takes them; kept till the list changes.
    pub(crate) fn drawn_biomes(&mut self) -> Result<std::sync::Arc<wanderdelve_ground::Biomes>, String> {
        if let Some(table) = &self.surface()?.table {
            return Ok(table.clone());
        }
        let (table, _) = self.biome_table().expect("the biomes are read");
        let table = std::sync::Arc::new(table);
        self.surface()?.table = Some(table.clone());
        Ok(table)
    }

    /// The looks the biome of the cell at (x, z) gives its kinds of ground, by name, in the order
    /// its definition gives them; none where it's not known.
    pub fn biome_looks(&self, x: f64, z: f64) -> Vec<String> {
        let Some(surface) = &self.surface else {
            return Vec::new();
        };
        let cell = ((x / 8.0).floor() as i64, (z / 8.0).floor() as i64);
        let Some(code) = self.terrain.read(|g| g.terrain(cell.0, cell.1)) else {
            return Vec::new();
        };
        let Some(Some(name)) = surface.list.get(usize::from(code / 16)) else {
            return Vec::new();
        };
        let Some(asset) = surface.assets.iter().find(|a| &a.name == name) else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        let classes = asset.definition.get("ground").and_then(Value::as_object);
        for class in classes.into_iter().flat_map(|c| c.values()) {
            for key in ["look", "patch"] {
                if let Some(look) = class.get(key).and_then(Value::as_str)
                    && !out.iter().any(|l| l == look)
                {
                    out.push(look.to_string());
                }
            }
        }
        out
    }

    /// How many biomes the Land lists, which grows as biomes are painted that it hadn't.
    pub fn biomes_listed(&self) -> usize {
        self.surface.as_ref().map_or(0, |s| s.list.len())
    }

    /// Whether the biome cells of terrain `code` have is one for wet ground, by its tags.
    pub(crate) fn is_wet_biome(&self, code: u16) -> bool {
        self.surface.as_ref().is_some_and(|surface| {
            let name = surface.list.get(usize::from(code / 16)).cloned().flatten();
            let asset = surface.assets.iter().find(|a| Some(&a.name) == name.as_ref());
            let tags = asset.and_then(|a| a.definition.get("tags")?.as_array());
            tags.is_some_and(|t| t.iter().any(|t| t == Kind::Wet.name()))
        })
    }

    /// The biomes that fit `climate` and `kind`, by name.
    pub fn fitting_biomes(&self, climate: Climate, kind: Kind) -> Vec<String> {
        let assets = self.surface.as_ref().map(|s| &s.assets[..]).unwrap_or_default();
        kept::fitting(assets, climate, kind)
            .into_iter()
            .map(String::from)
            .collect()
    }

    /// Biome `name`'s terrain code, its sparse ground's if `sparse`, putting it on the Land's list
    /// if it isn't.
    pub fn biome_code(&mut self, name: &str, sparse: bool) -> Result<u16, String> {
        let surface = self.surface()?;
        let Some(asset) = surface.assets.iter().find(|a| a.name == name) else {
            return Err(format!("no package here has biome {name}"));
        };
        let sub = if sparse {
            let subs = asset.definition.get("subBiomes").and_then(Value::as_array);
            let id = subs.into_iter().flatten().find_map(|s| {
                (s.get("name").and_then(Value::as_str) == Some("sparse")).then(|| s.get("id")?.as_u64())?
            });
            id.ok_or_else(|| format!("{name} has no sparse ground"))? as u16
        } else {
            0
        };
        let place = match surface.list.iter().position(|n| n.as_deref() == Some(name)) {
            Some(p) => p,
            None => {
                surface.list.push(Some(name.to_string()));
                surface.table = None;
                surface.listed = true;
                surface.list.len() - 1
            }
        };
        Ok((place * 16) as u16 + sub)
    }

    /// What ground nobody painted takes, as the Land has it now.
    pub fn automatic(&mut self) -> Result<Automatic, String> {
        let land = &self.package.lands[&self.land];
        let surface = self.surface.as_mut().ok_or("the biomes haven't been read")?;
        let before = surface.list.len();
        let auto = kept::automatic(&land.settings, &land.records, &mut surface.list, &surface.assets);
        surface.listed |= surface.list.len() != before;
        Ok(auto)
    }

    /// Paints biome `biome` on the squares `shape` covers that `only` allows, or, for None, takes
    /// away what's painted there, as part of the stroke being made, and works the cells round
    /// them out again. How many squares it painted.
    pub fn paint_biome(
        &mut self,
        shape: &Shape,
        only: &Only,
        biome: Option<(&str, bool)>,
    ) -> Result<usize, String> {
        let painted = self.paint_biome_later(shape, only, biome)?;
        self.bake_pending()?;
        Ok(painted)
    }

    /// As `paint_biome`, but the cells round the squares are worked out when the stroke ends, so
    /// a brush can paint as it moves.
    pub fn paint_biome_later(
        &mut self,
        shape: &Shape,
        only: &Only,
        biome: Option<(&str, bool)>,
    ) -> Result<usize, String> {
        let squares = self.terrain.read(|ground| shape.squares(ground, only))?;
        let code = match biome {
            Some((name, sparse)) => self.biome_code(name, sparse)?,
            None => UNPAINTED,
        };
        let stroke = self.stroke.get_or_insert_with(Default::default);
        self.terrain.edit(|ground| {
            let mut changed = Vec::new();
            for &(sx, sz) in &squares {
                if ground.seed(sx, sz) != Some(code) && stroke.set_seed(ground, (sx, sz), code) {
                    changed.push((sx * SQUARE_CELLS, sz * SQUARE_CELLS));
                }
            }
            changed
        });
        if let Some((from, to)) = reached(&squares) {
            let surface = self.surface()?;
            surface.pending = Some(match surface.pending {
                Some((a, b)) => ((a.0.min(from.0), a.1.min(from.1)), (b.0.max(to.0), b.1.max(to.1))),
                None => (from, to),
            });
        }
        Ok(squares.len())
    }

    /// Works out the cells round the squares painted since they were last worked out.
    fn bake_pending(&mut self) -> Result<(), String> {
        let Some((from, to)) = self.surface()?.pending.take() else {
            return Ok(());
        };
        let auto = self.automatic()?;
        self.bake_tiles(&auto, from, to);
        Ok(())
    }

    /// Works out again the cells round where the stroke being made shaped the ground, as part of
    /// it, when the biomes have been read.
    pub(crate) fn follow_ground(&mut self) {
        if self.surface.is_none() || self.bake_pending().is_err() {
            return;
        }
        let Some((from, to)) = self.stroke.as_ref().and_then(|s| s.shaped()) else {
            return;
        };
        let Ok(auto) = self.automatic() else {
            return;
        };
        let reach = SeedMap::new(|_, _| 0, BY_GROUND, auto.widths.clone()).reach() + 64.0;
        let tile = |corner: i64, by: f64| {
            ((corner as f64 * wanderdelve_ground::CELL_FT + by) / wanderdelve_ground::TILE_FT).floor() as i64
        };
        let first = (tile(from.0, -reach), tile(from.1, -reach));
        let last = (tile(to.0, reach) + 1, tile(to.1, reach) + 1);
        self.bake_tiles(&auto, first, last);
    }

    /// Works out again the terrain of every cell of the Land, as part of the stroke being made.
    /// How many cells changed.
    pub fn bake_biomes(&mut self) -> Result<usize, String> {
        Ok(self.bake_every_biome()?.len())
    }

    /// The same, giving the cells that changed.
    pub fn bake_every_biome(&mut self) -> Result<Vec<(i64, i64)>, String> {
        let auto = self.automatic()?;
        let chunks: Vec<(i32, i32)> = self.terrain.read(|g| g.chunks().collect());
        let tiles = (wanderdelve_source::grid::CELLS / wanderdelve_ground::TILE_CELLS) as i64;
        let mut changed = Vec::new();
        for (cx, cz) in chunks {
            let from = (i64::from(cx) * tiles, i64::from(cz) * tiles);
            changed.extend(self.bake_tiles_where(&auto, from, (from.0 + tiles, from.1 + tiles), &|_| true));
        }
        Ok(changed)
    }

    /// How many of `cells` are in each of the Land's zones, by id, those with any, and how many
    /// are in none.
    pub fn cells_by_zone(&self, cells: &[(i64, i64)]) -> (BTreeMap<String, usize>, usize) {
        let zones = self.zones();
        let cell = wanderdelve_ground::CELL_FT;
        let (mut by, mut outside) = (BTreeMap::new(), 0);
        for &(gx, gz) in cells {
            let at = [(gx as f64 + 0.5) * cell, (gz as f64 + 0.5) * cell];
            match zones
                .iter()
                .find(|z| z.points.len() >= 3 && crate::outlines::inside(&z.points, at))
            {
                Some(z) => *by.entry(z.id.clone()).or_insert(0) += 1,
                None => outside += 1,
            }
        }
        (by, outside)
    }

    /// Works out again the terrain of the cells inside zone `id`'s outline, as part of the stroke
    /// being made, dithered into the old terrain across its edge (`bake_outline_biomes`). How
    /// many cells changed.
    pub fn bake_zone_biomes(&mut self, id: &str) -> Result<usize, String> {
        let outline = self.zone(id)?.points;
        if outline.len() < 3 {
            return Err(format!("zone {id} has no outline"));
        }
        self.bake_outline_biomes(&outline)
    }

    /// The same for area `id`.
    pub fn bake_area_biomes(&mut self, id: &str) -> Result<usize, String> {
        let outline = self.area(id)?.points;
        if outline.len() < 3 {
            return Err(format!("area {id} has no outline"));
        }
        self.bake_outline_biomes(&outline)
    }

    /// Works out again the terrain of the cells inside `outline`, leaving the ground round it as
    /// it is. Across its edge, from EDGE_FT inside to EDGE_FT outside, fresh cells thin out and
    /// the old show through, dithered, so the two meet without a straight line.
    fn bake_outline_biomes(&mut self, outline: &[[f64; 2]]) -> Result<usize, String> {
        let auto = self.automatic()?;
        let tile = |ft: f64| (ft / wanderdelve_ground::TILE_FT).floor() as i64;
        let (mut from, mut to) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
        for [x, z] in outline {
            (from.0, from.1) = (from.0.min(tile(x - EDGE_FT)), from.1.min(tile(z - EDGE_FT)));
            (to.0, to.1) = (to.0.max(tile(x + EDGE_FT) + 1), to.1.max(tile(z + EDGE_FT) + 1));
        }
        let cell = wanderdelve_ground::CELL_FT;
        let fresh = |(gx, gz): (i64, i64)| {
            let at = [(gx as f64 + 0.5) * cell, (gz as f64 + 0.5) * cell];
            let inside = crate::outlines::inside(outline, at);
            let away = edge_distance(outline, at);
            if away >= EDGE_FT {
                return inside;
            }
            let into = if inside { away } else { -away };
            dither(gx, gz) < (into + EDGE_FT) / (2.0 * EDGE_FT)
        };
        Ok(self.bake_tiles_where(&auto, from, to, &fresh).len())
    }

    /// Works out again the terrain of tiles `from` to before `to`, as part of the stroke being
    /// made; how many cells changed.
    fn bake_tiles(&mut self, auto: &Automatic, from: Tile, to: Tile) -> usize {
        self.bake_tiles_where(auto, from, to, &|_| true).len()
    }

    /// Works out again the terrain of the cells of tiles `from` to before `to` that `keep` takes,
    /// as part of the stroke being made; the cells that changed.
    fn bake_tiles_where(
        &mut self,
        auto: &Automatic,
        from: Tile,
        to: Tile,
        keep: &dyn Fn((i64, i64)) -> bool,
    ) -> Vec<(i64, i64)> {
        let mut changes = self.terrain.read(|ground| bake(ground, auto, from, to));
        changes.retain(|&(at, _)| keep(at));
        if changes.is_empty() {
            return Vec::new();
        }
        let stroke = self.stroke.get_or_insert_with(Default::default);
        self.terrain.edit(|ground| {
            changes
                .iter()
                .filter(|&&(at, t)| stroke.set_terrain(ground, at, t))
                .map(|&(at, _)| at)
                .collect()
        });
        changes.into_iter().map(|(at, _)| at).collect()
    }

    /// The Land's climate where no area says another.
    pub fn climate(&self) -> Climate {
        kept::climate(&self.land_ref().settings)
    }

    /// The biome picked for `climate` and `kind`, by name.
    pub fn picked(&self, climate: Climate, kind: Kind) -> Option<String> {
        kept::pick(&self.land_ref().settings, climate, kind).map(String::from)
    }

    /// The Land's climate areas, by id.
    pub fn climate_areas(&self) -> Vec<(String, Area)> {
        let records = &self.land_ref().records;
        records
            .of(kept::AREAS)
            .filter_map(|(id, r)| {
                let mut one = wanderdelve_source::records::Records::default();
                one.insert(kept::AREAS, id, r.clone()).ok()?;
                kept::areas(&one).pop().map(|a| (id.to_string(), a))
            })
            .collect()
    }

    /// Sets the Land's climate where no area says another, and works its cells out again. Undo
    /// doesn't take back a change to climates.
    pub fn set_climate(&mut self, climate: Climate) -> Result<usize, String> {
        self.land_mut()
            .settings
            .insert("climate".into(), json!(climate.name()));
        self.rebake_for_climates()
    }

    /// Picks `biome` for `climate` and `kind`, and works the Land's cells out again. Undo doesn't
    /// take back a change to climates.
    pub fn set_pick(&mut self, climate: Climate, kind: Kind, biome: &str) -> Result<usize, String> {
        if !self.biome_names().iter().any(|n| n == biome) {
            return Err(format!("no package here has biome {biome}"));
        }
        kept::set_pick(&mut self.land_mut().settings, climate, kind, biome);
        self.rebake_for_climates()
    }

    /// Works the Land's cells out again after its climates changed, outside undo, since undo
    /// doesn't take back the climates.
    fn rebake_for_climates(&mut self) -> Result<usize, String> {
        self.end_stroke();
        let changed = self.bake_biomes();
        self.stroke = None;
        changed
    }

    /// Adds a climate area, and works the cells round it out again; its id.
    pub fn add_climate_area(&mut self, area: Area) -> Result<String, String> {
        if area.points.len() < 3 {
            return Err("give three points or more round the area".into());
        }
        let records = &self.land_ref().records;
        let id = (1..)
            .map(|n| format!("climate{n}"))
            .find(|id| records.get(kept::AREAS, id).is_none())
            .expect("a free id");
        let record = kept::area_record(&area);
        self.land_mut()
            .records
            .insert(kept::AREAS, &id, record)
            .map_err(|e| e.to_string())?;
        self.bake_area(&area)?;
        Ok(id)
    }

    /// Takes away climate area `id`, and works the cells round it out again.
    pub fn remove_climate_area(&mut self, id: &str) -> Result<(), String> {
        let Some(area) = self
            .climate_areas()
            .into_iter()
            .find(|(i, _)| i == id)
            .map(|(_, a)| a)
        else {
            return Err(format!("the Land has no climate area {id}"));
        };
        self.land_mut().records.remove(kept::AREAS, id);
        self.bake_area(&area)?;
        Ok(())
    }

    /// Works out again the cells within reach of `area`, outside undo, since undo doesn't take
    /// back the climates.
    fn bake_area(&mut self, area: &Area) -> Result<(), String> {
        self.end_stroke();
        let auto = self.automatic()?;
        let squares: Vec<Square> = area
            .points
            .iter()
            .map(|&(x, z)| ((x / 64.0).floor() as i64, (z / 64.0).floor() as i64))
            .collect();
        if let Some((from, to)) = reached(&squares) {
            self.bake_tiles(&auto, from, to);
        }
        self.stroke = None;
        Ok(())
    }

    /// Writes the Land's biome list, if it's changed.
    pub(crate) fn save_biomes(&mut self, folder: &Folder) -> Result<(), String> {
        let path = format!("lands/{}/biomes.json", self.land);
        let Some(surface) = self.surface.as_mut().filter(|s| s.listed) else {
            return Ok(());
        };
        let text = wanderdelve_source::pretty(&json!({ "biomes": surface.list }));
        folder.write(&path, &text).map_err(|e| e.to_string())?;
        surface.listed = false;
        Ok(())
    }
}

/// The tiles the cells of `squares`' bounds and those within a painted seed's reach are in, from
/// and to before; None for no squares.
fn reached(squares: &[Square]) -> Option<(Tile, Tile)> {
    let reach = SeedMap::new(|_, _| 0, PAINTED, Default::default()).reach();
    let (x0, z0) = squares
        .iter()
        .fold((i64::MAX, i64::MAX), |(x, z), s| (x.min(s.0), z.min(s.1)));
    let (x1, z1) = squares
        .iter()
        .fold((i64::MIN, i64::MIN), |(x, z), s| (x.max(s.0), z.max(s.1)));
    if squares.is_empty() {
        return None;
    }
    let tile = |ft: f64| (ft / wanderdelve_ground::TILE_FT).floor() as i64;
    let from = (tile(x0 as f64 * 64.0 - reach), tile(z0 as f64 * 64.0 - reach));
    let to = (
        tile((x1 + 1) as f64 * 64.0 + reach) + 1,
        tile((z1 + 1) as f64 * 64.0 + reach) + 1,
    );
    Some((from, to))
}

/// How far each side of a zone's or area's edge its bake dithers into the ground round it.
const EDGE_FT: f64 = 32.0;

/// How far `at` is from the nearest edge of `outline`, feet.
fn edge_distance(outline: &[[f64; 2]], at: [f64; 2]) -> f64 {
    let mut best = f64::INFINITY;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let long = dx * dx + dz * dz;
        let t = if long > 0.0 {
            (((at[0] - a[0]) * dx + (at[1] - a[1]) * dz) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min((at[0] - a[0] - t * dx).hypot(at[1] - a[1] - t * dz));
    }
    best
}

/// A number in [0, 1) for cell (gx, gz), the same every time, scattered from cell to cell.
fn dither(gx: i64, gz: i64) -> f64 {
    let mut h =
        (gx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (gz as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}
