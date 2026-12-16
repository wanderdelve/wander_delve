//! The editor's screen: a Land's terrain in 3D, flown over and shaped with the ground brushes, the
//! ridge tool and erosion, with ground too steep to walk shown red, a pane saying how the tool
//! works, undo, redo and saving, and play-testing it in the app. Erosion runs on a thread of its
//! own, the ground shown as it goes, and nothing else changes the ground till it's done.
//! Leaving with changes not saved asks first.

pub(super) use objects::kind_button;
use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, PointerButton};
use std::sync::{Arc, Mutex};

use glam::Vec3;
use wanderdelve_render::shapes::{Shape, SharedShapes, area, disc};
use wanderdelve_render::sky::Sky;

use crate::editor::biome_tool::{BiomeTool, How};
use crate::editor::brush::{Brush, Tool, radii};
use crate::editor::flow;
use crate::editor::fly::{Fly, Moving};
use crate::editor::grow_tool::{GrowTool, Over};
use crate::editor::handles::Handles;
use crate::editor::object_tool::ObjectTool;
use crate::editor::paint_tool::PaintTool;
use crate::editor::pick::ground_hit;
use crate::editor::picked::Picked;
use crate::editor::polygon::Polygon;
use crate::editor::ridge_tool::{self, Outcome, RidgeTool};
use crate::editor::selection::Selection;
use crate::editor::snap::SnapGrid;
use crate::editor::steep;
use crate::editor::structure_tool::StructureTool;
use crate::editor::template_tool::TemplateTool;
use crate::editor::tiles::{Drawn, Tiles};
use crate::loading::Loading;
use crate::screen::{Nav, Screen};
use crate::screens::playing::{PlayingScreen, Starter};
use crate::solo::Host;
use crate::{Shared, WorldView, theme};
use wanderdelve_edit::Editing;
use wanderdelve_edit::biomes::climate::{Area, Climate};
use wanderdelve_edit::biomes::kinds::Kind as GroundKind;
use wanderdelve_edit::erosion::flow::Flow;
use wanderdelve_edit::erosion::job::{Job, Stage};
use wanderdelve_edit::erosion::{Pass, Style};
use wanderdelve_edit::growing::Objects;
use wanderdelve_edit::water::Kind;
use wanderdelve_render::Within;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_world::World;

/// What the view tells you of flying it.
pub const HINT: &str = "Drag with the right button to look  ·  W A S D to fly  ·  Q down, E up, twice to go through rock  ·  scroll to go nearer";
/// And in the rock.
pub const ROCK_HINT: &str = "In the rock, caves show as outlines  ·  W A S D, Q and E to fly anywhere  ·  Come out over the ground or into a cave";

/// A Land opened, with why its biomes couldn't be read if they couldn't, or why it couldn't open.
/// The Land opened, a problem reading its biomes, and what draws its trees and objects.
type Opened = Result<(Editing, Option<String>, Option<Drawn>), String>;

/// What draws the trees and objects placed on the Land being edited, from the packages in
/// `packages`, or None, said, where they can't be read.
fn drawn_objects(editing: &mut Editing, folder: &Path, packages: &Path) -> Option<Drawn> {
    let mut read = || -> Result<Drawn, String> {
        let set = wanderdelve_source::PackageSet::among(folder, &[packages.to_path_buf()])
            .map_err(|e| e.to_string())?;
        Ok(Drawn {
            catalogue: crate::packages::catalogue(&set),
            objects: editing.objects()?,
            slug: editing.slug().to_string(),
        })
    };
    read()
        .map_err(|e| tracing::warn!("the Land's trees and objects aren't drawn: {e}"))
        .ok()
}

/// The editor's screen.
pub struct EditScreen {
    title: String,
    /// The package's folder and which Land, till it's asked for.
    to_open: Option<(PathBuf, Option<String>)>,
    opening: Option<Loading<Opened>>,
    editing: Option<Editing>,
    /// The Land's terrain as the view draws it, the same each frame so it's read once.
    tiles: Option<Arc<Tiles>>,
    fly: Option<Fly>,
    /// Why it couldn't open the Land, or save it.
    problem: Option<String>,
    /// Why the Land's biomes couldn't be read, so the biome tools can't work.
    biome_problem: Option<String>,
    /// How many biomes the view's table of them lists, to make it again as painting adds more;
    /// None till it's made.
    listed: Option<usize>,
    /// Asking whether to leave with changes not saved.
    leaving: bool,
    brush: Brush,
    /// A brush stroke is being made, the left button held since it started.
    stroking: bool,
    /// How wide the ground the screen shows is where the brush is, feet, for the brush's sizes.
    across: f64,
    show_steep: bool,
    /// Whether the view's fogged as in play: clearer without, for shaping far ground.
    fogged: bool,
    /// The overlay over steep ground, where it was made round and the terrain's edits it shows,
    /// and when it was made.
    steep: Option<Steep>,
    /// What's drawn over the ground: the brush and the overlay.
    shapes: SharedShapes,
    /// The ground under the cursor last frame, x, y and z in feet, and any water's level there.
    under: Option<[f64; 3]>,
    under_water: Option<f64>,
    /// The ridge being shaped, live till the tool's left.
    ridge: RidgeTool,
    /// The erosion tools' area, laid as a polygon or the whole Land, how many steps each runs,
    /// and Erode's style.
    area: Polygon,
    whole: bool,
    valley_steps: u32,
    erode_steps: u32,
    style: Style,
    /// Erosion running, till it's done.
    job: Option<Job>,
    /// Where water runs, worked out for the terrain's edits it says, or being worked out; and
    /// the Flow tool's overlay of it, as last made.
    flow: Option<(u64, Arc<Flow>)>,
    flowing: Option<Loading<(u64, Option<Flow>)>>,
    flow_shown: Option<FlowShown>,
    /// The water tools: what's being drawn, and their settings.
    water: crate::editor::water_tool::WaterTool,
    /// The cave tools: what's picked, and their settings.
    caves: crate::editor::cave_tool::CaveTool,
    /// The Biome tool: what it paints and how.
    biome: BiomeTool,
    /// The Climates tool: the area being laid, the climate it's to have, and whether the picks
    /// show.
    climate_area: Polygon,
    area_climate: Climate,
    picks_open: bool,
    /// The Paint tool: the look it paints and how strongly.
    paint: PaintTool,
    /// The Grow tool's area, what it grew last, and its growing.
    grow: GrowTool,
    /// The looks of the biome under the cursor, which the Paint tool lists first.
    biome_looks: Vec<String>,
    /// The Object tool: what it places and how.
    object: ObjectTool,
    /// The objects the packages have, once read, and what draws them, for their thumbnails.
    objects: Option<Arc<Objects>>,
    catalogue: Option<Arc<Catalogue>>,
    /// The Structure tool: what it places and how, the structures there are to place, once
    /// listed, and its ghost as shown last.
    structure: StructureTool,
    shelves: Option<Vec<wanderdelve_edit::growing::Shelf>>,
    structure_ghost: Option<structures::Shown>,
    /// The Template tool: what it stamps and how, and its ghost as shown last.
    template: TemplateTool,
    template_ghost: Option<templates::Shown>,
    /// What's picked being saved as a template, while its window's open.
    saving: Option<save_template::Saving>,
    /// How many scenes it's pictured, to know each by.
    scenes: u64,
    /// The ghosts the tools show this frame, handed to what draws them once it's done.
    ghosts: Vec<wanderdelve_source::placements::Placement>,
    ghost_structures: Vec<wanderdelve_render::ground::tiles::GhostStructure>,
    /// The Slab tool, the ghosts of what it's drawing this frame, and where its pointer snapped.
    slab: crate::editor::slab_tool::SlabTool,
    ghost_slabs: Vec<wanderdelve_render::ground::tiles::GhostSlab>,
    slab_snap: Option<[f64; 3]>,
    /// The Graveyards and Arrivals tools' state, and a picked one's name as it's typed.
    marking: crate::editor::markers::Markers,
    marker_name: Option<String>,
    /// The Gathering tool's state.
    gathering: gathering::Gathering,
    /// The Zones tool's state, and a field's text as it's typed.
    zoning: crate::editor::outline_tool::OutlineTool,
    zone_text: Option<(egui::Id, String)>,
    /// The Locations tool's outlines and region points.
    locating: crate::editor::outline_tool::OutlineTool,
    regioning: locations::RegionEdit,
    /// The Roads tool's clicks, and its routing.
    roading: crate::editor::road_tool::RoadTool,
    roads: roads::Roading,
    /// The Places tool's kind and clicks.
    placing: places::Placing,
    /// The Mobs and NPCs tool's kinds, clicks and list.
    uniting: units::Uniting,
    finds: finds::Review,
    /// What isn't ready on the Land, the Review, Find a way and Measure tools' work, and you, while
    /// you walk about.
    ready: ready::Readiness,
    reviewing: review::Reviewing,
    ways: ways::Wayfinding,
    measuring: measure::Measuring,
    walking: Option<about::Walking>,
    questing: quests::Questing,
    /// The Spawn areas tool's outline, area picked and question.
    spawning: spawn_areas::Spawning,
    /// The grid placing snaps to.
    grid: SnapGrid,
    /// The Pick tool: the objects picked, and their dragging.
    pick: Selection<Picked>,
    /// How far each structure picked reaches from its anchor, by structure, for its ring.
    reaches: std::collections::HashMap<String, f64>,
    /// The objects poking into the structures picked, with what was picked and the Land's edits
    /// when they were found.
    inside: Option<(
        Vec<Picked>,
        [u64; 2],
        Vec<wanderdelve_source::placements::Placement>,
    )>,
    moving: Option<pick::Moving>,
    /// The handles that move and turn what's picked, and whether things turn freely.
    handles: Handles,
    /// What was last copied, as a template, and while it's being pasted, its turn.
    copied: Option<wanderdelve_edit::templates::Template>,
    pasting: Option<f64>,
    /// The readable fields of the object picked, as they're typed.
    draft: Option<settings::Draft>,
    /// The loot tables there are, read once, and the items suggested for what was last typed.
    loot_tables: Option<Vec<wanderdelve_edit::naming::Named>>,
    item_hints: Option<(String, Vec<wanderdelve_edit::naming::Named>)>,
    /// The loot item last typed into, whose suggestions show till one's taken.
    hinting: Option<usize>,
    /// The field being typed in, whose typing is one change to undo till it loses the
    /// keyboard, and whether a change was typed this frame.
    typing: Option<egui::Id>,
    typed: bool,
    /// Where the view was on the screen last frame, for windows kept over it.
    view_rect: Option<egui::Rect>,
}

