//! The editor's screen: a Land's terrain in 3D, flown over and shaped with the ground brushes, the
//! ridge tool and erosion, with ground too steep to walk shown red if asked, a pane saying how the tool
//! works, undo, redo and saving, and play-testing it in the app. Erosion runs on a thread of its
//! own, the ground shown as it goes, and nothing else changes the ground till it's done.
//! Leaving with changes not saved asks first.

use self::erosion::{ERODE_STEPS, VALLEY_STEPS};
use self::flow::FlowShown;
use self::grabs::Takes;
use self::ground::Steep;
use self::overlay::Seen;
pub(super) use objects::kind_button;
use std::path::{Path, PathBuf};
#[cfg(test)]
pub(crate) use tool_panel::PANEL_WIDTH;
pub use you::{HINT, ROCK_HINT};

use egui::{Key, Modifiers};
use std::sync::{Arc, Mutex};

use glam::Vec3;
use wanderdelve_render::shapes::SharedShapes;

use crate::editor::biome_tool::{BiomeTool, How};
use crate::editor::brush::{Brush, Tool};
use crate::editor::fly::Fly;
use crate::editor::grow_tool::{GrowTool, Over};
use crate::editor::handles::Handles;
use crate::editor::object_tool::ObjectTool;
use crate::editor::paint_tool::PaintTool;
use crate::editor::pick::{floor_hit, ground_hit};
use crate::editor::picked::Picked;
use crate::editor::polygon::Polygon;
use crate::editor::ridge_tool::RidgeTool;
use crate::editor::selection::Selection;
use crate::editor::snap::SnapGrid;
use crate::editor::structure_tool::StructureTool;
use crate::editor::template_tool::TemplateTool;
use crate::editor::tiles::{Drawn, Tiles};
use crate::loading::Loading;
use crate::screen::{Nav, Screen};
use crate::screens::playing::{PlayingScreen, Starter};
use crate::screens::records::RecordsScreen;
use crate::screens::widgets::{Leaving, Typing, ask, ask_to_leave};
use crate::solo::Host;
use crate::{Shared, WorldView, theme};
use wanderdelve_edit::Editing;
use wanderdelve_edit::biomes::climate::Climate;
use wanderdelve_edit::erosion::Style;
use wanderdelve_edit::erosion::flow::Flow;
use wanderdelve_edit::erosion::job::Job;
use wanderdelve_edit::growing::Objects;
use wanderdelve_render::Within;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::objects::Catalogue;
use wanderdelve_world::World;
use wanderdelve_world::dungeons::End;

/// A Land opened, with why its biomes couldn't be read if they couldn't, or why it couldn't open.
/// The Land opened, a problem reading its biomes, and what draws its trees and objects.
type Opened = Result<(Editing, Option<String>, Option<Drawn>), String>;

