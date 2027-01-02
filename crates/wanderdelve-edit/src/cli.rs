//! `delvedit`, the editor on the command line: each command reads a package's source in a folder,
//! and prints what it found as JSON or changes the package. It knows nothing of git and has no
//! undo: whoever runs it keeps the folder's history.

mod atmospheres;
#[cfg(test)]
mod atmospheres_tests;
mod batch;
#[cfg(test)]
mod batch_tests;
mod clockwise;
mod definitions;
#[cfg(test)]
mod definitions_tests;
mod dungeon_flows;
#[cfg(test)]
mod dungeon_flows_tests;
mod finds;
#[cfg(test)]
mod finds_tests;
mod floor_plans;
#[cfg(test)]
mod floor_plans_tests;
mod flow;
#[cfg(test)]
mod flow_tests;
mod graph;
#[cfg(test)]
mod graph_tests;
mod ground;
#[cfg(test)]
mod ground_tests;
mod groups;
#[cfg(test)]
mod groups_tests;
mod layout;
#[cfg(test)]
mod layout_tests;
mod looking;
#[cfg(test)]
mod looking_tests;
mod masses;
#[cfg(test)]
mod masses_tests;
mod packages;
#[cfg(test)]
mod packages_tests;
mod placing;
#[cfg(test)]
mod placing_tests;
mod records;
#[cfg(test)]
mod records_tests;
mod stories;
#[cfg(test)]
mod stories_tests;
mod surface;
#[cfg(test)]
mod surface_tests;
mod switches;
#[cfg(test)]
mod switches_tests;

use atmospheres::AtmosphereCommand;
use definitions::DefinitionCommand;
use floor_plans::FloorPlanCommand;
use graph::GraphCommand;
use ground::{WaterCommand, apply_op, erode, run_ops, water};
use groups::GroupCommand;
use layout::{
    AreaCommand, LocationCommand, PinCommand, RegionCommand, RoadCommand, RouteCommand, WornCommand,
    ZoneCommand, area, location, pin, region, road, route, worn, zone,
};
use looking::{Check, Sheet, check, details, get, lights, map, picture, render, sheet, skilling, validate};
use masses::MassCommand;
use packages::{DependCommand, DungeonCommand, LandCommand, WorldCommand, depend, dungeon, land, new, world};
use placing::{
    ArrivalCommand, GraveyardCommand, LinkstoneCommand, LootCommand, ObjectCommand, PortalCommand,
    SlabCommand, SpawnAreaCommand, StructureCommand, TemplateCommand, UnitCommand, arrival, graveyard,
    linkstone, loot, object, portal, slab, spawn_area, structure, template, unit,
};
use records::{
    ClassCommand, DialogueCommand, FactionCommand, FlagCommand, ItemCommand, LootTableCommand, OriginCommand,
    ProfessionCommand, QuestCommand, class, dialogue, faction, flag, item, loot_table, origin, profession,
    quest,
};
use stories::{AchievementCommand, LoreCommand};
use surface::{BiomeCommand, ClimateCommand, GatherCommand, biome, climate, gather};
use switches::SwitchCommand;

