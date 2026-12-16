//! `delvedit`, the editor on the command line: each command reads a package's source in a folder,
//! and prints what it found as JSON or changes the package. It knows nothing of git and has no
//! undo: whoever runs it keeps the folder's history.

mod definitions;
mod finds;
mod flow;
mod stories;

use std::path::PathBuf;

use definitions::DefinitionCommand;
use stories::{AchievementCommand, LoreCommand};

use anyhow::{Context as _, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use wanderdelve_ground::CELL_FT;
use wanderdelve_source::files::Folder;
use wanderdelve_source::{Land, Manifest, Records};

use crate::biomes::climate::{Area, Climate};
use crate::biomes::kinds::Kind as GroundKind;
use crate::biomes::paint::{Only, Shape as Painted};
use crate::catalog_definitions::Definition;
use crate::erosion::Shape;
use crate::ops::Op;
use crate::ridge::Peak;
use crate::river::River;
use crate::water::{Kind, Lake};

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
    /// Draws views of a Land into PNGs, from a views file: a JSON list of cameras, each with `at`
    /// ([x, z] on the ground or [x, y, z], feet), and `above`, `heading`, `tilt`, `fov` and
    /// `name` if wanted. Prints the files written.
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
        /// Draws the views at midnight, not midday.
        #[arg(long)]
        night: bool,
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
    /// roads and caves, the gear its quests reward, and its secrets, each with what to do about it.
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
    /// Runs the operations in a JSON file in order and saves the Land once: a list of objects,
    /// each with `op` (raise, lower, smooth, flatten, ramp, ridge, erode, valleys, fill, drain,
    /// river, lake, wet, water_flow, pools, shallows or dig) and that command's options, such as {"op": "raise", "at": [100, 200], "radius": 80, "height": 20}. Prints the
    /// corners each changed. Also accepts locationSet (id and fields), locationAdd,
    /// locationRemove, and the cave operations: caveEntrance, caveSet, cavePassage,
    /// caveRoughOut, caveStamp, caveBrush, caveLock, caveDress, caveMove, caveRename,
    /// caveScore, caveTheme, caveHewn, caveRemove and caveNetworks. A passage takes from and
    /// to as point or entrance ids or [x,y,z], width 16–64 ft and height 16–48 ft.
    /// Location overlaps are checked at the end. Nothing is saved on validation failure.
    Run {
        #[command(flatten)]
        land: OnLand,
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

/// What `water` does.
#[derive(Subcommand, Debug)]
pub enum WaterCommand {
    /// Floods still water at LEVEL feet out from a point, over each cell joined to it whose lowest
    /// corner is under the level, and saves the Land. Refuses water that would spill off the
    /// ground, spread more than a mile, or share a 64 ft square with water at another level.
    /// Prints the cells changed.
    Fill {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its surface, feet.
        #[arg(long, allow_hyphen_values = true)]
        level: f64,
        #[arg(long, value_enum, default_value_t)]
        kind: Kind,
    },
    /// Takes away the water joined to a point, and saves the Land.
    Drain {
        #[command(flatten)]
        land: OnLand,
        /// A point in the water, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Sets a stretch of river along a line drawn downstream, and saves the Land. Its water stands
    /// at one level within reach of the line, where the ground's lower, and runs along it. It stops
    /// at the edge of each 64 ft square with other water or the sea in it, so draw it on into the
    /// lake it leaves and the water it ends in. Make a river of stretches, each a little lower than
    /// the one before. Prints the corners and cells changed and how it measures up.
    River {
        #[command(flatten)]
        land: OnLand,
        /// A point down its middle, X,Z in feet, from upstream. Give two or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// How far from the line its water can be, feet, 8 to 400.
        #[arg(long, default_value_t = crate::river::REACH_FT)]
        reach: f64,
        /// Its surface, feet; 4 ft over the lowest ground within reach without it.
        #[arg(long, allow_hyphen_values = true)]
        level: Option<f64>,
        /// How fast it runs in the middle, feet a second, 15.75 at most.
        #[arg(long, default_value_t = crate::river::SPEED)]
        speed: f64,
        /// Digs its bed along the line first, this many feet under its level, 20 at most.
        #[arg(long)]
        bed: Option<f64>,
        /// Where its water starts from, X,Z in feet; the lowest ground within reach without it.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Dries the river within reach in place of setting it, and no other water.
        #[arg(long, conflicts_with_all = ["level", "bed", "at", "plan"])]
        dry: bool,
        /// Places a waterfall of this shape, such as plunge or curtain, where it drops to the water
        /// at its foot, scaled to the drop. Needs --packages.
        #[arg(long, requires = "packages", conflicts_with = "dry")]
        fall: Option<String>,
        #[command(flatten)]
        among: Among,
        /// Says how it would measure up and changes nothing.
        #[arg(long)]
        plan: bool,
    },
    /// Sets still water inside an outline, and saves the Land: the ground inside lower than its
    /// level, joined to where it starts, goes wet, and other water inside dries but the sea. Refuses
    /// water that would share a 64 ft square with the sea, or with other water outside the outline.
    /// Prints the cells changed and how it measures up.
    Lake {
        #[command(flatten)]
        land: OnLand,
        /// A point round where it can be, X,Z in feet. Give three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// Its surface, feet.
        #[arg(long, allow_hyphen_values = true, required_unless_present_any = ["dry", "plan"])]
        level: Option<f64>,
        #[arg(long, value_enum, default_value_t)]
        kind: Kind,
        /// Where it starts from, X,Z in feet; the lowest ground inside without it.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Dries the water inside in place of setting it, but for the sea.
        #[arg(long, conflicts_with_all = ["level", "at", "plan"])]
        dry: bool,
        /// Says how it would measure up and changes nothing. Without --level, it's how high the
        /// ground inside is.
        #[arg(long)]
        plan: bool,
    },
    /// Wets the dry cells in an area at the level of the water in their 64 ft square, or with --dry
    /// dries the wet ones, and saves the Land. Never the sea.
    Wet {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        #[arg(long)]
        dry: bool,
    },
    /// Sets how the water in an area runs, and saves the Land. Never the sea.
    Flow {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        /// The way it runs, degrees from east toward south.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        direction: f64,
        /// How fast, feet a second, 0 for still and 15.75 at most.
        #[arg(long)]
        speed: f64,
    },
    /// Digs small pools scattered in a circle, for swamps and marshes, fills them, and saves the
    /// Land. They keep off steep ground, water and each other.
    Pools {
        #[command(flatten)]
        land: OnLand,
        /// The circle's middle, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its radius, feet.
        #[arg(long)]
        radius: f64,
        /// The most it digs.
        #[arg(long, default_value_t = crate::pools::COUNT)]
        count: u32,
        /// About how wide each is, feet, 32 to 240.
        #[arg(long, default_value_t = crate::pools::SIZE_FT)]
        size: f64,
        /// Picks where they go.
        #[arg(long, default_value_t = 1)]
        seed: u32,
        /// Their kind of water. Without it, they're swamp where most of the circle has a biome for
        /// wet ground, which needs --packages, and otherwise ponds.
        #[arg(long, value_enum)]
        kind: Option<Kind>,
        #[command(flatten)]
        among: Among,
    },
    /// Shelves the sea floor up toward the shore in an area, and saves the Land. Only raises ground
    /// under the sea, never out of it, so the coast stays put.
    Shallows {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        /// How far out from the shore they reach, feet.
        #[arg(long, default_value_t = crate::shallows::WIDTH_FT)]
        width: f64,
        /// How deep they are at the shore, feet.
        #[arg(long, default_value_t = crate::shallows::DEPTH_FT)]
        depth: f64,
        /// How far they ease out over at the area's edge, feet.
        #[arg(long, default_value_t = crate::shallows::FADE_FT)]
        fade: f64,
    },
    /// Digs a channel for water to follow along a line, from upstream, and saves the Land. Its floor
    /// follows the ground down, runs level through rises and never climbs, with 45° banks.
    Dig {
        #[command(flatten)]
        land: OnLand,
        /// A point along it, X,Z in feet, from upstream. Give two or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// How wide its floor is, feet.
        #[arg(long, default_value_t = crate::ops::DIG_WIDTH_FT)]
        width: f64,
        /// How far under the ground its floor runs, feet.
        #[arg(long, default_value_t = crate::ops::DIG_DEPTH_FT)]
        depth: f64,
        /// Refuses to cut further than this under the ground, feet.
        #[arg(long, default_value_t = crate::ops::DIG_MOST_FT)]
        max_depth: f64,
    },
}

/// An area of water: inside an outline, or a circle.
#[derive(clap::Args, Debug)]
pub struct WaterArea {
    /// A point round the area, X,Z in feet. Give three or more, or --at and --radius.
    #[arg(long = "point", value_parser = place, allow_hyphen_values = true, conflicts_with = "at")]
    points: Vec<[f64; 2]>,
    /// A circle's middle, X,Z in feet.
    #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius", required_unless_present = "points")]
    at: Option<[f64; 2]>,
    /// Its radius, feet.
    #[arg(long, requires = "at")]
    radius: Option<f64>,
}

impl WaterArea {
    fn points(&self) -> Option<Vec<[f64; 2]>> {
        (!self.points.is_empty()).then(|| self.points.clone())
    }
}

/// What `biome` does.
#[derive(Subcommand, Debug)]
pub enum BiomeCommand {
    /// Paints a biome, or with --erase none, on the squares in a circle, an outline or a fill,
    /// keeping to ground of a slope, height or nearness to water if asked, works the cells within
    /// reach out again, and saves the Land. Ground with no biome painted takes its climate's
    /// biome for its kind of ground. Prints the squares painted.
    Paint {
        #[command(flatten)]
        on: Surfaced,
        /// The biome, by name, such as stock-biomes:forest.
        #[arg(long, required_unless_present = "erase", conflicts_with = "erase")]
        biome: Option<String>,
        /// Takes away what's painted, so the ground takes its climate's biome.
        #[arg(long)]
        erase: bool,
        /// Paints the biome's sparse ground, with fewer trees.
        #[arg(long)]
        sparse: bool,
        /// The middle of a circle, X,Z in feet, with --radius.
        #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius", conflicts_with_all = ["area", "fill"])]
        at: Option<[f64; 2]>,
        /// The circle's radius, feet: a mile at most.
        #[arg(long)]
        radius: Option<f64>,
        /// A point round an outline, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, conflicts_with = "fill")]
        area: Vec<[f64; 2]>,
        /// Fills from the square at X,Z over those painted as it is, jumping gaps of a square or two.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        fill: Option<[f64; 2]>,
        /// Only ground this steep, MIN,MAX in degrees.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        slope: Option<[f64; 2]>,
        /// Only ground this high, MIN,MAX in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        height: Option<[f64; 2]>,
        /// Only ground within this many feet of water.
        #[arg(long, conflicts_with = "far_from_water")]
        near_water: Option<f64>,
        /// Only ground farther than this many feet from water.
        #[arg(long)]
        far_from_water: Option<f64>,
    },
    /// Works every cell's terrain out again from the biomes painted and the climates, and saves
    /// the Land. Prints the cells changed.
    Bake {
        #[command(flatten)]
        on: Surfaced,
    },
}

/// What `climate` does.
#[derive(Subcommand, Debug)]
pub enum ClimateCommand {
    /// Prints the Land's climate, its areas of other climates, and each climate's biome for each
    /// kind of ground with the biomes that would fit.
    Show {
        #[command(flatten)]
        on: Surfaced,
    },
    /// Sets the Land's climate where no area says another, and saves it.
    Set {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: ClimateName,
    },
    /// Sets a climate's biome for a kind of ground, and saves the Land.
    Pick {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: ClimateName,
        #[arg(long, value_enum)]
        kind: KindName,
        /// The biome, by name, such as stock-biomes:taiga.
        #[arg(long)]
        biome: String,
    },
    /// Adds an area of a climate, and saves the Land. Prints its id.
    Area {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long, value_enum)]
        climate: ClimateName,
        /// A point round the area, X,Z in feet, in order. Give three or more.
        #[arg(long = "area", value_parser = place, allow_hyphen_values = true, required = true)]
        area: Vec<[f64; 2]>,
    },
    /// Takes away a climate area by its id, and saves the Land.
    Remove {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        id: String,
    },
}

/// A climate, as the command line names it.
#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub enum ClimateName {
    Cold,
    Temperate,
    Hot,
    Dry,
}

impl From<ClimateName> for Climate {
    fn from(c: ClimateName) -> Climate {
        match c {
            ClimateName::Cold => Climate::Cold,
            ClimateName::Temperate => Climate::Temperate,
            ClimateName::Hot => Climate::Hot,
            ClimateName::Dry => Climate::Dry,
        }
    }
}

/// A kind of ground, as the command line names it.
#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub enum KindName {
    Flat,
    Steep,
    Wet,
    Shore,
    High,
}