mod about;
mod cave_draft;
mod cave_hands;
mod caves;
mod finds;
mod gathering;
mod locations;
mod markers;
mod measure;
mod objects;
mod pick;
mod places;
mod quests;
mod ready;
mod review;
mod roads;
mod save_template;
mod settings;
mod slabs;
mod spawn_areas;
mod structures;
mod templates;
mod units;
mod water;
mod ways;
mod zones;
pub(crate) use zones::parse_levels;

/// The Flow tool's overlay, where it was made round and the edits of the flow it shows.
struct FlowShown {
    shapes: Vec<Shape>,
    around: [f64; 2],
    edits: u64,
}

/// A checkbox for a band of values, from and to, `start` when it's ticked, each within `range`.
fn band(
    ui: &mut egui::Ui,
    label: &str,
    band: &mut Option<[f64; 2]>,
    start: [f64; 2],
    range: std::ops::RangeInclusive<f64>,
) {
    let mut on = band.is_some();
    if ui.checkbox(&mut on, label).changed() {
        *band = on.then_some(start);
    }
    if let Some([lo, hi]) = band {
        ui.add(egui::DragValue::new(lo).range(range.clone()));
        ui.label("to");
        ui.add(egui::DragValue::new(hi).range(range));
    }
}

/// What a climate's called.
fn climate_name(climate: Climate) -> &'static str {
    match climate {
        Climate::Cold => "Cold",
        Climate::Temperate => "Temperate",
        Climate::Hot => "Hot",
        Climate::Dry => "Dry",
    }
}

/// What a kind of ground's called.
fn kind_label(kind: GroundKind) -> &'static str {
    match kind {
        GroundKind::Flat => "Flat",
        GroundKind::Steep => "Steep",
        GroundKind::Wet => "Wet",
        GroundKind::Shore => "Shore",
        GroundKind::High => "High",
    }
}

/// The colour a climate's areas are outlined in.
fn climate_colour(climate: Climate) -> egui::Color32 {
    match climate {
        Climate::Cold => egui::Color32::from_rgb(170, 210, 255),
        Climate::Temperate => egui::Color32::from_rgb(150, 230, 140),
        Climate::Hot => egui::Color32::from_rgb(255, 170, 110),
        Climate::Dry => egui::Color32::from_rgb(235, 215, 140),
    }
}

/// What a kind of water's called.
fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Lake => "Lake",
        Kind::Pond => "Pond",
        Kind::Swamp => "Swamp",
    }
}

/// The overlay over ground too steep to walk, as last made.
struct Steep {
    shape: Option<Shape>,
    around: [f64; 2],
    edits: u64,
    made: f64,
}

/// How wide the brush's ring is on the screen, points.
const RING_PX: f32 = 3.0;

/// How often the overlay's made again while the ground's changing, seconds.
const STEEP_EVERY_S: f64 = 0.25;

/// How many steps Valleys and Erode run unless changed, and the most either may.
const VALLEY_STEPS: u32 = 300;
const ERODE_STEPS: u32 = 150;
const MOST_STEPS: u32 = 1000;

/// What a style's called.
fn style_name(style: Style) -> &'static str {
    match style {
        Style::Mountains => "Mountains",
        Style::Hills => "Hills",
    }
}

impl EditScreen {
    /// Opens Land `land` of the package in source folder `folder`, or its only Land, off the
    /// window's thread once it shows.
    pub fn open(folder: &Path, land: Option<String>) -> EditScreen {
        EditScreen {
            title: format!("Edit {}", folder.display()),
            to_open: Some((folder.to_path_buf(), land)),
            opening: None,
            editing: None,
            tiles: None,
            fly: None,
            problem: None,
            biome_problem: None,
            listed: None,
            leaving: false,
            brush: Brush::default(),
            stroking: false,
            across: 1500.0,
            show_steep: true,
            fogged: false,
            steep: None,
            shapes: Arc::new(Mutex::new(Vec::new())),
            under: None,
            under_water: None,
            ridge: RidgeTool::default(),
            area: Polygon::default(),
            whole: false,
            valley_steps: VALLEY_STEPS,
            erode_steps: ERODE_STEPS,
            style: Style::Mountains,
            job: None,
            flow: None,
            flowing: None,
            flow_shown: None,
            water: Default::default(),
            caves: Default::default(),
            biome: BiomeTool::default(),
            climate_area: Polygon::default(),
            area_climate: Climate::Cold,
            picks_open: false,
            paint: PaintTool::default(),
            grow: GrowTool::default(),
            biome_looks: Vec::new(),
            object: ObjectTool::default(),
            objects: None,
            catalogue: None,
            structure: StructureTool::default(),
            shelves: None,
            structure_ghost: None,
            template: TemplateTool::default(),
            template_ghost: None,
            saving: None,
            scenes: 0,
            ghosts: Vec::new(),
            ghost_structures: Vec::new(),
            slab: Default::default(),
            ghost_slabs: Vec::new(),
            slab_snap: None,
            marking: Default::default(),
            marker_name: None,
            gathering: Default::default(),
            zoning: Default::default(),
            zone_text: None,
            locating: Default::default(),
            regioning: Default::default(),
            roading: Default::default(),
            roads: Default::default(),
            placing: Default::default(),
            uniting: Default::default(),
            finds: Default::default(),
            ready: Default::default(),
            reviewing: Default::default(),
            ways: Default::default(),
            measuring: Default::default(),
            walking: None,
            questing: Default::default(),
            spawning: Default::default(),
            grid: SnapGrid::default(),
            pick: Selection::default(),
            reaches: Default::default(),
            inside: None,
            moving: None,
            handles: Handles::default(),
            copied: None,
            pasting: None,
            draft: None,
            loot_tables: None,
            item_hints: None,
            hinting: None,
            typing: None,
            typed: false,
            view_rect: None,
        }
    }

    /// The editor on a Land already open.
    pub fn of(editing: Editing) -> EditScreen {
        let mut screen = EditScreen {
            title: String::new(),
            to_open: None,
            opening: Some(Loading::done(Ok((editing, None, None)))),
            editing: None,
            tiles: None,
            fly: None,
            problem: None,
            biome_problem: None,
            listed: None,
            leaving: false,
            brush: Brush::default(),
            stroking: false,
            across: 1500.0,
            show_steep: true,
            fogged: false,
            steep: None,
            shapes: Arc::new(Mutex::new(Vec::new())),
            under: None,
            under_water: None,
            ridge: RidgeTool::default(),
            area: Polygon::default(),
            whole: false,
            valley_steps: VALLEY_STEPS,
            erode_steps: ERODE_STEPS,
            style: Style::Mountains,
            job: None,
            flow: None,
            flowing: None,
            flow_shown: None,
            water: Default::default(),
            caves: Default::default(),
            biome: BiomeTool::default(),
            climate_area: Polygon::default(),
            area_climate: Climate::Cold,
            picks_open: false,
            paint: PaintTool::default(),
            grow: GrowTool::default(),
            biome_looks: Vec::new(),
            object: ObjectTool::default(),
            objects: None,
            catalogue: None,
            structure: StructureTool::default(),
            shelves: None,
            structure_ghost: None,
            template: TemplateTool::default(),
            template_ghost: None,
            saving: None,
            scenes: 0,
            ghosts: Vec::new(),
            ghost_structures: Vec::new(),
            slab: Default::default(),
            ghost_slabs: Vec::new(),
            slab_snap: None,
            marking: Default::default(),
            marker_name: None,
            gathering: Default::default(),
            zoning: Default::default(),
            zone_text: None,
            locating: Default::default(),
            regioning: Default::default(),
            roading: Default::default(),
            roads: Default::default(),
            placing: Default::default(),
            uniting: Default::default(),
            finds: Default::default(),
            ready: Default::default(),
            reviewing: Default::default(),
            ways: Default::default(),
            measuring: Default::default(),
            walking: None,
            questing: Default::default(),
            spawning: Default::default(),
            grid: SnapGrid::default(),
            pick: Selection::default(),
            reaches: Default::default(),
            inside: None,
            moving: None,
            handles: Handles::default(),
            copied: None,
            pasting: None,
            draft: None,
            loot_tables: None,
            item_hints: None,
            hinting: None,
            typing: None,
            typed: false,
            view_rect: None,
        };
        screen.opened_with(None);
        screen
    }

    /// Takes the Land once it's open, its biomes read from the packages in `packages`.
    fn opened(&mut self, ctx: &egui::Context, packages: PathBuf) {
        self.opened_with(Some((ctx, packages)));
    }

