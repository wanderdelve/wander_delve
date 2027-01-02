//! The editor's model and operations, on a package's source: a Land opened to change, with undo,
//! saved back to its folder only where it changed. The app's editor and `delvedit` both work
//! through it.

pub mod aggro_rings;
#[cfg(test)]
mod aggro_rings_tests;
pub mod areas;
pub mod arrivals;
#[cfg(test)]
mod arrivals_tests;
mod arriving;
#[cfg(test)]
mod arriving_tests;
pub mod atmospheres;
#[cfg(test)]
mod atmospheres_tests;
pub mod biomes;
#[cfg(test)]
mod biomes_tests;
pub mod building;
#[cfg(test)]
mod building_tests;
pub mod catalog;
pub mod catalog_achievements;
pub mod catalog_classes;
#[cfg(test)]
mod catalog_classes_tests;
pub mod catalog_definitions;
#[cfg(test)]
mod catalog_definitions_tests;
pub mod catalog_dialogues;
#[cfg(test)]
mod catalog_dialogues_tests;
pub mod catalog_factions;
#[cfg(test)]
mod catalog_factions_tests;
pub mod catalog_flags;
#[cfg(test)]
mod catalog_flags_tests;
pub mod catalog_items;
#[cfg(test)]
mod catalog_items_tests;
pub mod catalog_joins;
pub mod catalog_kits;
#[cfg(test)]
mod catalog_kits_tests;
pub mod catalog_lore;
#[cfg(test)]
mod catalog_lore_tests;
pub mod catalog_objects;
pub mod catalog_origins;
#[cfg(test)]
mod catalog_origins_tests;
pub mod catalog_professions;
#[cfg(test)]
mod catalog_professions_tests;
pub mod catalog_quests;
#[cfg(test)]
mod catalog_quests_tests;
pub mod catalog_structures;
pub mod catalog_units;
pub mod catalog_world;
pub use wanderdelve_draft::cave_air;
pub mod cave_brush;
#[cfg(test)]
mod cave_brush_tests;
pub use wanderdelve_draft::cave_caverns;
mod cave_decals;
#[cfg(test)]
mod cave_decals_tests;
mod cave_draft;
#[cfg(test)]
mod cave_draft_tests;
mod cave_dress;
#[cfg(test)]
mod cave_dress_tests;
pub mod cave_floors;
mod cave_ground;
#[cfg(test)]
mod cave_ground_tests;
pub mod cave_joins;
pub mod cave_lips;
pub mod cave_near;
pub mod cave_ops;
#[cfg(test)]
mod cave_ops_tests;
pub use wanderdelve_draft::cave_passage;
pub mod cave_pools;
#[cfg(test)]
mod cave_pools_tests;
mod cave_regions;
#[cfg(test)]
mod cave_regions_tests;
pub use wanderdelve_draft::cave_rough;
#[cfg(test)]
mod cave_rough_tests;
pub use wanderdelve_draft::cave_route;
pub mod cave_scatter;
#[cfg(test)]
mod cave_scatter_tests;
pub use wanderdelve_draft::cave_shapes;
mod cave_sink;
#[cfg(test)]
mod cave_sink_tests;
pub use wanderdelve_draft::cave_stamps;
#[cfg(test)]
mod cave_stamps_tests;
pub mod cave_ways;
pub mod channel;
pub mod checking;
#[cfg(test)]
mod checking_tests;
pub mod class_sim;
pub mod cli;
#[cfg(test)]
mod cli_tests;
pub mod collections;
#[cfg(test)]
mod collections_tests;
pub mod details;
#[cfg(test)]
mod details_tests;
pub mod draft;
#[cfg(test)]
mod draft_tests;
pub mod drafting;
pub mod drawn_caves;
#[cfg(test)]
mod drawn_caves_tests;
pub mod dungeon_stages;
#[cfg(test)]
mod dungeon_stages_tests;
mod dungeon_ways;
#[cfg(test)]
mod dungeon_ways_tests;
pub mod dungeons;
pub mod erosion;
#[cfg(test)]
mod erosion_tests;
pub mod falls;
#[cfg(test)]
mod falls_tests;
pub mod finds;
pub mod floor_draft;
pub mod flows;
#[cfg(test)]
mod flows_tests;
pub mod forces;
pub mod gather_fill;
#[cfg(test)]
mod gather_fill_tests;
pub mod gathering;
#[cfg(test)]
mod gathering_tests;
pub mod graph;
pub mod graph_picture;
#[cfg(test)]
mod graph_picture_tests;
#[cfg(test)]
mod graph_tests;
pub mod graveyards;
#[cfg(test)]
mod graveyards_tests;
pub mod group_checks;
#[cfg(test)]
mod group_checks_tests;
pub mod group_views;
#[cfg(test)]
mod group_views_tests;
pub mod groups;
#[cfg(test)]
mod groups_tests;
pub mod growing;
mod growing_clear;
#[cfg(test)]
mod growing_tests;
pub mod hanging;
#[cfg(test)]
mod hanging_tests;
mod ids;
#[cfg(test)]
mod ids_tests;
pub mod images;
#[cfg(test)]
mod images_tests;
pub use wanderdelve_draft::json;
pub mod ladders;
#[cfg(test)]
mod ladders_tests;
mod land_rows;
pub mod lawn;
#[cfg(test)]
mod lib_tests;
pub mod lights;
pub mod linkstones;
#[cfg(test)]
mod linkstones_tests;
pub mod locations;
#[cfg(test)]
mod locations_tests;
pub mod looks;
#[cfg(test)]
mod looks_tests;
pub mod loot;
#[cfg(test)]
mod loot_tests;
pub mod map;
#[cfg(test)]
mod map_tests;
pub mod mass_views;
pub mod masses;
#[cfg(test)]
mod masses_tests;
pub mod music;
pub mod naming;
pub use wanderdelve_draft::noise;
pub mod object_faces;
#[cfg(test)]
mod object_faces_tests;
pub mod object_parts;
#[cfg(test)]
mod object_parts_tests;
mod object_scaling;
pub mod scene_page;
pub use dungeon_ways::Walked;
pub use object_scaling::tube_set;
pub mod ops;
#[cfg(test)]
mod ops_tests;
pub use wanderdelve_draft::outlines;
pub mod packages;
pub mod painting;
#[cfg(test)]
mod painting_tests;
pub mod picture;
pub mod placing;
#[cfg(test)]
mod placing_tests;
pub mod plan;
pub mod plan_decor;
mod plan_decor_problems;
pub use wanderdelve_draft::plan_hull;
pub mod plan_marks;
pub mod plan_moves;
#[cfg(test)]
mod plan_moves_tests;
pub mod plan_problems;
#[cfg(test)]
mod plan_problems_tests;
pub use wanderdelve_draft::plan_shapes;
#[cfg(test)]
mod plan_shapes_tests;
pub mod plan_stories;
pub mod plan_tools;
pub mod plan_views;
pub use wanderdelve_draft::plan_walls;
pub mod pools;
#[cfg(test)]
mod pools_tests;
pub mod portal_doorways;
#[cfg(test)]
mod portal_doorways_tests;
pub mod portals;
#[cfg(test)]
mod portals_tests;
pub mod questing;
pub mod ready;
#[cfg(test)]
mod ready_tests;
pub mod recipe_sources;
pub mod regions;
#[cfg(test)]
mod regions_tests;
pub mod repaint;
#[cfg(test)]
mod repaint_tests;
pub mod review;
pub mod review_sheet;
pub mod ridge;
#[cfg(test)]
mod ridge_tests;
pub mod river;
#[cfg(test)]
mod river_tests;
pub mod road_route;
#[cfg(test)]
mod road_route_tests;
pub mod roads;
#[cfg(test)]
mod roads_tests;
pub mod scatter;
#[cfg(test)]
mod scatter_tests;
pub mod scene;
#[cfg(test)]
mod scene_tests;
pub mod setup;
pub mod shallows;
#[cfg(test)]
mod shallows_tests;
pub mod sketch;
#[cfg(test)]
mod sketch_tests;
pub mod skilling;
pub mod slab_shapes;
#[cfg(test)]
mod slab_shapes_tests;
pub mod slabs;
#[cfg(test)]
mod slabs_tests;
pub mod spawn_areas;
#[cfg(test)]
mod spawn_areas_tests;
pub mod structure_library;
#[cfg(test)]
mod structure_library_tests;
pub mod surface;
#[cfg(test)]
mod surface_tests;
pub mod switches;
#[cfg(test)]
mod switches_tests;
pub mod template_parts;
pub mod templates;
#[cfg(test)]
mod templates_tests;
pub mod terrain;
#[cfg(test)]
mod terrain_tests;
#[cfg(test)]
mod testing;
pub mod touching;
pub mod traps;
#[cfg(test)]
mod traps_tests;
pub mod tuning;
#[cfg(test)]
mod tuning_tests;
pub mod units;
#[cfg(test)]
mod units_tests;
pub mod walking;
pub mod water;
pub mod water_flow;
#[cfg(test)]
mod water_tests;
pub mod wetting;
pub mod worn;
pub mod zones;
#[cfg(test)]
mod zones_tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wanderdelve_source::Package;
use wanderdelve_source::caves::Caves;
use wanderdelve_source::edit::{Corner, History, Stroke};
use wanderdelve_source::land::Ground;
use wanderdelve_source::placements::Placements;
use wanderdelve_source::records::Records;