impl From<KindName> for GroundKind {
    fn from(k: KindName) -> GroundKind {
        match k {
            KindName::Flat => GroundKind::Flat,
            KindName::Steep => GroundKind::Steep,
            KindName::Wet => GroundKind::Wet,
            KindName::Shore => GroundKind::Shore,
            KindName::High => GroundKind::High,
        }
    }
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

/// What `object` does. A pick is X,Z, the object whose middle is nearest it, within 1 ft.
#[derive(Subcommand, Debug)]
pub enum ObjectCommand {
    /// Places an object by hand, on the ground or at a height of its own, and saves the Land.
    /// Prints it as placed.
    Place {
        #[command(flatten)]
        land: OnLand,
        /// Its kind: another package's object, `<slug>:<id>`, or by bare id one of the package's.
        #[arg(long)]
        kind: String,
        /// Where it stands, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A height of its own, feet, rather than on the ground.
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// Degrees, kept to 64ths of a turn.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
        /// A factor of its kind's size, a quarter to 5.
        #[arg(long, default_value_t = 1.0)]
        scale: f64,
        /// On the ground, how far over it, -8 to 7.75 ft.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        lift: f64,
    },
    /// Lists the objects within a radius of a point, nearest first. Changes nothing.
    Near {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Feet.
        #[arg(long, default_value_t = 50.0)]
        radius: f64,
    },
    /// Moves objects and turns them together about their middle, and saves the Land. Prints them
    /// as they stand after.
    Move {
        #[command(flatten)]
        land: OnLand,
        /// An object to move, X,Z. Give one or more.
        #[arg(long = "pick", value_parser = place, allow_hyphen_values = true, required = true)]
        picks: Vec<[f64; 2]>,
        /// How far, DX,DZ in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        by: [f64; 2],
        /// How far up, feet: on the ground, its lift.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        up: f64,
        /// Degrees to turn them, kept to 64ths of a turn.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
        /// What they turn about, X,Z, rather than their middle.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        about: Option<[f64; 2]>,
    },
    /// Changes objects, and saves the Land. Prints them as they stand after.
    Change {
        #[command(flatten)]
        land: OnLand,
        /// An object to change, X,Z. Give one or more.
        #[arg(long = "pick", value_parser = place, allow_hyphen_values = true, required = true)]
        picks: Vec<[f64; 2]>,
        /// The change, as JSON: any of `scale`, `lift`, `blocking` (none, low, full or as-kind),
        /// `night` (true, false or as-kind), `keepHeight` and `settings`, whose `label`, `text`,
        /// `look`, `inLibrary`, `set`, `loot` and `secret` are set, or taken away by null.
        change: String,
    },
    /// Takes objects away, and saves the Land. Prints how many.
    Remove {
        #[command(flatten)]
        land: OnLand,
        /// An object to take away, X,Z. Give one or more.
        #[arg(long = "pick", value_parser = place, allow_hyphen_values = true, required = true)]
        picks: Vec<[f64; 2]>,
    },
}

/// The packages a structure command reads other packages' structures and objects among.
#[derive(clap::Args, Debug)]
pub struct Among {
    /// The installed packages: needed for another package's structures and templates, and to look for objects
    /// poking into walls.
    #[arg(long)]
    packages: Option<PathBuf>,
}

/// What `structure` does. A structure is picked by its id.
#[derive(Subcommand, Debug)]
pub enum StructureCommand {
    /// Places a structure, its anchor on the ground or at a height of its own, and saves the Land.
    /// Refused where it would overlap another. Prints it as placed, with the objects poking into
    /// its walls.
    Place {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The structure: another package's, `<slug>:<id>`, or by bare id one of the package's.
        #[arg(long)]
        structure: String,
        /// Where its anchor stands, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A height of its own, feet, rather than on the ground (or a ship's on the water).
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// Degrees.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
    },
    /// Lists the structures there are to place: the latest version of each in the package and
    /// those it reads, by collection, a variant set's structures together. Changes nothing.
    Library {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Lists the structures whose anchors are within a radius of a point, nearest first, or with
    /// --covering, those whose floors cover the point. Changes nothing.
    Near {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Feet.
        #[arg(long, default_value_t = 100.0)]
        radius: f64,
        /// Those whose floors cover the point instead, the latest placed first.
        #[arg(long)]
        covering: bool,
    },
    /// Moves structures and turns them together about their middle, and saves the Land. Refused
    /// where one would overlap another. Prints them as they stand after.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// A structure to move, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// How far, DX,DZ in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        by: [f64; 2],
        /// How far up, feet.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        up: f64,
        /// Degrees to turn them.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
        /// What they turn about, X,Z, rather than the middle of their anchors.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        about: Option<[f64; 2]>,
    },
    /// Puts structures on an older version of their structure on the latest, where they stood,
    /// and saves the Land. Prints those it upgraded.
    Upgrade {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// A structure to upgrade, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// Lists the objects poking into a structure's walls, floors or roofs. Changes nothing.
    Inside {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The structure, by id.
        #[arg(long)]
        id: String,
    },
    /// Takes structures away, and saves the Land. Prints how many.
    Remove {
        #[command(flatten)]
        land: OnLand,
        /// A structure to take away, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `slab` does. A slab is picked by its id.
#[derive(Subcommand, Debug)]
pub enum SlabCommand {
    /// Draws a shape in slabs and saves the Land. Refused, saying why, where a slab would be no
    /// good. Prints the slabs added.
    Draw {
        #[command(flatten)]
        land: OnLand,
        /// The shape, as JSON: {"shape": "floor", "a": [x, y, z], "b": [x, y, z], "yaw": 0}; or
        /// polygon {points, top}, ramp {a, b, c, d} or stairs {a, b, run, rise, steps?, risers?}.
        #[arg(long)]
        shape: String,
        /// A preset's name, or a surface as JSON: {"color": "#rrggbb", "preset"|"pattern"|"tile": ...}.
        #[arg(long, value_parser = surface)]
        surface: Value,
        /// Feet.
        #[arg(long, default_value_t = crate::slab_shapes::DEFAULT_THICKNESS_FT)]
        thickness: f64,
    },
    /// Lists the slabs with a corner within a radius of a point, nearest first, or with --over,
    /// those over or under the point, highest first. Changes nothing.
    Near {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Feet.
        #[arg(long, default_value_t = 50.0)]
        radius: f64,
        /// Those over or under the point instead.
        #[arg(long)]
        over: bool,
    },
    /// Moves slabs and turns them together about the middle of their `at`s, and saves the Land.
    /// Prints them as moved.
    Move {
        #[command(flatten)]
        land: OnLand,
        /// A slab to move, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// How far, DX,DZ in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        by: [f64; 2],
        /// How far up, feet.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        up: f64,
        /// Degrees to turn them.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
    },
    /// Changes slabs' thickness, surface or whole turn, and saves the Land. Prints them as
    /// changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        /// A slab to change, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// Feet.
        #[arg(long)]
        thickness: Option<f64>,
        /// A preset's name, or a surface as JSON.
        #[arg(long, value_parser = surface)]
        surface: Option<Value>,
        /// YAW,PITCH,ROLL in degrees.
        #[arg(long, value_parser = turn3, allow_hyphen_values = true)]
        turn: Option<[f64; 3]>,
    },
    /// Takes slabs away, and saves the Land. Prints how many.
    Remove {
        #[command(flatten)]
        land: OnLand,
        /// A slab to take away, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `unit` does. A mob or NPC placed is picked by its id.
#[derive(Subcommand, Debug)]
pub enum UnitCommand {
    /// Places a creature or an NPC, at the lowest of its levels, and saves the Land. Prints it as
    /// placed.
    Place {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The creature, by id; another package's as <package>:<id>.
        #[arg(long, conflicts_with = "npc", required_unless_present = "npc")]
        creature: Option<String>,
        /// The kind of NPC, by id.
        #[arg(long)]
        npc: Option<String>,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its height in feet; left out, it stands on the ground wherever that is.
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// Degrees it faces.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        yaw: f64,
    },
    /// Lists the creatures and NPC kinds that can be placed. Changes nothing.
    Kinds {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Lists the units by name, with what each does, those matching every filter given. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// Words in its name, kind or id.
        #[arg(long)]
        text: Option<String>,
        /// NPCs alone.
        #[arg(long, conflicts_with = "creatures")]
        npcs: bool,
        /// Creatures alone.
        #[arg(long)]
        creatures: bool,
        /// vendor, trainer, innkeeper, mail, "gives quests" or "takes quests".
        #[arg(long)]
        role: Option<String>,
    },
    /// Lists the units within a radius of a point, nearest first. Changes nothing.
    Near {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Feet.
        #[arg(long, default_value_t = 50.0)]
        radius: f64,
    },
    /// Prints what's wrong with units where they stand, those named or every one, leaving out
    /// those that are fine. Changes nothing.
    Check {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// A unit to check, by id. None checks them all.
        #[arg(long = "id")]
        ids: Vec<String>,
    },
    /// Moves units and turns them together about the middle of where they stand, with their
    /// patrols, and saves the Land. Prints them as moved.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// A unit to move, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// How far, DX,DZ in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        by: [f64; 2],
        /// How far up, feet, for those not on the ground.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        up: f64,
        /// Degrees to turn them.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
    },
    /// Changes units' settings, and saves the Land. Prints them as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// A unit to change, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        /// The settings to change, as a JSON object of the spawns schema's fields: {"levels": [3,
        /// 5], "wander": null, ...}. null takes one away.
        #[arg(long)]
        set: String,
    },
    /// Takes units away, and saves the Land. Prints how many.
    Remove {
        #[command(flatten)]
        land: OnLand,
        /// A unit to take away, by id. Give one or more.
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `spawn-area` does. A spawn area is picked by its id.
#[derive(Subcommand, Debug)]
pub enum SpawnAreaCommand {
    /// Lists the spawn areas, each with its outline, spawns and how many mobs it has. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Draws a spawn area and scatters its mobs, and saves the Land. Prints it and its mobs.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// Its outline's corners, as JSON: [[x, z], ...].
        #[arg(long)]
        points: String,
        /// Its spawns, as JSON: [{"creature": "wolf", "density": 2, "levels": [3, 5], "pack":
        /// [1, 3], "respawn": 300}, ...].
        #[arg(long)]
        spawns: String,
        #[arg(long, default_value = "")]
        name: String,
        /// Its mobs come back faster the fewer of them are alive.
        #[arg(long)]
        refill: bool,
        /// Another seed scatters them differently.
        #[arg(long, default_value_t = 0)]
        seed: u32,
    },
    /// Changes a spawn area's name, points, refill, spawns or notes, leaving its mobs as they are,
    /// and saves the Land. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        /// The fields to change, as a JSON object; null takes one away.
        #[arg(long)]
        set: String,
    },
    /// Scatters a spawn area's mobs again, in place of all it has, and saves the Land. Prints
    /// them.
    Scatter {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        #[arg(long, default_value_t = 0)]
        seed: u32,
    },
    /// Takes a spawn area away with its mobs, or with --keep-mobs leaves them on their own, and
    /// saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long)]
        id: String,
        #[arg(long)]
        keep_mobs: bool,
    },
}

/// What `loot` lists.
#[derive(Subcommand, Debug)]
pub enum LootCommand {
    /// The loot tables the package and those read among have, as its loot names them.
    Tables {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Up to 50 items whose id or name has some words in it.
    Items {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long, default_value = "")]
        like: String,
    },
}

/// What `arrival` does. An arrival is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ArrivalCommand {
    /// Lists the Land's arrivals. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Places an arrival, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long, default_value = "")]
        name: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// The way characters face, radians; 0 faces +z.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        yaw: f64,
    },
    /// Renames, moves or turns an arrival, and saves the Land. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Radians.
        #[arg(long, allow_hyphen_values = true)]
        yaw: Option<f64>,
    },
    /// Takes an arrival away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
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

/// What `item` does. An item is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ItemCommand {
    /// Lists the package's items by name. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints an item, with its budget, what its stats come to and how they were arrived at.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds an item, uncommon, item level 50, for the chest in leather with standard stats unless
    /// its fields say, and saves the package. Prints it.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        /// Its fields, as JSON, such as {"slot": "twoHand", "weaponType": "staff", "itemLevel": 120}.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Changes an item's fields, null taking one away, and saves the package. Standard stats are
    /// worked out again when its slot, weapon type, quality or item level change. Prints it.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Gives an item standard stats, and saves the package. Prints them.
    Guide {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        /// primary for whichever the wearer uses, one of strength, agility or intellect, or none.
        #[arg(long, default_value = "primary")]
        primary: String,
        /// One to three of critRating, hasteRating, masteryRating and versatilityRating.
        #[arg(long = "secondary")]
        secondaries: Vec<String>,
        /// The first of two secondaries' percent.
        #[arg(long, default_value_t = 50)]
        split: u32,
    },
    /// Cuts an item's stats down to its budget, keeping their proportions, and saves the package.
    Fit {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Takes items away, and saves the package. One the package's loot tables name stays unless
    /// --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `quest` does. A quest is picked by its id, an objective by its id in the quest.
#[derive(Subcommand, Debug)]
pub enum QuestCommand {
    /// Lists the quests on every Land by level, with how many problems each has. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a quest, what handing it in pays and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Prints the chain the quests make, as columns of cards and the links between them. Changes
    /// nothing.
    Chain {
        #[command(flatten)]
        on: OnPackage,
        /// Only the quests on this Land.
        #[arg(long)]
        land: Option<String>,
    },
    /// Adds a quest on a Land, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        land: String,
        #[arg(long)]
        name: String,
        /// The NPC placed on the Land that gives it.
        #[arg(long, default_value = "")]
        giver: String,
        #[arg(long, default_value = "")]
        zone: String,
    },
    /// Changes a quest's fields, given as JSON, null taking one away, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Adds an objective of a kind: kill, bring, talk, reach, use, act or standing. Saves the
    /// package and prints its id.
    AddObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        kind: String,
    },
    /// Puts an objective, given whole as JSON with its id, and saves the package.
    PutObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
    },
    /// Changes an objective's kind, keeping its id, text and map areas, and saves the package.
    ObjectiveKind {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
        #[arg(long)]
        kind: String,
    },
    /// Moves an objective to a place, from 1, and saves the package.
    MoveObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
        #[arg(long)]
        to: usize,
    },
    /// Takes an objective away, and saves the package.
    RemoveObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
    },
    /// Takes a quest away, and saves the package. One another quest or a dialogue names stays
    /// unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `class` does. A class is picked by its id, a part by its id or a resource's key.
#[derive(Subcommand, Debug)]
pub enum ClassCommand {
    /// Lists the package's classes by name, with how many problems each has. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a class and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a class, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a class's own fields, given as JSON, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes a class away, and saves the package. One an offered origin opens stays unless
    /// --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a new part to one of a class's lists: abilities, statuses, units, specializations or
    /// resources. Saves the package and prints its id or key.
    AddPart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        /// A new resource's kind: mana, energy, rage or points.
        #[arg(long)]
        kind: Option<String>,
    },
    /// Puts a part, given whole as JSON, in one of a class's lists, and saves the package.
    PutPart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        part: String,
    },
    /// Takes a part away, and saves the package. One the class still names stays unless --anyway.
    RemovePart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        part: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a new talent to the tier at a level, and saves the package. Prints its id.
    AddTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        level: i64,
    },
    /// Puts a talent, given whole as JSON, in the tier at a level, and saves the package.
    PutTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        level: i64,
        #[arg(long)]
        talent: String,
    },
    /// Takes a talent away, and saves the package.
    RemoveTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        talent: String,
    },
    /// Simulates a class, as the package has it saved, against a same-level normal mob, and judges
    /// it against the base line. Changes nothing.
    Sim {
        #[command(flatten)]
        on: OnPackage,
        /// What to simulate, as JSON: class, level, specialization, talents, creature, quality,
        /// runs and seed.
        #[arg(long)]
        ask: String,
    },
}