use crate::catalog_definitions::Definition;
use crate::erosion::Shape;
use crate::ops::Op;
use crate::ridge::Peak;
use anyhow::{Context as _, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use wanderdelve_source::files::Folder;

/// The editor on the command line, on a package's source in a folder.
#[derive(Parser, Debug)]
#[command(name = "delvedit", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List or change secrets and readables on a Land.
    #[command(subcommand)]
    Finds(finds::Finds),
    /// Annotate the Land's zones, hubs, NPCs and other subjects.
    #[command(subcommand)]
    Note(finds::Note),
    /// Adds the forces at work in a zone, changes, rubs out and removes them: each a name, a colour,
    /// where its activity comes from and strokes to where it pushes. The game never reads them.
    #[command(subcommand)]
    Force(flow::ForceCommand),
    /// Plans a zone's quest lines and quests, makes quests from their plans, and links quests to the
    /// hubs whose goals they count toward. `note change` sets the rest of a plan.
    #[command(subcommand)]
    QuestPlan(flow::QuestPlanCommand),
    /// Plans a zone's NPCs, and places them. `note change` sets the rest of a plan.
    #[command(subcommand)]
    NpcPlan(flow::NpcPlanCommand),
    /// Starts an empty package in a new folder named for its slug, at version 0.1 with nothing it
    /// builds on. Prints its slug, name and folder.
    New {
        /// The folder its own folder goes in.
        dir: PathBuf,
        /// Its name, as players see it.
        name: String,
        /// What other packages call it, in lowercase letters, digits and dashes. Made from its name
        /// if not given.
        #[arg(long)]
        slug: Option<String>,
    },
    /// Adds and removes the packages this one builds on. `get` with kind `package` lists them.
    #[command(subcommand)]
    Depend(DependCommand),
    /// Makes the package a World, and shows and changes its settings.
    #[command(subcommand)]
    World(WorldCommand),
    /// Gives the package a new Land.
    #[command(subcommand)]
    Land(LandCommand),
    /// Prints what the package holds as JSON. With no kind, the kinds of record it and each of its
    /// Lands hold. With a kind, its records' ids, or with an id too, that record. Kind `package`
    /// is its manifest, and kind `land` a Land's settings.
    Get {
        /// The package's source folder.
        folder: PathBuf,
        /// A kind of record, or `package` or `land`.
        kind: Option<String>,
        /// A record's id.
        id: Option<String>,
        /// Reads Land KEY's records, or its settings for kind `land`, in place of the package's.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
    },
    /// Checks the package as the compactor does, among the installed packages it needs, and
    /// prints every problem, each saying where. Exits 1 when there are any.
    Validate {
        /// The package's source folder.
        folder: PathBuf,
        /// The installed packages it's checked among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws views of a Land into PNGs, from a views file: a JSON
    /// list of cameras, each with `at` ([x, z] on the ground or [x, y, z], feet), and `above`,
    /// `heading`, `tilt`, `fov` and `name` if wanted. The people and creatures placed in it stand
    /// idle where they spawn, facing their way. Prints the files written.
    Render {
        /// The package's source folder.
        folder: PathBuf,
        /// The views file.
        views: PathBuf,
        /// Where the pictures go.
        #[arg(long)]
        out: PathBuf,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// The pictures' size, WIDTHxHEIGHT.
        #[arg(long, default_value = "1280x720", value_parser = size)]
        size: (u32, u32),
        /// Leaves the fog out.
        #[arg(long)]
        no_fog: bool,
        /// Draws the views at midnight, as --time midnight.
        #[arg(long, conflicts_with = "time")]
        night: bool,
        /// The time of day it's drawn at: dawn, morning, noon, afternoon, dusk or midnight. A
        /// dungeon or instanced Land is drawn at its own, and under its own atmosphere, unless
        /// given; anywhere else at midday.
        #[arg(long, value_parser = packages::named(&wanderdelve_world::dungeons::SkyTime::ALL))]
        time: Option<wanderdelve_world::dungeons::SkyTime>,
        /// The kind of sky it's drawn under: normal, overcast or black. A dungeon or instanced
        /// Land is drawn under its own unless given; anywhere else under a normal one.
        #[arg(long, value_parser = packages::named(&wanderdelve_world::dungeons::SkyKind::ALL))]
        sky: Option<wanderdelve_world::dungeons::SkyKind>,
        /// Leaves out the people and creatures placed on it.
        #[arg(long)]
        no_units: bool,
        /// How caves are drawn: as played; only their floors, with the ground left out so they're
        /// seen from over it; or their floors green where a character walks and amber where only
        /// a mob climbs, with red along each lip a character drops off and can't walk back up.
        #[arg(long, value_enum, default_value_t)]
        caves: CavesShown,
        /// The installed packages it's drawn among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws objects, structures, templates, creatures, NPCs and player characters into a PNG,
    /// standing in a row on a lawn at true scale, as the source has them now. Prints the file, its
    /// size in pixels, and how wide, tall and deep each subject is in feet.
    Picture {
        /// The package's source folder.
        folder: PathBuf,
        /// What to draw, left to right: `object:`, `structure:`, `template:`, `creature:` or `npc:`
        /// and an id, such as `object:barrel` or `object:stock-objects:barrel`, or `character:` and
        /// a JSON file of a player character's look. A repeating object takes how many segments
        /// after a `*`, such as `object:fence*5`.
        #[arg(required = true)]
        subjects: Vec<crate::picture::Subject>,
        #[command(flatten)]
        how: looking::PictureArgs,
        /// Where the picture goes.
        #[arg(long)]
        out: PathBuf,
        /// The installed packages it's drawn among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws a collection's objects onto review sheets, JPEGs of a few rows each: a row an
    /// object, its name over it, and across it its reference picture, how it looked in another
    /// copy of the package, and how it looks now at midday and at sunset. Writes `<out>-1.jpg` and
    /// on, and prints them, and the objects the other copy couldn't draw.
    Sheet {
        /// The package's source folder.
        folder: PathBuf,
        /// The collection whose objects are drawn.
        collection: String,
        /// Another copy of the package's source, such as its last release unpacked, for how they
        /// looked before.
        #[arg(long)]
        before: Option<PathBuf>,
        /// A folder of reference pictures, each `<object id>.png` or `.jpg`.
        #[arg(long)]
        refs: Option<PathBuf>,
        #[command(flatten)]
        how: looking::SheetArgs,
        /// Where the sheets go: `farm.jpg` writes `farm-1.jpg` and on.
        #[arg(long)]
        out: PathBuf,
        /// The installed packages it's drawn among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Draws a top-down map of an area of a Land into a PNG: its ground coloured by height, low
    /// green to high white, and hill-shaded, lit from the northwest. Prints the file, its size,
    /// and the lowest and highest ground in it.
    Map {
        /// The package's source folder.
        folder: PathBuf,
        /// The area's northwest corner, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: Option<[f64; 2]>,
        /// The area's southeast corner, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: Option<[f64; 2]>,
        /// Overlay named hubs, camps, locations, regions and forces.
        #[arg(long)]
        plan: bool,
        /// Limit the plan to this zone and use its bounds if corners are omitted.
        #[arg(long)]
        zone: Option<String>,
        /// Overlay where each placed mob notices players: its aggro radius washed light red, or
        /// blue for one that sees through stealth, with a faint ring inside a plain one where it
        /// spots a stealthed player of its own level. Give --packages for another package's
        /// creatures.
        #[arg(long)]
        aggro: bool,
        #[command(flatten)]
        among: Among,
        /// The picture.
        #[arg(long)]
        out: PathBuf,
        /// Feet a pixel.
        #[arg(long, default_value_t = 8.0)]
        ft_per_px: f64,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// Draws how water drains the ground over it: each drainage basin tinted its own colour,
        /// streams as blue lines, wider the more ground drains through them, and pits, where
        /// water pools with no way out, as red dots.
        #[arg(long)]
        flow: bool,
    },
    /// Prints everything on a Land within a radius of a point as JSON, nearest first, as the game
    /// reads it: the ground there, the zones and locations the point is in, objects and trees,
    /// structures and slabs, creatures and NPCs, gathering points, graveyards and spawns, cave
    /// entrances, and the other records that are somewhere, such as hubs, camps and spawn areas.
    Details {
        /// The package's source folder.
        folder: PathBuf,
        /// The point, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// How far round it to look, feet: a mile at most.
        #[arg(long)]
        radius: f64,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// The installed packages it's read among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Lists the lights that look like another instead of themselves, because too many kinds of
    /// light reach the same place, as JSON: where each is, the object or structure it's on, or that
    /// it's the day at a cave's mouth, its colour, and how many kinds meet there. Lights alike in
    /// colour, motion and whether they're only at night are one kind, though a flickering one is
    /// one of three by where it stands. A place holds eight kinds at most, and sometimes fewer, as
    /// places side by side share them. Changes nothing.
    Lights {
        /// The package's source folder.
        folder: PathBuf,
        /// Looks only round a point, X,Z in feet, not over the whole Land.
        #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius")]
        at: Option<[f64; 2]>,
        /// How far round it to look, feet: a mile at most.
        #[arg(long, requires = "at")]
        radius: Option<f64>,
        /// The Land, by its key, when the package has more than one.
        #[arg(long, value_name = "KEY")]
        land: Option<String>,
        /// The installed packages it's read among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: PathBuf,
    },
    /// Reviews a zone: prints as JSON what's wrong with its hubs, its mobs' levels and packs, its
    /// roads and caves, water hanging in the air, the gear its quests reward, and its secrets, each with what to do about it.
    /// Exits 1 for any. `check traps` finds where a character can't get out of it. With --show, it
    /// prints its hubs and mobs as they're judged instead. With --professions, it says how easily
    /// each of the World's professions gains skill through the zone's levels, green, yellow or red,
    /// and what to add where one can't, from the nodes, skinnable mobs, water and recipes it has.
    Review {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The zone, by its id.
        #[arg(long)]
        zone: String,
        #[arg(long)]
        show: bool,
        #[arg(long, conflicts_with = "show")]
        professions: bool,
    },
    /// Finds the shortest way between two points on foot or swimming, over the ground alone, and
    /// prints it as JSON: how long it is, how much of it's swum, and where it turns. Exits 1 when
    /// there's none that short.
    Walk {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// Where it ends.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// The longest way to look for, feet.
        #[arg(long, default_value_t = crate::walking::MOST_FT)]
        most: f64,
    },
    /// Raises the ground in a soft dome, HEIGHT feet at its middle, and saves the Land. Prints the
    /// corners changed.
    Raise {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// Feet at the middle.
        #[arg(long)]
        height: f64,
    },
    /// Lowers the ground in a soft bowl, HEIGHT feet at its middle, and saves the Land.
    Lower {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// Feet at the middle.
        #[arg(long)]
        height: f64,
    },
    /// Evens out bumps, moving each corner SHARE of the way to the average round it, less toward
    /// the edge, and saves the Land.
    Smooth {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// How far each corner moves toward the average, 0 to 1.
        #[arg(long, default_value_t = 0.5)]
        share: f64,
    },
    /// Brings the ground to TO feet, all the way over the inner half and less beyond, and saves
    /// the Land.
    Flatten {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
        /// The height, feet.
        #[arg(long, allow_hyphen_values = true)]
        to: f64,
    },
    /// Lays a straight slope WIDTH feet wide between two points, at the ground's heights there or
    /// those given, fading into the ground over half its width more each side, and saves the Land.
    Ramp {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// Where it ends, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// How wide its straight part is, feet.
        #[arg(long)]
        width: f64,
        /// Its height at the start, feet, in place of the ground's.
        #[arg(long, allow_hyphen_values = true)]
        from_height: Option<f64>,
        /// Its height at the end, feet, in place of the ground's.
        #[arg(long, allow_hyphen_values = true)]
        to_height: Option<f64>,
    },
    /// Raises a ridge along three points or more, branching where they say, its ends on the
    /// ground, and saves the Land. Each side falls at its angle
    /// until it meets the ground, and the higher ground wins where they meet, so crossing ridges
    /// merge. A spur is a ridge of its own that starts at a point of another.
    Ridge {
        #[command(flatten)]
        land: OnLand,
        /// A point of the crest in order, X,Z,HEIGHT in feet, then if not 60° the angles in
        /// degrees its crest's sides fall at here, LEFT,RIGHT looking along it from the point it
        /// joins, and at that point, FROM_LEFT,FROM_RIGHT. Each joins the point before it, or point N with
        /// :N after, so a ridge can branch, three crests at most meeting at a point. Its ends, the
        /// points only one other joins, sit on the ground: give them as X,Z or X,Z,,LEFT,RIGHT.
        /// Give three or more.
        #[arg(long = "point", value_parser = peak, allow_hyphen_values = true, required = true)]
        points: Vec<Peak>,
        /// How jagged the crest is: each joint of its sections near 200 ft long pulled down by up
        /// to this percent of its height above the ground, 10 at most.
        #[arg(long, default_value_t = 0.0)]
        roughness: f64,
        /// Picks the dips' pattern.
        #[arg(long, default_value_t = 0)]
        seed: u64,
    },
    /// Erodes an area of the Land, or all its dry ground, as running water and creep would, in
    /// rock of varying hardness, and saves the Land. Valleys cut and join downhill, with ridges
    /// and spurs between them. The change eases in over 200 ft inside the area's edge, water from
    /// round it counts, and the sea is left. Says how far along it is as it goes.
    Erode {
        #[command(flatten)]
        land: OnLand,
        /// A point round the area, X,Z in feet, in order. Give three or more, or --all.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required_unless_present = "all", conflicts_with = "all")]
        area: Vec<[f64; 2]>,
        /// Erodes all the Land's dry ground.
        #[arg(long)]
        all: bool,
        /// How long it erodes, in steps.
        #[arg(long, default_value_t = crate::erosion::eroder::STEPS)]
        amount: u32,
        /// Mountains' sharp crests, or hills' rounded ones.
        #[arg(long, value_enum, default_value_t = Shape::Mountains)]
        style: Shape,
    },
    /// Carves the main valleys of an area of the Land, or all its dry ground, and the ridges
    /// between them, as running water and creep would over a long time, on 128 ft cells, and
    /// saves the Land. Run erode after it for the gullies and rills. The change eases in over
    /// 200 ft inside the area's edge, and the sea is left. Says how far along it
    /// is as it goes.
    Valleys {
        #[command(flatten)]
        land: OnLand,
        /// A point round the area, X,Z in feet, in order. Give three or more, or --all.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required_unless_present = "all", conflicts_with = "all")]
        area: Vec<[f64; 2]>,
        /// Carves all the Land's dry ground.
        #[arg(long)]
        all: bool,
        /// How long it carves, in steps.
        #[arg(long, default_value_t = crate::erosion::VALLEY_STEPS)]
        amount: u32,
    },
    /// Runs the operations in a JSON file in order: a list of objects, each with `op` and its
    /// options. Any other command is an operation too, its words as `op` and its options as keys,
    /// such as {"op": "quest change", "id": "q1", "fields": {"title": "Wolves"}}: a list of numbers
    /// is a place such as X,Z, a list of anything else gives an option again for each, and JSON
    /// is passed as it is. The folder, --land, --flow and --packages given to run are used where
    /// an operation leaves them out. Prints what each operation did, in order.
    ///
    /// The ground's operations are raise, lower, smooth, flatten, ramp, ridge, erode, valleys,
    /// drain, river, lake, wet, water_flow, pools, shallows and dig, such as {"op": "raise",
    /// "at": [100, 200], "radius": 80, "height": 20}, with locationSet (id and fields),
    /// locationAdd, locationRemove, and the cave operations: caveEntrance, caveSet, cavePassage,
    /// caveRoughOut, caveStamp, caveBrush, caveLock, caveDress, caveMove, caveRename, caveScore,
    /// caveTheme, caveHewn, caveRemove, caveJoin, caveJoinSet, caveSink, caveDraft and
    /// caveNetworks. A passage takes from and to as point or entrance ids or [x,y,z], width
    /// 16–64 ft and height 16–48 ft. These work on one copy of the Land, saved when the list
    /// ends or another command comes, with location overlaps checked then. Other commands save
    /// as they go, so an operation that fails stops the list with those before it done. Then it
    /// prints what each before it did, and which of those went unsaved with the copy, and says
    /// which failed and why.
    Run {
        #[command(flatten)]
        at: InFlow,
        #[command(flatten)]
        among: Among,
        /// The operations file.
        ops: PathBuf,
    },
    /// Sets and dries lakes, ponds, swamps, rivers, pools and shallows, and digs channels.
    #[command(subcommand)]
    Water(WaterCommand),
    /// Places objects by hand and changes them.
    #[command(subcommand)]
    Object(ObjectCommand),
    /// Places structures, moves, turns and upgrades them, and takes them away.
    #[command(subcommand)]
    Structure(StructureCommand),
    /// Lists templates, stamps them, and saves what's picked as one.
    #[command(subcommand)]
    Template(TemplateCommand),
    /// Draws slabs (floors, polygons, ramps and stairs), and moves, changes and removes them.
    #[command(subcommand)]
    Slab(SlabCommand),
    /// Places mobs and NPCs, lists and checks them, and moves, changes and removes them.
    #[command(subcommand)]
    Unit(UnitCommand),
    /// Draws spawn areas, which scatter mobs that stay their own, and changes, scatters and removes
    /// them.
    #[command(subcommand)]
    SpawnArea(SpawnAreaCommand),
    /// Lists the loot tables and items a placed object's loot can name. Changes nothing.
    #[command(subcommand)]
    Loot(LootCommand),
    /// Places arrivals, where characters start, and renames, moves, turns and removes them.
    #[command(subcommand)]
    Arrival(ArrivalCommand),
    /// Sums up a flow's design stages. An instanced Land's settings are `land dungeon`'s.
    #[command(subcommand)]
    Dungeon(DungeonCommand),
    /// Places portals' ends, each on a Land and joined to the one of its name, one end on an
    /// instanced Land and the other not, and lists, changes and removes them.
    #[command(subcommand)]
    Portal(PortalCommand),
    /// Places a Land's flows, each a dungeon's stages tied to a point in it, and lists, renames,
    /// moves and removes them. The stage commands work in one with --flow.
    #[command(subcommand)]
    Flow(dungeon_flows::FlowCommand),
    /// Designs a dungeon's graph, the first stage of building one: its sections in order, the spaces in
    /// each, the paths that join spaces and the routes drawn through them. Each command needs
    /// --flow.
    #[command(subcommand)]
    Graph(GraphCommand),
    /// Roughs out a dungeon's masses, its second stage: boxes and rounds at true scale made from its
    /// graph's spaces, and markings where doors, stairs, holes and gaps between them will go. Each
    /// command needs --flow.
    #[command(subcommand)]
    Mass(MassCommand),
    /// Shows a dungeon's floor plans whole, its third stage: every structure placed in it, each floor
    /// at its height with its rooms labelled, as pictures or a page to turn round. Each command needs
    /// --flow.
    #[command(subcommand)]
    FloorPlan(FloorPlanCommand),
    /// Sets out a dungeon's groups and patrols, its fourth stage: where each fight will be, with an
    /// aggro radius, a difficulty and tags, before any unit is placed. Each command needs --flow.
    #[command(subcommand)]
    Group(GroupCommand),
    /// Lists, adds, changes and removes an instanced Land's switches: each on or off in each copy,
    /// turned on by a group all dead, an object used, an area entered, a boss's phase or other
    /// switches, each naming groups, never units. Objects go by them with their present setting's on, off and during, and
    /// units with their appears setting.
    #[command(subcommand)]
    Switch(SwitchCommand),
    /// Shows and sets places' atmospheres, their ambient light and fog: a zone's, a location's or
    /// its region's, a cave network's, the Land's own and the World's. A biome's and a cave theme's
    /// are in their assets.
    #[command(subcommand)]
    Atmosphere(AtmosphereCommand),
    /// Places Linkstones, the glowing spheres you travel between, on a Land, connects
    /// them to each other, and lists, changes and removes them.
    #[command(subcommand)]
    Linkstone(LinkstoneCommand),
    /// Places graveyards, where ghosts go, and renames, moves and removes them.
    #[command(subcommand)]
    Graveyard(GraveyardCommand),
    /// Draws areas, the outlines that quest objectives, their marks on the map and innkeepers' rest
    /// areas name by id, and changes and removes them. They may overlap.
    #[command(subcommand)]
    Area(AreaCommand),
    /// Wears ground to earth, trodden grass or cobbles, for squares, yards and camp floors, and
    /// changes and removes what's worn. It's drawn over roads, and never moves the ground.
    #[command(subcommand)]
    Worn(WornCommand),
    /// Adds, changes and removes the package's items, and works out their stats from their budget.
    #[command(subcommand)]
    Item(ItemCommand),
    /// Edits the quests on the package's Lands: their fields, objectives and chain, and says what
    /// each pays and what's wrong with it.
    #[command(subcommand)]
    Quest(QuestCommand),
    /// Edits the package's classes: their parts, talents and what's wrong with them, and simulates
    /// one against the base line.
    #[command(subcommand)]
    Class(ClassCommand),
    /// Edits the World's professions: its own, and its changes to other packages'.
    #[command(subcommand)]
    Profession(ProfessionCommand),
    /// Edits the package's origins, and which the World offers, with their classes and arrivals.
    #[command(subcommand)]
    Origin(OriginCommand),
    /// Edits creature kinds, looks, kit abilities, tactics and loot.
    #[command(subcommand)]
    Creature(DefinitionCommand),
    /// Edits NPC kinds, looks, stats and lines.
    #[command(subcommand)]
    Npc(DefinitionCommand),
    /// Builds object assets from palettes, pieces and lights.
    #[command(subcommand)]
    ObjectKind(DefinitionCommand),
    /// Edits the images objects and slabs wear, each pixel two characters: an ink, then its opacity.
    #[command(subcommand)]
    Image(DefinitionCommand),
    /// Edits structures and preserves the plans that placements still use.
    #[command(subcommand)]
    StructurePlan(DefinitionCommand),
    /// Groups plans into named collections.
    #[command(subcommand)]
    StructureCollection(DefinitionCommand),
    /// Edits templates of objects, slabs and structures relative to an anchor.
    #[command(subcommand)]
    TemplatePlan(DefinitionCommand),
    /// Lists looks, kits, abilities, statuses and loot choices for unit kinds.
    UnitChoices {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Searches and edits Markdown lore assets.
    #[command(subcommand)]
    Lore(LoreCommand),
    /// Edits World achievements, stock choices and the sender of reward letters.
    #[command(subcommand, visible_alias = "achievements")]
    Achievement(AchievementCommand),
    /// Edits the package's reputation factions.
    #[command(subcommand)]
    Faction(FactionCommand),
    /// Edits the package's character flags, what the game remembers of each character.
    #[command(subcommand)]
    Flag(FlagCommand),
    /// Edits the package's dialogues: their lines, choices and openings.
    #[command(subcommand)]
    Dialogue(DialogueCommand),
    /// Sets and removes the package's loot tables, what lootable objects roll.
    #[command(subcommand)]
    LootTable(LootTableCommand),
    /// Places gathering points, fills zones with them, and says how each zone is covered.
    #[command(subcommand)]
    Gather(GatherCommand),
    /// Pins hubs, dungeons and camps on the layout sketch, and changes and removes them.
    #[command(subcommand)]
    Pin(PinCommand),
    /// Sets the route through a zone's hubs, in the order players come to them.
    #[command(subcommand)]
    Route(RouteCommand),
    /// Draws named locations in zones, each growing a region round it, and changes and removes
    /// them.
    #[command(subcommand)]
    Location(LocationCommand),
    /// Grows a zone's regions round its locations, or edits their boundaries by hand.
    #[command(subcommand)]
    Region(RegionCommand),
    /// Draws zones, each its own outline never overlapping another, and changes, checks and removes
    /// them.
    #[command(subcommand)]
    Zone(ZoneCommand),
    /// Routes roads, trails and footpaths between their pins, changes, checks and removes them,
    /// and levels the ground across them.
    #[command(subcommand)]
    Road(RoadCommand),
    /// Paints biomes on the Land's 64 ft squares and works its cells' terrain out from them.
    #[command(subcommand)]
    Biome(BiomeCommand),
    /// Sets the Land's climates, which give ground nobody painted its biomes.
    #[command(subcommand)]
    Climate(ClimateCommand),
    /// Paints a look on the ground, such as grass or rock, or with --erase takes painting by hand
    /// away, in a circle or an outline, STRENGTH of the way and easing out over FADE feet inside
    /// the edge, and saves the Land. Ground nobody painted shows the look its biome gives its kind
    /// of ground. Prints the tiles changed.
    Paint {
        #[command(flatten)]
        on: Surfaced,
        /// The look, by name in grounds.json, such as grass, rock or sand.
        #[arg(long, required_unless_present = "erase", conflicts_with = "erase")]
        look: Option<String>,
        /// Moves the ground back to the looks its biome gives it.
        #[arg(long)]
        erase: bool,
        /// The middle of a circle, X,Z in feet, with --radius.
        #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius", conflicts_with = "area")]
        at: Option<[f64; 2]>,
        /// The circle's radius, feet.
        #[arg(long)]
        radius: Option<f64>,
        /// A point round an outline, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true)]
        area: Vec<[f64; 2]>,
        /// How much of the way it goes, over 0 and at most 1.
        #[arg(long, default_value_t = 1.0)]
        strength: f64,
        /// Feet inside the edge it eases out over: a quarter of a circle's radius, or none for an
        /// outline, unless given.
        #[arg(long)]
        fade: Option<f64>,
    },
    /// Fills an outline, or the region of the biome at a point, with what its biomes grow, their
    /// scatters, and saves the Land. What the editor placed there before goes; what was placed by
    /// hand stays. The same area, biomes and seed give the same layout. Prints how many it cleared
    /// and placed.
    Fill {
        #[command(flatten)]
        on: Surfaced,
        /// A point round an outline, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required_unless_present = "biome_at", conflicts_with = "biome_at")]
        area: Vec<[f64; 2]>,
        /// A point in the biome whose region to fill: the 64 ft chunks of it joined to the one
        /// there, across gaps of a chunk, as far as 4 miles across round it. X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        biome_at: Option<[f64; 2]>,
        /// Picks the layout.
        #[arg(long, default_value_t = 1, allow_hyphen_values = true)]
        seed: i32,
    },
    /// Takes away the trees and objects standing within a radius of a point, measured to their
    /// middles, or with no radius the nearest within 4 ft, and saves the Land. Prints how many.
    ClearScatter {
        #[command(flatten)]
        on: Surfaced,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Feet.
        #[arg(long, default_value_t = 0.0)]
        radius: f64,
        /// Only trees.
        #[arg(long, conflicts_with = "objects_only")]
        trees_only: bool,
        /// Only objects that aren't trees.
        #[arg(long)]
        objects_only: bool,
    },
    /// Looks at the ground without changing it.
    #[command(subcommand)]
    Check(Check),
}

/// A Land whose biomes are read from the installed packages.
#[derive(clap::Args, Debug)]
pub struct Surfaced {
    #[command(flatten)]
    land: OnLand,
    /// The installed packages it's read among: the newest of each it depends on.
    #[arg(long, default_value = "packages")]
    packages: PathBuf,
}

/// The packages a structure command reads other packages' structures and objects among.
#[derive(clap::Args, Debug)]
pub struct Among {
    /// The installed packages: needed for another package's structures, templates and objects' signs, and
    /// to look for objects poking into walls.
    #[arg(long)]
    packages: Option<PathBuf>,
}

/// A package's source, to edit its own records, read among the installed packages when given.
#[derive(clap::Args, Debug)]
pub struct OnPackage {
    /// The package's source folder.
    folder: PathBuf,
    /// The installed packages it's read among, to check what it names of theirs.
    #[arg(long)]
    packages: Option<PathBuf>,
}

/// The objects `picks` name: each the one nearest it, within 1 ft.
fn picked(
    editing: &crate::Editing,
    picks: &[[f64; 2]],
) -> Result<Vec<wanderdelve_source::placements::Placement>> {
    let mut out: Vec<wanderdelve_source::placements::Placement> = Vec::new();
    for at in picks {
        let near = editing.objects_near(*at, 1.0);
        let p = near
            .into_iter()
            .find(|p| !out.contains(p))
            .ok_or_else(|| anyhow!("there's no object within 1 ft of {},{}", at[0], at[1]))?;
        out.push(p);
    }
    Ok(out)
}

/// A Land of a package's source.
#[derive(clap::Args, Debug)]
pub struct OnLand {
    /// The package's source folder.
    folder: PathBuf,
    /// The Land, by its key, when the package has more than one.
    #[arg(long = "land", value_name = "KEY")]
    key: Option<String>,
}

/// A Land, and the flow to work in: for the commands of a dungeon's stages.
#[derive(clap::Args, Debug)]
pub struct InFlow {
    #[command(flatten)]
    land: OnLand,
    /// The Land's flow to work in, by its id: what the graph and the other stages read and change.
    #[arg(long, value_name = "ID")]
    flow: Option<String>,
}

/// A round brush's place and size.
#[derive(clap::Args, Debug)]
pub struct Round {
    /// Its middle, X,Z in feet.
    #[arg(long, value_parser = place, allow_hyphen_values = true)]
    at: [f64; 2],
    /// Its radius, feet: a mile at most.
    #[arg(long)]
    radius: f64,
}

/// A place given as X,Z, in feet.
fn place(text: &str) -> Result<[f64; 2], String> {
    let (x, z) = text.split_once(',').ok_or("give a place as X,Z")?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok([parse(x).ok_or("x in feet")?, parse(z).ok_or("z in feet")?])
}

/// Levels given as LOW,HIGH, each a whole number.
fn levels_of(text: &str) -> Result<[u32; 2], String> {
    text.split_once(',')
        .and_then(|(low, high)| Some([low.trim().parse().ok()?, high.trim().parse().ok()?]))
        .ok_or_else(|| "give levels as LOW,HIGH, in whole numbers".into())
}

/// A ridge's point given as X,Z,HEIGHT, or X,Z at an end; then if wanted LEFT,RIGHT, the angles
/// its crest's sides fall at here, and FROM_LEFT,FROM_RIGHT, where it joins, an end's height left
/// empty: X,Z,,LEFT,RIGHT; and :N after for the point it joins, if not the one before.
fn peak(text: &str) -> Result<Peak, String> {
    let (text, joins) = match text.split_once(':') {
        Some((point, n)) => (
            point,
            Some(
                n.trim()
                    .parse::<usize>()
                    .map_err(|_| "give the point it joins as :N, from 1")?,
            ),
        ),
        None => (text, None),
    };
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let parts: Vec<&str> = text.split(',').collect();
    let wrong = || {
        "give a point as X,Z,HEIGHT, or X,Z at an end, then LEFT,RIGHT and FROM_LEFT,FROM_RIGHT if wanted"
            .to_string()
    };
    if !matches!(parts.len(), 2 | 3 | 5 | 7) {
        return Err(wrong());
    }
    let at = [
        number(parts[0]).ok_or_else(wrong)?,
        number(parts[1]).ok_or_else(wrong)?,
    ];
    let height = match parts.get(2).map(|v| v.trim()) {
        None | Some("") => None,
        Some(v) => Some(number(v).ok_or_else(wrong)?),
    };
    let pair = |i: usize| -> Result<Option<[f64; 2]>, String> {
        if parts.len() <= i {
            return Ok(None);
        }
        Ok(Some([
            number(parts[i]).ok_or_else(wrong)?,
            number(parts[i + 1]).ok_or_else(wrong)?,
        ]))
    };
    Ok(Peak {
        height,
        joins,
        sides: pair(3)?,
        from_sides: pair(5)?,
        ..Peak::end(at)
    })
}

/// A size given as WIDTHxHEIGHT, in pixels.
fn size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text.split_once('x').ok_or("give a size as WIDTHxHEIGHT")?;
    let parse = |v: &str| v.parse::<u32>().ok().filter(|&v| v > 0);
    Ok((
        parse(w).ok_or("a width in pixels")?,
        parse(h).ok_or("a height in pixels")?,
    ))
}

/// What a command prints, and whether it found the package wanting, to exit 1.
pub struct Printed {
    pub text: String,
    pub wanting: bool,
}

impl Printed {
    /// Prints `value`, saying whether it found the package `wanting`.
    fn checked(value: &Value, wanting: bool) -> Result<Printed> {
        Ok(Printed {
            wanting,
            ..Printed::json(value)?
        })
    }

    fn json(value: &Value) -> Result<Printed> {
        Ok(Printed {
            text: serde_json::to_string_pretty(value)?,
            wanting: false,
        })
    }
}

/// Why a command stopped partway, with what it did before, to print before the reason.
#[derive(Debug)]
pub struct Stopped {
    /// What it did before it stopped, printed as a command's output is.
    pub done: String,
    /// Why it stopped.
    pub why: String,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Stopped {}

/// Runs a command: what it prints.
pub fn run(cli: Cli) -> Result<Printed> {
    match cli.command {
        Command::New { dir, name, slug } => new(&dir, &name, slug.as_deref()),
        Command::Depend(command) => depend(command),
        Command::World(command) => world(command),
        Command::Land(command) => land(command),
        Command::Get {
            folder,
            kind,
            id,
            land,
        } => get(&folder, kind.as_deref(), id.as_deref(), land.as_deref()),
        Command::Validate { folder, packages } => validate(&folder, &packages),
        Command::Render {
            folder,
            views,
            out,
            land,
            size,
            no_fog,
            night,
            time,
            sky,
            no_units,
            caves,
            packages,
        } => {
            let how = wanderdelve_render::views::Drawing {
                size,
                fogged: !no_fog,
                time: night
                    .then_some(wanderdelve_world::dungeons::SkyTime::Midnight)
                    .or(time),
                sky,
                own: true,
                settings: Default::default(),
                caves_as: caves.into(),
            };
            render(&folder, &views, &out, land, how, !no_units, &packages)
        }
        Command::Picture {
            folder,
            subjects,
            how,
            out,
            packages,
        } => picture(&folder, &subjects, &how, &out, &packages),
        Command::Sheet {
            folder,
            collection,
            before,
            refs,
            how,
            out,
            packages,
        } => sheet(Sheet {
            path: &folder,
            collection: &collection,
            before: before.as_deref(),
            refs: refs.as_deref(),
            args: &how,
            out: &out,
            packages: &packages,
        }),
        Command::Map {
            folder,
            from,
            to,
            out,
            ft_per_px,
            land,
            flow,
            plan,
            zone,
            aggro,
            among,
        } => {
            let mut e = None;
            if plan || zone.is_some() {
                e = Some(crate::Editing::open(&folder, land.as_deref()).map_err(anyhow::Error::msg)?);
            }
            let rings = match aggro {
                true => {
                    let on = OnLand {
                        folder: folder.clone(),
                        key: land.clone(),
                    };
                    Some(opened_among(&on, &among)?.aggro_rings())
                }
                false => None,
            };
            let (from, to) = match (from, to) {
                (Some(a), Some(b)) => (a, b),
                (None, None) if zone.is_some() => {
                    let z = e
                        .as_ref()
                        .unwrap()
                        .zone(zone.as_deref().unwrap())
                        .map_err(anyhow::Error::msg)?;
                    let mut lo = [f64::INFINITY; 2];
                    let mut hi = [f64::NEG_INFINITY; 2];
                    for p in &z.points {
                        for d in 0..2 {
                            lo[d] = lo[d].min(p[d] - ft_per_px * 16.);
                            hi[d] = hi[d].max(p[d] + ft_per_px * 16.);
                        }
                    }
                    (lo, hi)
                }
                _ => bail!("give --from and --to, or --zone"),
            };
            map(
                &folder,
                crate::map::Area { from, to, ft_per_px },
                &out,
                land.as_deref(),
                looking::Overlays {
                    flow,
                    plan: e.as_ref(),
                    zone: zone.as_deref(),
                    rings: rings.as_deref(),
                },
            )
        }
        Command::Details {
            folder,
            at,
            radius,
            land,
            packages,
        } => details(
            &folder,
            crate::details::Circle { at, radius },
            land.as_deref(),
            &packages,
        ),
        Command::Lights {
            folder,
            at,
            radius,
            land,
            packages,
        } => {
            let circle = at
                .zip(radius)
                .map(|(at, radius)| crate::details::Circle { at, radius });
            lights(&folder, circle, land.as_deref(), &packages)
        }
        Command::Review {
            land,
            among,
            zone,
            show,
            professions,
        } => {
            let mut e = opened_among(&land, &among)?;
            let msg = anyhow::Error::msg;
            if professions {
                // The World's own professions need its packages read, if only itself.
                if e.surface.is_none() {
                    e.read_biomes(&[]).map_err(msg)?;
                }
                return skilling(&e.skilling(&zone).map_err(msg)?);
            }
            let mut c = among_catalog(&land, &among)?;
            if show {
                let hubs = e.zone_hubs(&zone, &mut c).map_err(msg)?;
                let mobs = e.zone_mobs(&zone).map_err(msg)?;
                return Printed::json(&json!({ "zone": zone, "hubs": hubs, "mobs": mobs }));
            }
            let review = e.review(&zone, &mut c).map_err(msg)?;
            Printed::checked(&json!({ "zone": zone, "problems": review }), !review.is_fine())
        }
        Command::Walk { land, from, to, most } => {
            let (state, way) = editing(&land)?.walk(from, to, most).map_err(anyhow::Error::msg)?;
            Printed::checked(&json!({ "state": state, "way": way }), way.is_none())
        }
        Command::Raise { land, brush, height } => apply_op(
            &land,
            Op::Raise {
                at: brush.at,
                radius: brush.radius,
                height,
            },
        ),
        Command::Lower { land, brush, height } => apply_op(
            &land,
            Op::Lower {
                at: brush.at,
                radius: brush.radius,
                height,
            },
        ),
        Command::Smooth { land, brush, share } => apply_op(
            &land,
            Op::Smooth {
                at: brush.at,
                radius: brush.radius,
                share,
            },
        ),
        Command::Flatten { land, brush, to } => apply_op(
            &land,
            Op::Flatten {
                at: brush.at,
                radius: brush.radius,
                to,
            },
        ),
        Command::Ramp {
            land,
            from,
            to,
            width,
            from_height,
            to_height,
        } => apply_op(
            &land,
            Op::Ramp {
                from,
                to,
                width,
                from_height,
                to_height,
            },
        ),
        Command::Ridge {
            land,
            points,
            roughness,
            seed,
        } => apply_op(
            &land,
            Op::Ridge {
                points,
                roughness,
                seed,
            },
        ),
        Command::Erode {
            land,
            area,
            all,
            amount,
            style,
        } => erode(
            &land,
            (!all).then_some(area),
            crate::erosion::Pass::Erode(style.into()),
            amount,
        ),
        Command::Valleys {
            land,
            area,
            all,
            amount,
        } => erode(
            &land,
            (!all).then_some(area),
            crate::erosion::Pass::Valleys,
            amount,
        ),
        Command::Run { at, among, ops } => {
            let text =
                std::fs::read_to_string(&ops).with_context(|| format!("couldn't read {}", ops.display()))?;
            let list: Vec<Value> = serde_json::from_str(&text)
                .with_context(|| format!("{} isn't a list of operations", ops.display()))?;
            run_ops(&at, &among, list)
        }
        Command::Water(c) => water(c),
        Command::Object(c) => object(c),
        Command::Structure(c) => structure(c),
        Command::Template(c) => template(c),
        Command::Slab(c) => slab(c),
        Command::Unit(c) => unit(c),
        Command::Graveyard(c) => graveyard(c),
        Command::Area(c) => area(c),
        Command::Worn(c) => worn(c),
        Command::Road(c) => road(c),
        Command::Zone(c) => zone(c),
        Command::Quest(c) => quest(c),
        Command::Class(c) => class(c),
        Command::Profession(c) => profession(c),
        Command::Origin(c) => origin(c),
        Command::Creature(c) => definitions::run(Definition::Creature, c),
        Command::Npc(c) => definitions::run(Definition::Npc, c),
        Command::Image(c) => definitions::run(Definition::Image, c),
        Command::ObjectKind(c) => definitions::run(Definition::Object, c),
        Command::StructurePlan(c) => definitions::run(Definition::Structure, c),
        Command::StructureCollection(c) => definitions::run(Definition::StructureCollection, c),
        Command::TemplatePlan(c) => definitions::run(Definition::Template, c),
        Command::UnitChoices { on } => Printed::json(&catalog(&on)?.unit_choices()),
        Command::Lore(c) => stories::lore(c),
        Command::Achievement(c) => stories::achievement(c),
        Command::Faction(c) => faction(c),
        Command::Flag(c) => flag(c),
        Command::Dialogue(c) => dialogue(c),
        Command::Item(c) => item(c),
        Command::LootTable(c) => loot_table(c),
        Command::Gather(c) => gather(c),
        Command::Pin(c) => pin(c),
        Command::Route(c) => route(c),
        Command::Location(c) => location(c),
        Command::Region(c) => region(c),
        Command::Arrival(c) => arrival(c),
        Command::Dungeon(c) => dungeon(c),
        Command::Portal(c) => portal(c),
        Command::Flow(c) => dungeon_flows::flow(c),
        Command::Graph(c) => graph::graph(c),
        Command::Mass(c) => masses::mass(c),
        Command::FloorPlan(c) => floor_plans::floor_plan(c),
        Command::Group(c) => groups::group(c),
        Command::Switch(c) => switches::switch(c),
        Command::Atmosphere(c) => atmospheres::atmosphere(c),
        Command::Linkstone(c) => linkstone(c),
        Command::Loot(c) => loot(c),
        Command::SpawnArea(c) => spawn_area(c),
        Command::Biome(c) => biome(c),
        Command::Climate(c) => climate(c),
        Command::Fill {
            on,
            area,
            biome_at,
            seed,
        } => {
            let grow = match biome_at {
                Some(at) => crate::growing::Grow::BiomeAt(at),
                None => crate::growing::Grow::Outline(area),
            };
            let mut editing = surfaced(&on)?;
            let mut said = -1;
            let (cleared, placed) = editing
                .grow(&grow, seed, &mut |p| {
                    let now = (p * 10.0).floor() as i32;
                    if now > said {
                        said = now;
                        eprintln!("filling: {}%", now * 10);
                    }
                })
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "cleared": cleared, "placed": placed }))
        }
        Command::ClearScatter {
            on,
            at,
            radius,
            trees_only,
            objects_only,
        } => {
            let mut editing = surfaced(&on)?;
            let count = editing
                .clear_scatter(at, radius, !objects_only, !trees_only)
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "count": count }))
        }
        Command::Paint {
            on,
            look,
            erase,
            at,
            radius,
            area,
            strength,
            fade,
        } => {
            let reach = match (at, radius) {
                (Some(at), Some(radius)) => crate::painting::Reach::Circle {
                    at,
                    radius,
                    fade: fade.unwrap_or(radius / 4.0),
                },
                _ if !area.is_empty() => crate::painting::Reach::Area {
                    points: area,
                    fade: fade.unwrap_or(0.0),
                },
                _ => bail!("give --at and --radius, or --area three times or more"),
            };
            let look = match (erase, look) {
                (false, Some(name)) => Some(crate::painting::look_id(&name).map_err(anyhow::Error::msg)?),
                _ => None,
            };
            let mut editing = surfaced(&on)?;
            let changed = editing
                .paint_look(&reach, strength, look)
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
        Command::Finds(c) => finds::finds(c),
        Command::Note(c) => finds::note(c),
        Command::Force(c) => flow::force(c),
        Command::QuestPlan(c) => flow::quest_plan(c),
        Command::NpcPlan(c) => flow::npc_plan(c),
        Command::Check(c) => check(c),
    }
}

/// Opens the Land to edit with its biomes read.
fn surfaced(on: &Surfaced) -> Result<crate::Editing> {
    let mut editing = editing(&on.land)?;
    editing
        .read_biomes(std::slice::from_ref(&on.packages))
        .map_err(anyhow::Error::msg)?;
    Ok(editing)
}

/// The Land on `land` open, among the packages `among` names.
/// The same, in the flow `at` picks.
fn opened_among_in(at: &InFlow, among: &Among) -> Result<crate::Editing> {
    let mut editing = opened_among(&at.land, among)?;
    editing
        .pick_flow(at.flow.as_deref())
        .map_err(anyhow::Error::msg)?;
    Ok(editing)
}

fn opened_among(land: &OnLand, among: &Among) -> Result<crate::Editing> {
    let mut editing = editing(land)?;
    if let Some(packages) = &among.packages {
        editing
            .read_biomes(std::slice::from_ref(packages))
            .map_err(anyhow::Error::msg)?;
    }
    Ok(editing)
}

/// The package's own records, read among the installed packages when they're given.
fn among_catalog(land: &OnLand, among: &Among) -> Result<crate::catalog::Catalog> {
    let mut c = crate::catalog::Catalog::open(&land.folder).map_err(anyhow::Error::msg)?;
    if let Some(p) = &among.packages {
        c.read_among(std::slice::from_ref(p))
            .map_err(anyhow::Error::msg)?;
    }
    Ok(c)
}

/// Opens a package's own records to edit.
fn catalog(on: &OnPackage) -> Result<crate::catalog::Catalog> {
    open(&on.folder)?;
    let mut c = crate::catalog::Catalog::open(&on.folder).map_err(anyhow::Error::msg)?;
    if let Some(p) = &on.packages {
        c.read_among(std::slice::from_ref(p))
            .map_err(anyhow::Error::msg)?;
    }
    Ok(c)
}

/// Saves a catalog and prints `out`.
fn catalog_saved(mut c: crate::catalog::Catalog, out: Value) -> Result<Printed> {
    c.save().map_err(anyhow::Error::msg)?;
    Printed::json(&out)
}

/// A JSON object given on the command line.
fn json_object(text: &str, what: &str) -> Result<Map<String, Value>> {
    match serde_json::from_str(text).map_err(|e| anyhow!("{what} as JSON: {e}"))? {
        Value::Object(m) => Ok(m),
        _ => bail!("{what} is a JSON object"),
    }
}

/// Opens the Land to edit.
fn editing(land: &OnLand) -> Result<crate::Editing> {
    let key = land_key(&open(&land.folder)?, land.key.as_deref())?;
    crate::Editing::open(&land.folder, Some(&key)).map_err(anyhow::Error::msg)
}

/// Opens the Land to edit, working in the flow given.
fn editing_in(at: &InFlow) -> Result<crate::Editing> {
    let mut editing = editing(&at.land)?;
    editing
        .pick_flow(at.flow.as_deref())
        .map_err(anyhow::Error::msg)?;
    Ok(editing)
}

/// Saves the Land and prints `out`.
fn saved(mut editing: crate::Editing, out: Value) -> Result<Printed> {
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&out)
}