use terrain::Terrain;

fn read_package(folder: &Path) -> Result<Package, String> {
    Package::read(folder).map_err(|e| format!("{}: {e}", folder.display()))
}

/// A package's Land open to edit: the package as its source folder has it, the Land's ground
/// shared with drawing (`Terrain`), and what's been done to it.
pub struct Editing {
    folder: PathBuf,
    package: Package,
    /// The key of the open Land among the package's.
    land: String,
    /// The flow being worked in, by id: what a stage's records are read from and written to.
    flow: Option<String>,
    terrain: Arc<Terrain>,
    history: History,
    /// The stroke a tool is making, kept in the history when it ends.
    stroke: Option<Stroke>,
    /// The Land's biomes, once read.
    surface: Option<surface::Surface>,
    /// Whether the Land's records have changed since it was opened or saved.
    rows_changed: bool,
    /// How many times the Land's records have changed, undone and redone among them.
    row_edits: u64,
    /// The structures' plans placed structures name, read as they're asked for.
    plans: building::Plans,
}

impl Editing {
    /// Opens Land `land` of the package in source folder `folder`, or its only Land where `land`
    /// is None.
    pub fn open(folder: &Path, land: Option<&str>) -> Result<Editing, String> {
        let package = read_package(folder)?;
        let land = match land {
            Some(key) => key.to_string(),
            None => {
                let mut keys = package.lands.keys();
                match (keys.next(), keys.next()) {
                    (Some(key), None) => key.clone(),
                    (None, _) => return Err(format!("{} has no Land", folder.display())),
                    _ => return Err(format!("{} has more than one Land: say which", folder.display())),
                }
            }
        };
        Editing::of(folder, package, land)
    }