/// What `profession` does. A profession is picked by the name the World lists it under, or by
/// its id for one of the package's own it doesn't list.
#[derive(Subcommand, Debug)]
pub enum ProfessionCommand {
    /// Lists the World's professions and the package's own. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a profession as the World makes it, and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Prints the World's professions' recipes, or one profession's: whether play has each, why not,
    /// and where what it uses comes from, with how easily near the recipe's level. Changes nothing.
    Sources {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: Option<String>,
    },
    /// Adds a profession of the package's own, listed in the World, and saves the package.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a profession's own fields, as JSON: name, kind, icon, description, ranks, needs,
    /// gathers and notes; another package's, only its notes. Saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        fields: String,
    },
    /// Sets an entry, given as JSON with its id, in one of a profession's lists: recipes, items,
    /// nodes, corpses, catches or drops. Saves the package.
    PutEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        entry: String,
    },
    /// Adds a new entry to a list, or a copy of one with --copy, and saves the package. Prints its
    /// id.
    AddEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        /// The id of the entry to copy.
        #[arg(long)]
        copy: Option<String>,
    },
    /// Takes an entry away, and saves the package.
    RemoveEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        id: String,
    },
    /// Lists a profession in the World under a name, and saves the package.
    ListIn {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        /// The package's own by id, or another's as <package>:<id>.
        #[arg(long)]
        id: String,
    },
    /// Stops the World listing a profession, and saves the package.
    Unlist {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Takes a profession of the package's own away, and its listing, and saves the package.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// What `origin` does. An origin is picked by its id, another package's as `<package>:<id>`.
#[derive(Subcommand, Debug)]
pub enum OriginCommand {
    /// Lists the package's origins, each saying whether the World offers it, and the World's
    /// offers in order. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Lists the bodies an origin can be built on. Changes nothing.
    Bodies {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Adds an origin, built on the humanoid body, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes an origin's name, description, body or notes, given as JSON, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes an origin away, and saves the package. One the World offers stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Offers an origin in the World, or changes its offer, and saves the package.
    Offer {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        /// A class its characters can take; every class the World has without.
        #[arg(long = "class")]
        classes: Vec<String>,
        /// Where its characters start, in the order character making shows them.
        #[arg(long = "arrival", required = true)]
        arrivals: Vec<String>,
    },
    /// Moves an offer to a place in the order, from 1, and saves the package.
    MoveOffer {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long = "to")]
        to: usize,
    },
    /// Stops offering an origin, and saves the package.
    Withdraw {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// What `faction` does. A faction is picked by its id.
#[derive(Subcommand, Debug)]
pub enum FactionCommand {
    /// Lists the package's factions by group, each with the standing characters start at.
    /// Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a faction, and what names it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a faction, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a faction's fields, as JSON: name, text, group, start, peaceful, links and closes,
    /// null taking one away. Checked first; saves the package and prints it.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes a faction away, and saves the package. One something names stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `dialogue` does. A dialogue is picked by its id, a line by its key, a choice by its number
/// from 1.
#[derive(Subcommand, Debug)]
pub enum DialogueCommand {
    /// Lists the package's dialogues, each by what it first says. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a dialogue and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a dialogue that says "Well met." and offers "Goodbye.", and saves the package.
    Add {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Takes a dialogue away, and saves the package. One a placed NPC says stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a line, and saves the package. Prints its key.
    AddLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        text: String,
        /// Where it sits in the graph, X,Y.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        at: [f64; 2],
    },
    /// Changes what a line says or where it sits, and saves the package.
    ChangeLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
    },
    /// Takes a line away, the choices that went to it closing the talk instead, and saves the
    /// package.
    RemoveLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
    /// Starts the dialogue at a line, and saves the package.
    Start {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
    /// Adds a choice to a line, and saves the package.
    AddChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        text: String,
        /// A line's key, or do:close, do:vendor, do:train, do:mail or do:home.
        #[arg(long = "to")]
        to: String,
    },
    /// Changes a choice, and saves the package.
    ChangeChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        choice: usize,
        #[arg(long)]
        text: Option<String>,
        #[arg(long = "to")]
        to: Option<String>,
        #[arg(long)]
        restore: Option<bool>,
        /// When it's offered, as JSON such as {"finished": ["q1"]}, or null for always.
        #[arg(long)]
        when: Option<String>,
    },
    /// Moves a choice to another place among its line's, or with no --to takes it away, and saves
    /// the package.
    MoveChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        choice: usize,
        #[arg(long = "to")]
        to: Option<usize>,
    },
    /// Makes a line open the talk when its when holds, or with null no opening, and saves the
    /// package.
    Opening {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        when: String,
    },
    /// Moves an opening one earlier, and saves the package.
    OpenEarlier {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
}

/// What `loot-table` does.
#[derive(Subcommand, Debug)]
pub enum LootTableCommand {
    /// Lists the package's loot tables. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Sets a loot table from JSON, {"name", "bands": [{"from", "gold", "gear", "pools": [{"chance",
    /// "items", "count"}]}]}, checked first, and saves the package.
    Put {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        table: String,
    },
    /// Takes a loot table away, and saves the package.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// What `gather` does. A profession is one of the World's that gathers from nodes, by its name
/// there.
#[derive(Subcommand, Debug)]
pub enum GatherCommand {
    /// Lists the professions that gather from nodes, and their nodes. Changes nothing.
    Professions {
        #[command(flatten)]
        on: Surfaced,
    },
    /// Lists the Land's gathering points and targets. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Places a point by hand, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A kind of node that spawns there; any that suit its zone without.
        #[arg(long = "node")]
        nodes: Vec<String>,
    },
    /// Takes points away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// Fills a zone with a profession's points, keeping those placed by hand, sets its target, and
    /// saves the Land. Prints its skill bands, with advice for those nothing in the zone suits.
    Fill {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
        /// The same seed places the same points; a new one each time without.
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Takes a profession's points in a zone away, or with --filled only those a fill placed, and
    /// saves the Land.
    Clear {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        filled: bool,
    },
    /// Says how a zone is covered for a profession. Changes nothing.
    Coverage {
        #[command(flatten)]
        on: Surfaced,
        #[arg(long)]
        profession: String,
        #[arg(long)]
        zone: String,
    },
}

/// What `pin` does, to the pins of `--kind`: hubs, dungeons or camps. A pin is picked by its id.
#[derive(Subcommand, Debug)]
pub enum PinCommand {
    /// Lists the Land's pins of a kind, each with whether play's map shows it. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
    },
    /// Places a pin, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        name: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its kind's own fields, as JSON, such as {"type": "town", "levels": [1, 3]} for a hub or
        /// {"kind": "raid"} for a dungeon.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Changes a pin, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Whether play's map shows it.
        #[arg(long)]
        shown: Option<bool>,
        /// Fields to set, as JSON; null takes one away.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Takes pins away, and saves the Land. A hub leaves the routes it's on.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        kind: String,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `route` does.
#[derive(Subcommand, Debug)]
pub enum RouteCommand {
    /// Lists the Land's routes. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Sets a zone's route, and saves the Land. Prints it.
    Set {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        /// Its hubs' ids, in the order players come to them.
        #[arg(long = "hub", required = true)]
        hubs: Vec<String>,
        /// Bends in the way between hubs, as JSON: [{"from": id, "to": id, "points": [[x, z], ...]}].
        #[arg(long)]
        legs: Option<String>,
    },
    /// Puts a hub on a zone's route, right after another or else first, taking it from wherever on
    /// it it was, and saves the Land. Bends between hubs that still follow each other stay.
    Put {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        hub: String,
        #[arg(long)]
        after: Option<String>,
    },
    /// Takes a hub off a zone's route, and saves the Land.
    Take {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        hub: String,
    },
    /// Bends the way from a hub to the next on a zone's route, in place of the bends it had, and
    /// saves the Land. With no points it's straight.
    Bend {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long)]
        from: String,
        /// X,Z in feet, in order.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
    },
    /// Takes a zone's route away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
}

/// What `location` does. A location is picked by its id.
#[derive(Subcommand, Debug)]
pub enum LocationCommand {
    /// Lists locations with outlines and regions, optionally limited to one zone.
    List {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: Option<String>,
    },
    /// Draws a location, cut back to where the others end, grows its zone's regions again, and
    /// saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Renames a location or gives it a new outline, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
    },
    /// Takes locations away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
}

/// What `region` does, to the regions of the zone picked by `--zone`.
#[derive(Subcommand, Debug)]
pub enum RegionCommand {
    /// Grows the zone's regions round its locations again, unless it keeps them, and saves the
    /// Land. Prints them.
    Grow {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
    /// Moves a boundary point in every region that has it, and saves the Land. The zone keeps its
    /// regions from then on.
    Move {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
    },
    /// Adds a boundary point on the edge from A to B, in every region with that edge.
    AddPoint {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        a: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        b: [f64; 2],
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Takes a boundary point out of every region that has it.
    RemovePoint {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Sets whether the zone keeps its regions as they are; letting them go grows them again.
    Keep {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
        #[arg(long, action = clap::ArgAction::Set)]
        keep: bool,
    },
}

/// What `zone` does. A zone is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ZoneCommand {
    /// Lists the Land's zones. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Draws a zone, cut back to where the zones round it end and snapped onto them, and saves the
    /// Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        name: String,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Changes a zone, and saves the Land. Prints it, with what the change left outside every zone,
    /// which stays where it is.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// A new outline: X,Z in feet, three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true)]
        points: Vec<[f64; 2]>,
        /// LOW,HIGH, or "hubs" to take its hubs' levels.
        #[arg(long)]
        levels: Option<String>,
        /// How many players its mobs are built for.
        #[arg(long)]
        group_size: Option<u32>,
        /// What lies beyond stretches of its edge, as JSON: [{"from": [x, z], "to": [x, z],
        /// "label": "..."}, ...].
        #[arg(long)]
        beyond: Option<String>,
    },
    /// Takes zones away, and saves the Land. Prints what that left outside every zone.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// How a zone compares with the guidance for its size, and the stretches of its edge along
    /// its neighbours. Changes nothing.
    Check {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
    /// Lists the hubs, camps, dungeons, locations, NPCs and spawn areas in no zone. Changes nothing.
    Strays {
        #[command(flatten)]
        land: OnLand,
    },
}

/// What `road` does. A road is picked by its id. Roads paint the cells they cover and never move
/// the ground.
#[derive(Subcommand, Debug)]
pub enum RoadCommand {
    /// Lists the Land's roads. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Routes a road through its pins over the ground, keeping round structures and crossing water
    /// only where a bridge could, and saves the Land. Prints it, with how it was routed: where it's
    /// steeper than its grade and where it crosses water, ft along it. A new one unless `--id`.
    Route {
        #[command(flatten)]
        land: OnLand,
        /// The road to route again, keeping its kind, width and grade unless they're given.
        #[arg(long)]
        id: Option<String>,
        /// X,Z in feet, two or more, in order.
        #[arg(long = "pin", value_parser = place, allow_hyphen_values = true, required = true)]
        pins: Vec<[f64; 2]>,
        /// footpath, trail or road; a trail by default.
        #[arg(long)]
        kind: Option<String>,
        /// Ft; its kind's by default.
        #[arg(long)]
        width: Option<f64>,
        /// How steeply it's meant to climb at most, ft a foot; its kind's by default.
        #[arg(long)]
        grade: Option<f64>,
    },
    /// Changes a road's kind, width or grade, keeping its line, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        width: Option<f64>,
        #[arg(long)]
        grade: Option<f64>,
    },
    /// Takes roads away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
    },
    /// Says how steeply each road climbs, and where it's in trouble: steeper than its grade, over
    /// a gap it needs a bridge for, or over one too long to bridge. Changes nothing.
    Check {
        #[command(flatten)]
        land: OnLand,
        /// The roads to check; all of them by default.
        #[arg(long = "id")]
        ids: Vec<String>,
    },
    /// Levels the ground across roads in a circle, never along them, and saves the Land.
    Level {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        #[arg(long)]
        radius: f64,
        /// How far toward level at the middle, more than 0 to 1.
        #[arg(long, default_value_t = 1.0)]
        share: f64,
    },
}

/// What `graveyard` does. A graveyard is picked by its id.
#[derive(Subcommand, Debug)]
pub enum GraveyardCommand {
    /// Lists the Land's graveyards. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Places a graveyard, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// What players see.
        #[arg(long)]
        name: String,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Moves or renames a graveyard, and saves the Land. Prints it as changed.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
    },
    /// Takes a graveyard away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// What `area` does. An area is picked by its id.
#[derive(Subcommand, Debug)]
pub enum AreaCommand {
    /// Lists the Land's areas, each with what names it, or only those that hold a point. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        /// Only those that hold X,Z.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
    },
    /// Draws an area, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet, three or more, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// What it's for, for authors to read.
        #[arg(long)]
        notes: Option<String>,
    },
    /// Changes an area, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// A new outline: X,Z in feet, three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required_unless_present = "notes")]
        points: Vec<[f64; 2]>,
        /// What it's for, or "" for none.
        #[arg(long)]
        notes: Option<String>,
    },
    /// Takes an area away, and saves the Land. One something names stays unless --anyway.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `worn` does. Worn ground is picked by its id.
#[derive(Subcommand, Debug)]
pub enum WornCommand {
    /// Lists the Land's worn ground. Where two overlap, the later in the list shows. Changes
    /// nothing.
    List {
        #[command(flatten)]
        land: OnLand,
    },
    /// Wears the ground inside an outline, and saves the Land. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// X,Z in feet, 3 to 64, round its outline.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// earth, trodden or cobbles.
        #[arg(long, default_value = "earth")]
        surface: String,
    },
    /// Changes worn ground, and saves the Land. Prints it.
    Change {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// A new outline: X,Z in feet, 3 to 64.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required_unless_present = "surface")]
        points: Vec<[f64; 2]>,
        /// earth, trodden or cobbles.
        #[arg(long)]
        surface: Option<String>,
    },
    /// Takes worn ground away, and saves the Land.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// A surface given as a preset's name or as JSON.
