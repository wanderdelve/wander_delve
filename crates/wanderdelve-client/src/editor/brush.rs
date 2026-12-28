//! The ground tools as the editor's view runs them: which tool, its size in feet and its strength,
//! each frame's dab while the button's held, a ramp's two clicks, and water filled or drained by a
//! click. The operations are `wanderdelve_edit::ops`'.

use wanderdelve_edit::ops::{MOST_FT, Op};
use wanderdelve_edit::water::Kind;
use wanderdelve_ground::CELL_FT;

/// A ground tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Ramp,
    Ridge,
    Fill,
    Drain,
    Lake,
    River,
    Channel,
    Touch,
    Pools,
    Shallows,
    Valleys,
    Erode,
    Flow,
    Biome,
    Climate,
    Paint,
    Grow,
    Object,
    Structure,
    Template,
    Slab,
    Graveyard,
    Arrival,
    Portal,
    Linkstone,
    /// A Land's dungeon flows: where each is, and which one's worked in.
    Flows,
    /// A dungeon's graph: its sections, spaces, paths and routes.
    Graph,
    /// A flow's masses, and the markings of the ways between them.
    Masses,
    /// A flow's groups and patrols.
    Groups,
    Gather,
    Zone,
    Location,
    Road,
    LevelRoad,
    Place,
    Unit,
    Quest,
    Finds,
    Review,
    Way,
    Measure,
    SpawnArea,
    /// Outlines other things name.
    Area,
    /// Squares, yards and camp floors.
    Worn,
    /// The way through a zone, hub to hub, and what each hub's quests come to.
    Path,
    /// What pushes on what in a zone, as strokes and where they come from.
    Forces,
    /// A zone's quests before they're made, in lines.
    QuestPlans,
    /// The NPCs a zone has and needs.
    NpcPlans,
    Caves,
    Entrance,
    Join,
    Cavern,
    Passage,
    Blocks,
    Sculpt,
    SmoothRock,
    FlattenRock,
    Stamp,
    Pick,
}

impl Tool {
    pub const ALL: [Tool; 63] = [
        Tool::Raise,
        Tool::Lower,
        Tool::Smooth,
        Tool::Flatten,
        Tool::Ramp,
        Tool::Ridge,
        Tool::Fill,
        Tool::Drain,
        Tool::Lake,
        Tool::River,
        Tool::Channel,
        Tool::Touch,
        Tool::Pools,
        Tool::Shallows,
        Tool::Valleys,
        Tool::Erode,
        Tool::Flow,
        Tool::Biome,
        Tool::Climate,
        Tool::Paint,
        Tool::Grow,
        Tool::Object,
        Tool::Structure,
        Tool::Template,
        Tool::Slab,
        Tool::Graveyard,
        Tool::Arrival,
        Tool::Portal,
        Tool::Linkstone,
        Tool::Flows,
        Tool::Graph,
        Tool::Masses,
        Tool::Groups,
        Tool::Gather,
        Tool::Zone,
        Tool::Location,
        Tool::Area,
        Tool::Road,
        Tool::LevelRoad,
        Tool::Worn,
        Tool::Place,
        Tool::Unit,
        Tool::Quest,
        Tool::Path,
        Tool::Forces,
        Tool::QuestPlans,
        Tool::NpcPlans,
        Tool::Finds,
        Tool::Review,
        Tool::Way,
        Tool::Measure,
        Tool::SpawnArea,
        Tool::Caves,
        Tool::Entrance,
        Tool::Join,
        Tool::Cavern,
        Tool::Passage,
        Tool::Blocks,
        Tool::Sculpt,
        Tool::SmoothRock,
        Tool::FlattenRock,
        Tool::Stamp,
        Tool::Pick,
    ];