    /// Starts opening the Land, with a context to wake the window when it's done and the
    /// packages its biomes are read from, or takes it once it's open.
    fn opened_with(&mut self, starting: Option<(&egui::Context, PathBuf)>) {
        if let (Some((ctx, packages)), Some((folder, land))) = (starting, self.to_open.take()) {
            self.opening = Some(Loading::start(ctx, move || {
                let mut editing = Editing::open(&folder, land.as_deref())?;
                let biomes = editing.read_biomes(std::slice::from_ref(&packages)).err();
                let drawn = biomes
                    .is_none()
                    .then(|| drawn_objects(&mut editing, &folder, &packages))
                    .flatten();
                Ok((editing, biomes, drawn))
            }));
        }
        let Some(done) = self.opening.as_ref().and_then(Loading::take) else {
            return;
        };
        self.opening = None;
        match done {
            Ok((editing, biome_problem, drawn)) => {
                self.biome_problem = biome_problem;
                self.title = format!("Edit {} · {}", editing.slug(), editing.land());
                let terrain = editing.terrain();
                let bounds = terrain.bounds().unwrap_or([0.0; 4]);
                let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
                self.fly = Some(Fly::over(bounds, terrain.height_at(middle.0, middle.1)));
                let tiles = Tiles::of(terrain.clone());
                if let Some(drawn) = drawn {
                    self.catalogue = Some(drawn.catalogue.clone());
                    tiles.set_objects(drawn);
                }
                self.tiles = Some(Arc::new(tiles));
                self.editing = Some(editing);
                self.show_biomes();
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// Draws the cells as the Land's biomes list them, once they're read and whenever painting
    /// lists more.
    fn show_biomes(&mut self) {
        let (Some(editing), Some(tiles)) = (&self.editing, &self.tiles) else {
            return;
        };
        if self.listed == Some(editing.biomes_listed()) {
            return;
        }
        if let Some((table, listed)) = editing.biome_table() {
            tiles.set_biomes(table);
            self.listed = Some(listed);
        }
    }

    /// Leaves the ridge being shaped as plain ground, and water being drawn as it is, their stroke
    /// kept to undo.
    fn harden(&mut self) {
        if self.brush.tool.waters() {
            self.keep_water();
        }
        if self.ridge.active() {
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
            self.ridge.finish();
        }
    }

    /// Raises the ridge again after it changed, or takes it away when it has no peak.
    fn raise_ridge(&mut self, outcome: Outcome) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        match outcome {
            Outcome::Nothing => {}
            Outcome::NewRidge => editing.end_stroke(),
            Outcome::Changed => {
                self.problem = editing.replace_stroke(self.ridge.ridge.op().as_ref()).err();
            }
        }
    }

    /// Starts the erosion tool's run over its area, waking the window as it goes.
    fn run(&mut self, ctx: &egui::Context) {
        let area = self.erosion_area();
        let (Some(editing), Some(area), None) = (&mut self.editing, area, &self.job) else {
            return;
        };
        let (pass, steps) = match self.brush.tool {
            Tool::Valleys => (Pass::Valleys, self.valley_steps),
            _ => (Pass::Erode(self.style), self.erode_steps),
        };
        let ctx = ctx.clone();
        self.job = Some(editing.erode(area, pass, steps, Box::new(move || ctx.request_repaint())));
    }

    /// Takes the run once it's done, keeping what it did to undo.
    fn take_job(&mut self) {
        if !self.job.as_ref().is_some_and(Job::is_done) {
            return;
        }
        let (Some(job), Some(editing)) = (self.job.take(), &mut self.editing) else {
            return;
        };
        self.problem = editing.finish_job(job).err();
        self.area.clear();
    }

    /// The ring the erosion tools work on, None for the whole Land; nothing till it's laid.
    fn erosion_area(&self) -> Option<Option<Vec<[f64; 2]>>> {
        if self.whole {
            Some(None)
        } else {
            self.area.ring().map(Some)
        }
    }

    /// The Flow tool's overlay round `around`: where water runs is worked out again on a thread
    /// of its own whenever the ground's changed, and the overlay's made again as it changes or
    /// the view moves on.
    fn flow_overlay(
        &mut self,
        ctx: &egui::Context,
        terrain: &Arc<wanderdelve_edit::terrain::Terrain>,
        around: [f64; 2],
    ) -> Vec<Shape> {
        if let Some((edits, flow)) = self.flowing.as_ref().and_then(Loading::take) {
            self.flowing = None;
            self.flow = flow.map(|f| (edits, Arc::new(f)));
            self.flow_shown = None;
        }
        let edits = terrain.edits();
        let stale = self.flow.as_ref().is_none_or(|(e, _)| *e != edits);
        if stale && self.flowing.is_none() && !self.stroking && !self.busy() {
            let terrain = terrain.clone();
            self.flowing = Some(Loading::start(ctx, move || (edits, terrain.read(Flow::of))));
        }
        let Some((flow_edits, flow)) = &self.flow else {
            return Vec::new();
        };
        let remake = self.flow_shown.as_ref().is_none_or(|s| {
            let moved = (s.around[0] - around[0]).hypot(s.around[1] - around[1]) > flow::REACH_FT / 4.0;
            moved || s.edits != *flow_edits
        });
        if remake {
            self.flow_shown = Some(FlowShown {
                shapes: flow::overlay(flow, terrain, around[0], around[1]),
                around,
                edits: *flow_edits,
            });
        }
        self.flow_shown
            .as_ref()
            .map(|s| s.shapes.clone())
            .unwrap_or_default()
    }

    /// Whether erosion's running, so nothing else may change the ground.
    fn busy(&self) -> bool {
        self.finds.scanning()
            || self.job.is_some()
            || self.grow.progress().is_some()
            || self.gathering.busy()
            || self.roads.busy()
    }

    fn save(&mut self) {
        self.harden();
        if let Some(editing) = &mut self.editing {
            self.problem = editing.save().err();
        }
    }

    /// The row over the view: Back, Undo, Redo, Save, and what's not saved.
    fn bar(&mut self, ui: &mut egui::Ui, packages: &Path) -> Nav {
        let mut nav = Nav::Stay;
        ui.horizontal(|ui| {
            let changed = self.editing.as_ref().is_some_and(Editing::changed);
            let busy = self.busy();
            if ui.add_enabled(!busy, egui::Button::new("‹ Back")).clicked() {
                if changed {
                    self.leaving = true;
                } else {
                    nav = Nav::Back;
                }
            }
            ui.add_space(12.0);
            ui.label(theme::heading(&self.title, 22.0));
            ui.add_space(24.0);
            let Some(editing) = &self.editing else {
                return;
            };
            let (can_undo, can_redo) = (editing.can_undo() && !busy, editing.can_redo() && !busy);
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo (Ctrl+Z)"))
                .clicked()
            {
                self.harden();
                self.pick.clear();
                self.finds.refresh();
                self.questing.refresh();
                self.editing.as_mut().expect("open").undo();
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Redo (Ctrl+Shift+Z)"))
                .clicked()
            {
                self.harden();
                self.pick.clear();
                self.finds.refresh();
                self.questing.refresh();
                self.editing.as_mut().expect("open").redo();
            }
            if ui
                .add_enabled(changed && !busy, egui::Button::new("Save (Ctrl+S)"))
                .clicked()
            {
                self.save();
            }
            ui.label(if changed { "Not saved" } else { "Saved" });
            ui.add_space(24.0);
            let label = if changed {
                "Save and play-test"
            } else {
                "Play-test"
            };
            if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                nav = self.play_test(packages);
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Records…"))
                .on_hover_text("The package's items and loot tables")
                .clicked()
            {
                let folder = self.editing.as_ref().expect("open").folder().to_path_buf();
                nav = Nav::open(crate::screens::records::RecordsScreen::open(&folder));
            }
        });
        nav
    }

    /// Saves the Land, then plays it in the app among the packages in `packages`, standing under
    /// the camera.
    fn play_test(&mut self, packages: &Path) -> Nav {
        self.save();
        let (Some(editing), Some(fly), None) = (&self.editing, &self.fly, &self.problem) else {
            return Nav::Stay;
        };
        let folder = editing.folder().to_path_buf();
        let land = editing.land().to_string();
        let (x, z) = (f64::from(fly.at.x), f64::from(fly.at.z));
        let y = editing.terrain().height_at(x, z).unwrap_or(0.0);
        let packages = packages.to_path_buf();
        let start: Starter = Box::new(move || {
            let world =
                World::open_among(&folder, &packages).map_err(|e| format!("couldn't read the Land: {e}"))?;
            Host::play_test(world, &land, [x, y, z])
        });
        Nav::open(PlayingScreen::hosted(&self.title, Host::tester(), start))
    }

    /// The rows of ground tools: which tool, then its settings, such as the brush's size and
    /// strength, and the steepness overlay.
    fn tools(&mut self, ui: &mut egui::Ui) {
        if self.editing.is_none() {
            return;
        }
        let busy = self.busy();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // The cave tools are behind one button, with a row of their own, and so are those that
            // look the Land over.
            let shown = |t: &Tool| match t {
                Tool::Caves | Tool::Review => true,
                t => !t.caves() && !t.reviews(),
            };
            for tool in Tool::ALL.into_iter().filter(shown) {
                let now = self.brush.tool;
                let grouped = tool.caves() && now.caves() || tool.reviews() && now.reviews();
                let chosen = ui
                    .add_enabled(
                        !busy,
                        egui::Button::selectable(grouped || now == tool, tool.name()),
                    )
                    .on_hover_text(tool.tip());
                if chosen.clicked() && now != tool && !grouped {
                    self.harden();
                    self.brush.pick(tool);
                    self.water.start_over(tool);
                }
            }
        });
        // The tool's settings on a row of their own, so the view's the same size whatever tool
        // while they fit on one line.
        ui.horizontal_wrapped(|ui| {
            if self.brush.tool.reviews() {
                self.review_switch(ui);
            }
            if self.brush.tool.erodes() {
                self.erosion_tools(ui);
                return;
            }
            if self.brush.tool.waters() {
                self.water_tools(ui);
                return;
            }
            if self.brush.tool.caves() {
                self.cave_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Biome {
                self.biome_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Climate {
                self.climate_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Paint {
                self.paint_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Grow {
                self.grow_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Object {
                self.object_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Structure {
                self.structure_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Template {
                self.template_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Slab {
                self.slab_tools(ui);
                return;
            }
            if matches!(self.brush.tool, Tool::Graveyard | Tool::Arrival) {
                self.marker_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Gather {
                self.gather_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Zone {
                self.zone_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Location {
                self.location_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Road {
                self.road_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Place {
                self.place_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Finds {
                self.find_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Review {
                self.review_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Way {
                self.way_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Measure {
                self.measure_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Quest {
                self.quest_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Unit {
                self.unit_tools(ui);
                return;
            }
            if self.brush.tool == Tool::SpawnArea {
                self.spawn_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Pick {
                self.pick_tools(ui);
                return;
            }
            if self.brush.tool == Tool::Flow {
                if self.flowing.is_some() {
                    ui.spinner();
                    ui.label("Working out where water runs…");
                } else if let Some((_, flow)) = &self.flow {
                    ui.label(format!(
                        "{} basins · {} pits 4 ft deep or more",
                        flow.basins,
                        flow.pits.len()
                    ));
                }
                ui.checkbox(&mut self.show_steep, "Show ground too steep to walk");
                ui.checkbox(&mut self.fogged, "Fog as in play");
                return;
            }
            if self.brush.tool == Tool::Ridge {
                let mut roughness = self.ridge.ridge.roughness;
                let rough = ui.add(egui::Slider::new(&mut roughness, 0.0..=10.0).text("Roughness (%)"));
                let reroll = ui
                    .button("New pattern")
                    .on_hover_text("Jag the crests another way");
                if rough.changed() || reroll.clicked() {
                    self.ridge.ridge.roughness = roughness;
                    if reroll.clicked() {
                        self.ridge.ridge.seed += 1;
                    }
                    self.raise_ridge(Outcome::Changed);
                }
                if ui
                    .add_enabled(self.ridge.active(), egui::Button::new("Done"))
                    .on_hover_text("Leave the ridge as plain ground")
                    .clicked()
                {
                    self.harden();
                }
                ui.checkbox(&mut self.show_steep, "Show ground too steep to walk");
                ui.checkbox(&mut self.fogged, "Fog as in play");
                return;
            }
            let (least, most) = radii(self.across);
            ui.add(
                egui::Slider::new(&mut self.brush.radius, least..=most)
                    .logarithmic(true)
                    .clamping(egui::SliderClamping::Never)
                    .fixed_decimals(0)
                    .text("Size (ft)"),
            );
            if self.brush.tool == Tool::Fill {
                let mut level = self.brush.level.unwrap_or_default();
                let changed = ui
                    .add(
                        egui::DragValue::new(&mut level)
                            .speed(0.5)
                            .suffix(" ft")
                            .prefix("Level "),
                    )
                    .changed();
                if changed {
                    self.brush.level = Some(level);
                }
                egui::ComboBox::from_label("Kind")
                    .selected_text(kind_name(self.brush.kind))
                    .show_ui(ui, |ui| {
                        for kind in [Kind::Lake, Kind::Pond, Kind::Swamp] {
                            ui.selectable_value(&mut self.brush.kind, kind, kind_name(kind));
                        }
                    });
            } else {
                ui.add(egui::Slider::new(&mut self.brush.strength, 0.05..=1.0).text("Strength"));
            }
            ui.checkbox(&mut self.show_steep, "Show ground too steep to walk");
            ui.checkbox(&mut self.fogged, "Fog as in play");
        });
        let tip = match self.brush.ramp_from {
            Some(_) => "Click where the ramp ends",
            None if self.brush.tool == Tool::Biome => self.biome.how.tip(),
            None if self.brush.tool == Tool::Grow => self.grow.over.tip(),
            None => self.brush.tool.tip(),
        };
        ui.horizontal(|ui| {
            ui.label(theme::muted(tip));
            if let Some([_, ground, _]) = self.under {
                ui.add_space(16.0);
                let water = self
                    .under_water
                    .map(|w| format!(" · water {w:.1} ft"))
                    .unwrap_or_default();
                ui.label(theme::muted(format!("Ground here {ground:.1} ft{water}")));
            }
        });
    }

    /// The erosion tools' settings: the whole Land or the points laid, how much, Erode's style,
    /// and Run; or while it runs, how far along it is and Stop.
    fn erosion_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.job {
            let status = job.status();
            let doing = match status.stage {
                Stage::Reading => "Reading the ground…",
                Stage::Eroding => "Eroding…",
                Stage::Finishing | Stage::Done => "Finishing…",
            };
            ui.add(
                egui::ProgressBar::new(status.progress as f32)
                    .desired_width(240.0)
                    .show_percentage(),
            );
            ui.label(doing);
            if ui
                .button("Stop")
                .on_hover_text("Stop and put the ground back")
                .clicked()
            {
                job.stop();
            }
            return;
        }
        ui.checkbox(&mut self.whole, "Whole Land");
        let steps = match self.brush.tool {
            Tool::Valleys => &mut self.valley_steps,
            _ => &mut self.erode_steps,
        };
        ui.add(
            egui::Slider::new(steps, 10..=MOST_STEPS)
                .logarithmic(true)
                .text("Amount"),
        );
        if self.brush.tool == Tool::Erode {
            egui::ComboBox::from_label("Style")
                .selected_text(style_name(self.style))
                .show_ui(ui, |ui| {
                    for style in [Style::Mountains, Style::Hills] {
                        ui.selectable_value(&mut self.style, style, style_name(style));
                    }
                });
        }
        if ui
            .add_enabled(!self.area.is_empty(), egui::Button::new("Clear points"))
            .clicked()
        {
            self.area.clear();
        }
        let ready = self.erosion_area().is_some();
        let run = ui
            .add_enabled(ready, egui::Button::new("Run"))
            .on_disabled_hover_text("Click three points round the ground first, or tick Whole Land");
        if run.clicked() {
            self.run(ui.ctx());
        }
        ui.checkbox(&mut self.show_steep, "Show ground too steep to walk");
        ui.checkbox(&mut self.fogged, "Fog as in play");
    }

    /// The Biome tool's settings: the biome, sparse, how it paints, and the ground it keeps to.
    fn biome_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.biome_problem {
            ui.label(format!("The Land's biomes couldn't be read: {problem}"));
            return;
        }
        let names = self
            .editing
            .as_ref()
            .map(Editing::biome_names)
            .unwrap_or_default();
        let none = "None: the climate's";
        egui::ComboBox::from_label("Biome")
            .selected_text(self.biome.biome.as_deref().unwrap_or(none))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.biome.biome, None, none);
                for name in names {
                    let shown = name.clone();
                    ui.selectable_value(&mut self.biome.biome, Some(name), shown);
                }
            });
        ui.add_enabled(
            self.biome.biome.is_some(),
            egui::Checkbox::new(&mut self.biome.sparse, "Sparse"),
        )
        .on_hover_text("Fewer trees");
        for how in How::ALL {
            if ui
                .add(egui::Button::selectable(self.biome.how == how, how.name()))
                .on_hover_text(how.tip())
                .clicked()
            {
                self.biome.how = how;
            }
        }
        match self.biome.how {
            How::Brush => {
                let (least, most) = radii(self.across);
                ui.add(
                    egui::Slider::new(&mut self.brush.radius, least..=most)
                        .logarithmic(true)
                        .clamping(egui::SliderClamping::Never)
                        .fixed_decimals(0)
                        .text("Size (ft)"),
                );
            }
            How::Area => {
                if ui
                    .add_enabled(!self.biome.area.is_empty(), egui::Button::new("Clear points"))
                    .clicked()
                {
                    self.biome.area.clear();
                }
                let shape = self.biome.area_shape();
                let paint = ui
                    .add_enabled(shape.is_some(), egui::Button::new("Paint"))
                    .on_disabled_hover_text("Click three points round the ground first");
                if let (true, Some(shape), Some(editing)) = (paint.clicked(), shape, &mut self.editing) {
                    let only = self.biome.only();
                    self.problem = editing.paint_biome(&shape, &only, self.biome.painted()).err();
                    editing.end_stroke();
                    self.biome.area.clear();
                }
            }
            How::Fill => {}
        }
        ui.separator();
        ui.label("Only where");
        band(ui, "Slope (°)", &mut self.biome.slope, [0.0, 35.0], 0.0..=90.0);
        band(
            ui,
            "Height (ft)",
            &mut self.biome.height,
            [0.0, 500.0],
            -1000.0..=20000.0,
        );
        let mut near = self.biome.water.is_some();
        if ui.checkbox(&mut near, "Water").changed() {
            self.biome.water = near.then_some(100.0);
        }
        if let Some(water) = &mut self.biome.water {
            let mut within = *water >= 0.0;
            let mut ft = water.abs();
            egui::ComboBox::from_id_salt("water")
                .selected_text(if within { "within" } else { "beyond" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut within, true, "within");
                    ui.selectable_value(&mut within, false, "beyond");
                });
            ui.add(egui::DragValue::new(&mut ft).range(1.0..=5280.0).suffix(" ft"));
            *water = if within { ft } else { -ft };
        }
    }

    /// The Climates tool's settings: the Land's climate, its picks, the area being laid and the
    /// climate it's to have, and the areas there are.
    fn climate_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.biome_problem {
            ui.label(format!("The Land's biomes couldn't be read: {problem}"));
            return;
        }
        let Some(editing) = &mut self.editing else {
            return;
        };
        let mut climate = editing.climate();
        egui::ComboBox::from_label("Land's climate")
            .selected_text(climate_name(climate))
            .show_ui(ui, |ui| {
                for c in Climate::ALL {
                    ui.selectable_value(&mut climate, c, climate_name(c));
                }
            });
        if climate != editing.climate() {
            self.problem = editing.set_climate(climate).err();
        }
        ui.toggle_value(&mut self.picks_open, "Biomes for each…")
            .on_hover_text("Which biome each climate gives each kind of ground");
        ui.separator();
        egui::ComboBox::from_label("New area's climate")
            .selected_text(climate_name(self.area_climate))
            .show_ui(ui, |ui| {
                for c in Climate::ALL {
                    ui.selectable_value(&mut self.area_climate, c, climate_name(c));
                }
            });
        if ui
            .add_enabled(!self.climate_area.is_empty(), egui::Button::new("Clear points"))
            .clicked()
        {
            self.climate_area.clear();
        }
        let ring = self.climate_area.ring();
        let add = ui
            .add_enabled(ring.is_some(), egui::Button::new("Add area"))
            .on_disabled_hover_text("Click three points round the ground first");
        if let (true, Some(ring)) = (add.clicked(), ring) {
            let points = ring.iter().map(|p| (p[0], p[1])).collect();
            let area = Area {
                climate: self.area_climate,
                points,
            };
            self.problem = editing.add_climate_area(area).err();
            self.climate_area.clear();
        }
        for (id, area) in editing.climate_areas() {
            let label = format!("Remove {id}, {}", climate_name(area.climate));
            if ui.button(label).on_hover_text("Take this area away").clicked() {
                self.problem = editing.remove_climate_area(&id).err();
            }
        }
    }

    /// The Grow tool's settings: an area or a biome's region, Grow and Regrow; or while it grows,
    /// how far along it is.
    fn grow_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.biome_problem {
            ui.label(format!("The Land's biomes couldn't be read: {problem}"));
            return;
        }
        if let Some(progress) = self.grow.progress() {
            ui.add(
                egui::ProgressBar::new(progress as f32)
                    .desired_width(240.0)
                    .show_percentage(),
            );
            ui.label("Growing…");
            return;
        }
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        for over in Over::ALL {
            ui.selectable_value(&mut self.grow.over, over, over.name());
        }
        if self.grow.over == Over::Area {
            if ui
                .add_enabled(!self.grow.area.is_empty(), egui::Button::new("Clear points"))
                .clicked()
            {
                self.grow.area.clear();
            }
            let grow = ui
                .add_enabled(self.grow.area.ring().is_some(), egui::Button::new("Grow"))
                .on_hover_text("Fill the area with what its biomes grow, in place of what was grown there")
                .on_disabled_hover_text("Click three points round the ground first");
            if grow.clicked() {
                self.problem = self.grow.grow_area(ui.ctx(), editing).err();
            }
        }
        let regrow = ui
            .add_enabled(self.grow.can_regrow(), egui::Button::new("Regrow"))
            .on_hover_text("Grow the last area again another way");
        if regrow.clicked() {
            self.problem = self.grow.regrow(ui.ctx(), editing).err();
        }
        if let Some((cleared, placed)) = self.grow.done {
            ui.label(theme::muted(format!("Cleared {cleared}, placed {placed}")));
        }
    }

    /// The Paint tool's settings: the look, the biome's under the cursor first, Erase, the brush's
    /// size and its strength.
    fn paint_tools(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.biome_problem {
            ui.label(format!("The Land's biomes couldn't be read: {problem}"));
            return;
        }
        let all = &wanderdelve_render::looks::LOOKS.names;
        let choices = PaintTool::choices(&self.biome_looks, all);
        let shown = self.paint.look.clone().unwrap_or_else(|| "Erase".into());
        egui::ComboBox::from_label("Look")
            .selected_text(shown)
            .height(400.0)
            .show_ui(ui, |ui| {
                for (n, name) in choices.into_iter().enumerate() {
                    if n == self.biome_looks.len() && n > 0 {
                        ui.separator();
                    }
                    let shown = name.clone();
                    ui.selectable_value(&mut self.paint.look, Some(name), shown);
                }
            })
            .response
            .on_hover_text("The biome's looks under the cursor come first");
        let erasing = self.paint.look.is_none();
        if ui
            .add(egui::Button::selectable(erasing, "Erase"))
            .on_hover_text("Takes painting by hand away, back to the looks the biome gives the ground")
            .clicked()
        {
            self.paint.look = if erasing { Some("grass".into()) } else { None };
        }
        let (least, most) = radii(self.across);
        ui.add(
            egui::Slider::new(&mut self.brush.radius, least..=most)
                .logarithmic(true)
                .clamping(egui::SliderClamping::Never)
                .fixed_decimals(0)
                .text("Size (ft)"),
        );
        ui.add(egui::Slider::new(&mut self.paint.strength, 0.05..=1.0).text("Strength"));
    }

    /// The window of each climate's biome for each kind of ground, while it's open.
    fn picks_window(&mut self, ctx: &egui::Context) {
        let (true, Some(editing)) = (
            self.picks_open && self.brush.tool == Tool::Climate,
            &mut self.editing,
        ) else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Biomes for each climate and kind of ground")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("picks").striped(true).show(ui, |ui| {
                    ui.label("");
                    for kind in GroundKind::ALL {
                        ui.label(kind_label(kind));
                    }
                    ui.end_row();
                    for climate in Climate::ALL {
                        ui.label(climate_name(climate));
                        for kind in GroundKind::ALL {
                            let picked = editing.picked(climate, kind);
                            let shown = picked.as_deref().unwrap_or("as flat");
                            let named = format!("{} {}", climate_name(climate), kind_label(kind));
                            egui::ComboBox::from_id_salt((climate, kind))
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    for name in editing.fitting_biomes(climate, kind) {
                                        let on = picked.as_deref() == Some(name.as_str());
                                        if ui.selectable_label(on, &name).clicked() {
                                            chosen = Some((climate, kind, name));
                                        }
                                    }
                                })
                                .response
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &named)
                                });
                        }
                        ui.end_row();
                    }
                });
            });
        self.picks_open = open;
        if let Some((climate, kind, name)) = chosen {
            self.problem = editing.set_pick(climate, kind, &name).err();
        }
    }

    /// The keys the bar's buttons name.
    fn keys(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() || self.busy() {
            return;
        }
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let (redo, undo, save) = ui.input_mut(|i| {
            (
                i.consume_key(shift, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::S),
            )
        });
        if redo || undo {
            self.finds.refresh();
            self.questing.refresh();
            self.harden();
            self.pick.clear();
            // What the ghost would overlap may have changed.
            self.structure_ghost = None;
            self.template_ghost = None;
        }
        if let Some(editing) = &mut self.editing {
            if redo {
                editing.redo();
            } else if undo {
                editing.undo();
            }
        }
        if save {
            self.save();
        }
        if self.brush.tool == Tool::Object {
            self.object_keys(ui);
        }
        if self.brush.tool == Tool::Structure {
            self.structure_keys(ui);
        }
        if self.brush.tool == Tool::Template {
            self.template_keys(ui);
        }
        if self.brush.tool == Tool::Pick {
            self.pick_keys(ui);
        }
        if matches!(self.brush.tool, Tool::Graveyard | Tool::Arrival) {
            self.marker_keys(ui);
        }
        if self.brush.tool == Tool::Zone {
            self.zone_keys(ui);
        }
        if self.brush.tool == Tool::Location {
            self.location_keys(ui);
        }
        if self.brush.tool == Tool::Road {
            self.road_keys(ui);
        }
        if self.brush.tool == Tool::Place {
            self.place_keys(ui);
        }
        if self.brush.tool == Tool::Unit {
            self.unit_keys(ui);
        }
        if self.brush.tool.waters() {
            self.water_keys(ui);
        }
        if self.brush.tool.caves() {
            self.cave_keys(ui);
        }
    }

    /// What the camera's in.
    fn within(&self) -> Within {
        match (&self.editing, &self.fly) {
            (Some(editing), Some(fly)) => fly.within(editing.terrain()),
            _ => Within::Air,
        }
    }

    /// The terrain in 3D, flown over, filling what's left of the screen.
    fn view(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        if self.editing.is_none() || self.fly.is_none() {
            return;
        }
        let in_rock = self.within() == Within::Rock;
        ui.label(theme::muted(match self.walking {
            Some(_) => about::HINT,
            None if in_rock => ROCK_HINT,
            None => HINT,
        }));
        let rect = ui.available_rect_before_wrap();
        self.view_rect = Some(rect);
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if response.dragged_by(PointerButton::Secondary) {
            let d = response.drag_delta();
            self.fly.as_mut().expect("open").turn(d.x, d.y);
        }
        let on_foot = self.walk_on(ui, f64::from(dt));
        let (Some(editing), Some(fly)) = (&self.editing, &mut self.fly) else {
            return;
        };
        let terrain = editing.terrain().clone();
        let height = |x: f32, z: f32| terrain.height_at(f64::from(x), f64::from(z)).map(|h| h as f32);
        let picking = self.brush.tool == Tool::Pick;
        if !on_foot && !ui.ctx().egui_wants_keyboard_input() {
            let moving = ui.input(|i| {
                let axis = |plus: &[Key], minus: &[Key]| {
                    let down = |keys: &[Key]| keys.iter().any(|&k| i.key_down(k));
                    f32::from(u8::from(down(plus))) - f32::from(u8::from(down(minus)))
                };
                // The Pick tool's up and down arrows raise and lower what's picked.
                let (ahead, back): (&[Key], &[Key]) = match picking {
                    true => (&[Key::W], &[Key::S]),
                    false => (&[Key::W, Key::ArrowUp], &[Key::S, Key::ArrowDown]),
                };
                Moving {
                    forward: axis(ahead, back),
                    right: axis(&[Key::D, Key::ArrowRight], &[Key::A, Key::ArrowLeft]),
                    up: axis(&[Key::E], &[Key::Q]),
                }
            });
            // Flying down or up twice running goes through the ground, or a cave's floor or roof.
            let (taps, now) = ui.input(|i| {
                let tap = |e: &egui::Event| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        ..
                    } => match key {
                        Key::Q => Some(false),
                        Key::E => Some(true),
                        _ => None,
                    },
                    _ => None,
                };
                (i.events.iter().filter_map(tap).collect::<Vec<_>>(), i.time)
            });
            for up in taps {
                fly.tap(up, now);
            }
            if moving.up == 0.0 {
                fly.let_go();
            }
            if moving != Moving::default() {
                fly.fly(moving, dt, &*terrain);
                ui.ctx().request_repaint();
            }
        }
        if response.hovered() && !on_foot {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0.0 {
                fly.scroll(wheel, &*terrain);
            }
        }

        let aspect = rect.width() / rect.height().max(1.0);
        let camera = fly.camera(aspect);
        let pick = |p: egui::Pos2| {
            let x = (p.x - rect.left()) / rect.width() * 2.0 - 1.0;
            let y = 1.0 - (p.y - rect.top()) / rect.height() * 2.0;
            ground_hit(camera.at, camera.ray(x, y), height)
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let over = response.hovered() || self.stroking;
        // From inside a cave or the rock there's no ground to point at.
        let inside = fly.in_cave(&*terrain) || fly.in_rock(&*terrain);
        let pick = |p| (!inside).then(|| pick(p)).flatten();
        let cursor = pointer.filter(|_| over).and_then(pick);
        let middle = pick(rect.center());
        self.gathering.middle = middle.map(|g| [f64::from(g.x), f64::from(g.z)]);
        if let Some(seen) = cursor.or(middle) {
            let far = f64::from(seen.distance(camera.at));
            let half = f64::from((camera.fov / 2.0).to_radians().tan() * aspect);
            self.across = 2.0 * far * half;
        }
        let feet = |p: Vec3| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        self.under = cursor.map(feet);
        self.under_water = cursor.and_then(|p| terrain.water_at(f64::from(p.x), f64::from(p.z)));
        // Water's level starts 10 ft over the ground in the middle of the view.
        if self.brush.level.is_none()
            && let Some(seen) = middle
        {
            self.brush.level = Some((f64::from(seen.y) + 10.0).round());
        }
        let (pressed, down, released) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
            )
        });
        if self.brush.tool == Tool::Ridge {
            let outcome = {
                let editing = self.editing.as_ref().expect("open");
                let view = Seen {
                    camera: &camera,
                    rect,
                    editing,
                };
                let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
                let at = pointer.map(|p| [p.x, p.y]);
                match at {
                    Some(at) if pressed && response.hovered() => self.ridge.press(&view, at, hit),
                    Some(at) if released => self.ridge.release(&view, at),
                    Some(at) if down => {
                        self.ridge.drag_to(&view, at, hit);
                        Outcome::Nothing
                    }
                    _ if response.secondary_clicked() => self.ridge.stop().1,
                    _ => Outcome::Nothing,
                }
            };
            self.raise_ridge(outcome);
        }
        if self.brush.tool.erodes() && !self.whole && !self.busy() {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            match pointer.map(|p| [p.x, p.y]) {
                Some(at) if pressed && response.hovered() => self.area.press(&view, at, hit),
                _ if released => self.area.release(),
                _ if down => self.area.drag_to(hit),
                _ if response.secondary_clicked() => {
                    self.area.take_last();
                }
                _ => {}
            }
        }
        if self.brush.tool == Tool::Biome && self.biome.how == How::Area {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            match pointer.map(|p| [p.x, p.y]) {
                Some(at) if pressed && response.hovered() => self.biome.area.press(&view, at, hit),
                _ if released => self.biome.area.release(),
                _ if down => self.biome.area.drag_to(hit),
                _ if response.secondary_clicked() => {
                    self.biome.area.take_last();
                }
                _ => {}
            }
        }
        if self.brush.tool == Tool::Climate {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            match pointer.map(|p| [p.x, p.y]) {
                Some(at) if pressed && response.hovered() => self.climate_area.press(&view, at, hit),
                _ if released => self.climate_area.release(),
                _ if down => self.climate_area.drag_to(hit),
                _ if response.secondary_clicked() => {
                    self.climate_area.take_last();
                }
                _ => {}
            }
        }
        if self.brush.tool == Tool::Grow && self.biome_problem.is_none() && !self.busy() {
            let editing = self.editing.as_mut().expect("open");
            let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            match self.grow.over {
                Over::Area => {
                    let view = Seen {
                        camera: &camera,
                        rect,
                        editing,
                    };
                    match pointer.map(|p| [p.x, p.y]) {
                        Some(at) if pressed && response.hovered() => self.grow.area.press(&view, at, hit),
                        _ if released => self.grow.area.release(),
                        _ if down => self.grow.area.drag_to(hit),
                        _ if response.secondary_clicked() => {
                            self.grow.area.take_last();
                        }
                        _ => {}
                    }
                }
                Over::Region => {
                    if let (true, true, Some(at)) = (pressed, response.hovered(), hit) {
                        let grow = wanderdelve_edit::growing::Grow::BiomeAt(at);
                        self.problem = self.grow.start(ui.ctx(), editing, grow, 1).err();
                    }
                }
            }
        }
        if self.brush.tool == Tool::Paint && self.biome_problem.is_none() {
            let editing = self.editing.as_mut().expect("open");
            let here = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            if let Some(at) = here {
                self.biome_looks = editing.biome_looks(at[0], at[1]);
            }
            if pressed && response.hovered() && here.is_some() {
                self.stroking = true;
            }
            if self.stroking && down {
                let look = self
                    .paint
                    .look
                    .as_deref()
                    .map(wanderdelve_edit::painting::look_id);
                let dab = here.and_then(|at| self.paint.dab(at, self.brush.radius));
                if let Some(dab) = dab {
                    self.problem = match look.transpose() {
                        Ok(look) => editing.paint_look(&dab, self.paint.strength, look).err(),
                        Err(e) => Some(e),
                    };
                }
                ui.ctx().request_repaint();
            } else if self.stroking {
                self.stroking = false;
                self.paint.lift();
                editing.end_stroke();
            }
        }
        if self.brush.tool == Tool::Biome && self.biome_problem.is_none() {
            let editing = self.editing.as_mut().expect("open");
            let here = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
            let only = self.biome.only();
            match self.biome.how {
                How::Fill => {
                    if let (true, true, Some(at)) = (pressed, response.hovered(), here) {
                        let fill = wanderdelve_edit::biomes::paint::Shape::Fill { at };
                        self.problem = editing.paint_biome(&fill, &only, self.biome.painted()).err();
                        editing.end_stroke();
                    }
                }
                How::Brush => {
                    if pressed && response.hovered() && here.is_some() {
                        self.stroking = true;
                    }
                    if self.stroking && down {
                        let dab = here.and_then(|at| self.biome.dab(at, self.brush.radius));
                        if let Some(dab) = dab {
                            self.problem = editing.paint_biome_later(&dab, &only, self.biome.painted()).err();
                        }
                        ui.ctx().request_repaint();
                    } else if self.stroking {
                        self.stroking = false;
                        self.biome.lift();
                        editing.end_stroke();
                    }
                }
                How::Area => {}
            }
        }
        let hit = cursor.map(|p| [f64::from(p.x), f64::from(p.z)]);
        self.ghosts.clear();
        self.ghost_structures.clear();
        self.ghost_slabs.clear();
        self.place_object(hit, pressed && response.hovered());
        self.place_structure(hit, pressed && response.hovered());
        self.place_template(hit, pressed && response.hovered());
        let input = pick::Pointer {
            at: pointer,
            ground: cursor,
            pressed,
            down,
            released,
            add: ui.input(|i| i.modifiers.shift),
        };
        self.pick_input(&camera, rect, &input, response.hovered());
        self.slab_input(ui, &camera, rect, &input, response.hovered());
        self.marker_input(&camera, rect, &input, response.hovered());
        self.gather_input(&input, response.hovered());
        self.zone_input(&camera, rect, &input, response.hovered());
        self.location_input(&camera, rect, &input, response.hovered());
        self.road_input(ui.ctx(), &camera, rect, &input, response.hovered());
        self.place_input(&camera, rect, &input, response.hovered());
        self.way_input(&input, response.hovered());
        self.measure_input(&input, response.hovered());
        self.quest_input(&camera, rect, &input, response.hovered());
        self.unit_input(&camera, rect, &input, response.hovered());
        self.spawn_input(&camera, rect, &input, response.hovered());
        let back = response.secondary_clicked();
        self.water_input(&camera, rect, &input, (response.hovered(), back));
        self.cave_input(&camera, rect, &input, (response.hovered(), back));
        if let Some(tiles) = &self.tiles {
            tiles.set_ghost_slabs(std::mem::take(&mut self.ghost_slabs));
            tiles.set_ghosts(std::mem::take(&mut self.ghosts));
            tiles.set_ghost_structures(std::mem::take(&mut self.ghost_structures));
        }
        let editing = self.editing.as_mut().expect("open");
        if self.brush.tool != Tool::Ridge
            && self.brush.tool != Tool::Biome
            && self.brush.tool != Tool::Climate
            && self.brush.tool != Tool::Paint
            && self.brush.tool != Tool::Grow
            && !self.brush.tool.places()
            && !self.brush.tool.waters()
            && !self.brush.tool.erodes()
            && pressed
            && response.hovered()
            && let Some(at) = cursor
        {
            if self.brush.tool.clicks() {
                if let Some(op) = self.brush.click(feet(at)) {
                    self.problem = editing.apply(&op).err();
                    editing.end_stroke();
                }
            } else {
                self.brush.start(feet(at));
                self.stroking = true;
            }
        }
        if self.stroking && !matches!(self.brush.tool, Tool::Biome | Tool::Paint) {
            if down {
                if let Some((at, radius, share)) =
                    cursor.and_then(|at| self.brush.road_level(feet(at), f64::from(dt)))
                {
                    self.problem = editing.level_road(at, radius, share).err();
                } else if let Some(op) = cursor.and_then(|at| self.brush.dab(feet(at), f64::from(dt))) {
                    self.problem = editing.apply(&op).err();
                }
                ui.ctx().request_repaint();
            } else {
                self.stroking = false;
                editing.end_stroke();
            }
        }

        // Rings RING_PX points wide on the screen, whatever their size.
        let ft_per_point = self.across as f32 / rect.width().max(1.0);
        // What's laid on the ground is lifted about a point's worth of feet at its distance, to
        // stay over far ground the renderer draws coarser.
        let half_fov = (camera.fov / 2.0).to_radians().tan();
        let lift = |at: Vec3| at.distance(camera.at) * half_fov * 2.0 / rect.height().max(1.0);
        let mut shapes = Vec::new();
        if self.show_steep {
            let look = middle.unwrap_or(camera.at);
            let around = [f64::from(look.x), f64::from(look.z)];
            let now = ui.input(|i| i.time);
            let edits = terrain.edits();
            let stale = self.steep.as_ref().is_none_or(|s| {
                let moved = (s.around[0] - around[0]).hypot(s.around[1] - around[1]) > steep::REACH_FT / 4.0;
                moved || (s.edits != edits && (!self.stroking || now - s.made > STEEP_EVERY_S))
            });
            if stale {
                self.steep = Some(Steep {
                    shape: steep::overlay(&terrain, around[0], around[1]),
                    around,
                    edits,
                    made: now,
                });
            }
            if let Some(mut shape) = self.steep.as_ref().and_then(|s| s.shape.clone()) {
                shape.look.model[3][1] += lift(look);
                shapes.push(shape);
            }
        }
        if self.brush.tool == Tool::Flow {
            let look = middle.unwrap_or(camera.at);
            let around = [f64::from(look.x), f64::from(look.z)];
            shapes.extend(self.flow_overlay(ui.ctx(), &terrain, around));
        }
        shapes.extend(self.way_shapes(ui.ctx()));
        let ring = |center: Vec3, radius: f32, color: [f32; 3]| {
            let inner = (1.0 - RING_PX * ft_per_point / radius).clamp(0.5, 0.98);
            let mesh = disc(radius, inner, 0.0, std::f32::consts::TAU, center, 0.0, &height);
            area(Arc::new(mesh), center + Vec3::Y * lift(center), 0.0, color, 0.85)
        };
        let biome_ring = match self.brush.tool {
            Tool::Biome => self.biome.how == How::Brush,
            Tool::Climate | Tool::Lake | Tool::River | Tool::Channel | Tool::Shallows => false,
            _ => true,
        };
        let ringed = !matches!(self.brush.tool, Tool::Ridge | Tool::Flow)
            && !self.brush.tool.erodes()
            && !self.brush.tool.places()
            && biome_ring;
        if let Some(at) = cursor.filter(|_| ringed) {
            // Water fills from a point, so its tools mark the point, not a brush's size.
            let water = matches!(self.brush.tool, Tool::Fill | Tool::Drain);
            shapes.push(match water {
                _ if self.brush.tool == Tool::Touch => {
                    ring(at, self.water.touch_radius as f32, [0.4, 0.75, 1.0])
                }
                true => ring(at, ft_per_point * 10.0, [0.4, 0.75, 1.0]),
                false => ring(at, self.brush.radius as f32, [1.0, 1.0, 1.0]),
            });
        }
        if let Some([x, y, z]) = self.brush.ramp_from {
            let r = (self.brush.radius / 2.0) as f32;
            shapes.push(ring(Vec3::new(x as f32, y as f32, z as f32), r, [1.0, 0.85, 0.2]));
        }
        for (at, r) in self.picked_rings() {
            shapes.push(ring(at, r, [1.0, 0.88, 0.4]));
        }
        for (at, r) in self.inside_rings() {
            shapes.push(ring(at, r, [0.88, 0.25, 0.23]));
        }
        *self.shapes.lock().expect("the editor's shapes") = shapes;

        // What's drawn over the view stays off the tools above it.
        ui.shrink_clip_rect(rect);
        ui.painter().rect_filled(rect, 0.0, theme::PANEL);
        if let Some(id) = shared.view_texture {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }
        if self.brush.tool == Tool::Ridge {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            draw_ridge(ui.painter(), &self.ridge, &view, pointer.filter(|_| over));
        }
        if self.brush.tool.erodes() && !self.whole {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let to = pointer.filter(|_| over && self.job.is_none());
            self.area
                .draw(ui.painter(), &view, to, egui::Color32::from_rgb(140, 220, 255));
        }
        if self.brush.tool == Tool::Biome && self.biome.how == How::Area {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let to = pointer.filter(|_| over);
            self.biome
                .area
                .draw(ui.painter(), &view, to, egui::Color32::from_rgb(170, 240, 140));
        }
        if self.brush.tool == Tool::Climate {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            for (_, area) in editing.climate_areas() {
                let mut laid = Polygon::default();
                laid.points = area.points.iter().map(|&(x, z)| [x, z]).collect();
                laid.draw(ui.painter(), &view, None, climate_colour(area.climate));
            }
            let to = pointer.filter(|_| over);
            self.climate_area
                .draw(ui.painter(), &view, to, egui::Color32::WHITE);
        }
        if self.brush.tool == Tool::Grow && self.grow.over == Over::Area {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let to = pointer.filter(|_| over && !self.busy());
            self.grow
                .area
                .draw(ui.painter(), &view, to, egui::Color32::from_rgb(120, 220, 120));
        }
        self.draw_pick_box(ui.painter());
        self.draw_slab_lines(ui.painter(), &camera, rect);
        self.draw_markers(ui.painter(), &camera, rect);
        self.draw_gathering(ui.painter(), &camera, rect);
        self.draw_zones(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_locations(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_roads(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_places(ui.painter(), &camera, rect);
        self.draw_finds(
            ui.painter(),
            &camera,
            rect,
            pointer.filter(|_| over),
            response.clicked(),
        );
        self.draw_review(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_not_ready(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_way(ui.painter(), &camera, rect);
        self.draw_measure(ui.painter(), &camera, rect);
        self.draw_quest(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_units(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_spawn_areas(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_water(ui.painter(), &camera, rect, pointer.filter(|_| over));
        self.draw_caves(ui.painter(), &camera, rect, pointer.filter(|_| over));
        if self.brush.tool == Tool::Pick
            && let Some(middle) = self.picked_middle()
        {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            self.handles.draw(ui.painter(), &view, middle);
        }
        self.object_strip(ui.ctx(), shared, rect);
        self.structure_strip(ui.ctx(), rect);
        self.template_strip(ui.ctx(), rect);
        let snapping = self.brush.tool == Tool::Object;
        if let (true, Some(at)) = (snapping && self.grid.on, cursor) {
            let editing = self.editing.as_ref().expect("open");
            let view = Seen {
                camera: &camera,
                rect,
                editing,
            };
            let around = self.grid.snap([f64::from(at.x), f64::from(at.z)]);
            self.grid.draw(ui.painter(), &view, around);
        }
        let help: Vec<&str> = match self.brush.tool {
            Tool::Ridge => self.ridge.help().to_vec(),
            Tool::Biome => vec![self.biome.how.tip()],
            Tool::Grow => vec![self.grow.over.tip()],
            Tool::Slab => vec![self.slab.mode.tip()],
            tool => vec![tool.tip()],
        };
        help_pane(ui.painter(), rect, self.brush.tool.name(), &help);
        self.view_buttons(ui.ctx(), rect);
        let scale = ui.ctx().pixels_per_point();
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
            camera,
            sky: Sky::day(),
            fogged: self.fogged,
            within: self.within(),
            ground: self
                .tiles
                .clone()
                .map(|t| t as wanderdelve_render::ground::loader::Shared),
            particles: None,
            shapes: Some(self.shapes.clone()),
            figures: None,
        });
    }

    /// The buttons over the view's bottom left corner, which no tool's panel takes: what isn't
    /// ready, and walking about. They're in a layer of their own, so a press on one isn't a press
    /// on the view.
    fn view_buttons(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let busy = self.busy();
        let back = egui::Frame::new()
            .fill(egui::Color32::from_black_alpha(170))
            .corner_radius(6.0);
        egui::Area::new(egui::Id::unique("view buttons"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(rect.left_bottom() + egui::vec2(8.0, -8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    back.show(ui, |ui| self.ready_button(ui));
                    back.show(ui, |ui| ui.add_enabled_ui(!busy, |ui| self.walk_button(ui)));
                });
            });
    }

    /// Asks whether to leave with changes not saved.
    fn ask_to_leave(&mut self, ui: &mut egui::Ui) -> Nav {
        let mut nav = Nav::Stay;
        egui::Window::new("Leave without saving?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.label("This Land has changes that aren't saved.");
                ui.horizontal(|ui| {
                    if ui.button("Save and leave").clicked() {
                        self.save();
                        if self.problem.is_none() {
                            nav = Nav::Back;
                        }
                        self.leaving = false;
                    }
                    if ui.button("Leave without saving").clicked() {
                        nav = Nav::Back;
                    }
                    if ui.button("Stay").clicked() {
                        self.leaving = false;
                    }
                });
            });
        nav
    }
}

impl Screen for EditScreen {
    fn keeps_typing(&self) -> bool {
        true
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn has_header(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        self.opened(ui.ctx(), shared.folders.packages());
        self.show_biomes();
        self.take_job();
        self.take_fill();
        self.road_jobs(ui.ctx());
        self.keep_ready(ui.ctx());
        if let Some(editing) = &mut self.editing {
            self.grow.take(editing);
        }
        self.picks_window(ui.ctx());
        // Escape is Back, which asks first when there are changes not saved.
        let mut escaped = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escaped && self.walking.take().is_some() {
            escaped = false;
        }
        // Escape stops laying a ridge, or lets go of its point, before it's Back.
        if escaped && self.brush.tool == Tool::Ridge {
            let (stopped, outcome) = self.ridge.stop();
            self.raise_ridge(outcome);
            escaped = !stopped;
        }
        // Escape takes back the erosion tools' last point before it's Back, where they work on
        // points, and does nothing while erosion runs.
        if escaped && self.brush.tool.erodes() && (self.busy() || !self.whole && self.area.take_last()) {
            escaped = false;
        }
        if escaped
            && self.brush.tool == Tool::Biome
            && self.biome.how == How::Area
            && self.biome.area.take_last()
        {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Climate && self.climate_area.take_last() {
            escaped = false;
        }
        if escaped
            && self.brush.tool == Tool::Grow
            && self.grow.over == Over::Area
            && self.grow.area.take_last()
        {
            escaped = false;
        }
        if escaped && self.brush.tool.waters() && self.water_escape() {
            escaped = false;
        }
        if escaped && self.brush.tool.caves() && self.cave_escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Slab && self.slab.escape() {
            escaped = false;
        }
        if escaped
            && matches!(self.brush.tool, Tool::Graveyard | Tool::Arrival)
            && self.marking.picked.take().is_some()
        {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Zone && self.zoning.escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::SpawnArea && self.spawn_escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Way && self.ways.escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Measure && self.measuring.escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Quest && self.questing.escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Unit && self.unit_escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Place && self.placing.markers.picked.take().is_some() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Road && self.roading.escape() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Location && (self.region_escape() || self.locating.escape()) {
            escaped = false;
        }
        // Escape stops pasting, then lets go of what's picked, before it's Back.
        if escaped && self.brush.tool == Tool::Pick && self.pasting.take().is_some() {
            escaped = false;
        }
        if escaped && self.brush.tool == Tool::Pick && !self.pick.is_empty() {
            self.pick.clear();
            escaped = false;
        }
        let mut nav = self.bar(ui, &shared.folders.packages());
        if escaped {
            if self.editing.as_ref().is_some_and(Editing::changed) {
                self.leaving = true;
            } else {
                nav = Nav::Back;
            }
        }
        if let Some(problem) = &self.problem {
            ui.label(theme::muted(problem.as_str()));
        }
        if self.opening.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Opening the Land…");
            });
        }
        self.tools(ui);
        self.object_window(ui.ctx(), shared);
        self.structure_window(ui.ctx());
        self.template_window(ui.ctx());
        self.save_template_window(ui.ctx(), shared);
        self.settings_window(ui.ctx());
        self.clear_window(ui.ctx());
        self.coverage_window(ui.ctx());
        self.zone_window(ui.ctx());
        self.location_window(ui.ctx());
        self.place_window(ui.ctx());
        self.find_window(ui.ctx());
        self.review_window(ui.ctx());
        let origins = self.ready_window(ui.ctx());
        if !matches!(origins, Nav::Stay) {
            nav = origins;
        }
        self.quest_window(ui.ctx(), shared);
        self.unit_window(ui.ctx());
        self.unit_list_window(ui.ctx());
        self.spawn_window(ui.ctx());
        self.water_window(ui.ctx());
        self.cave_window(ui.ctx());
        self.keys(ui);
        self.view(ui, shared);
        if self.leaving {
            let asked = self.ask_to_leave(ui);
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        }
        nav
    }
}

/// The view as the ridge tool sees it.
struct Seen<'a> {
    camera: &'a Camera,
    rect: egui::Rect,
    editing: &'a Editing,
}

impl Seen<'_> {
    fn shown(&self) -> crate::editor::view::Shown<'_> {
        crate::editor::view::Shown {
            camera: self.camera,
            rect: self.rect,
        }
    }
}

impl ridge_tool::View for Seen<'_> {
    fn screen(&self, at: [f64; 2], y: f64) -> Option<[f32; 2]> {
        self.shown().screen(at, y)
    }

    fn ground(&self, at: [f64; 2]) -> f64 {
        self.editing.height_before_stroke(at[0], at[1]).unwrap_or(0.0)
    }

    fn feet_per_point(&self, at: [f64; 2], y: f64) -> f64 {
        self.shown().feet_per_point(at, y)
    }

    fn on_level(&self, at: [f32; 2], y: f64) -> Option<[f64; 2]> {
        self.shown().on_level(at, y)
    }
}

/// The ridge over the view: its crests, its points, the one selected with its ring and handles,
/// and while points are laid, a line from the last to the pointer.
fn draw_ridge(painter: &egui::Painter, tool: &RidgeTool, view: &Seen, pointer: Option<egui::Pos2>) {
    use ridge_tool::View as _;
    let pos = |p: [f32; 2]| egui::pos2(p[0], p[1]);
    let ridge = &tool.ridge;
    let crest = egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 230, 160));
    for c in &ridge.crests {
        if let (Some(a), Some(b)) = (tool.point_on_screen(view, c.a), tool.point_on_screen(view, c.b)) {
            painter.line_segment([pos(a), pos(b)], crest);
        }
    }
    if let (Some(Some(last)), Some(to)) = (tool.drawing, pointer)
        && let Some(from) = tool.point_on_screen(view, last)
    {
        painter.line_segment(
            [pos(from), to],
            egui::Stroke::new(1.5, egui::Color32::from_white_alpha(160)),
        );
    }
    let dark = egui::Stroke::new(1.5, egui::Color32::from_black_alpha(200));
    for i in 0..ridge.nodes.len() {
        let Some(p) = tool.point_on_screen(view, i) else {
            continue;
        };
        let fill = if tool.selected == Some(i) {
            egui::Color32::from_rgb(255, 200, 60)
        } else if ridge.is_end(i) {
            egui::Color32::from_rgb(170, 200, 255)
        } else {
            egui::Color32::WHITE
        };
        painter.circle(pos(p), 6.0, fill, dark);
    }
    if let Some((_, p)) = tool.ring(view) {
        painter.circle_stroke(
            pos(p),
            ridge_tool::RING_PX,
            egui::Stroke::new(3.0, egui::Color32::WHITE),
        );
    }
    if let Some((i, h)) = tool.height_handle(view)
        && let Some(p) = tool.point_on_screen(view, i)
    {
        painter.line_segment([pos(p), pos(h)], egui::Stroke::new(1.5, egui::Color32::WHITE));
        painter.rect(
            egui::Rect::from_center_size(pos(h), egui::vec2(10.0, 10.0)),
            1.0,
            egui::Color32::WHITE,
            dark,
            egui::StrokeKind::Middle,
        );
        painter.text(
            pos(h) + egui::vec2(9.0, 0.0),
            egui::Align2::LEFT_CENTER,
            format!("{:.0} ft", ridge.height(i)),
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
        );
    }
    for (c, i, side, p) in tool.side_handles(view) {
        let (spot, h) = ridge.handle_spot(c, i);
        if let Some(top) = view.screen(spot, h) {
            painter.line_segment(
                [pos(top), pos(p)],
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(140)),
            );
        }
        let angle = ridge.sides_at(c, i)[side as usize];
        painter.circle(pos(p), 5.0, egui::Color32::from_rgb(255, 210, 40), dark);
        painter.text(
            pos(p) + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{angle:.0}°"),
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
        );
    }
}

/// A small pane in the view's lower right saying how the tool works.
fn help_pane(painter: &egui::Painter, rect: egui::Rect, title: &str, lines: &[&str]) {
    let font = egui::FontId::proportional(13.0);
    let text = format!("{title}\n{}", lines.join("\n"));
    let galley = painter.layout(text, font, egui::Color32::WHITE, 360.0);
    let pad = egui::vec2(10.0, 8.0);
    let size = galley.size() + pad * 2.0;
    let at = rect.right_bottom() - size - egui::vec2(12.0, 12.0);
    painter.rect_filled(
        egui::Rect::from_min_size(at, size),
        6.0,
        egui::Color32::from_black_alpha(170),
    );
    painter.galley(at + pad, galley, egui::Color32::WHITE);
}