fn surface(text: &str) -> Result<Value, String> {
    if text.trim_start().starts_with('{') {
        serde_json::from_str(text).map_err(|e| format!("a surface as JSON: {e}"))
    } else {
        Ok(Value::String(text.to_string()))
    }
}

/// A turn given as YAW,PITCH,ROLL.
fn turn3(text: &str) -> Result<[f64; 3], String> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()
        .ok_or("give a turn as YAW,PITCH,ROLL in degrees")?;
    parts
        .try_into()
        .map_err(|_| "give a turn as YAW,PITCH,ROLL in degrees".to_string())
}

/// What `template` does.
#[derive(Subcommand, Debug)]
pub enum TemplateCommand {
    /// Lists the templates the package and those it's read among have. Changes nothing.
    List {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Stamps a template, its anchor on the ground's mean under it or at a height of its own: its
    /// slabs and objects copied in and its structures placed, all or none. Saves the Land and
    /// prints what it placed.
    Stamp {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// The template: another package's, `<slug>:<id>`, or by bare id one of the package's.
        #[arg(long)]
        template: String,
        /// Where its anchor stands, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A height of its own, feet, rather than on the ground.
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// Degrees.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
    },
    /// Saves what's picked as a template of the package's, written at once. Prints its id.
    Save {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// Its name.
        #[arg(long)]
        name: String,
        /// The collection it's in.
        #[arg(long)]
        collection: Option<String>,
        /// An object in it, X,Z: the one nearest, within 1 ft.
        #[arg(long = "pick", value_parser = place, allow_hyphen_values = true)]
        picks: Vec<[f64; 2]>,
        /// A structure in it, by id.
        #[arg(long = "structure")]
        structures: Vec<String>,
        /// A slab in it, by id.
        #[arg(long = "slab")]
        slabs: Vec<String>,
        /// Keeps the ground's heights under it.
        #[arg(long)]
        with_ground: bool,
        /// One of the package's templates it replaces, by id.
        #[arg(long)]
        replacing: Option<String>,
    },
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

/// What `check` looks at.
#[derive(Subcommand, Debug)]
pub enum Check {
    /// Try entrance yaws, lengths and slopes against the terrain at X,Z.
    Entrance {
        #[command(flatten)]
        land: OnLand,
        #[arg(long,value_parser=place,allow_hyphen_values=true)]
        at: [f64; 2],
        #[arg(long, default_value_t = 18.)]
        width: f64,
        #[arg(long,value_parser=["natural","mine"],default_value="natural")]
        style: String,
    },
    /// Check every hub pair in both directions, eye 6 ft to roof 20 ft. Exit 1 for any visible pair.
    Hubs {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        zone: String,
    },
    /// Lists what on the Land isn't ready: roads in trouble, units that can't be or stand where they
    /// can't, caves with spots you can't get out of or to, and zones with no locations. And the
    /// package's lore that names entries there aren't or has changed since it was checked, and its
    /// origins that can't be played. Exits 1 for any.
    Ready {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
    },
    /// Find places characters can enter but cannot walk or swim out of.
    Traps {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        #[arg(long, required_unless_present = "at")]
        zone: Option<String>,
        #[arg(long,value_parser=place,allow_hyphen_values=true,requires="radius")]
        at: Option<[f64; 2]>,
        #[arg(long, requires = "at")]
        radius: Option<f64>,
    },
    /// Prints the cells within a radius steeper than the 50° characters can walk, steepest first,
    /// each at its middle with its steeper face's slope in degrees.
    Steepness {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        brush: Round,
    },
    /// Prints the ground's height, and any water's level, at each point.
    Heights {
        #[command(flatten)]
        land: OnLand,
        /// Points, each X,Z in feet.
        #[arg(value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
    },
    /// Prints the ground's height and slope along a straight line, where it's a wall, steeper than
    /// the 50° characters can walk, and how much of the line is in each band of slope.
    Profile {
        #[command(flatten)]
        land: OnLand,
        /// Where the line starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        from: [f64; 2],
        /// Where it ends.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        to: [f64; 2],
        /// How far apart it reads the ground, feet, 8 or more. Over 16 ft can miss a low cliff.
        #[arg(long, default_value_t = 16.0)]
        step: f64,
    },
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

/// The most cells `check steepness` lists.
const MOST_STEEP: usize = 200;

/// The most steps `check profile` takes.
const MOST_STEPS: f64 = 2000.0;

/// The bands of slope `check profile` shares a line between, each up to so many degrees.
const SLOPE_BANDS: [(&str, f64); 5] = [
    ("under 5", 5.0),
    ("5 to 15", 15.0),
    ("15 to 35", 35.0),
    ("35 to 50", 50.0),
    ("over 50", f64::INFINITY),
];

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
    fn json(value: &Value) -> Result<Printed> {
        Ok(Printed {
            text: serde_json::to_string_pretty(value)?,
            wanting: false,
        })
    }
}

/// Runs a command: what it prints.
pub fn run(cli: Cli) -> Result<Printed> {
    match cli.command {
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
            packages,
        } => {
            let how = wanderdelve_render::views::Drawing {
                size,
                fogged: !no_fog,
                night,
            };
            render(&folder, &views, &out, land.as_deref(), how, &packages)
        }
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
        } => {
            let mut e = None;
            if plan || zone.is_some() {
                e = Some(crate::Editing::open(&folder, land.as_deref()).map_err(anyhow::Error::msg)?);
            }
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
                flow,
                e.as_ref(),
                zone.as_deref(),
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
            let mut out = Printed::json(&json!({ "zone": zone, "problems": review }))?;
            out.wanting = !review.is_fine();
            Ok(out)
        }
        Command::Walk { land, from, to, most } => {
            let (state, way) = editing(&land)?.walk(from, to, most).map_err(anyhow::Error::msg)?;
            let mut out = Printed::json(&json!({ "state": state, "way": way }))?;
            out.wanting = way.is_none();
            Ok(out)
        }
        Command::Raise { land, brush, height } => brush_ops(
            &land,
            vec![Op::Raise {
                at: brush.at,
                radius: brush.radius,
                height,
            }],
        ),
        Command::Lower { land, brush, height } => brush_ops(
            &land,
            vec![Op::Lower {
                at: brush.at,
                radius: brush.radius,
                height,
            }],
        ),
        Command::Smooth { land, brush, share } => brush_ops(
            &land,
            vec![Op::Smooth {
                at: brush.at,
                radius: brush.radius,
                share,
            }],
        ),
        Command::Flatten { land, brush, to } => brush_ops(
            &land,
            vec![Op::Flatten {
                at: brush.at,
                radius: brush.radius,
                to,
            }],
        ),
        Command::Ramp {
            land,
            from,
            to,
            width,
            from_height,
            to_height,
        } => brush_ops(
            &land,
            vec![Op::Ramp {
                from,
                to,
                width,
                from_height,
                to_height,
            }],
        ),
        Command::Ridge {
            land,
            points,
            roughness,
            seed,
        } => brush_ops(
            &land,
            vec![Op::Ridge {
                points,
                roughness,
                seed,
            }],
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
        Command::Run { land, among, ops } => {
            let text =
                std::fs::read_to_string(&ops).with_context(|| format!("couldn't read {}", ops.display()))?;
            let list: Vec<Value> = serde_json::from_str(&text)
                .with_context(|| format!("{} isn't a list of operations", ops.display()))?;
            run_ops(&land, &among, list)
        }
        Command::Water(WaterCommand::Fill {
            land,
            at,
            level,
            kind,
        }) => brush_ops(&land, vec![Op::Fill { at, level, kind }]),
        Command::Water(WaterCommand::Drain { land, at }) => brush_ops(&land, vec![Op::Drain { at }]),
        Command::Water(WaterCommand::River {
            land,
            points,
            reach,
            level,
            speed,
            bed,
            at,
            dry,
            fall,
            among,
            plan,
        }) => river(
            &land,
            &among,
            fall.as_deref(),
            River {
                points,
                reach,
                level,
                speed,
                bed,
                at,
                dry,
            },
            plan,
        ),
        Command::Water(WaterCommand::Lake {
            land,
            points,
            level,
            kind,
            at,
            dry,
            plan,
        }) => {
            let lake = Lake {
                points,
                level,
                kind,
                at,
                dry,
            };
            let mut e = editing(&land)?;
            let measured = if dry {
                None
            } else {
                Some(e.measure_lake(&lake).map_err(anyhow::Error::msg)?)
            };
            if plan {
                return Printed::json(&json!({ "lake": measured }));
            }
            let changed = e.apply(&Op::Lake(lake)).map_err(anyhow::Error::msg)?;
            e.save().map_err(anyhow::Error::msg)?;
            match measured {
                Some(m) => Printed::json(&json!({ "changed": changed, "lake": m })),
                None => Printed::json(&json!({ "changed": changed })),
            }
        }
        Command::Water(WaterCommand::Wet { land, area, dry }) => brush_ops(
            &land,
            vec![Op::Wet {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                wet: !dry,
            }],
        ),
        Command::Water(WaterCommand::Flow {
            land,
            area,
            direction,
            speed,
        }) => brush_ops(
            &land,
            vec![Op::WaterFlow {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                direction,
                speed,
            }],
        ),
        Command::Water(WaterCommand::Pools {
            land,
            at,
            radius,
            count,
            size,
            seed,
            kind,
            among,
        }) => {
            let mut e = opened_among(&land, &among)?;
            let op = Op::Pools {
                at,
                radius,
                count,
                size,
                seed,
                kind,
            };
            let changed = e.apply(&op).map_err(anyhow::Error::msg)?;
            e.save().map_err(anyhow::Error::msg)?;
            Printed::json(&json!({ "changed": changed }))
        }
        Command::Water(WaterCommand::Shallows {
            land,
            area,
            width,
            depth,
            fade,
        }) => brush_ops(
            &land,
            vec![Op::Shallows {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                width,
                depth,
                fade,
            }],
        ),
        Command::Water(WaterCommand::Dig {
            land,
            points,
            width,
            depth,
            max_depth,
        }) => brush_ops(
            &land,
            vec![Op::Dig {
                points,
                width,
                depth,
                max_depth,
            }],
        ),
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
        Command::Dialogue(c) => dialogue(c),
        Command::Item(c) => item(c),
        Command::LootTable(c) => loot_table(c),
        Command::Gather(c) => gather(c),
        Command::Pin(c) => pin(c),
        Command::Route(c) => route(c),
        Command::Location(c) => location(c),
        Command::Region(c) => region(c),
        Command::Arrival(c) => arrival(c),
        Command::Loot(LootCommand::Tables { land, among }) => {
            Printed::json(&serde_json::to_value(opened_among(&land, &among)?.loot_tables())?)
        }
        Command::Loot(LootCommand::Items { land, among, like }) => Printed::json(&serde_json::to_value(
            opened_among(&land, &among)?.items_like(&like),
        )?),
        Command::SpawnArea(c) => spawn_area(c),
        Command::Biome(BiomeCommand::Paint {
            on,
            biome,
            erase,
            sparse,
            at,
            radius,
            area,
            fill,
            slope,
            height,
            near_water,
            far_from_water,
        }) => {
            let shape = match (at, radius, fill) {
                (Some(at), Some(radius), _) => Painted::Circle { at, radius },
                (_, _, Some(at)) => Painted::Fill { at },
                _ if !area.is_empty() => Painted::Area(area),
                _ => bail!("give --at and --radius, --area three times or more, or --fill"),
            };
            let only = Only {
                slope,
                height,
                water: near_water.or(far_from_water.map(|ft| -ft)),
            };
            let biome = (!erase).then_some(biome).flatten();
            paint_biome(&on, &shape, &only, biome.as_deref().map(|b| (b, sparse)))
        }
        Command::Biome(BiomeCommand::Bake { on }) => {
            let mut editing = surfaced(&on)?;
            let changed = editing.bake_biomes().map_err(anyhow::Error::msg)?;
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&json!({ "changed": changed }))
        }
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
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&json!({ "cleared": cleared, "placed": placed }))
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
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&json!({ "count": count }))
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
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&json!({ "changed": changed }))
        }
        Command::Finds(c) => finds::finds(c),
        Command::Note(c) => finds::note(c),
        Command::Force(c) => flow::force(c),
        Command::QuestPlan(c) => flow::quest_plan(c),
        Command::NpcPlan(c) => flow::npc_plan(c),
        Command::Check(Check::Entrance {
            land,
            at,
            width,
            style,
        }) => {
            let e = editing(&land)?;
            Printed::json(
                &crate::cave_ops::entrances(e.terrain(), at, width, &style).map_err(anyhow::Error::msg)?,
            )
        }
        Command::Check(Check::Hubs { land, zone }) => {
            let report = editing(&land)?.hub_sight(&zone).map_err(anyhow::Error::msg)?;
            let mut out = Printed::json(&report)?;
            out.wanting = report["visible"].as_array().is_some_and(|a| !a.is_empty());
            Ok(out)
        }
        Command::Check(Check::Ready { land, among }) => {
            let mut e = opened_among(&land, &among)?;
            let mut c = among_catalog(&land, &among)?;
            let mut found = e.not_ready().map_err(anyhow::Error::msg)?;
            found.extend(e.package_not_ready(&mut c).map_err(anyhow::Error::msg)?);
            let mut out = Printed::json(&json!({ "land": e.land(), "notReady": found }))?;
            out.wanting = !found.is_empty();
            Ok(out)
        }
        Command::Check(Check::Traps {
            land,
            among,
            zone,
            at,
            radius,
        }) => {
            let e = opened_among(&land, &among)?;
            Printed::json(
                &e.traps(zone.as_deref(), at.zip(radius))
                    .map_err(anyhow::Error::msg)?,
            )
        }
        Command::Check(Check::Steepness { land, brush }) => steepness(&land, &brush),
        Command::Check(Check::Heights { land, points }) => heights(&land, &points),
        Command::Check(Check::Profile { land, from, to, step }) => profile(&land, from, to, step),
    }
}