    /// The tools as they're shown, grouped by what they're for.
    pub const GROUPS: [(&str, &[Tool]); 7] = [
        (
            "Plan",
            &[
                Tool::Flows,
                Tool::Graph,
                Tool::Masses,
                Tool::Groups,
                Tool::Zone,
                Tool::Location,
                Tool::Area,
                Tool::Place,
                Tool::Path,
                Tool::Forces,
                Tool::QuestPlans,
                Tool::NpcPlans,
            ],
        ),
        (
            "Shape",
            &[
                Tool::Raise,
                Tool::Lower,
                Tool::Smooth,
                Tool::Flatten,
                Tool::Ramp,
                Tool::Ridge,
                Tool::Valleys,
                Tool::Erode,
                Tool::Fill,
                Tool::Drain,
                Tool::Lake,
                Tool::River,
                Tool::Channel,
                Tool::Shallows,
                Tool::Touch,
                Tool::Biome,
                Tool::Climate,
                Tool::Grow,
            ],
        ),
        (
            "Caves",
            &[
                Tool::Caves,
                Tool::Entrance,
                Tool::Join,
                Tool::Cavern,
                Tool::Passage,
                Tool::Blocks,
                Tool::Sculpt,
                Tool::SmoothRock,
                Tool::FlattenRock,
                Tool::Stamp,
            ],
        ),
        (
            "Detail",
            &[
                Tool::Pools,
                Tool::Road,
                Tool::LevelRoad,
                Tool::Worn,
                Tool::Paint,
                Tool::Gather,
            ],
        ),
        (
            "Build",
            &[
                Tool::Pick,
                Tool::Object,
                Tool::Structure,
                Tool::Template,
                Tool::Slab,
                Tool::Graveyard,
                Tool::Arrival,
                Tool::Portal,
                Tool::Linkstone,
            ],
        ),
        (
            "Mobs, NPCs and quests",
            &[Tool::Unit, Tool::SpawnArea, Tool::Quest],
        ),
        (
            "Review",
            &[Tool::Review, Tool::Finds, Tool::Way, Tool::Measure, Tool::Flow],
        ),
    ];

    /// Whether it works in a dungeon, which has only what's placed in it.
    pub fn indoors(self) -> bool {
        matches!(
            self,
            Tool::Pick
                | Tool::Object
                | Tool::Structure
                | Tool::Template
                | Tool::Slab
                | Tool::Unit
                | Tool::Portal
                | Tool::Linkstone
                | Tool::Measure
                | Tool::Graph
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Raise => "Raise",
            Tool::Lower => "Lower",
            Tool::Smooth => "Smooth",
            Tool::Flatten => "Flatten",
            Tool::Ramp => "Ramp",
            Tool::Ridge => "Ridge",
            Tool::Fill => "Fill water",
            Tool::Drain => "Drain water",
            Tool::Lake => "Lake",
            Tool::River => "River",
            Tool::Channel => "Channel",
            Tool::Touch => "Touch up water",
            Tool::Pools => "Pools",
            Tool::Shallows => "Shallows",
            Tool::Valleys => "Valleys",
            Tool::Erode => "Erode",
            Tool::Flow => "Flow",
            Tool::Biome => "Biomes",
            Tool::Climate => "Climates",
            Tool::Paint => "Paint",
            Tool::Grow => "Grow",
            Tool::Object => "Object",
            Tool::Structure => "Structure",
            Tool::Template => "Template",
            Tool::Slab => "Slab",
            Tool::Graveyard => "Graveyards",
            Tool::Arrival => "Arrivals",
            Tool::Portal => "Portals",
            Tool::Linkstone => "Linkstones",
            Tool::Flows => "Flows",
            Tool::Graph => "Graph",
            Tool::Masses => "Masses",
            Tool::Groups => "Groups",
            Tool::Gather => "Gathering",
            Tool::Zone => "Zones",
            Tool::Location => "Locations",
            Tool::Road => "Roads",
            Tool::LevelRoad => "Level road",
            Tool::Place => "Places",
            Tool::Unit => "Mobs and NPCs",
            Tool::Finds => "Finds",
            Tool::Review => "Zone checks",
            Tool::Way => "Find a way",
            Tool::Measure => "Measure",
            Tool::Quest => "Quests",
            Tool::Path => "Adventure path",
            Tool::Forces => "Forces",
            Tool::QuestPlans => "Quest plans",
            Tool::NpcPlans => "NPC plans",
            Tool::SpawnArea => "Spawn areas",
            Tool::Area => "Areas",
            Tool::Worn => "Worn ground",
            Tool::Caves => "Pick entrances",
            Tool::Entrance => "Cave entrance",
            Tool::Join => "Join caves",
            Tool::Cavern => "Cavern",
            Tool::Passage => "Passage",
            Tool::Blocks => "Blocks",
            Tool::Sculpt => "Sculpt",
            Tool::SmoothRock => "Smooth rock",
            Tool::FlattenRock => "Flatten rock",
            Tool::Stamp => "Stamp",
            Tool::Pick => "Pick",
        }
    }