    /// Opens Land `land` of `package`, in source folder `folder`.
    fn of(folder: &Path, mut package: Package, land: String) -> Result<Editing, String> {
        let kept = package
            .lands
            .get_mut(&land)
            .ok_or_else(|| format!("{} has no Land {land}", folder.display()))?;
        let ground = std::mem::take(&mut kept.ground);
        let placed = std::mem::take(&mut kept.placements);
        let mut editing = Editing {
            folder: folder.to_path_buf(),
            package,
            land,
            terrain: Arc::new(Terrain::with(ground, placed)),
            flow: None,
            history: History::default(),
            stroke: None,
            surface: None,
            rows_changed: false,
            row_edits: 0,
            plans: building::Plans::default(),
        };
        editing.show_structures();
        editing.show_slabs();
        editing.show_roads();
        editing.show_caves();
        Ok(editing)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The package's slug.
    pub fn slug(&self) -> &str {
        &self.package.manifest.slug
    }

    /// The key of the Land being edited.
    pub fn land(&self) -> &str {
        &self.land
    }

    /// The Land's ground, as drawing reads it.
    pub fn terrain(&self) -> &Arc<Terrain> {
        &self.terrain
    }

    /// Sets corner `at`'s height, quarter feet, as part of the stroke being made, starting one
    /// where none is.
    pub fn set_height(&mut self, at: Corner, height: i32) {
        let stroke = self.stroke.get_or_insert_with(Stroke::default);
        self.terrain.edit(|ground| {
            stroke.set(ground, at, height);
            vec![at]
        });
    }

    /// Runs `op` as part of the stroke being made, starting one where none is; how many corners
    /// and cells of water it changed. One that would break a cave or move a locked mouth's ground is
    /// refused, but erosion leaves that ground as it was.
    pub fn apply(&mut self, op: &ops::Op) -> Result<usize, String> {
        let op = self.with_water_kind(op);
        let op = &*op;
        let mut changes = self.terrain.read(|ground| op.changes(ground))?;
        if matches!(op, ops::Op::Erode { .. } | ops::Op::Valleys { .. }) {
            self.spare_caves(&mut changes);
        }
        self.apply_changes(&changes)
    }

    /// Takes out of `changes` the heights that would break a cave or move a locked mouth's ground.
    pub fn spare_caves(&self, changes: &mut ops::Changes) {
        let land = &self.package.lands[&self.land];
        let stay = self.terrain.read(|ground| {
            let of = |(gx, gz): Corner| ground.height(gx, gz);
            let moves: Vec<_> = changes
                .heights
                .iter()
                .filter_map(|&(at, h)| Some((at, of(at)?, h)))
                .collect();
            cave_ground::held(land, of, &moves)
        });
        changes.heights.retain(|(at, _)| !stay.contains(at));
    }

    /// Makes `changes` as part of the stroke being made, starting one where none is; how many
    /// corners and cells of water it changed. Changes that would break a cave or move a locked
    /// mouth's ground are refused.
    pub fn apply_changes(&mut self, changes: &ops::Changes) -> Result<usize, String> {
        let land = &self.package.lands[&self.land];
        self.terrain
            .read(|ground| cave_ground::guard(land, ground, &changes.heights, None))?;
        let cells: u32 = self.terrain.read(|ground| {
            changes
                .water
                .iter()
                .map(|&((sx, sz), w)| (ground.water(sx, sz).unwrap_or_default().wet ^ w.wet).count_ones())
                .sum()
        });
        let stroke = self.stroke.get_or_insert_with(Stroke::default);
        self.terrain.edit(|ground| changes.make(ground, stroke));
        Ok(changes.heights.len() + cells as usize)
    }

    /// Takes back the stroke being made and runs `op` in its place, or none: so a tool can keep
    /// changing what it made, each time from the ground as it was before. How many corners and
    /// cells of water it changed; on a problem, the stroke's left as it was.
    pub fn replace_stroke(&mut self, op: Option<&ops::Op>) -> Result<usize, String> {
        let op = op.map(|op| self.with_water_kind(op));
        let op = op.as_deref();
        let old = self.stroke.take().unwrap_or_default();
        let mut result = Ok(0);
        let mut stroke = Stroke::default();
        let land = &self.package.lands[&self.land];
        self.terrain.edit(|ground| {
            let mut changed = old.undo(ground);
            let changes = op.map(|op| op.changes(ground)).transpose().and_then(|changes| {
                if let Some(c) = &changes {
                    cave_ground::guard(land, ground, &c.heights, None)?;
                }
                Ok(changes)
            });
            let changes = match changes {
                Ok(changes) => changes.unwrap_or_default(),
                Err(e) => {
                    old.redo(ground);
                    result = Err(e);
                    stroke = old.clone();
                    return changed;
                }
            };
            changed.extend(changes.make(ground, &mut stroke));
            result = Ok(changes.heights.len() + changes.water.len());
            changed
        });
        if !stroke.is_empty() {
            self.stroke = Some(stroke);
        }
        result
    }

    /// `op` with its pools' kind of water worked out where it doesn't say: swamp where most of the
    /// ground in their circle has a biome for wet ground, otherwise ponds.
    fn with_water_kind<'a>(&self, op: &'a ops::Op) -> std::borrow::Cow<'a, ops::Op> {
        use std::borrow::Cow;
        let ops::Op::Pools {
            at,
            radius,
            kind: None,
            ..
        } = op
        else {
            return Cow::Borrowed(op);
        };
        let area = wetting::Area::Circle(*at, *radius);
        if area.check().is_err() {
            return Cow::Borrowed(op);
        }
        let cells = area.cells();
        let wet = self.terrain.read(|ground| {
            let codes = cells.cells().filter_map(|(gx, gz)| ground.terrain(gx, gz));
            codes.filter(|code| self.is_wet_biome(*code)).count()
        });
        let mut op = op.clone();
        if let ops::Op::Pools { kind, .. } = &mut op {
            *kind = Some(if 2 * wet > cells.count() {
                water::Kind::Swamp
            } else {
                water::Kind::Pond
            });
        }
        Cow::Owned(op)
    }

    /// How `lake` measures up on the ground as it is, or why it can't be set. One with no level
    /// gives the ground it could stand on. Changes nothing.
    pub fn measure_lake(&self, lake: &water::Lake) -> Result<wetting::Measured, String> {
        self.terrain
            .read(|ground| lake.measure(&draft::Draft::new(ground)))
    }

    /// How `river` measures up on the ground as it is, with its bed dug if it digs one, or why it
    /// can't be set. Changes nothing.
    pub fn measure_river(&self, river: &river::River) -> Result<river::Measured, String> {
        self.terrain
            .read(|ground| river.measure(&mut draft::Draft::new(ground)))
    }

    /// The ground's height at the corner nearest (x, z) before the stroke being made, feet, or
    /// None off the ground.
    pub fn height_before_stroke(&self, x: f64, z: f64) -> Option<f64> {
        let at = (
            (x / wanderdelve_ground::CELL_FT).round() as i64,
            (z / wanderdelve_ground::CELL_FT).round() as i64,
        );
        let before = self.stroke.as_ref().and_then(|s| s.before(at));
        before
            .or_else(|| self.terrain.read(|g| g.height(at.0, at.1)))
            .map(|h| f64::from(h) / 4.0)
    }

    /// Starts `pass` for `steps` over the ring `area`, or all the Land's ground for none, on a
    /// thread of its own, ending the stroke being made first. Nothing else may change the ground
    /// till it's given to `finish_job`. `wake` is called when there's something new to show.
    pub fn erode(
        &mut self,
        area: Option<Vec<[f64; 2]>>,
        pass: erosion::Pass,
        steps: u32,
        wake: Box<dyn Fn() + Send>,
    ) -> erosion::job::Job {
        self.end_stroke();
        erosion::job::Job::start(self.terrain.clone(), area, pass, steps, wake)
    }

    /// Waits for `job` to end and keeps what it did to undo, as one stroke, but for ground it would
    /// have broken a cave or moved a locked mouth's edge with, which goes back as it was.
    pub fn finish_job(&mut self, job: erosion::job::Job) -> Result<(), String> {
        let mut stroke = job.finish()?;
        let moves: Vec<_> = stroke.changed_heights().collect();
        let land = &self.package.lands[&self.land];
        let stay = self
            .terrain
            .read(|g| cave_ground::held(land, |(gx, gz)| g.height(gx, gz), &moves));
        self.terrain.edit(|ground| {
            let back = moves.iter().filter(|(at, ..)| stay.contains(at));
            back.map(|&(at, before, _)| {
                stroke.set(ground, at, before);
                at
            })
            .collect()
        });
        self.end_stroke();
        self.stroke = Some(stroke);
        self.end_stroke();
        Ok(())
    }

    /// Ends the stroke being made, keeping it to undo. Where it shaped the ground, the cells round
    /// it are worked out again first, in it, so unpainted ground's biomes follow the ground.
    pub fn end_stroke(&mut self) {
        self.follow_ground();
        self.repaint_changed();
        if let Some(stroke) = self.stroke.take() {
            self.history.push(stroke);
        }
    }

    /// Takes back the latest stroke.
    pub fn undo(&mut self) {
        self.end_stroke();
        self.go_through_history(History::undo);
    }

    /// Does again the latest stroke undone.
    pub fn redo(&mut self) {
        self.end_stroke();
        self.go_through_history(History::redo);
    }

    /// Has `step` take back or do again a stroke, and shows the Land as it then is.
    fn go_through_history(
        &mut self,
        step: impl FnOnce(
            &mut History,
            &mut Ground,
            &mut Placements,
            &mut Records,
            &mut Caves,
            &mut serde_json::Map<String, serde_json::Value>,
        ) -> Vec<Corner>,
    ) {
        let history = &mut self.history;
        let land = self
            .package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited");
        let settings = &mut land.settings;
        self.terrain.edit_all(|ground, placed| {
            step(
                history,
                ground,
                placed,
                &mut land.records,
                &mut land.caves,
                settings,
            )
        });
        self.rows_edited();
        self.show_structures();
        self.show_slabs();
        self.show_roads();
        self.show_caves();
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.stroke.is_some()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Counts a change to the Land's records.
    fn rows_edited(&mut self) {
        self.rows_changed = true;
        self.row_edits += 1;
    }

    /// Numbers that change whenever the Land does: its ground and what's placed on it, and its
    /// records.
    pub fn edits(&self) -> [u64; 2] {
        [self.terrain.edits(), self.row_edits]
    }

    /// Whether anything's changed since it was opened or saved.
    pub fn changed(&self) -> bool {
        self.terrain.read(Ground::changed) || self.terrain.read_placed(|p| p.changed()) || self.rows_changed
    }

    /// Saves what changed to the package's folder.
    pub fn save(&mut self) -> Result<(), String> {
        self.end_stroke();
        let folder = wanderdelve_source::files::Folder::open(&self.folder).map_err(|e| e.to_string())?;
        let land = self
            .package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited");
        self.terrain.with_ground(|ground, placed| {
            std::mem::swap(&mut land.ground, ground);
            std::mem::swap(&mut land.placements, placed);
            let written = land.write(&folder).map_err(|e| e.to_string());
            std::mem::swap(&mut land.ground, ground);
            std::mem::swap(&mut land.placements, placed);
            written
        })?;
        self.save_biomes(&folder)?;
        self.rows_changed = false;
        Ok(())
    }
}