/// Opens the Land to edit.
/// Erodes `area` of the Land, or all of it, in `pass` for `amount` steps, saying how far along it
/// is, and saves it.
fn erode(
    land: &OnLand,
    area: Option<Vec<[f64; 2]>>,
    pass: crate::erosion::Pass,
    amount: u32,
) -> anyhow::Result<Printed> {
    crate::erosion::check(area.as_deref(), amount).map_err(anyhow::Error::msg)?;
    let mut editing = editing(land)?;
    let mut said = -1;
    let mut changes = editing
        .terrain()
        .read(|ground| {
            crate::erosion::changes(ground, area.as_deref(), pass, amount, &mut |p| {
                let now = (p * 20.0).floor() as i32;
                if now > said {
                    said = now;
                    eprintln!("eroding: {}%", now * 5);
                }
                true
            })
        })
        .map_err(anyhow::Error::msg)?
        .unwrap_or_default();
    editing.spare_caves(&mut changes);
    let changed = editing.apply_changes(&changes).map_err(anyhow::Error::msg)?;
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&json!({ "changed": changed }))
}

/// Opens the Land to edit with its biomes read.
fn surfaced(on: &Surfaced) -> Result<crate::Editing> {
    let mut editing = editing(&on.land)?;
    editing
        .read_biomes(std::slice::from_ref(&on.packages))
        .map_err(anyhow::Error::msg)?;
    Ok(editing)
}

fn paint_biome(on: &Surfaced, shape: &Painted, only: &Only, biome: Option<(&str, bool)>) -> Result<Printed> {
    shape.check().map_err(anyhow::Error::msg)?;
    let mut editing = surfaced(on)?;
    let painted = editing
        .paint_biome(shape, only, biome)
        .map_err(anyhow::Error::msg)?;
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&json!({ "painted": painted }))
}

fn climate(command: ClimateCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    match command {
        ClimateCommand::Show { on } => {
            let mut editing = surfaced(&on)?;
            let mut picks = Map::new();
            for c in Climate::ALL {
                let mut kinds = Map::new();
                for k in GroundKind::ALL {
                    let fits = editing.fitting_biomes(c, k);
                    kinds.insert(
                        k.name().into(),
                        json!({"biome": editing.picked(c, k), "fits": fits}),
                    );
                }
                picks.insert(c.name().into(), Value::Object(kinds));
            }
            let areas: Vec<Value> = editing
                .climate_areas()
                .into_iter()
                .map(|(id, a)| {
                    let points: Vec<[f64; 2]> = a.points.iter().map(|&(x, z)| [x, z]).collect();
                    json!({"id": id, "climate": a.climate.name(), "points": points})
                })
                .collect();
            let out = json!({"climate": editing.climate().name(), "areas": areas, "picks": picks});
            // Showing picks what nothing had, so keep those picks.
            editing.save().map_err(anyhow::Error::msg)?;
            Printed::json(&out)
        }
        ClimateCommand::Set { on, climate } => {
            let mut editing = surfaced(&on)?;
            let changed = editing.set_climate(climate.into()).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
        ClimateCommand::Pick {
            on,
            climate,
            kind,
            biome,
        } => {
            let mut editing = surfaced(&on)?;
            let changed = editing
                .set_pick(climate.into(), kind.into(), &biome)
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "changed": changed }))
        }
        ClimateCommand::Area { on, climate, area } => {
            let mut editing = surfaced(&on)?;
            let points = area.iter().map(|p| (p[0], p[1])).collect();
            let id = editing
                .add_climate_area(Area {
                    climate: climate.into(),
                    points,
                })
                .map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "id": id }))
        }
        ClimateCommand::Remove { on, id } => {
            let mut editing = surfaced(&on)?;
            editing.remove_climate_area(&id).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs an `object` command.
fn object(command: ObjectCommand) -> Result<Printed> {
    use wanderdelve_source::placements::Placement;
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    match command {
        ObjectCommand::Place {
            land,
            kind,
            at,
            y,
            turn,
            scale,
            lift,
        } => {
            let mut editing = editing(&land)?;
            let mut p = Placement::new(&kind, at[0], at[1]);
            if let Some(y) = y {
                p.at = vec![at[0], y, at[1]];
            }
            (p.turn, p.scale, p.lift) = (turn, scale, lift);
            let placed = editing.place_object(p).map_err(anyhow::Error::msg)?;
            saved(editing, serde_json::to_value(placed)?)
        }
        ObjectCommand::Near { land, at, radius } => {
            let editing = editing(&land)?;
            Printed::json(&serde_json::to_value(editing.objects_near(at, radius))?)
        }
        ObjectCommand::Move {
            land,
            picks,
            by,
            up,
            turn,
            about,
        } => {
            let mut editing = editing(&land)?;
            let picked = picked(&editing, &picks)?;
            let moved = editing
                .move_objects(&picked, by, up, turn, about)
                .map_err(anyhow::Error::msg)?;
            saved(editing, serde_json::to_value(moved)?)
        }
        ObjectCommand::Change { land, picks, change } => {
            let change: crate::placing::Change =
                serde_json::from_str(&change).context("the change isn't one")?;
            let mut editing = editing(&land)?;
            let picked = picked(&editing, &picks)?;
            let changed = editing
                .change_objects(&picked, &change)
                .map_err(anyhow::Error::msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        ObjectCommand::Remove { land, picks } => {
            let mut editing = editing(&land)?;
            let picked = picked(&editing, &picks)?;
            let count = editing.remove_objects(&picked).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "count": count }))
        }
    }
}

/// The Land on `land` open, among the packages `among` names.
fn opened_among(land: &OnLand, among: &Among) -> Result<crate::Editing> {
    let mut editing = editing(land)?;
    if let Some(packages) = &among.packages {
        editing
            .read_biomes(std::slice::from_ref(packages))
            .map_err(anyhow::Error::msg)?;
    }
    Ok(editing)
}

/// How a zone's professions level, each skill's ease in runs of skills alike.
fn skilling(s: &crate::skilling::Skilling) -> Result<Printed> {
    let rows: Vec<Value> = s
        .rows
        .iter()
        .map(|row| {
            let runs: Vec<Value> = row
                .cells
                .chunk_by(|a, b| a.ease == b.ease)
                .map(|run| json!({"skills": [run[0].skill, run[run.len() - 1].skill], "ease": run[0].ease}))
                .collect();
            json!({"profession": row.profession, "name": row.name, "runs": runs})
        })
        .collect();
    let mut out = Printed::json(
        &json!({"zone": s.zone, "skills": s.skills, "professions": rows, "problems": s.problems}),
    )?;
    out.wanting = !s.problems.is_empty();
    Ok(out)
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

/// Runs a `template` command.
fn template(command: TemplateCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        TemplateCommand::List { land, among } => {
            let editing = opened_among(&land, &among)?;
            Printed::json(&serde_json::to_value(editing.templates().map_err(msg)?)?)
        }
        TemplateCommand::Stamp {
            land,
            among,
            template,
            at,
            y,
            turn,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let at = match y {
                Some(y) => vec![at[0], y, at[1]],
                None => at.to_vec(),
            };
            let stamped = editing.stamp_template(&template, &at, turn).map_err(msg)?;
            editing.save().map_err(msg)?;
            Printed::json(&serde_json::to_value(stamped)?)
        }
        TemplateCommand::Save {
            land,
            among,
            name,
            collection,
            picks,
            structures,
            slabs,
            with_ground,
            replacing,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let objects = picked(&editing, &picks)?;
            let mut t = editing
                .capture_template(&name, &objects, &structures, &slabs, with_ground)
                .map_err(msg)?;
            t.collection = collection;
            let id = editing.save_template(t, replacing.as_deref()).map_err(msg)?;
            Printed::json(&json!({ "id": id }))
        }
    }
}