    /// What it does, said where it's chosen.
    pub fn tip(self) -> &'static str {
        match self {
            Tool::Raise => "Hold the left button to raise the ground in a soft dome",
            Tool::Lower => "Hold the left button to lower the ground in a soft bowl",
            Tool::Smooth => "Hold the left button to even out bumps",
            Tool::Flatten => "Hold the left button to flatten to the height where you started",
            Tool::Ramp => "Click where a ramp starts, then where it ends: it's as wide as the brush",
            Tool::Ridge => "Click points along a mountain ridge, then shape it with its handles",
            Tool::Fill => "Click to flood still water at the level set, out over the ground below it",
            Tool::Drain => "Click water to take it away",
            Tool::Lake => {
                "Click points round a lake, then set its level  ·  drag points to move them  ·  Enter keeps it"
            }
            Tool::River => {
                "Click points downstream, then set its level  ·  it starts in still water and ends in other water  ·  Enter keeps it"
            }
            Tool::Channel => "Click points downstream to dig a bed that never climbs  ·  Enter keeps it",
            Tool::Touch => {
                "Hold the left button to wet or dry ground by hand, or drag the way water should run"
            }
            Tool::Pools => "Click to scatter small pools in the ring",
            Tool::Shallows => "Click points round sea along a shore, then Raise the sea floor toward it",
            Tool::Valleys => {
                "Click points round ground to carve its main valleys, or tick Whole Land, then Run"
            }
            Tool::Erode => "Click points round ground to wear gullies into it, or tick Whole Land, then Run",
            Tool::Flow => "Shows where water runs: each basin tinted, streams wider as more joins, pits red",
            Tool::Biome => "Paints biomes; ground with none takes its climate's for its kind of ground",
            Tool::Climate => "Click points round ground and Add area to give it another climate",
            Tool::Paint => "Hold the left button to paint a look on the ground, or erase painting by hand",
            Tool::Grow => "Fills an area, or a biome's region, with the trees and objects its biomes grow",
            Tool::Object => "Click to place the object chosen  ·  C and V turn it  ·  [ and ] size it",
            Tool::Template => {
                "Click to stamp the template chosen, on a 4 ft grid  ·  C and V turn it  ·  red where a structure would overlap another"
            }
            Tool::Structure => {
                "Click to place the structure chosen, on a 4 ft grid  ·  C and V turn it  ·  red where it would overlap another"
            }
            Tool::Slab => "Draw floors, ramps and stairs in slabs",
            Tool::Graveyard => {
                "Click the ground to add a graveyard, or one to pick it  ·  drag to move  ·  Delete takes away"
            }
            Tool::Arrival => {
                "Click the ground to add where characters arrive, or one to pick it  ·  drag it to move, its handle to face  ·  Delete takes away"
            }
            Tool::Portal => {
                "Click to add a portal's end, or one to pick it  ·  drag it to move, its handle to face  ·  you come out 4 ft in front of it  ·  Delete takes away"
            }
            Tool::Flows => {
                "Click the ground to add a flow, or one to work in it  ·  drag to move one holding only a graph  ·  Delete takes away an empty one"
            }
            Tool::Groups => {
                "Click in a mass to place a group, or on one to pick it  ·  drag one to move it  ·  Draw patrols: click each stop, then Finish patrol  ·  Delete takes away"
            }
            Tool::Masses => {
                "Drag over the ground to draw a mass, or click one to pick it  ·  drag one picked to move it  ·  Mark ways: click in one mass, then another  ·  Delete takes away"
            }
            Tool::Graph => {
                "Click in a section to add a space, or on a space or path to pick it  ·  drag from one space to another to join them by a path  ·  drag elsewhere to pan, scroll to zoom"
            }
            Tool::Linkstone => {
                "Click to add a Linkstone, or one to pick it  ·  drag it to move, its handle to face  ·  Delete takes away"
            }
            Tool::Gather => "Click the ground to place a gathering point, or a point to take it away",
            Tool::Zone => {
                "Click outside every zone to draw one, two clicks on an edge tracing it, or in one to pick it  ·  drag its points  ·  Delete takes a point away"
            }
            Tool::Location => {
                "Click outside every location to draw one, or in one to pick it  ·  drag its points or its zone's region points  ·  Delete takes a point away"
            }
            Tool::Road => {
                "Click to lay a road's pins, Enter or a click on the last keeps it  ·  click a road to pick it, drag its pins, press its line to add one  ·  Delete takes a pin away"
            }
            Tool::LevelRoad => {
                "Hold the left button over a road to level the ground across it, never along it"
            }
            Tool::Place => {
                "Click the ground to place a hub, dungeon or camp, or one to pick it  ·  drag to move  ·  Delete takes away"
            }
            Tool::Finds => "Review secrets, readables and traps, or annotate the Land.",
            Tool::Review => {
                "What's wrong in a zone: its hubs, mobs' levels, professions, paths, rewards and secrets"
            }
            Tool::Way => {
                "Click where to start, then where to go, for the shortest way on foot or swimming  ·  over the ground alone, not slabs, structures or caves"
            }
            Tool::Measure => {
                "Drag over the ground to measure it: how long a line is, or a circle's radius and area"
            }
            Tool::Path => {
                "Click a hub to pick it, or drag from one to another to put that one next on the path  ·  click the path to bend it, drag a bend to move it, Delete takes it away"
            }
            Tool::Forces => {
                "The forces at work in the zone: draw where each acts and which way it pushes, and put loci where its activity comes from  ·  the game never reads them"
            }
            Tool::QuestPlans => {
                "Plan the zone's quests in lines, then make each one  ·  each shows by its giver's hub with its level, dashed till it's made: click one to pick it"
            }
            Tool::NpcPlans => {
                "Plan who lives in the zone and what they're like, then place each one  ·  one not placed yet is dashed, by its hub: click one to pick it"
            }
            Tool::Quest => "Edit quests on this Land. Click an NPC or object to pick a target.",
            Tool::Area => {
                "Outlines that quests, the map and rest areas name  ·  Draw outline, then click its corners  ·  click in one to pick it, again for the one under it"
            }
            Tool::Worn => {
                "Squares, yards and camp floors  ·  Draw outline, then click its corners  ·  click in one to pick it, again for the one under it"
            }
            Tool::SpawnArea => {
                "Draw area, then click its corners  ·  click in one to pick it  ·  Escape takes back a corner"
            }
            Tool::Unit => {
                "Click the ground to place the kind chosen, or one to pick it  ·  drag it to move, its handle to face  ·  Delete takes away"
            }
            Tool::Caves => {
                "Click an entrance's dot to pick it  ·  fly in by a mouth, or Go inside  ·  Delete takes away"
            }
            Tool::Entrance => {
                "Click a hillside to open an entrance into it, the way you're looking  ·  C and V turn it  ·  red where it can't go"
            }
            Tool::Join => {
                "From inside a cave, click its rock to join it to the cave straight on behind it  ·  or click a cellar doorway's dot  ·  click a join's dot to pick it  ·  Delete takes away"
            }
            Tool::Cavern => {
                "Click over where a cavern goes, then drag its dot to move it  ·  C and V turn it  ·  red where its roof's too near the ground  ·  Carve digs the draft"
            }
            Tool::Passage => {
                "Drag from one dot to another to join them  ·  click a passage to pick it  ·  red where there's no way  ·  Carve digs the draft"
            }
            Tool::Blocks => {
                "From inside a cave, click a block of rock to dig it out, or Fill in to put one there  ·  a right click does the other"
            }
            Tool::Sculpt => {
                "From inside a cave, hold the left button to dig or fill rock  ·  [ and ] size it  ·  Box works between two blocks you click"
            }
            Tool::SmoothRock => {
                "From inside a cave, hold the left button to even out floors, walls and roofs  ·  [ and ] size it"
            }
            Tool::FlattenRock => {
                "From inside a cave, hold the left button on a floor or roof to level it to the height where you started  ·  [ and ] size it"
            }
            Tool::Stamp => {
                "From inside a cave, click a floor, wall or roof to put the piece there  ·  C and V turn it  ·  orange fills, blue opens"
            }
            Tool::Pick => {
                "Click a thing to pick it, Shift-click to add  ·  drag to move, or drag a box  ·  C and V turn  ·  ↑ ↓ raise and lower  ·  Delete takes away"
            }
        }
    }

    /// Whether it works by clicks rather than while the button's held.
    pub fn clicks(self) -> bool {
        matches!(
            self,
            Tool::Ramp | Tool::Ridge | Tool::Fill | Tool::Drain | Tool::Valleys | Tool::Erode | Tool::Flow
        )
    }

    /// Whether it places or picks objects, not shaping the ground.
    pub fn places(self) -> bool {
        matches!(
            self,
            Tool::Object
                | Tool::Structure
                | Tool::Template
                | Tool::Slab
                | Tool::Graveyard
                | Tool::Arrival
                | Tool::Portal
                | Tool::Linkstone
                | Tool::Gather
                | Tool::Zone
                | Tool::Location
                | Tool::Road
                | Tool::Place
                | Tool::Flows
                | Tool::Masses
                | Tool::Groups
                | Tool::Unit
                | Tool::Finds
                | Tool::Review
                | Tool::Way
                | Tool::Measure
                | Tool::Quest
                | Tool::Path
                | Tool::Forces
                | Tool::QuestPlans
                | Tool::NpcPlans
                | Tool::SpawnArea
                | Tool::Area
                | Tool::Worn
                | Tool::Pick
        ) || self.caves()
    }

    /// Whether it plans how a zone plays.
    pub fn plans(self) -> bool {
        matches!(
            self,
            Tool::Path | Tool::Forces | Tool::QuestPlans | Tool::NpcPlans
        )
    }

    /// Whether it works on caves.
    pub fn caves(self) -> bool {
        matches!(self, Tool::Caves | Tool::Entrance | Tool::Join) || self.drafts_caves() || self.works_rock()
    }

    /// Whether it works a cave's rock by hand, from inside it.
    pub fn works_rock(self) -> bool {
        matches!(
            self,
            Tool::Blocks | Tool::Sculpt | Tool::SmoothRock | Tool::FlattenRock | Tool::Stamp
        )
    }

    /// Whether it lays out caverns and passages to carve.
    pub fn drafts_caves(self) -> bool {
        matches!(self, Tool::Cavern | Tool::Passage)
    }

    /// Whether it sets water, or a bed for it, by its own clicks and drags.
    pub fn waters(self) -> bool {
        matches!(
            self,
            Tool::Lake | Tool::River | Tool::Channel | Tool::Touch | Tool::Pools | Tool::Shallows
        )
    }

    /// Whether it erodes an area, laid by clicks round it.
    pub fn erodes(self) -> bool {
        matches!(self, Tool::Valleys | Tool::Erode)
    }
}