/// What draws the trees and objects placed on the Land being edited, and its paint, from the packages in
/// `packages`, or None, said, where they can't be read.
fn drawn_objects(editing: &mut Editing, folder: &Path, packages: &Path) -> Option<Drawn> {
    let mut read = || -> Result<Drawn, String> {
        let set = wanderdelve_source::PackageSet::among(folder, &[packages.to_path_buf()])
            .map_err(|e| e.to_string())?;
        Ok(Drawn {
            grounds: crate::packages::ground_textures(&set),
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
    /// The Records screen to open once the Land's changes are saved.
    records: Option<RecordsScreen>,
    brush: Brush,
    /// A brush stroke is being made, the left button held since it started.
    stroking: bool,
    /// How wide the ground the screen shows is where the brush is, feet, for the brush's sizes.
    across: f64,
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
    /// In a dungeon, the height things go at where there's no floor, ft.
    level: f64,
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
    /// The cave themes and scores its packages have.
    looks: looks::Looks,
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
    portaling: portals::Portaling,
    linking: linkstones::Linking,
    /// The Graph tool's state.
    graphing: graph::Graphing,
    marker_name: Option<String>,
    /// The Gathering tool's state.
    gathering: gathering::Gathering,
    /// The Zones tool's state, and a field's text as it's typed.
    zoning: crate::editor::outline_tool::OutlineTool,
    zone_text: Typing,
    /// The Locations tool's outlines and region points.
    locating: crate::editor::outline_tool::OutlineTool,
    regioning: locations::RegionEdit,
    /// The Roads tool's clicks, and its routing.
    roading: crate::editor::road_tool::RoadTool,
    roads: roads::Roading,
    /// The Places tool's kind and clicks.
    placing: places::Placing,
    /// The Masses tool's state.
    massing: masses::Massing,
    /// The Groups tool's state.
    grouping: flow_groups::Grouping,
    /// The flow to work in once the Land's read again.
    flow_to_pick: Option<String>,
    /// The Flows tool's clicks.
    dungeon_flows: dungeon_flows::Flowing,
    /// The Mobs and NPCs tool's kinds, clicks and list.
    uniting: units::Uniting,
    /// The Units tool's Switches window, on an instanced Land.
    switching: switches::Switching,
    finds: finds::Review,
    /// What isn't ready on the Land, and the Review, Find a way and Measure tools' work.
    ready: ready::Readiness,
    /// The lights that look like another, and whether it's night.
    lights: lights::Lights,
    reviewing: review::Reviewing,
    ways: ways::Wayfinding,
    measuring: measure::Measuring,
    /// You in the Land, once it's shown, your body as it's drawn, and what the left button's doing.
    you: Option<you::You>,
    body: you::Body,
    press: grabs::Press,
    questing: quests::Questing,
    /// The Zone flow tools' state.
    planning: planning::Planning,
    /// The Spawn areas tool's outline, area picked and question.
    spawning: spawn_areas::Spawning,
    /// The Areas and the Worn ground tools.
    areas: outlined::Outlining,
    wearing: outlined::Outlining,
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
    /// The picked ladder's spot being dragged: by its top, or by its foot.
    spot_held: Option<bool>,
    /// The handles that move and turn what's picked, and whether things turn freely.
    handles: Handles,
    /// What was last copied, as a template, and while it's being pasted, its turn.
    copied: Option<wanderdelve_edit::templates::Template>,
    pasting: Option<f64>,
    /// The readable fields of the object picked, as they're typed.
    draft: Option<settings::Draft>,
    /// The loot tables there are, read once, and the items suggested for what was last typed.
    loot_tables: Option<Vec<wanderdelve_edit::naming::Named>>,
    /// The character flags an object can go by, once asked for.
    flags: Option<crate::form::Opts>,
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

mod atmospheres;
#[cfg(test)]
mod atmospheres_tests;
mod biomes;
mod boss_spots;
mod cave_draft;
mod cave_hands;
mod cave_joins;
mod caves;
mod dungeon_flows;
#[cfg(test)]
mod dungeon_tests;
mod erosion;
mod finds;
mod flow;
mod flow_groups;
mod gathering;
mod grabs;
mod graph;
mod ground;
mod ladder_spots;
mod lights;
mod linkstones;
mod locations;
mod looks;
mod markers;
mod masses;
mod measure;
mod objects;
mod outlined;
mod overlay;
mod pick;
mod places;
mod planning;
mod portals;
mod quests;
mod ready;
#[cfg(test)]
mod returned_tests;
mod review;
mod ridge;
mod roads;
mod save_template;
mod settings;
mod slabs;
mod spawn_areas;
mod structures;
mod switches;
#[cfg(test)]
mod switches_tests;
mod templates;
mod tool_panel;
mod units;
mod water;
mod ways;
mod you;
mod zones;
pub(crate) use zones::parse_levels;

/// Where the camera starts in dungeon `editing`: off from the middle of its structures, looking down
/// at them.
fn over_dungeon(editing: &Editing) -> Fly {
    /// How far off it starts, ft.
    const OFF_FT: f32 = 120.0;
    let placed = editing.structures();
    let n = placed.len().max(1) as f64;
    let middle = [0, 1, 2].map(|k| (placed.iter().map(|p| p.at[k]).sum::<f64>() / n) as f32);
    let mut fly = Fly::at(Vec3::ZERO, 0.0, -35.0);
    fly.look_at(Vec3::from_array(middle), OFF_FT);
    fly
}

/// Where you come into the place that's open by its first portal, or with none, its first Linkstone.
fn first_way_in(editing: &Editing) -> Option<[f64; 3]> {
    let portal = editing.portals_seen().into_iter().next().map(|e| End {
        at: e.portal.at,
        yaw: e.portal.yaw,
        width: e.portal.width,
        height: e.portal.height,
    });
    let stone = || {
        editing
            .linkstones()
            .into_iter()
            .next()
            .map(|s| End::new(s.at, s.yaw))
    };
    Some(portal.or_else(stone)?.clear())
}

impl EditScreen {
    /// Opens Land `land` of the package in source folder `folder`, or its only Land, off the
    /// window's thread once it shows.
    pub fn open(folder: &Path, land: Option<String>) -> EditScreen {
        let mut screen = EditScreen::titled(format!("Edit {}", folder.display()));
        screen.to_open = Some((folder.to_path_buf(), land));
        screen
    }

    /// Opens dungeon `id` of the package in source folder `folder`, the same.
    pub fn open_dungeon(folder: &Path, id: &str) -> EditScreen {
        EditScreen::open(folder, Some(wanderdelve_world::dungeons::ground_name(id)))
    }

    /// Whether the Graph tool's graph is shown in the view's place: in an old dungeon, or on a Land
    /// with a flow picked.
    fn graph_shown(&self) -> bool {
        self.brush.tool == Tool::Graph && (self.indoors() || self.flow_picked().is_some())
    }

    /// Whether it's a dungeon that's open.
    fn indoors(&self) -> bool {
        self.editing.as_ref().is_some_and(|e| e.dungeon().is_some())
    }

    /// In a dungeon, the height of the floor under the pointer, or the level where there's none.
    fn floor_under(&self) -> Option<f64> {
        self.indoors()
            .then(|| self.under.map_or(self.level, |[_, y, _]| y))
    }

    /// The screen called `title`, with no Land yet.
    fn titled(title: String) -> EditScreen {
        EditScreen {
            title,
            to_open: None,
            opening: None,
            editing: None,
            tiles: None,
            fly: None,
            problem: None,
            biome_problem: None,
            listed: None,
            leaving: false,
            records: None,
            brush: Brush::default(),
            stroking: false,
            across: 1500.0,
            fogged: false,
            steep: None,
            shapes: Arc::new(Mutex::new(Vec::new())),
            under: None,
            under_water: None,
            level: 0.0,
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
            looks: Default::default(),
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
            portaling: Default::default(),
            linking: Default::default(),
            graphing: Default::default(),
            marker_name: None,
            gathering: Default::default(),
            zoning: Default::default(),
            zone_text: Typing::default(),
            locating: Default::default(),
            regioning: Default::default(),
            roading: Default::default(),
            roads: Default::default(),
            placing: Default::default(),
            dungeon_flows: Default::default(),
            massing: Default::default(),
            grouping: Default::default(),
            flow_to_pick: None,
            uniting: Default::default(),
            switching: Default::default(),
            finds: Default::default(),
            ready: Default::default(),
            lights: Default::default(),
            reviewing: Default::default(),
            ways: Default::default(),
            measuring: Default::default(),
            you: None,
            body: Default::default(),
            press: Default::default(),
            questing: Default::default(),
            planning: Default::default(),
            spawning: Default::default(),
            areas: Default::default(),
            wearing: Default::default(),
            grid: SnapGrid::default(),
            pick: Selection::default(),
            reaches: Default::default(),
            inside: None,
            moving: None,
            spot_held: None,
            handles: Handles::default(),
            copied: None,
            pasting: None,
            draft: None,
            loot_tables: None,
            flags: None,
            item_hints: None,
            hinting: None,
            typing: None,
            typed: false,
            view_rect: None,
        }
    }

    /// The editor on a Land already open.
    pub fn of(editing: Editing) -> EditScreen {
        let mut screen = EditScreen::titled(String::new());
        screen.opening = Some(Loading::done(Ok((editing, None, None))));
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
                let place = match editing.dungeon() {
                    Some(_) => editing.place_name(),
                    None => editing.land(),
                };
                self.title = format!("Edit {} · {place}", editing.slug());
                if editing.dungeon().is_some() {
                    if !self.brush.tool.indoors() {
                        self.brush.pick(Tool::Structure);
                    }
                    self.fly.get_or_insert_with(|| over_dungeon(&editing));
                }
                let terrain = editing.terrain();
                let bounds = terrain.bounds().unwrap_or([0.0; 4]);
                let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
                // One read again is looked at from where it was.
                self.fly
                    .get_or_insert_with(|| Fly::over(bounds, terrain.height_at(middle.0, middle.1)));
                let tiles = Tiles::of(terrain.clone());
                if let Some(drawn) = drawn {
                    self.catalogue = Some(drawn.catalogue.clone());
                    self.objects = Some(drawn.objects.clone());
                    tiles.set_objects(drawn);
                }
                self.tiles = Some(Arc::new(tiles));
                let mut editing = editing;
                if let Some(flow) = self.flow_to_pick.take() {
                    // A flow taken away since is no longer worked in.
                    let _ = editing.pick_flow(Some(&flow));
                }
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

    /// Takes back the last change, or with `again` makes the last one taken back again.
    fn go_back(&mut self, again: bool) {
        self.finds.refresh();
        self.questing.refresh();
        self.harden();
        self.pick.clear();
        self.planning.let_go();
        // What the ghost would overlap may have changed.
        self.structure_ghost = None;
        self.template_ghost = None;
        if let Some(editing) = &mut self.editing {
            match again {
                true => editing.redo(),
                false => editing.undo(),
            };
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
                self.go_back(false);
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Redo (Ctrl+Shift+Z)"))
                .clicked()
            {
                self.go_back(true);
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
                nav = self.open_records(RecordsScreen::open);
            }
        });
        nav
    }

    /// Saves the Land, then plays it in the app among the packages in `packages`, standing where you
    /// are, or under there. Flying over a dungeon, with no ground to come down to, it starts inside
    /// the first portal, or with none, in front of the first Linkstone.
    fn play_test(&mut self, packages: &Path) -> Nav {
        self.save();
        let (Some(editing), Some([x, _, z]), None) = (&self.editing, self.here(), &self.problem) else {
            return Nav::Stay;
        };
        let folder = editing.folder().to_path_buf();
        let land = editing.land().to_string();
        let door = first_way_in(editing);
        let at = match (self.standing(), self.indoors()) {
            (Some([_, y, _]), _) => [x, y, z],
            (None, true) => door.unwrap_or([x, self.level, z]),
            (None, false) => [x, editing.terrain().height_at(x, z).unwrap_or(0.0), z],
        };
        let packages = packages.to_path_buf();
        let start: Starter = Box::new(move || {
            let world = World::open_among(&folder, &packages)
                .map_err(|e| format!("couldn't read the package: {e}"))?;
            Host::play_test(world, &land, at)
        });
        Nav::open(PlayingScreen::hosted(&self.title, Host::tester(), start))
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
            self.go_back(redo);
        }
        if save {
            self.save();
        }
        match self.brush.tool {
            Tool::Object => self.object_keys(ui),
            Tool::Structure => self.structure_keys(ui),
            Tool::Template => self.template_keys(ui),
            Tool::Pick => self.pick_keys(ui),
            Tool::Graveyard | Tool::Arrival => self.marker_keys(ui),
            Tool::Portal => self.portal_keys(ui),
            Tool::Linkstone => self.linkstone_keys(ui),
            Tool::Zone => self.zone_keys(ui),
            Tool::Location => self.location_keys(ui),
            Tool::Road => self.road_keys(ui),
            Tool::Place => self.place_keys(ui),
            Tool::Flows => self.flow_keys(ui),
            Tool::Masses => self.mass_keys(ui),
            Tool::Groups => self.group_keys(ui),
            Tool::Path => self.path_keys(ui),
            Tool::Forces => self.force_keys(ui),
            Tool::Unit => self.unit_keys(ui),
            Tool::Area | Tool::Worn => self.outlined_keys(ui),
            tool if tool.waters() => self.water_keys(ui),
            tool if tool.caves() => self.cave_keys(ui),
            _ => {}
        }
    }

    /// Escape stops what the tool's doing, or lets go of what it has, before it's Back. False when
    /// there was nothing.
    /// Closes a window that's showing whatever the tool's doing: the list of what's not ready
    /// first, then the tool's library or list.
    fn window_escape(&mut self) {
        let tool = self.brush.tool;
        let open = [
            (&mut self.ready.open, true),
            (&mut self.object.library_open, tool == Tool::Object),
            (&mut self.structure.library_open, tool == Tool::Structure),
            (&mut self.template.library_open, tool == Tool::Template),
            (&mut self.picks_open, tool == Tool::Climate),
            (&mut self.uniting.listing, tool == Tool::Unit),
        ];
        if let Some((open, _)) = open.into_iter().find(|(open, here)| **open && *here) {
            *open = false;
        }
    }

    fn tool_escape(&mut self) -> bool {
        // What was being dragged is left where it is, as a change of its own.
        if self.brush.tool.plans()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
        match self.brush.tool {
            Tool::Ridge => self.ridge_escape(),
            Tool::Biome => self.biome.how == How::Area && self.biome.area.take_last(),
            Tool::Climate => self.climate_area.take_last(),
            Tool::Grow => self.grow.over == Over::Area && self.grow.area.take_last(),
            Tool::Slab => self.slab.escape(),
            Tool::Graveyard | Tool::Arrival => self.marking.picked.take().is_some(),
            Tool::Portal => self.portaling.markers.picked.take().is_some(),
            Tool::Linkstone => self.linking.markers.picked.take().is_some(),
            Tool::Graph => self.graphing.escape(),
            Tool::Masses => self.massing.escape(),
            Tool::Groups => self.grouping.escape(),
            Tool::Zone => self.zoning.escape(),
            Tool::SpawnArea => self.spawn_escape(),
            Tool::Area | Tool::Worn => self.outlined_escape(),
            Tool::Way => self.ways.escape(),
            Tool::Measure => self.measuring.escape(),
            Tool::Quest => self.questing.escape(),
            Tool::Path => self.planning.path.escape(),
            Tool::Forces => self.planning.forces.escape(),
            Tool::QuestPlans => self.planning.quests.escape(),
            Tool::NpcPlans => self.planning.npcs.escape(),
            Tool::Unit => self.unit_escape(),
            Tool::Place => self.placing.markers.picked.take().is_some(),
            Tool::Flows => {
                let working = self.flow_picked().is_some();
                self.work_in(None);
                working
            }
            Tool::Road => self.roading.escape(),
            Tool::Location => self.region_escape() || self.locating.escape(),
            Tool::Pick if self.pasting.take().is_some() => true,
            Tool::Pick => {
                let picked = !self.pick.is_empty();
                self.pick.clear();
                picked
            }
            tool if tool.erodes() => self.erosion_escape(),
            tool if tool.waters() => self.water_escape(),
            tool if tool.caves() => self.cave_escape(),
            _ => false,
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
        let rect = ui.available_rect_before_wrap();
        self.view_rect = Some(rect);
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.move_you(ui, &response, f64::from(dt));
        let (Some(editing), Some(fly)) = (&self.editing, &self.fly) else {
            return;
        };
        let terrain = editing.terrain().clone();
        let height = |x: f32, z: f32| terrain.height_at(f64::from(x), f64::from(z)).map(|h| h as f32);

        let aspect = rect.width() / rect.height().max(1.0);
        let camera = fly.camera(aspect);
        let floors = |x: f32, z: f32| -> Vec<f32> {
            let you = self.you.as_ref();
            let sample = you
                .and_then(|you| crate::walker::WalkGround::sample(&you.footing, f64::from(x), f64::from(z)));
            sample.map_or_else(Vec::new, |s| s.footholds.iter().map(|&h| h as f32).collect())
        };
        let indoors = self.indoors();
        let pick = |p: egui::Pos2| {
            let x = (p.x - rect.left()) / rect.width() * 2.0 - 1.0;
            let y = 1.0 - (p.y - rect.top()) / rect.height() * 2.0;
            match indoors {
                true => floor_hit(camera.at, camera.ray(x, y), floors, self.level as f32),
                false => ground_hit(camera.at, camera.ray(x, y), height),
            }
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let over = response.hovered() || self.stroking;
        // From inside a cave or the rock there's no ground to point at.
        let inside = fly.in_cave(&terrain) || fly.in_rock(&terrain);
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
        let input = pick::Pointer {
            at: pointer,
            ground: cursor,
            hovered: response.hovered(),
            pressed: pressed && response.hovered(),
            down,
            released,
            add: ui.input(|i| i.modifiers.shift),
            back: response.secondary_clicked(),
            clicked: response.clicked(),
        };
        let mut takes = Takes::Nothing;
        if input.pressed || input.hovered && !input.down {
            takes = self.takes_drag(&camera, rect, &input);
        }
        if takes == Takes::Thing {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let input = self.share_press(ui.ctx(), input, takes);
        self.take_input(ui, &camera, rect, &input);
        self.brush_input(ui, &input, f64::from(dt));
        let show_steep = shared.options.editor.show_steep;
        let shapes = self.ground_shapes(ui, &camera, rect, (cursor, middle), &terrain, show_steep);
        *self.shapes.lock().expect("the editor's shapes") = shapes;

        // What's drawn over the view stays off the tools above it.
        ui.shrink_clip_rect(rect);
        ui.painter().rect_filled(rect, 0.0, theme::PANEL);
        if let Some(id) = shared.view_texture {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, egui::Color32::WHITE);
        }
        self.draw_tool(ui, shared, &camera, rect, &input, pointer.filter(|_| over));
        self.view_buttons(ui.ctx(), shared, rect);
        let figures = self.your_body(ui.ctx(), shared.folders.packages(), f64::from(dt));
        let scale = ui.ctx().pixels_per_point();
        shared.view = Some(WorldView {
            size: ((rect.width() * scale) as u32, (rect.height() * scale) as u32),
            camera,
            sky: self.sky(),
            fogged: self.fogged,
            sight_ft: None,
            backdrop: None,
            behind: false,
            within: self.within(),
            air: Default::default(),
            ground: self
                .tiles
                .clone()
                .map(|t| t as wanderdelve_render::ground::loader::Shared),
            particles: None,
            shapes: Some(self.shapes.clone()),
            figures: Some(figures),
            marks: Vec::new(),
        });
    }

    /// Gives the tools the pointer over the view at `rect`: the one chosen that works on the ground,
    /// then those that place things, which show their ghosts and let go of them when another's
    /// chosen, so they're told whichever it is.
    fn take_input(&mut self, ui: &egui::Ui, camera: &Camera, rect: egui::Rect, input: &pick::Pointer) {
        match self.brush.tool {
            Tool::Ridge => self.ridge_input(camera, rect, input),
            Tool::Biome => self.biome_input(ui.ctx(), camera, rect, input),
            Tool::Climate => self.climate_input(camera, rect, input),
            Tool::Grow => self.grow_input(ui.ctx(), camera, rect, input),
            Tool::Paint => self.paint_input(ui.ctx(), input),
            tool if tool.erodes() => self.erosion_input(camera, rect, input),
            _ => {}
        }
        let hit = input.spot();
        self.ghosts.clear();
        self.ghost_structures.clear();
        self.ghost_slabs.clear();
        let ground = input.ground.map(|g| [g.x, g.y, g.z].map(f64::from));
        self.place_object(hit, ground, input.pressed);
        self.place_structure(hit, input.pressed);
        self.place_template(hit, input.pressed);
        self.pick_input(camera, rect, input);
        self.slab_input(ui, camera, rect, input);
        self.marker_input(camera, rect, input);
        self.portal_input(camera, rect, input);
        self.linkstone_input(camera, rect, input);
        self.gather_input(input);
        self.zone_input(camera, rect, input);
        self.location_input(camera, rect, input);
        self.road_input(ui.ctx(), camera, rect, input);
        self.place_input(camera, rect, input);
        self.flow_input(camera, rect, input);
        self.mass_input(camera, rect, input);
        self.group_input(camera, rect, input);
        self.planning_input(camera, rect, input);
        self.way_input(input);
        self.measure_input(input);
        self.quest_input(camera, rect, input);
        self.unit_input(camera, rect, input);
        self.spawn_input(camera, rect, input);
        self.outlined_input(camera, rect, input);
        self.water_input(camera, rect, input);
        self.cave_input(camera, rect, input);
        if let Some(tiles) = &self.tiles {
            tiles.set_ghost_slabs(std::mem::take(&mut self.ghost_slabs));
            let mut ghosts = std::mem::take(&mut self.ghosts);
            ghosts.extend(self.linkstone_holders());
            tiles.set_ghosts(ghosts);
            tiles.set_ghost_structures(std::mem::take(&mut self.ghost_structures));
        }
    }

    /// Draws what the tools lay over the view at `rect`, with the pointer at `pointer` while it's
    /// over it. Each knows when to show, and what's drawn later is on top.
    fn draw_tool(
        &mut self,
        ui: &egui::Ui,
        shared: &mut Shared,
        camera: &Camera,
        rect: egui::Rect,
        input: &pick::Pointer,
        pointer: Option<egui::Pos2>,
    ) {
        let view = Seen::of(camera, rect, self.editing.as_ref().expect("open"));
        match self.brush.tool {
            Tool::Ridge => ridge::draw_ridge(ui.painter(), &self.ridge, &view, pointer),
            tool if tool.erodes() => self.draw_erosion(ui.painter(), &view, pointer),
            _ => self.draw_biomes(ui.painter(), &view, pointer),
        }
        self.draw_pick_box(ui.painter());
        self.draw_ladder_spots(ui.painter(), camera, rect);
        self.draw_slab_lines(ui.painter(), camera, rect);
        self.draw_markers(ui.painter(), camera, rect);
        self.draw_ends(ui.painter(), camera, rect);
        self.draw_linkstones(ui.painter(), camera, rect);
        self.draw_gathering(ui.painter(), camera, rect);
        self.draw_zones(ui.painter(), camera, rect, pointer);
        self.draw_locations(ui.painter(), camera, rect, pointer);
        self.draw_roads(ui.painter(), camera, rect, pointer);
        self.draw_places(ui.painter(), camera, rect);
        self.draw_flows(ui.painter(), camera, rect);
        self.draw_masses(ui.painter(), camera, rect);
        self.draw_groups(ui.painter(), camera, rect);
        self.draw_planning(ui.painter(), camera, rect, pointer);
        self.draw_finds(ui.painter(), camera, rect, pointer, input.clicked);
        self.draw_review(ui.painter(), camera, rect, pointer);
        self.draw_not_ready(ui.painter(), camera, rect, pointer);
        self.draw_lights(ui.painter(), camera, rect, pointer);
        self.draw_way(ui.painter(), camera, rect);
        self.draw_measure(ui.painter(), camera, rect);
        self.draw_quest(ui.painter(), camera, rect, pointer);
        self.draw_units(ui.painter(), camera, rect, pointer);
        self.draw_spawn_areas(ui.painter(), camera, rect, pointer);
        self.draw_outlined(ui.painter(), camera, rect, pointer);
        self.draw_water(ui.painter(), camera, rect, pointer);
        self.draw_caves(ui.painter(), camera, rect, pointer);
        if self.brush.tool == Tool::Pick
            && let Some(middle) = self.picked_middle()
        {
            let view = Seen::of(camera, rect, self.editing.as_ref().expect("open"));
            self.handles.draw(ui.painter(), &view, middle);
        }
        self.object_strip(ui.ctx(), shared, rect);
        self.structure_strip(ui.ctx(), rect);
        self.template_strip(ui.ctx(), rect);
        let snapping = self.brush.tool == Tool::Object;
        if let (true, Some(at)) = (snapping && self.grid.on, input.ground) {
            let view = Seen::of(camera, rect, self.editing.as_ref().expect("open"));
            let around = self.grid.snap([f64::from(at.x), f64::from(at.z)]);
            self.grid.draw(ui.painter(), &view, around);
        }
    }

    /// The buttons over the view's bottom left corner, which no tool's panel takes: what isn't
    /// ready, night and steep ground, under how many lights look like another. They're in a layer
    /// of their own, so a press on one isn't a press on the view.
    fn view_buttons(&mut self, ctx: &egui::Context, shared: &mut Shared, rect: egui::Rect) {
        let back = egui::Frame::new()
            .fill(egui::Color32::from_black_alpha(170))
            .corner_radius(6.0);
        egui::Area::new(egui::Id::unique("view buttons"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(rect.left_bottom() + egui::vec2(8.0, -8.0))
            .show(ctx, |ui| {
                if let Some(said) = self.lights_note() {
                    back.inner_margin(6.0)
                        .show(ui, |ui| ui.colored_label(ready::RED, said));
                }
                ui.horizontal(|ui| {
                    back.show(ui, |ui| self.ready_button(ui));
                    back.inner_margin(egui::Margin::symmetric(6, 0))
                        .show(ui, |ui| self.night_box(ui));
                    if !self.indoors() {
                        back.inner_margin(egui::Margin::symmetric(6, 0))
                            .show(ui, |ui| self.steep_box(ui, shared));
                    }
                });
            });
    }

    /// Flies to look at the ground at `at` from `from` ft off.
    fn look_near(&mut self, at: [f64; 2], from: f32) {
        if let (Some(editing), Some(fly)) = (&self.editing, &mut self.fly) {
            let y = editing.terrain().height_at(at[0], at[1]).unwrap_or(0.0);
            fly.look_at(glam::Vec3::new(at[0] as f32, y as f32, at[1] as f32), from);
        }
    }

    /// Ends a change made as one to undo, or says why it wasn't. Gives whether it was.
    fn keep<T>(&mut self, done: Result<T, String>) -> bool {
        if done.is_ok()
            && let Some(editing) = &mut self.editing
        {
            editing.end_stroke();
        }
        self.problem = done.err();
        self.problem.is_none()
    }

    /// Opens the package's records as `open` does. They can change what's on the Land, so it asks
    /// to save the Land's own changes first.
    fn open_records(&mut self, open: impl Fn(&Path) -> RecordsScreen) -> Nav {
        let Some(editing) = &self.editing else {
            return Nav::Stay;
        };
        let records = open(editing.folder());
        if editing.changed() {
            self.records = Some(records);
            return Nav::Stay;
        }
        Nav::open(records)
    }

    /// Reads the Land again as it's saved, with the same view, tool and flow worked in.
    fn read_again(&mut self) {
        let Some(editing) = &self.editing else {
            return;
        };
        let folder = editing.folder().to_path_buf();
        let mut again = EditScreen::open(&folder, Some(editing.land().to_string()));
        again.flow_to_pick = editing.flow().map(str::to_string);
        again.title.clone_from(&self.title);
        again.fly = self.fly.take();
        again.you = self.you.take();
        again.brush.pick(self.brush.tool);
        again.fogged = self.fogged;
        again.lights.night = self.lights.night;
        *self = again;
    }

    /// Asks to save the Land before its records open.
    fn ask_to_save_first(&mut self, ctx: &egui::Context) -> Nav {
        // Nothing half done is saved.
        if self.records.is_none() || self.busy() {
            return Nav::Stay;
        }
        let why = "Records can change what's on the Land, so its own changes are saved first.";
        let Some(yes) = ask(ctx, "Save this Land?", why, "Save and open records") else {
            return Nav::Stay;
        };
        let records = self.records.take();
        if yes {
            self.save();
            if self.problem.is_none()
                && let Some(records) = records
            {
                return Nav::open(records);
            }
        }
        Nav::Stay
    }

    /// Asks whether to leave with changes not saved.
    fn ask_to_leave(&mut self, ui: &mut egui::Ui) -> Nav {
        if self.busy() {
            return Nav::Stay;
        }
        let Some(answer) = ask_to_leave(ui.ctx(), "This Land has changes that aren't saved.") else {
            return Nav::Stay;
        };
        if answer == Leaving::Discard {
            return Nav::Back;
        }
        self.leaving = false;
        if answer == Leaving::Save {
            self.save();
            if self.problem.is_none() {
                return Nav::Back;
            }
        }
        Nav::Stay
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

    /// Reads the Land again where another screen wrote to its package, with the same view and tool.
    fn returned(&mut self, shared: &mut Shared) {
        let Some(editing) = &self.editing else {
            return;
        };
        let folder = editing.folder().to_path_buf();
        if !shared.written.remove(&folder) {
            return;
        }
        self.read_again();
    }

    fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) -> Nav {
        if let Some((folder, _)) = &self.to_open {
            // It's about to be read as it is now.
            shared.written.remove(folder);
        }
        self.opened(ui.ctx(), shared.folders.packages());
        self.show_biomes();
        self.take_job();
        self.take_fill();
        self.road_jobs(ui.ctx());
        self.keep_ready(ui.ctx());
        self.keep_lights(ui.ctx());
        if let Some(editing) = &mut self.editing {
            self.grow.take(editing);
        }
        self.picks_window(ui.ctx());
        // Escape cancels what the tool's doing, or else closes a window. Only Back leaves.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && !self.tool_escape() {
            self.window_escape();
        }
        let mut nav = self.bar(ui, &shared.folders.packages());
        if let Some(problem) = &self.problem {
            ui.label(theme::muted(problem.as_str()));
        }
        if self.opening.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Opening the Land…");
            });
        }
        // The graph's view isn't flown over.
        if self.editing.is_some() && !self.graph_shown() {
            let in_rock = self.within() == Within::Rock;
            ui.label(theme::muted(if in_rock { you::ROCK_HINT } else { you::HINT }));
        }
        self.tool_panel(ui);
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
        self.flow_window(ui.ctx());
        self.mass_window(ui.ctx());
        self.group_window(ui.ctx());
        self.planning_window(ui.ctx());
        self.find_window(ui.ctx());
        self.review_window(ui.ctx());
        let origins = self.ready_window(ui.ctx());
        if !matches!(origins, Nav::Stay) {
            nav = origins;
        }
        self.quest_window(ui.ctx(), shared);
        self.unit_window(ui.ctx());
        self.unit_list_window(ui.ctx());
        self.switch_window(ui.ctx());
        self.spawn_window(ui.ctx());
        self.outlined_window(ui.ctx());
        self.water_window(ui.ctx());
        self.cave_window(ui.ctx());
        self.keys(ui);
        // A dungeon's graph, or a flow's, takes the view's place.
        match self.graph_shown() {
            true => self.graph_view(ui),
            false => self.view(ui, shared),
        }
        let records = self.ask_to_save_first(ui.ctx());
        if !matches!(records, Nav::Stay) {
            nav = records;
        }
        if self.leaving {
            let asked = self.ask_to_leave(ui);
            if !matches!(asked, Nav::Stay) {
                nav = asked;
            }
        }
        nav
    }
}