/// The package source in `folder`, which has to be one.
fn open(folder: &std::path::Path) -> Result<Folder> {
    if !wanderdelve_source::files::is_package(folder) {
        bail!("{} isn't a package's source", folder.display());
    }
    Folder::open(folder).with_context(|| format!("couldn't open {}", folder.display()))
}

/// The Land named, or the package's only one when none is.
fn land_key(folder: &Folder, land: Option<&str>) -> Result<String> {
    let keys = folder.folders("lands")?;
    match land {
        Some(key) if keys.iter().any(|k| k == key) => Ok(key.to_string()),
        Some(key) => bail!("the package has no Land {key}"),
        None => match keys.as_slice() {
            [only] => Ok(only.clone()),
            [] => bail!("the package has no Land"),
            _ => bail!("the package has more than one Land: say which with --land"),
        },
    }
}

/// How `render` draws caves.
#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CavesShown {
    #[default]
    Played,
    Floors,
    Walkable,
}

impl From<CavesShown> for wanderdelve_render::ground::caves::CavesAs {
    fn from(c: CavesShown) -> Self {
        use wanderdelve_render::ground::caves::CavesAs;
        match c {
            CavesShown::Played => CavesAs::Played,
            CavesShown::Floors => CavesAs::Floors,
            CavesShown::Walkable => CavesAs::Walkable,
        }
    }
}