/// The brush: its tool, radius in feet and strength, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    pub tool: Tool,
    pub radius: f64,
    pub strength: f64,
    /// The height a flattening stroke flattens to: where it started.
    pub flat_to: Option<f64>,
    /// Where a ramp starts, once clicked: x, y, z in feet.
    pub ramp_from: Option<[f64; 3]>,
    /// The level water's filled to, feet, once set.
    pub level: Option<f64>,
    /// The kind of water filled.
    pub kind: Kind,
}

impl Default for Brush {
    fn default() -> Brush {
        Brush {
            tool: Tool::Raise,
            radius: 64.0,
            strength: 0.5,
            flat_to: None,
            ramp_from: None,
            level: None,
            kind: Kind::Lake,
        }
    }
}

/// The radii the brush's size offers when the screen shows ground `across` feet wide where it
/// is: across about a thirtieth of the screen to about a third, never under 3 cells across, and
/// a mile at most.
pub fn radii(across: f64) -> (f64, f64) {
    let least = (across / 60.0).clamp(1.5 * CELL_FT, MOST_FT / 2.0);
    (least, (across / 6.0).max(least * 2.0).min(MOST_FT))
}

/// How fast raise and lower move the brush's middle, feet a second for each foot of radius at
/// full strength.
const RAISE_PER_FT: f64 = 1.0;
/// How much of the way to the average smoothing moves the ground each second at full strength.
const SMOOTH_PER_S: f64 = 6.0;