/// Runs a `slab` command.
fn slab(command: SlabCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        SlabCommand::Draw {
            land,
            shape,
            surface,
            thickness,
        } => {
            let draw: crate::slabs::Draw = serde_json::from_str(&shape).context("--shape")?;
            let stuff = crate::slab_shapes::Stuff { thickness, surface };
            let mut editing = editing(&land)?;
            let added = editing.draw_slabs(&draw, &stuff).map_err(msg)?;
            saved(editing, serde_json::to_value(added)?)
        }
        SlabCommand::Near {
            land,
            at,
            radius,
            over,
        } => {
            let editing = editing(&land)?;
            let found = match over {
                true => editing.slabs_at(at[0], at[1]),
                false => editing.slabs_near(at, radius),
            };
            Printed::json(&serde_json::to_value(found)?)
        }
        SlabCommand::Move {
            land,
            ids,
            by,
            up,
            turn,
        } => {
            let mut editing = editing(&land)?;
            let moved = editing.move_slabs(&ids, [by[0], up, by[1]], turn).map_err(msg)?;
            saved(editing, serde_json::to_value(moved)?)
        }
        SlabCommand::Change {
            land,
            ids,
            thickness,
            surface,
            turn,
        } => {
            let mut editing = editing(&land)?;
            let change = crate::slabs::SlabChange {
                thickness,
                surface,
                turn,
            };
            let changed = editing.change_slabs(&ids, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        SlabCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_slabs(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

/// Runs a `spawn-area` command.
fn spawn_area(command: SpawnAreaCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        SpawnAreaCommand::List { land } => {
            let editing = editing(&land)?;
            let out: Vec<Value> = editing
                .spawn_areas()
                .into_iter()
                .map(|a| {
                    let mobs = editing.area_mobs(&a.id).len();
                    let mut v = serde_json::to_value(&a).expect("an area is JSON");
                    v["mobs"] = json!(mobs);
                    v
                })
                .collect();
            Printed::json(&Value::Array(out))
        }
        SpawnAreaCommand::Add {
            land,
            among,
            points,
            spawns,
            name,
            refill,
            seed,
        } => {
            let points: Vec<[f64; 2]> = serde_json::from_str(&points).context("--points")?;
            let spawns: Vec<crate::spawn_areas::Spawn> = serde_json::from_str(&spawns).context("--spawns")?;
            let mut editing = opened_among(&land, &among)?;
            let (area, mobs) = editing
                .add_spawn_area(&name, points, spawns, refill, seed)
                .map_err(msg)?;
            saved(editing, json!({ "area": area, "mobs": mobs }))
        }
        SpawnAreaCommand::Change { land, among, id, set } => {
            let Value::Object(changes) = serde_json::from_str(&set).context("--set")? else {
                anyhow::bail!("--set is a JSON object");
            };
            let mut editing = opened_among(&land, &among)?;
            let changed = editing.change_spawn_area(&id, &changes).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        SpawnAreaCommand::Scatter {
            land,
            among,
            id,
            seed,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let mobs = editing.scatter_spawn_area(&id, seed).map_err(msg)?;
            saved(editing, serde_json::to_value(mobs)?)
        }
        SpawnAreaCommand::Remove {
            land,
            among,
            id,
            keep_mobs,
        } => {
            let mut editing = opened_among(&land, &among)?;
            editing.remove_spawn_area(&id, keep_mobs).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs an `arrival` command.
fn arrival(command: ArrivalCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        ArrivalCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.arrivals())?),
        ArrivalCommand::Add { land, name, at, yaw } => {
            let mut editing = editing(&land)?;
            let a = editing.add_arrival(&name, at, yaw).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        ArrivalCommand::Change {
            land,
            id,
            name,
            at,
            yaw,
        } => {
            let mut editing = editing(&land)?;
            let change = crate::arrivals::ArrivalChange { name, at, yaw };
            let a = editing.change_arrival(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        ArrivalCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_arrival(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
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

/// Runs an `item` command.
fn item(command: ItemCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ItemCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.items())?),
        ItemCommand::Show { on, id } => {
            let c = catalog(&on)?;
            Printed::json(
                &json!({ "item": c.item(&id).map_err(msg)?, "budget": c.item_budget(&id).map_err(msg)? }),
            )
        }
        ItemCommand::Add { on, name, fields } => {
            let fields = fields.map_or(Ok(Map::new()), |f| json_object(&f, "fields"))?;
            let mut c = catalog(&on)?;
            let id = c.add_item(&name, &fields).map_err(msg)?;
            let out = json!(c.item(&id).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_item(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Guide {
            on,
            id,
            primary,
            secondaries,
            split,
        } => {
            let primary = if primary == "none" { String::new() } else { primary };
            let mut secondaries = secondaries;
            if secondaries.is_empty() {
                secondaries = crate::catalog_items::Choice::default().secondaries;
            }
            let choice = crate::catalog_items::Choice {
                primary,
                secondaries,
                split,
            };
            let mut c = catalog(&on)?;
            let out = json!(c.guide_item(&id, &choice).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Fit { on, id } => {
            let mut c = catalog(&on)?;
            let out = json!(c.fit_item(&id).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Remove { on, ids, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_items(&ids, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": ids }))
        }
    }
}

/// A when given on the command line: a JSON object, or null for none.
fn when_given(text: &str) -> Result<Option<Map<String, Value>>> {
    match text.trim() {
        "null" => Ok(None),
        t => json_object(t, "the when").map(Some),
    }
}

/// A choice's number from 1, as an index.
fn choice_index(n: usize) -> Result<usize> {
    n.checked_sub(1)
        .ok_or_else(|| anyhow!("choices are numbered from 1"))
}

/// Runs a `quest` command.
fn quest(command: QuestCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        QuestCommand::List { on } => {
            Printed::json(&serde_json::to_value(catalog(&on)?.quests().map_err(msg)?)?)
        }
        QuestCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let (land, q) = c.quest(&id).map_err(msg)?;
            let pay = c.pay_of_quest(&id).map_err(msg)?;
            let problems = c.check_quest(&id).map_err(msg)?;
            Printed::json(&json!({ "land": land, "quest": q, "pay": pay, "problems": problems }))
        }
        QuestCommand::Chain { on, land } => Printed::json(&serde_json::to_value(
            catalog(&on)?.quest_chain(land.as_deref()).map_err(msg)?,
        )?),
        QuestCommand::Add {
            on,
            land,
            name,
            giver,
            zone,
        } => {
            let mut c = catalog(&on)?;
            let id = c.add_quest(&land, &name, &giver, &zone).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        QuestCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_quest(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        QuestCommand::AddObjective { on, id, kind } => {
            let mut c = catalog(&on)?;
            let o = c.add_objective(&id, &kind).map_err(msg)?;
            catalog_saved(c, json!({ "id": o }))
        }
        QuestCommand::PutObjective { on, id, objective } => {
            let o = Value::Object(json_object(&objective, "the objective")?);
            let mut c = catalog(&on)?;
            c.put_objective(&id, &o).map_err(msg)?;
            let problems = c.check_quest(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        QuestCommand::ObjectiveKind {
            on,
            id,
            objective,
            kind,
        } => {
            let mut c = catalog(&on)?;
            c.set_objective_kind(&id, &objective, &kind).map_err(msg)?;
            catalog_saved(c, json!({ "changed": objective }))
        }
        QuestCommand::MoveObjective {
            on,
            id,
            objective,
            to,
        } => {
            let mut c = catalog(&on)?;
            c.move_objective(&id, &objective, choice_index(to)?)
                .map_err(msg)?;
            catalog_saved(c, json!({ "moved": objective }))
        }
        QuestCommand::RemoveObjective { on, id, objective } => {
            let mut c = catalog(&on)?;
            c.remove_objective(&id, &objective).map_err(msg)?;
            catalog_saved(c, json!({ "removed": objective }))
        }
        QuestCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_quest(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `class` command.
fn class(command: ClassCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ClassCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.classes())?),
        ClassCommand::Show { on, id } => {
            let c = catalog(&on)?;
            Printed::json(
                &json!({ "class": c.class(&id).map_err(msg)?, "problems": c.check_class(&id).map_err(msg)? }),
            )
        }
        ClassCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_class(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ClassCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_class(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        ClassCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_class(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        ClassCommand::AddPart { on, id, list, kind } => {
            let mut c = catalog(&on)?;
            let part = c.add_part(&id, &list, kind.as_deref()).map_err(msg)?;
            catalog_saved(c, json!({ "id": part }))
        }
        ClassCommand::PutPart { on, id, list, part } => {
            let part = Value::Object(json_object(&part, "the part")?);
            let mut c = catalog(&on)?;
            c.put_part(&id, &list, &part).map_err(msg)?;
            let problems = c.check_class(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        ClassCommand::RemovePart {
            on,
            id,
            list,
            part,
            anyway,
        } => {
            let mut c = catalog(&on)?;
            c.remove_part(&id, &list, &part, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": part }))
        }
        ClassCommand::AddTalent { on, id, level } => {
            let mut c = catalog(&on)?;
            let t = c.add_talent(&id, level).map_err(msg)?;
            catalog_saved(c, json!({ "id": t }))
        }
        ClassCommand::PutTalent {
            on,
            id,
            level,
            talent,
        } => {
            let talent = Value::Object(json_object(&talent, "the talent")?);
            let mut c = catalog(&on)?;
            c.put_talent(&id, level, &talent).map_err(msg)?;
            let problems = c.check_class(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        ClassCommand::RemoveTalent { on, id, talent } => {
            let mut c = catalog(&on)?;
            c.remove_talent(&id, &talent).map_err(msg)?;
            catalog_saved(c, json!({ "removed": talent }))
        }
        ClassCommand::Sim { on, ask } => {
            let ask: crate::class_sim::SimAsk =
                serde_json::from_value(Value::Object(json_object(&ask, "the ask")?))
                    .context("reading the ask")?;
            let packages: Vec<PathBuf> = on.packages.iter().cloned().collect();
            let report = crate::class_sim::simulate(&on.folder, &packages, &ask).map_err(msg)?;
            Printed::json(&serde_json::to_value(report)?)
        }
    }
}

/// Runs a `profession` command.
fn profession(command: ProfessionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ProfessionCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.professions())?),
        ProfessionCommand::Sources { on, name } => {
            let among: Vec<PathBuf> = on.packages.iter().cloned().collect();
            let source = crate::class_sim::source(&on.folder, &among).map_err(anyhow::Error::msg)?;
            let world = wanderdelve_world::World::read(source.alone())?;
            let mut report = crate::recipe_sources::recipe_report(&world);
            if let Some(name) = name {
                if !world.professions.contains_key(&name) {
                    bail!("the World has no profession {name}");
                }
                report.retain(|r| r.profession == name);
            }
            Printed::json(&serde_json::to_value(report)?)
        }
        ProfessionCommand::Show { on, name } => {
            let mut c = catalog(&on)?;
            let problems = c.check_profession(&name).map_err(msg)?;
            Printed::json(&json!({ "profession": c.profession(&name).map_err(msg)?, "problems": problems }))
        }
        ProfessionCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_profession(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ProfessionCommand::Change { on, name, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            c.change_profession(&name, &fields).map_err(msg)?;
            catalog_saved(c, json!({ "changed": name }))
        }
        ProfessionCommand::PutEntry {
            on,
            name,
            list,
            entry,
        } => {
            let entry = Value::Object(json_object(&entry, "the entry")?);
            let mut c = catalog(&on)?;
            c.put_entry(&name, &list, &entry).map_err(msg)?;
            catalog_saved(c, json!({ "put": entry["id"] }))
        }
        ProfessionCommand::AddEntry { on, name, list, copy } => {
            let mut c = catalog(&on)?;
            let base = match copy {
                Some(id) => Some(
                    c.profession(&name)
                        .map_err(msg)?
                        .get(&list)
                        .and_then(Value::as_array)
                        .and_then(|l| l.iter().find(|e| e["id"] == json!(id)).cloned())
                        .ok_or_else(|| anyhow!("{name} has no {list} entry {id}"))?,
                ),
                None => None,
            };
            let id = c.add_entry(&name, &list, base.as_ref()).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ProfessionCommand::RemoveEntry { on, name, list, id } => {
            let mut c = catalog(&on)?;
            c.remove_entry(&name, &list, &id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        ProfessionCommand::ListIn { on, name, id } => {
            let mut c = catalog(&on)?;
            c.list_profession(&name, &id).map_err(msg)?;
            catalog_saved(c, json!({ "listed": name }))
        }
        ProfessionCommand::Unlist { on, name } => {
            let mut c = catalog(&on)?;
            c.unlist_profession(&name).map_err(msg)?;
            catalog_saved(c, json!({ "unlisted": name }))
        }
        ProfessionCommand::Remove { on, id } => {
            let mut c = catalog(&on)?;
            c.remove_profession(&id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs an `origin` command.
fn origin(command: OriginCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        OriginCommand::List { on } => {
            let c = catalog(&on)?;
            Printed::json(&json!({ "origins": c.origins(), "offers": c.offers() }))
        }
        OriginCommand::Bodies { on } => Printed::json(&json!(catalog(&on)?.bodies())),
        OriginCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_origin(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        OriginCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_origin(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        OriginCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_origin(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        OriginCommand::Offer {
            on,
            id,
            classes,
            arrivals,
        } => {
            let offer = crate::catalog_origins::Offer {
                origin: id,
                classes: (!classes.is_empty()).then_some(classes),
                arrivals,
            };
            let mut c = catalog(&on)?;
            c.set_offer(&offer).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
        OriginCommand::MoveOffer { on, id, to } => {
            let mut c = catalog(&on)?;
            c.move_offer(&id, choice_index(to)?).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
        OriginCommand::Withdraw { on, id } => {
            let mut c = catalog(&on)?;
            c.withdraw_offer(&id).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
    }
}

/// Runs a `faction` command.
fn faction(command: FactionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        FactionCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.factions())?),
        FactionCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let uses = c.faction_uses(&id).map_err(msg)?;
            Printed::json(&json!({ "faction": c.faction(&id).map_err(msg)?, "uses": uses }))
        }
        FactionCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_faction(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        FactionCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_faction(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        FactionCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_faction(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `dialogue` command.
fn dialogue(command: DialogueCommand) -> Result<Printed> {
    use crate::catalog_dialogues::{Aim, ChoiceChange};
    let msg = anyhow::Error::msg;
    match command {
        DialogueCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.dialogues())?),
        DialogueCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let problems = c.check_dialogue(&id).map_err(msg)?;
            Printed::json(&json!({ "dialogue": c.dialogue(&id).map_err(msg)?, "problems": problems }))
        }
        DialogueCommand::Add { on } => {
            let mut c = catalog(&on)?;
            let id = c.add_dialogue().map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        DialogueCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_dialogue(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        DialogueCommand::AddLine { on, id, text, at } => {
            let mut c = catalog(&on)?;
            let key = c.add_line(&id, at, &text).map_err(msg)?;
            catalog_saved(c, json!({ "line": key }))
        }
        DialogueCommand::ChangeLine {
            on,
            id,
            line,
            text,
            at,
        } => {
            let mut c = catalog(&on)?;
            c.change_line(&id, &line, text.as_deref(), at).map_err(msg)?;
            catalog_saved(c, json!({ "changed": line }))
        }
        DialogueCommand::RemoveLine { on, id, line } => {
            let mut c = catalog(&on)?;
            c.remove_line(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "removed": line }))
        }
        DialogueCommand::Start { on, id, line } => {
            let mut c = catalog(&on)?;
            c.set_start(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "start": line }))
        }
        DialogueCommand::AddChoice {
            on,
            id,
            line,
            text,
            to,
        } => {
            let mut c = catalog(&on)?;
            let n = c.add_choice(&id, &line, &text, &Aim::parse(&to)).map_err(msg)?;
            catalog_saved(c, json!({ "choice": n + 1 }))
        }
        DialogueCommand::ChangeChoice {
            on,
            id,
            line,
            choice,
            text,
            to,
            restore,
            when,
        } => {
            let change = ChoiceChange {
                text,
                aim: to.as_deref().map(Aim::parse),
                restore,
                when: when.as_deref().map(when_given).transpose()?,
            };
            let mut c = catalog(&on)?;
            c.change_choice(&id, &line, choice_index(choice)?, &change)
                .map_err(msg)?;
            catalog_saved(c, json!({ "changed": choice }))
        }
        DialogueCommand::MoveChoice {
            on,
            id,
            line,
            choice,
            to,
        } => {
            let to = to.map(choice_index).transpose()?;
            let mut c = catalog(&on)?;
            c.move_choice(&id, &line, choice_index(choice)?, to)
                .map_err(msg)?;
            catalog_saved(c, json!({ "moved": choice }))
        }
        DialogueCommand::Opening { on, id, line, when } => {
            let when = when_given(&when)?;
            let mut c = catalog(&on)?;
            c.set_opening(&id, &line, when.as_ref()).map_err(msg)?;
            catalog_saved(c, json!({ "opening": line }))
        }
        DialogueCommand::OpenEarlier { on, id, line } => {
            let mut c = catalog(&on)?;
            c.open_earlier(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "earlier": line }))
        }
    }
}

/// Runs a `loot-table` command.
fn loot_table(command: LootTableCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        LootTableCommand::List { on } => {
            let tables: Vec<Value> = catalog(&on)?
                .loot_tables_own()
                .into_iter()
                .map(|(id, name)| json!({ "id": id, "name": name }))
                .collect();
            Printed::json(&json!(tables))
        }
        LootTableCommand::Put { on, id, table } => {
            let table = json_object(&table, "the table")?;
            let mut c = catalog(&on)?;
            c.put_loot_table(&id, &table).map_err(msg)?;
            catalog_saved(c, json!({ "put": id }))
        }
        LootTableCommand::Remove { on, id } => {
            let mut c = catalog(&on)?;
            c.remove_loot_table(&id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `gather` command.
fn gather(command: GatherCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        GatherCommand::Professions { on } => {
            let mut editing = surfaced(&on)?;
            Printed::json(&serde_json::to_value(&*editing.node_professions().map_err(msg)?)?)
        }
        GatherCommand::List { land } => {
            let editing = editing(&land)?;
            Printed::json(&json!({ "points": editing.gather_points(), "targets": editing.gather_targets() }))
        }
        GatherCommand::Add {
            on,
            profession,
            at,
            nodes,
        } => {
            let mut editing = surfaced(&on)?;
            let p = editing.add_gather_point(&profession, at, &nodes).map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        GatherCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_gather_points(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
        GatherCommand::Fill {
            on,
            profession,
            zone,
            seed,
        } => {
            let seed = seed.unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos() as u64)
            });
            let mut editing = surfaced(&on)?;
            let report = editing.fill_gathering(&profession, &zone, seed).map_err(msg)?;
            saved(editing, serde_json::to_value(report)?)
        }
        GatherCommand::Clear {
            land,
            profession,
            zone,
            filled,
        } => {
            let mut editing = editing(&land)?;
            let n = editing.clear_gathering(&profession, &zone, filled).map_err(msg)?;
            saved(editing, json!({ "removed": n }))
        }
        GatherCommand::Coverage { on, profession, zone } => {
            let mut editing = surfaced(&on)?;
            Printed::json(&serde_json::to_value(
                editing.gather_coverage(&profession, &zone).map_err(msg)?,
            )?)
        }
    }
}

/// JSON fields of a pin, an object.
fn pin_fields(text: Option<String>) -> Result<Map<String, Value>> {
    match text {
        None => Ok(Map::new()),
        Some(t) => match serde_json::from_str(&t)? {
            Value::Object(m) => Ok(m),
            _ => Err(anyhow::anyhow!("fields are a JSON object")),
        },
    }
}

/// Runs a `pin` command.
fn pin(command: PinCommand) -> Result<Printed> {
    use crate::sketch::PinChange;
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        PinCommand::List { land, kind } => {
            let editing = editing(&land)?;
            let pins: Vec<Value> = editing
                .pins(&kind)
                .map_err(msg)?
                .into_iter()
                .map(|p| {
                    let shown = editing.pin_shown(&kind, &p);
                    let mut v = serde_json::to_value(p).unwrap_or_default();
                    v["onMap"] = json!(shown);
                    v
                })
                .collect();
            Printed::json(&json!(pins))
        }
        PinCommand::Add {
            land,
            kind,
            name,
            at,
            fields,
        } => {
            let fields = pin_fields(fields)?;
            let mut editing = editing(&land)?;
            let p = editing.add_pin(&kind, &name, at, &fields).map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PinCommand::Change {
            land,
            kind,
            id,
            name,
            at,
            shown,
            fields,
        } => {
            let fields = pin_fields(fields)?;
            let mut editing = editing(&land)?;
            let p = editing
                .change_pin(
                    &kind,
                    &id,
                    &PinChange {
                        name,
                        at,
                        shown,
                        fields,
                    },
                )
                .map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PinCommand::Remove { land, kind, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_pins(&kind, &ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
    }
}

/// Runs a `route` command.
fn route(command: RouteCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        RouteCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.routes())?),
        RouteCommand::Set {
            land,
            zone,
            hubs,
            legs,
        } => {
            let legs: Vec<crate::sketch::Leg> = match legs {
                Some(l) => serde_json::from_str(&l).map_err(|e| msg(format!("legs as JSON: {e}")))?,
                None => Vec::new(),
            };
            let mut editing = editing(&land)?;
            let r = editing.set_route(&zone, &hubs, &legs).map_err(msg)?;
            saved(editing, serde_json::to_value(r)?)
        }
        RouteCommand::Put {
            land,
            zone,
            hub,
            after,
        } => {
            let mut editing = editing(&land)?;
            editing.route_after(&zone, &hub, after.as_deref()).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Take { land, zone, hub } => {
            let mut editing = editing(&land)?;
            editing.unroute(&zone, &hub).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Bend {
            land,
            zone,
            from,
            points,
        } => {
            let mut editing = editing(&land)?;
            editing.bend_route(&zone, &from, &points).map_err(msg)?;
            let route = editing.routes().into_iter().find(|r| r.zone == zone);
            saved(editing, json!(route))
        }
        RouteCommand::Remove { land, zone } => {
            let mut editing = editing(&land)?;
            editing.remove_route(&zone).map_err(msg)?;
            saved(editing, json!({ "removed": zone }))
        }
    }
}

/// Runs a `location` command.
fn location(command: LocationCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        LocationCommand::List { land, zone } => {
            let e = editing(&land)?;
            let locations = match zone {
                Some(id) => e.locations_in(&e.zone(&id).map_err(msg)?),
                None => e.locations(),
            };
            Printed::json(&json!(locations))
        }
        LocationCommand::Add { land, name, points } => {
            let mut editing = editing(&land)?;
            let l = editing.add_location(&name, &points).map_err(msg)?;
            saved(editing, serde_json::to_value(l)?)
        }
        LocationCommand::Change {
            land,
            id,
            name,
            points,
        } => {
            let mut editing = editing(&land)?;
            let points = (!points.is_empty()).then_some(points);
            let l = editing
                .change_location(&id, name.as_deref(), points.as_deref())
                .map_err(msg)?;
            saved(editing, serde_json::to_value(l)?)
        }
        LocationCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_locations(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
    }
}

/// Runs a `region` command.
fn region(command: RegionCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        RegionCommand::Grow { land, zone } => {
            let mut editing = editing(&land)?;
            editing.grow_regions(std::slice::from_ref(&zone)).map_err(msg)?;
            let regions = editing.zone_regions(&zone).map_err(msg)?;
            saved(editing, serde_json::to_value(regions)?)
        }
        RegionCommand::Move { land, zone, from, to } => {
            let mut editing = editing(&land)?;
            let changed = editing.move_region_point(&zone, from, to).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::AddPoint { land, zone, a, b, at } => {
            let mut editing = editing(&land)?;
            let changed = editing.add_region_point(&zone, a, b, at).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::RemovePoint { land, zone, at } => {
            let mut editing = editing(&land)?;
            let changed = editing.remove_region_point(&zone, at).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        RegionCommand::Keep { land, zone, keep } => {
            let mut editing = editing(&land)?;
            editing.keep_regions(&zone, keep).map_err(msg)?;
            saved(editing, json!({ "zone": zone, "keep": keep }))
        }
    }
}

/// Runs a `zone` command.
fn zone(command: ZoneCommand) -> Result<Printed> {
    use crate::zones::ZoneChange;
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        ZoneCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.zones())?),
        ZoneCommand::Add { land, name, points } => {
            let mut editing = editing(&land)?;
            let done = editing.add_zone(&name, &points).map_err(msg)?;
            saved(editing, serde_json::to_value(done)?)
        }
        ZoneCommand::Change {
            land,
            id,
            name,
            points,
            levels,
            group_size,
            beyond,
        } => {
            let levels = match levels.as_deref() {
                None => None,
                Some("hubs") => Some(None),
                Some(text) => Some(Some(levels_of(text).map_err(msg)?)),
            };
            let beyond = beyond
                .map(|b| serde_json::from_str(&b).map_err(|e| msg(format!("beyond as JSON: {e}"))))
                .transpose()?;
            let mut editing = editing(&land)?;
            let done = editing
                .change_zone(
                    &id,
                    &ZoneChange {
                        name,
                        points: (!points.is_empty()).then_some(points),
                        levels,
                        group_size: group_size.map(Some),
                        beyond,
                    },
                )
                .map_err(msg)?;
            saved(editing, serde_json::to_value(done)?)
        }
        ZoneCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            let left_out = editing.remove_zones(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids, "left_out": left_out }))
        }
        ZoneCommand::Check { land, id } => {
            let editing = editing(&land)?;
            Printed::json(&json!({
                "guidance": editing.zone_guidance(&id).map_err(msg)?,
                "neighbours": editing.zone_neighbours(&id).map_err(msg)?,
            }))
        }
        ZoneCommand::Strays { land } => Printed::json(&serde_json::to_value(editing(&land)?.strays())?),
    }
}

/// Runs a `road` command.
fn road(command: RoadCommand) -> Result<Printed> {
    use crate::roads::{RoadChange, RoadRoute};
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        RoadCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.roads())?),
        RoadCommand::Route {
            land,
            id,
            pins,
            kind,
            width,
            grade,
        } => {
            let mut editing = editing(&land)?;
            let (road, routed) = editing
                .route_road(&RoadRoute {
                    id,
                    pins,
                    kind,
                    width,
                    grade,
                })
                .map_err(msg)?;
            saved(editing, json!({ "road": road, "routed": routed }))
        }
        RoadCommand::Change {
            land,
            id,
            kind,
            width,
            grade,
        } => {
            let mut editing = editing(&land)?;
            let road = editing
                .change_road(&id, &RoadChange { kind, width, grade })
                .map_err(msg)?;
            saved(editing, serde_json::to_value(road)?)
        }
        RoadCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_roads(&ids).map_err(msg)?;
            saved(editing, json!({ "removed": ids }))
        }
        RoadCommand::Check { land, ids } => Printed::json(&serde_json::to_value(
            editing(&land)?.check_roads(&ids).map_err(msg)?,
        )?),
        RoadCommand::Level {
            land,
            at,
            radius,
            share,
        } => {
            let mut editing = editing(&land)?;
            let changed = editing.level_road(at, radius, share).map_err(msg)?;
            editing.end_stroke();
            saved(editing, json!({ "corners": changed }))
        }
    }
}

/// Runs a `graveyard` command.
fn graveyard(command: GraveyardCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        GraveyardCommand::List { land } => {
            Printed::json(&serde_json::to_value(editing(&land)?.graveyards())?)
        }
        GraveyardCommand::Add { land, name, at } => {
            let mut editing = editing(&land)?;
            let g = editing.add_graveyard(&name, at).map_err(msg)?;
            saved(editing, serde_json::to_value(g)?)
        }
        GraveyardCommand::Change { land, id, name, at } => {
            let mut editing = editing(&land)?;
            let g = editing.change_graveyard(&id, at, name.as_deref()).map_err(msg)?;
            saved(editing, serde_json::to_value(g)?)
        }
        GraveyardCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_graveyard(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs an `area` command.
fn area(command: AreaCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(msg)?;
        Printed::json(&out)
    };
    match command {
        AreaCommand::List { land, at } => {
            let editing = editing(&land)?;
            let uses = editing.area_uses();
            let listed: Vec<Value> = editing
                .areas()
                .into_iter()
                .filter(|a| at.is_none_or(|at| crate::slab_shapes::in_polygon(&a.points, at)))
                .map(|a| {
                    let by = uses.get(&a.id).cloned().unwrap_or_default();
                    json!({ "area": a, "namedBy": by })
                })
                .collect();
            Printed::json(&Value::Array(listed))
        }
        AreaCommand::Add { land, points, notes } => {
            let mut editing = editing(&land)?;
            let a = editing.add_area(&points, notes.as_deref()).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        AreaCommand::Change {
            land,
            id,
            points,
            notes,
        } => {
            let mut editing = editing(&land)?;
            let mut a = editing.area(&id).map_err(msg)?;
            if !points.is_empty() {
                a.points = points;
            }
            a.notes = notes.or(a.notes);
            let a = editing.put_area(&a).map_err(msg)?;
            saved(editing, serde_json::to_value(a)?)
        }
        AreaCommand::Remove { land, id, anyway } => {
            let mut editing = editing(&land)?;
            editing.remove_area(&id, anyway).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `worn` command.
fn worn(command: WornCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(msg)?;
        Printed::json(&out)
    };
    match command {
        WornCommand::List { land } => Printed::json(&serde_json::to_value(editing(&land)?.worn())?),
        WornCommand::Add {
            land,
            points,
            surface,
        } => {
            let mut editing = editing(&land)?;
            let w = editing.add_worn(&points, &surface).map_err(msg)?;
            saved(editing, serde_json::to_value(w)?)
        }
        WornCommand::Change {
            land,
            id,
            points,
            surface,
        } => {
            let mut editing = editing(&land)?;
            let mut w = editing.worn_ground(&id).map_err(msg)?;
            if !points.is_empty() {
                w.outline = points;
            }
            w.surface = surface.unwrap_or(w.surface);
            let w = editing.put_worn(&w).map_err(msg)?;
            saved(editing, serde_json::to_value(w)?)
        }
        WornCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_worn(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `unit` command.
fn unit(command: UnitCommand) -> Result<Printed> {
    use crate::units::{UnitFilter, Who};
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let msg = anyhow::Error::msg;
    match command {
        UnitCommand::Place {
            land,
            among,
            creature,
            npc,
            at,
            y,
            yaw,
        } => {
            let who = match (creature, npc) {
                (Some(c), _) => Who::Creature(c),
                (None, Some(n)) => Who::Npc(n),
                (None, None) => anyhow::bail!("give --creature or --npc"),
            };
            let at: Vec<f64> = match y {
                Some(y) => vec![at[0], y, at[1]],
                None => vec![at[0], at[1]],
            };
            let mut editing = opened_among(&land, &among)?;
            let placed = editing.place_unit(&who, &at, yaw).map_err(msg)?;
            saved(editing, serde_json::to_value(placed)?)
        }
        UnitCommand::Kinds { land, among } => {
            let mut editing = opened_among(&land, &among)?;
            Printed::json(&serde_json::to_value(editing.unit_kinds())?)
        }
        UnitCommand::List {
            land,
            among,
            text,
            npcs,
            creatures,
            role,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let filter = UnitFilter {
                text,
                npc: (npcs || creatures).then_some(npcs),
                role,
            };
            Printed::json(&serde_json::to_value(editing.unit_list(&filter))?)
        }
        UnitCommand::Near { land, at, radius } => {
            let editing = editing(&land)?;
            Printed::json(&serde_json::to_value(editing.units_near(at, radius))?)
        }
        UnitCommand::Check { land, among, ids } => {
            let mut editing = opened_among(&land, &among)?;
            let mut out = Vec::new();
            for u in editing.units() {
                if !ids.is_empty() && !ids.contains(&u.id) {
                    continue;
                }
                let problems = editing.unit_problems(&u);
                if !problems.is_empty() {
                    out.push(json!({ "id": u.id, "problems": problems }));
                }
            }
            if let Some(id) = ids.iter().find(|id| editing.unit(id).is_none()) {
                anyhow::bail!("there's no unit {id}");
            }
            Printed::json(&Value::Array(out))
        }
        UnitCommand::Move {
            land,
            among,
            ids,
            by,
            up,
            turn,
        } => {
            let mut editing = opened_among(&land, &among)?;
            let moved = editing.move_units(&ids, [by[0], up, by[1]], turn).map_err(msg)?;
            saved(editing, serde_json::to_value(moved)?)
        }
        UnitCommand::Change {
            land,
            among,
            ids,
            set,
        } => {
            let Value::Object(changes) = serde_json::from_str(&set).context("--set")? else {
                anyhow::bail!("--set is a JSON object");
            };
            let mut editing = opened_among(&land, &among)?;
            let changed = editing.change_units(&ids, &changes).map_err(msg)?;
            saved(editing, serde_json::to_value(changed)?)
        }
        UnitCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_units(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

/// Runs a `structure` command.
fn structure(command: StructureCommand) -> Result<Printed> {
    let saved = |mut editing: crate::Editing, out: Value| -> Result<Printed> {
        editing.save().map_err(anyhow::Error::msg)?;
        Printed::json(&out)
    };
    let among = opened_among;
    let msg = anyhow::Error::msg;
    match command {
        StructureCommand::Place {
            land,
            among: a,
            structure,
            at,
            y,
            turn,
        } => {
            let mut editing = among(&land, &a)?;
            let at = match y {
                Some(y) => vec![at[0], y, at[1]],
                None => at.to_vec(),
            };
            let placed = editing.place_structure(&structure, &at, turn).map_err(msg)?;
            let inside = editing.objects_inside(&placed).map_err(msg)?;
            saved(editing, json!({ "placed": placed, "objectsInside": inside }))
        }
        StructureCommand::Library { land, among: a } => {
            let mut editing = among(&land, &a)?;
            let shelves: Vec<Value> = editing
                .structure_library()
                .map_err(msg)?
                .into_iter()
                .map(|s| {
                    let tiles: Vec<Value> = s
                        .tiles
                        .into_iter()
                        .map(|t| json!({ "name": t.name, "structures": t.kinds }))
                        .collect();
                    json!({ "package": s.package, "collection": s.name, "tiles": tiles })
                })
                .collect();
            Printed::json(&Value::Array(shelves))
        }
        StructureCommand::Near {
            land,
            among: a,
            at,
            radius,
            covering,
        } => {
            let mut editing = among(&land, &a)?;
            let found = match covering {
                true => editing.structures_at(at[0], at[1]),
                false => editing.structures_near(at, radius),
            };
            Printed::json(&serde_json::to_value(found)?)
        }
        StructureCommand::Move {
            land,
            among: a,
            ids,
            by,
            up,
            turn,
            about,
        } => {
            let mut editing = among(&land, &a)?;
            let moved = editing
                .move_structures(&ids, &[by[0], up, by[1]], turn, about)
                .map_err(msg)?;
            saved(editing, serde_json::to_value(moved)?)
        }
        StructureCommand::Upgrade { land, among: a, ids } => {
            let mut editing = among(&land, &a)?;
            let up = editing.upgrade_structures(&ids).map_err(msg)?;
            saved(editing, serde_json::to_value(up)?)
        }
        StructureCommand::Inside { land, among: a, id } => {
            let mut editing = among(&land, &a)?;
            let p = editing
                .structure_placement(&id)
                .ok_or_else(|| anyhow!("there's no structure placed with id {id}"))?;
            Printed::json(&serde_json::to_value(editing.objects_inside(&p).map_err(msg)?)?)
        }
        StructureCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_structures(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

fn editing(land: &OnLand) -> Result<crate::Editing> {
    let key = land_key(&open(&land.folder)?, land.key.as_deref())?;
    crate::Editing::open(&land.folder, Some(&key)).map_err(anyhow::Error::msg)
}

/// An isolated copy of the Land is saved once after every operation has succeeded.
fn run_ops(land: &OnLand, among: &Among, list: Vec<Value>) -> Result<Printed> {
    let mut e = opened_among(land, among)?;
    let mut batch = crate::locations::LocationBatch::default();
    let mut changed = vec![];
    for (i, v) in list.into_iter().enumerate() {
        let apply = || -> Result<Value> {
            let action = v["op"].as_str().ok_or_else(|| anyhow!("give an op"))?;
            if matches!(action, "locationSet" | "locationAdd" | "locationRemove")
                || (matches!(action, "set" | "add" | "remove") && v["table"] == "locations")
            {
                return Ok(json!({"location":batch.apply(&mut e,&v).map_err(anyhow::Error::msg)?}));
            }
            if crate::cave_ops::OPS.contains(&action) {
                return e.cave_op(&v).map_err(anyhow::Error::msg);
            }
            let op: Op = serde_json::from_value(v)?;
            op.check().map_err(anyhow::Error::msg)?;
            Ok(json!(e.apply(&op).map_err(anyhow::Error::msg)?))
        };
        changed.push(apply().map_err(|err| anyhow!("operation {}: {err}", i + 1))?);
    }
    batch.finish(&mut e).map_err(anyhow::Error::msg)?;
    e.save().map_err(anyhow::Error::msg)?;
    let value = if changed.len() == 1 {
        changed.remove(0)
    } else {
        Value::Array(changed)
    };
    Printed::json(&json!({"changed":value}))
}

/// Runs brush operations `ops` on the Land in order, checking them all first, and saves it.
fn brush_ops(land: &OnLand, ops: Vec<Op>) -> Result<Printed> {
    for (n, op) in ops.iter().enumerate() {
        op.check().map_err(|e| anyhow!("operation {}: {e}", n + 1))?;
    }
    let mut editing = editing(land)?;
    let mut changed = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        changed.push(
            editing
                .apply(op)
                .map_err(|e| anyhow!("operation {}: {e}", n + 1))?,
        );
    }
    editing.save().map_err(anyhow::Error::msg)?;
    Printed::json(&match changed[..] {
        [one] => json!({ "changed": one }),
        _ => json!({ "changed": changed }),
    })
}

/// Sets `river`, with a fall at its foot if asked, and saves the Land, or with `plan` only
/// measures it.
fn river(land: &OnLand, among: &Among, fall: Option<&str>, river: River, plan: bool) -> Result<Printed> {
    river.check().map_err(anyhow::Error::msg)?;
    let mut editing = if fall.is_some() {
        opened_among(land, among)?
    } else {
        editing(land)?
    };
    if river.dry {
        let changed = editing.apply(&Op::River(river)).map_err(anyhow::Error::msg)?;
        editing.save().map_err(anyhow::Error::msg)?;
        return Printed::json(&json!({ "changed": changed }));
    }
    let measured = editing.measure_river(&river).map_err(anyhow::Error::msg)?;
    let fall = fall.map(|shape| editing.fall_at(&river, shape)).transpose();
    let fall = fall.map_err(anyhow::Error::msg)?;
    let mut said = json!({ "river": measured });
    if !plan {
        said["changed"] = json!(editing.apply(&Op::River(river)).map_err(anyhow::Error::msg)?);
    }
    if let Some(mut fall) = fall {
        if !plan {
            fall = editing.place_object(fall).map_err(anyhow::Error::msg)?;
        }
        said["fall"] = json!(fall);
    }
    if !plan {
        editing.save().map_err(anyhow::Error::msg)?;
    }
    Printed::json(&said)
}

fn steepness(land: &OnLand, brush: &Round) -> Result<Printed> {
    let circle = crate::details::Circle {
        at: brush.at,
        radius: brush.radius,
    };
    circle.check().map_err(anyhow::Error::msg)?;
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let limit = 50.0;
    let mut steep: Vec<([f64; 2], f64)> = circle
        .cells(CELL_FT)
        .filter_map(|(gx, gz)| {
            let middle = [(gx as f64 + 0.5) * CELL_FT, (gz as f64 + 0.5) * CELL_FT];
            let near = (middle[0] - brush.at[0]).hypot(middle[1] - brush.at[1]) <= brush.radius;
            near.then(|| terrain.steepness(gx, gz).map(|d| (middle, d)))?
        })
        .filter(|&(_, d)| d > limit)
        .collect();
    steep.sort_by(|a, b| b.1.total_cmp(&a.1));
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let cells: Vec<Value> = steep
        .iter()
        .take(MOST_STEEP)
        .map(|&(at, d)| json!({ "at": at, "degrees": round(d) }))
        .collect();
    Printed::json(&json!({
        "limit": limit,
        "too_steep": steep.len(),
        "steepest": steep.first().map(|s| round(s.1)),
        "cells": cells,
        "more": steep.len().saturating_sub(MOST_STEEP),
    }))
}

fn heights(land: &OnLand, points: &[[f64; 2]]) -> Result<Printed> {
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let found: Vec<Value> = points
        .iter()
        .map(|&[x, z]| {
            json!({
                "at": [x, z],
                "height": terrain.height_at(x, z).map(round),
                "water": terrain.water_at(x, z).map(round),
            })
        })
        .collect();
    Printed::json(&Value::Array(found))
}

fn profile(land: &OnLand, from: [f64; 2], to: [f64; 2], step: f64) -> Result<Printed> {
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    if !(step.is_finite() && step >= CELL_FT) {
        bail!("give a step of {CELL_FT} ft or more");
    }
    if length < step {
        bail!("the line is shorter than its step, {step} ft");
    }
    if length / step > MOST_STEPS {
        bail!("that's more than {MOST_STEPS} steps: give a longer --step or a shorter line");
    }
    let editing = editing(land)?;
    let terrain = editing.terrain();
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let (mut points, mut walls) = (Vec::new(), Vec::<[f64; 2]>::new());
    let mut bands = [0usize; SLOPE_BANDS.len()];
    let mut last: Option<(f64, f64)> = None;
    let mut steepest: Option<f64> = None;
    // The line's whole steps, then its end where they don't reach it.
    let whole = (length / step).floor() as usize;
    let mut along: Vec<f64> = (0..=whole).map(|i| i as f64 * step).collect();
    if length - whole as f64 * step > 1e-6 {
        along.push(length);
    }
    for ft in along {
        let at = [0, 1].map(|i| from[i] + (to[i] - from[i]) * ft / length);
        let height = terrain.height_at(at[0], at[1]);
        let slope = last
            .zip(height)
            .map(|((was_ft, was), now)| ((now - was) / (ft - was_ft)).atan().to_degrees());
        if let (Some(slope), Some((was_ft, _))) = (slope, last) {
            let steep = slope.abs();
            let band = SLOPE_BANDS.iter().position(|b| steep <= b.1);
            bands[band.unwrap_or(SLOPE_BANDS.len() - 1)] += 1;
            steepest = Some(steepest.map_or(steep, |s: f64| s.max(steep)));
            if steep > 50.0 {
                match walls.last_mut() {
                    Some(wall) if wall[1] == round(was_ft) => wall[1] = round(ft),
                    _ => walls.push([round(was_ft), round(ft)]),
                }
            }
        }
        points.push(json!({
            "ft": round(ft),
            "height": height.map(round),
            "slope": slope.map(round),
            "water": terrain.water_at(at[0], at[1]).map(round),
        }));
        last = height.map(|h| (ft, h));
    }
    let steps: usize = bands.iter().sum();
    let shares: Map<String, Value> = SLOPE_BANDS
        .iter()
        .zip(bands)
        .map(|((name, _), n)| {
            (
                (*name).into(),
                json!((n as f64 * 100.0 / steps.max(1) as f64).round()),
            )
        })
        .collect();
    Printed::json(&json!({
        "length": round(length),
        "steepest": steepest.map(round),
        "walls": walls,
        "percent": shares,
        "points": points,
    }))
}

fn details(
    path: &std::path::Path,
    circle: crate::details::Circle,
    land: Option<&str>,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land)?;
    circle.check().map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    Printed::json(&crate::details::details(&world, &key, circle).map_err(anyhow::Error::msg)?)
}

fn lights(
    path: &std::path::Path,
    circle: Option<crate::details::Circle>,
    land: Option<&str>,
    packages: &std::path::Path,
) -> Result<Printed> {
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    let circle = match circle {
        Some(c) => {
            c.check().map_err(anyhow::Error::msg)?;
            Some(c)
        }
        None => crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground)
            .bounds()
            .map(|[west, north, east, south]| crate::details::Circle {
                at: [(west + east) / 2., (north + south) / 2.],
                radius: (east - west).hypot(south - north) / 2.,
            }),
    };
    let Some(circle) = circle else {
        return Printed::json(&json!({"land": key, "lights": 0, "crowded": []}));
    };
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    Printed::json(&crate::lights::lights(&world, &key, circle)?)
}

fn map(
    path: &std::path::Path,
    area: crate::map::Area,
    out: &std::path::Path,
    land: Option<&str>,
    flow: bool,
    plan: Option<&crate::Editing>,
    zone: Option<&str>,
) -> Result<Printed> {
    let folder = open(path)?;
    let key = land_key(&folder, land)?;
    area.pixels().map_err(anyhow::Error::msg)?;
    let terrain = match plan {
        Some(e) => e.terrain().clone(),
        None => std::sync::Arc::new(crate::terrain::Terrain::new(Land::read(&folder, &key)?.ground)),
    };
    let mut map = crate::map::draw(
        area,
        |x, z| terrain.height_at(x, z),
        |x, z| terrain.water_at(x, z),
    )
    .map_err(anyhow::Error::msg)?;
    let routed = flow
        .then(|| terrain.read(crate::erosion::flow::Flow::of))
        .flatten();
    if let Some(routed) = &routed {
        routed.draw(&mut map.picture, area);
    }
    let counts = plan
        .map(|e| e.draw_plan(&mut map.picture, area, zone))
        .transpose()
        .map_err(anyhow::Error::msg)?;
    map.picture
        .save(out)
        .with_context(|| format!("couldn't write {}", out.display()))?;
    let mut said = json!({
        "file": out,
        "size": [map.picture.width(), map.picture.height()],
        "lowest": map.lowest,
        "highest": map.highest,
    });
    if let Some(routed) = &routed {
        said["basins"] = json!(routed.basins);
        said["pits"] = json!(routed.pits.len());
    }
    if let Some(c) = counts {
        said["plan"] = c;
    }
    Printed::json(&said)
}

fn render(
    path: &std::path::Path,
    views: &std::path::Path,
    out: &std::path::Path,
    land: Option<&str>,
    how: wanderdelve_render::views::Drawing,
    packages: &std::path::Path,
) -> Result<Printed> {
    let key = land_key(&open(path)?, land)?;
    let text =
        std::fs::read_to_string(views).with_context(|| format!("couldn't read {}", views.display()))?;
    let list = wanderdelve_render::views::read(&text).map_err(anyhow::Error::msg)?;
    let world = wanderdelve_world::World::open_among(path, packages)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    let gpu = wanderdelve_render::Gpu::headless()?;
    let written = wanderdelve_render::views::draw(&gpu, &world, &key, &list, out, how)?;
    Printed::json(&json!(written))
}

fn validate(path: &std::path::Path, packages: &std::path::Path) -> Result<Printed> {
    open(path)?;
    let problems = wanderdelve_server::compact::compact(path, packages).problems;
    let mut printed = Printed::json(&json!({ "problems": problems }))?;
    printed.wanting = !problems.is_empty();
    Ok(printed)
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

fn get(path: &std::path::Path, kind: Option<&str>, id: Option<&str>, land: Option<&str>) -> Result<Printed> {
    let folder = open(path)?;
    let found = match kind {
        None => {
            let records = Records::read(&folder, "records")?;
            let mut lands = Map::new();
            for key in folder.folders("lands")? {
                let land = Land::read_records(&folder, &key)?;
                lands.insert(key, json!(land.records.kinds().collect::<Vec<_>>()));
            }
            json!({"records": records.kinds().collect::<Vec<_>>(), "lands": lands})
        }
        Some("package") => serde_json::to_value(Manifest::read(&folder)?)?,
        Some("land") => Value::Object(Land::settings(&folder, &land_key(&folder, land)?)?),
        Some(kind) => {
            let records = match land {
                Some(_) => Land::read_records(&folder, &land_key(&folder, land)?)?.records,
                None => Records::read(&folder, "records")?,
            };
            match id {
                Some(id) => Value::Object(
                    records
                        .get(kind, id)
                        .cloned()
                        .ok_or_else(|| anyhow!("there's no {kind} {id}"))?,
                ),
                None => json!(records.of(kind).map(|(id, _)| id).collect::<Vec<_>>()),
            }
        }
    };
    Printed::json(&found)
}