impl Brush {
    /// Picks tool `tool`, forgetting a ramp half made.
    pub fn pick(&mut self, tool: Tool) {
        self.tool = tool;
        self.ramp_from = None;
    }

    /// Starts a stroke at `at` (x, y, z in feet).
    pub fn start(&mut self, at: [f64; 3]) {
        self.flat_to = Some(at[1]);
    }

    /// What the brush does over `dt` seconds held at `at`, or None for the ramp, which clicks.
    pub fn dab(&self, at: [f64; 3], dt: f64) -> Option<Op> {
        let (at, radius) = ([at[0], at[2]], self.radius.clamp(1.5 * CELL_FT, MOST_FT));
        let height = self.strength * radius * RAISE_PER_FT * dt;
        match self.tool {
            Tool::Raise => Some(Op::Raise { at, radius, height }),
            Tool::Lower => Some(Op::Lower { at, radius, height }),
            Tool::Smooth => Some(Op::Smooth {
                at,
                radius,
                share: (self.strength * SMOOTH_PER_S * dt).min(1.0),
            }),
            Tool::Flatten => self.flat_to.map(|to| Op::Flatten { at, radius, to }),
            Tool::Ramp
            | Tool::Ridge
            | Tool::Fill
            | Tool::Drain
            | Tool::Lake
            | Tool::River
            | Tool::Channel
            | Tool::Touch
            | Tool::Pools
            | Tool::Shallows
            | Tool::Valleys
            | Tool::Erode
            | Tool::Flow
            | Tool::Biome
            | Tool::Climate
            | Tool::Paint
            | Tool::Grow
            | Tool::Object
            | Tool::Structure
            | Tool::Template
            | Tool::Slab
            | Tool::Graveyard
            | Tool::Arrival
            | Tool::Portal
            | Tool::Linkstone
            | Tool::Flows
            | Tool::Graph
            | Tool::Masses
            | Tool::Groups
            | Tool::Gather
            | Tool::Zone
            | Tool::Location
            | Tool::Road
            | Tool::LevelRoad
            | Tool::Place
            | Tool::Unit
            | Tool::Finds
            | Tool::Review
            | Tool::Way
            | Tool::Measure
            | Tool::Quest
            | Tool::Path
            | Tool::Forces
            | Tool::QuestPlans
            | Tool::NpcPlans
            | Tool::SpawnArea
            | Tool::Area
            | Tool::Worn
            | Tool::Caves
            | Tool::Entrance
            | Tool::Join
            | Tool::Cavern
            | Tool::Passage
            | Tool::Blocks
            | Tool::Sculpt
            | Tool::SmoothRock
            | Tool::FlattenRock
            | Tool::Stamp
            | Tool::Pick => None,
        }
    }

    /// Where the level road brush levels over `dt` seconds held at `at` (x, y, z in feet), how
    /// far round, and how much of the way: None for any other tool.
    pub fn road_level(&self, at: [f64; 3], dt: f64) -> Option<([f64; 2], f64, f64)> {
        (self.tool == Tool::LevelRoad).then(|| {
            let radius = self.radius.clamp(1.5 * CELL_FT, MOST_FT);
            let share = (self.strength * SMOOTH_PER_S * dt).min(1.0);
            ([at[0], at[2]], radius, share)
        })
    }

    /// What a click at `at` does. With the ramp, the first marks its start, the second gives the
    /// ramp from there, as wide as the brush's radius, so with its fading sides it's the brush
    /// across. Water fills from there at the level set, or drains what's there.
    pub fn click(&mut self, at: [f64; 3]) -> Option<Op> {
        match self.tool {
            Tool::Fill => {
                return self.level.map(|level| Op::Fill {
                    at: [at[0], at[2]],
                    level,
                    kind: self.kind,
                });
            }
            Tool::Drain => return Some(Op::Drain { at: [at[0], at[2]] }),
            Tool::Ramp => {}
            _ => return None,
        }
        let Some(from) = self.ramp_from.take() else {
            self.ramp_from = Some(at);
            return None;
        };
        Some(Op::Ramp {
            from: [from[0], from[2]],
            to: [at[0], at[2]],
            width: self.radius,
            from_height: Some(from[1]),
            to_height: Some(at[1]),
        })
    }
}
