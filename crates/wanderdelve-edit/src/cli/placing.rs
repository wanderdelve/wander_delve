//! The commands for what's placed on a Land by hand: objects, structures, templates, slabs, units,
//! spawn areas, graveyards, arrivals, dungeons' portals and Linkstones.

use super::clockwise;
use super::{Among, OnLand, Printed, editing, opened_among, picked, place, saved};
use anyhow::{Context as _, Result, anyhow};
use clap::Subcommand;
use serde_json::{Value, json};

/// What `object` does. A pick is X,Z, the object whose middle is nearest it, within 1 ft.
#[derive(Subcommand, Debug)]
pub enum ObjectCommand {
    /// Places an object by hand, on the ground or at a height of its own, and saves the Land.
    /// Prints it as placed.
    Place {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        among: Among,
        /// Its kind: another package's object, `<slug>:<id>`, or by bare id one of the package's.
        #[arg(long)]
        kind: String,
        /// Where it stands, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// A height of its own, feet, rather than on the ground.
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        /// Degrees clockwise from above, kept to 64ths of a turn.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        turn: f64,
        /// Degrees it leans forward, the way it faces, -180 to 180; back for less than 0.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        tilt: f64,
        /// Degrees clockwise about its own upright axis, as built, before it's tilted and turned.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        spin: f64,
        /// A factor of its kind's size, a quarter to 5.
        #[arg(long, default_value_t = 1.0)]
        scale: f64,
        /// How many segments a repeating kind has, as a fence's panels or a ladder's rungs, 1 to
        /// 256.
        #[arg(long, default_value_t = 1)]
        segments: u16,
        /// On the ground, how far over it, -8 to 7.75 ft.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        lift: f64,
        /// For a ladder, where its top reaches, X,Y,Z in feet: it's turned, leant, given as many
        /// segments as come nearest and scaled a little to fit, in place of --turn, --tilt,
        /// --segments and --scale. Its front, where climbers stand, faces away from its lean.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        reach: Option<[f64; 3]>,
        /// For a ladder, where it puts you at its foot, X,Y,Z feet from its foot in its own axes at
        /// its scale: Y up, Z out its front. Its kind's spot if left out.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        foot: Option<[f64; 3]>,
        /// For a ladder, where it puts you at its top, X,Y,Z feet from its top, as --foot.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        top: Option<[f64; 3]>,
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
        /// Degrees to turn them clockwise from above, kept to 64ths of a turn.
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
        #[command(flatten)]
        among: Among,
        /// An object to change, X,Z. Give one or more.
        #[arg(long = "pick", value_parser = place, allow_hyphen_values = true, required = true)]
        picks: Vec<[f64; 2]>,
        /// The change, as JSON: any of `scale`, `lift`, `tilt` and `spin` (degrees, as `place`
        /// takes them), `segments`, a ladder's `spots` ({"foot": [x, y, z], "top": [x, y, z]} as
        /// `place` takes them, or as-kind), `blocking` (none, low, full or as-kind),
        /// `night` (true, false or as-kind), `keepHeight` and `settings`, whose `label`, `text`,
        /// `look`, `inLibrary`, `set`, `loot`, `secret`, `present`, `texts` and `colors` are set, or
        /// taken away by null. `text` is what it says when it's read. `texts` is what's written on
        /// its signs, by each sign's name on its kind, as {"name": "GUILD"}. `colors` are its own, as
        /// ["#aa2020"], for those its kind lets a placement set, in order. `present` says who it's
        /// there for by their flags, as {"if": ["a"], "unless": ["b"]}, and by an instanced Land's
        /// switches and a group's fight, a boss's, as {"on": ["gate"], "off": ["bridge"], "during": "boss"}.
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
        /// Degrees clockwise from above.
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
        /// Degrees to turn them clockwise from above.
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
        /// The shape, as JSON: {"shape": "floor", "a": [x, y, z], "b": [x, y, z], "yaw": 0}, its yaw
        /// in degrees clockwise from above; or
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
        /// Degrees to turn them clockwise from above.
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
        /// YAW,PITCH,ROLL in degrees, the yaw clockwise from above.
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
        /// The way it faces, degrees clockwise from above; 0 faces +z.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        yaw: f64,
        /// The dungeon group it's in, by id.
        #[arg(long)]
        group: Option<String>,
        /// The Land's flow its group is in, by id: where --group looks.
        #[arg(long, value_name = "ID")]
        flow: Option<String>,
        /// Its own name, shown in place of its kind's.
        #[arg(long)]
        name: Option<String>,
        /// The size of its dungeon it's in; left out, the smallest.
        #[arg(long)]
        size: Option<i64>,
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
        /// vendor, trainer, innkeeper, mail, tavern, "gives quests" or "takes quests".
        #[arg(long)]
        role: Option<String>,
        /// Those in this dungeon group, by id.
        #[arg(long)]
        group: Option<String>,
        /// The Land's flow its group is in, by id: where --group looks.
        #[arg(long, value_name = "ID")]
        flow: Option<String>,
        /// Those in this size of their dungeon; a unit given no size is in the smallest.
        #[arg(long)]
        size: Option<i64>,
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
        /// Degrees to turn them clockwise from above.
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
        #[arg(long, required_unless_present_any = ["group", "size"])]
        set: Option<String>,
        /// The dungeon group they're in, by id; empty takes them out of theirs.
        #[arg(long)]
        group: Option<String>,
        /// The Land's flow its group is in, by id: where --group looks.
        #[arg(long, value_name = "ID")]
        flow: Option<String>,
        /// The size of their dungeon they're in, one it comes in.
        #[arg(long)]
        size: Option<i64>,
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
    /// Changes a spawn area's name, points, refill, cave, spawns or notes, leaving its mobs as they are,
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
        /// The way characters face, radians clockwise from above; 0 faces +z.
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
        /// The way characters face, radians clockwise from above; 0 faces +z.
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

/// What to set of a Linkstone.
#[derive(clap::Args, Debug)]
pub struct LinkstoneSettings {
    /// Its foot's height in feet. Left out, it stands on the ground.
    #[arg(long, allow_hyphen_values = true)]
    y: Option<f64>,
    /// The way it faces, radians clockwise from above; 0 faces +z.
    #[arg(long, allow_hyphen_values = true)]
    yaw: Option<f64>,
    /// What players choosing where to go see it called. Left out or empty, they see the name of the
    /// Land or dungeon it's in.
    #[arg(long)]
    title: Option<String>,
    /// The way those who arrive at it face, radians clockwise from above; 0 faces +z. Left out or `as-before`, they face
    /// the way they did before.
    #[arg(long, value_parser = arrive, allow_hyphen_values = true)]
    arrive: Option<Arrive>,
    /// What it's held in: stone-plinth, iron-claws, grasping-roots, brass-rings, standing-stone or
    /// chains, which hang from the ceiling. Left out or empty, it's stone-plinth.
    #[arg(long)]
    holder: Option<String>,
    /// The pattern its fog moves in: welling-fog, opening-clouds, pool-rings, slow-breath,
    /// drawn-threads, deep-well, rising-motes or ink-veins. Left out or empty, it's deep-well.
    #[arg(long)]
    pattern: Option<String>,
    /// Its light's color, #rrggbb. Left out or empty, it's violet.
    #[arg(long)]
    color: Option<String>,
    /// Which way its fog runs, up or down. Left out or empty, it's up.
    #[arg(long)]
    flow: Option<String>,
    /// Whether it's a slot, for a World's joins to connect to another package's: true or false.
    /// One that's open is fine connected to nothing, and is unlit in play till it's joined.
    #[arg(long)]
    open: Option<bool>,
}

impl LinkstoneSettings {
    fn change(self, name: Option<String>, at: Option<[f64; 2]>) -> crate::linkstones::LinkstoneChange {
        crate::linkstones::LinkstoneChange {
            name,
            at,
            y: self.y,
            yaw: self.yaw.map(clockwise::radians),
            title: self.title,
            arrive: self.arrive.map(|a| a.0.map(clockwise::radians)),
            holder: self.holder,
            pattern: self.pattern,
            color: self.color,
            flow: self.flow,
            open: self.open,
        }
    }
}

/// The way those who arrive face, or None for the way they did before.
#[derive(Clone, Copy, Debug)]
pub struct Arrive(Option<f64>);

/// `--arrive`'s value.
fn arrive(value: &str) -> Result<Arrive, String> {
    match value {
        "as-before" => Ok(Arrive(None)),
        _ => value
            .parse()
            .map(|yaw| Arrive(Some(yaw)))
            .map_err(|_| "give a number of radians, or as-before".into()),
    }
}

/// What `linkstone` does. Each is picked by its id where it stands, and connected to by its name, one
/// no other in the package has.
#[derive(Subcommand, Debug)]
pub enum LinkstoneCommand {
    /// Lists every Linkstone in the package, where it stands and what it's connected to. Changes
    /// nothing.
    List {
        /// The package's source folder.
        folder: std::path::PathBuf,
    },
    /// Places a Linkstone, and saves the Land or dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// What others connect to it by.
        #[arg(long)]
        name: String,
        /// The middle of its foot, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        #[command(flatten)]
        settings: LinkstoneSettings,
    },
    /// Changes what's given of a Linkstone, and saves the Land or dungeon. Prints it as changed. Those
    /// on the same Land or in the same dungeon go by its new name; connect any elsewhere again.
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
        #[command(flatten)]
        settings: LinkstoneSettings,
    },
    /// Connects a Linkstone to another, on any Land or in any dungeon, and saves the Land or dungeon.
    /// You can go either way. Prints it as changed.
    Connect {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// The other's name.
        #[arg(long)]
        to: String,
    },
    /// Takes a connection away, and saves the Land or dungeon. Prints it as changed.
    Disconnect {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
        /// The other's name.
        #[arg(long)]
        from: String,
    },
    /// Takes a Linkstone away, and saves the Land or dungeon.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a portal's end.
#[derive(clap::Args, Debug)]
pub struct PortalSettings {
    /// Its foot's height in feet. Left out, it stands on the ground.
    #[arg(long, allow_hyphen_values = true)]
    y: Option<f64>,
    /// The way you face coming out of it, radians clockwise from above; 0 faces +z.
    #[arg(long, allow_hyphen_values = true)]
    yaw: Option<f64>,
    /// How wide and high it is, WIDTH,HEIGHT in feet: 8,10 if it isn't said.
    #[arg(long, value_parser = place)]
    size: Option<[f64; 2]>,
    /// The pattern its light moves in: welling-fog, opening-clouds, pool-rings, slow-breath,
    /// drawn-threads, deep-well, rising-motes or ink-veins. Left out or empty, it has its other
    /// end's, or the usual, deep-well.
    #[arg(long)]
    pattern: Option<String>,
    /// Its light's color, #rrggbb. Left out or empty, it has its other end's, or the usual: teal for
    /// a dungeon for one, blue for up to 5 and red for more.
    #[arg(long)]
    color: Option<String>,
    /// Whether it's a slot, for a World's joins to connect to another package's end: true or false.
    /// One that's open is fine joined to nothing, and is dark in play till it's joined.
    #[arg(long)]
    open: Option<bool>,
}

impl PortalSettings {
    fn change(self, name: Option<String>, at: Option<[f64; 2]>) -> crate::portals::PortalChange {
        crate::portals::PortalChange {
            name,
            at,
            y: self.y,
            yaw: self.yaw.map(clockwise::radians),
            size: self.size,
            pattern: self.pattern,
            color: self.color,
            open: self.open,
        }
    }
}

/// What `portal` does. A portal is two ends of the same name, one on an instanced Land and one on
/// another,
/// each picked by its id where it stands.
#[derive(Subcommand, Debug)]
pub enum PortalCommand {
    /// Lists every end in the package, where it stands and how many others have its name. Changes
    /// nothing.
    List {
        /// The package's source folder.
        folder: std::path::PathBuf,
    },
    /// Places an end, and saves the Land or dungeon. Prints it. You walk into it from its front and
    /// come out 4 ft in front of the other end, so leave room there.
    Add {
        #[command(flatten)]
        land: OnLand,
        /// The name it shares with its other end.
        #[arg(long)]
        name: String,
        /// The middle of its foot, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        #[command(flatten)]
        settings: PortalSettings,
    },
    /// Changes what's given of an end, and saves the Land or dungeon. Prints it as changed.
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
        #[command(flatten)]
        settings: PortalSettings,
    },
    /// Takes an end away, leaving its other end, and saves the Land or dungeon.
    Remove {
        #[command(flatten)]
        land: OnLand,
        #[arg(long)]
        id: String,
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

/// A surface given as a preset's name or as JSON.
pub(super) fn surface(text: &str) -> Result<Value, String> {
    if text.trim_start().starts_with('{') {
        serde_json::from_str(text).map_err(|e| format!("a surface as JSON: {e}"))
    } else {
        Ok(Value::String(text.to_string()))
    }
}

/// A point given as X,Y,Z, in feet.
pub(super) fn point(text: &str) -> Result<[f64; 3], String> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()
        .ok_or("give a point as X,Y,Z in feet")?;
    parts
        .try_into()
        .map_err(|_| "give a point as X,Y,Z in feet".to_string())
}

/// A turn given as YAW,PITCH,ROLL.
pub(super) fn turn3(text: &str) -> Result<[f64; 3], String> {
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
        /// Degrees clockwise from above.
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

/// Runs an `object` command.
pub(super) fn object(command: ObjectCommand) -> Result<Printed> {
    use wanderdelve_source::placements::Placement;
    match command {
        ObjectCommand::Place {
            land,
            among,
            kind,
            at,
            y,
            turn,
            tilt,
            spin,
            scale,
            segments,
            lift,
            reach,
            foot,
            top,
        } => {
            let ladder = reach.is_some() || foot.is_some() || top.is_some();
            let mut editing = if ladder {
                opened_among(&land, &among)?
            } else {
                editing(&land)?
            };
            let mut p = Placement::new(&kind, at[0], at[1]);
            if let Some(y) = y {
                p.at = vec![at[0], y, at[1]];
            }
            (p.turn, p.scale, p.lift) = (clockwise::degrees(turn), scale, lift);
            p.tilt = crate::placing::ten_thousandth(tilt);
            p.spin = crate::placing::ten_thousandth(clockwise::degrees(spin)) % 360.0;
            p.segments = segments;
            if foot.is_some() || top.is_some() {
                p.spots = Some(editing.ladder_spots(&p, foot, top).map_err(anyhow::Error::msg)?);
            }
            let placed = match reach {
                Some(top) => editing.place_ladder(p, top),
                None => editing.place_object(p),
            }
            .map_err(anyhow::Error::msg)?;
            saved(editing, clockwise::objects(serde_json::to_value(placed)?))
        }
        ObjectCommand::Near { land, at, radius } => {
            let editing = editing(&land)?;
            Printed::json(&clockwise::objects(serde_json::to_value(
                editing.objects_near(at, radius),
            )?))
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
                .move_objects(&picked, by, up, -turn, about)
                .map_err(anyhow::Error::msg)?;
            saved(editing, clockwise::objects(serde_json::to_value(moved)?))
        }
        ObjectCommand::Change {
            land,
            among,
            picks,
            change,
        } => {
            let mut change: crate::placing::Change =
                serde_json::from_str(&change).context("the change isn't one")?;
            change.spin = change.spin.map(clockwise::degrees);
            let mut editing = opened_among(&land, &among)?;
            let picked = picked(&editing, &picks)?;
            let changed = editing
                .change_objects(&picked, &change)
                .map_err(anyhow::Error::msg)?;
            saved(editing, clockwise::objects(serde_json::to_value(changed)?))
        }
        ObjectCommand::Remove { land, picks } => {
            let mut editing = editing(&land)?;
            let picked = picked(&editing, &picks)?;
            let count = editing.remove_objects(&picked).map_err(anyhow::Error::msg)?;
            saved(editing, json!({ "count": count }))
        }
    }
}

/// Runs a `template` command.
pub(super) fn template(command: TemplateCommand) -> Result<Printed> {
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
            let stamped = editing.stamp_template(&template, &at, -turn).map_err(msg)?;
            saved(editing, clockwise::stamped(serde_json::to_value(stamped)?))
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
pub(super) fn slab(command: SlabCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        SlabCommand::Draw {
            land,
            shape,
            surface,
            thickness,
        } => {
            let shape = clockwise::drawn(serde_json::from_str(&shape).context("--shape")?);
            let draw: crate::slabs::Draw = serde_json::from_value(shape).context("--shape")?;
            let stuff = crate::slab_shapes::Stuff { thickness, surface };
            let mut editing = editing(&land)?;
            let added = editing.draw_slabs(&draw, &stuff).map_err(msg)?;
            saved(editing, clockwise::slabs(serde_json::to_value(added)?))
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
            Printed::json(&clockwise::slabs(serde_json::to_value(found)?))
        }
        SlabCommand::Move {
            land,
            ids,
            by,
            up,
            turn,
        } => {
            let mut editing = editing(&land)?;
            let moved = editing.move_slabs(&ids, [by[0], up, by[1]], -turn).map_err(msg)?;
            saved(editing, clockwise::slabs(serde_json::to_value(moved)?))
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
                turn: turn.map(|[yaw, pitch, roll]| [if yaw == 0.0 { 0.0 } else { -yaw }, pitch, roll]),
            };
            let changed = editing.change_slabs(&ids, &change).map_err(msg)?;
            saved(editing, clockwise::slabs(serde_json::to_value(changed)?))
        }
        SlabCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_slabs(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

/// Runs a `spawn-area` command.
pub(super) fn spawn_area(command: SpawnAreaCommand) -> Result<Printed> {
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
            let mobs = clockwise::units(serde_json::to_value(mobs)?);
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
            saved(editing, clockwise::units(serde_json::to_value(mobs)?))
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
pub(super) fn arrival(command: ArrivalCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ArrivalCommand::List { land } => Printed::json(&clockwise::facings(serde_json::to_value(
            editing(&land)?.arrivals(),
        )?)),
        ArrivalCommand::Add { land, name, at, yaw } => {
            let mut editing = editing(&land)?;
            let a = editing
                .add_arrival(&name, at, clockwise::radians(yaw))
                .map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(a)?))
        }
        ArrivalCommand::Change {
            land,
            id,
            name,
            at,
            yaw,
        } => {
            let mut editing = editing(&land)?;
            let yaw = yaw.map(clockwise::radians);
            let change = crate::arrivals::ArrivalChange { name, at, yaw };
            let a = editing.change_arrival(&id, &change).map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(a)?))
        }
        ArrivalCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_arrival(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `linkstone` command.
pub(super) fn linkstone(command: LinkstoneCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        LinkstoneCommand::List { folder } => {
            let package = wanderdelve_source::Package::read(&folder)?;
            Printed::json(&clockwise::facings(serde_json::to_value(
                crate::linkstones::package_stones(&package),
            )?))
        }
        LinkstoneCommand::Add {
            land,
            name,
            at,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let s = editing
                .add_linkstone(&name, at, &settings.change(None, None))
                .map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(s)?))
        }
        LinkstoneCommand::Change {
            land,
            id,
            name,
            at,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let s = editing
                .change_linkstone(&id, &settings.change(name, at))
                .map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(s)?))
        }
        LinkstoneCommand::Connect { land, id, to } => {
            let mut editing = editing(&land)?;
            let s = editing.connect_linkstone(&id, &to).map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(s)?))
        }
        LinkstoneCommand::Disconnect { land, id, from } => {
            let mut editing = editing(&land)?;
            let s = editing.disconnect_linkstone(&id, &from).map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(s)?))
        }
        LinkstoneCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_linkstone(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `portal` command.
pub(super) fn portal(command: PortalCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        PortalCommand::List { folder } => {
            let package = wanderdelve_source::Package::read(&folder)?;
            Printed::json(&clockwise::facings(serde_json::to_value(
                crate::portals::package_ends(&package),
            )?))
        }
        PortalCommand::Add {
            land,
            name,
            at,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let p = editing
                .add_portal(&name, at, &settings.change(None, None))
                .map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(p)?))
        }
        PortalCommand::Change {
            land,
            id,
            name,
            at,
            settings,
        } => {
            let mut editing = editing(&land)?;
            let p = editing
                .change_portal(&id, &settings.change(name, at))
                .map_err(msg)?;
            saved(editing, clockwise::facings(serde_json::to_value(p)?))
        }
        PortalCommand::Remove { land, id } => {
            let mut editing = editing(&land)?;
            editing.remove_portal(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// Runs a `graveyard` command.
pub(super) fn graveyard(command: GraveyardCommand) -> Result<Printed> {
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

/// Runs a `unit` command.
pub(super) fn unit(command: UnitCommand) -> Result<Printed> {
    use crate::units::{UnitFilter, Who};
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
            group,
            flow,
            name,
            size,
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
            editing.pick_flow(flow.as_deref()).map_err(msg)?;
            let mut placed = editing
                .place_unit(&who, &at, clockwise::degrees(yaw))
                .map_err(msg)?;
            let ids = [placed.id.clone()];
            if let Some(name) = name {
                let named = serde_json::Map::from_iter([("name".into(), name.into())]);
                placed = editing.change_units(&ids, &named).map_err(msg)?.remove(0);
            }
            // Nothing's saved if the group's refused.
            if let Some(group) = group {
                placed = editing.group_units(&ids, &group).map_err(msg)?.remove(0);
            }
            if let Some(size) = size {
                placed = editing.size_units(&ids, size).map_err(msg)?.remove(0);
            }
            saved(editing, clockwise::units(serde_json::to_value(placed)?))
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
            group,
            flow,
            size,
        } => {
            let mut editing = opened_among(&land, &among)?;
            editing.pick_flow(flow.as_deref()).map_err(msg)?;
            let filter = UnitFilter {
                text,
                npc: (npcs || creatures).then_some(npcs),
                role,
                group,
                size,
            };
            Printed::json(&clockwise::units(serde_json::to_value(
                editing.unit_list(&filter),
            )?))
        }
        UnitCommand::Near { land, at, radius } => {
            let editing = editing(&land)?;
            Printed::json(&clockwise::units(serde_json::to_value(
                editing.units_near(at, radius),
            )?))
        }
        UnitCommand::Check { land, among, ids } => {
            let mut editing = opened_among(&land, &among)?;
            let mut out = Vec::new();
            for u in editing.units() {
                if !ids.is_empty() && !ids.contains(&u.id) {
                    continue;
                }
                let problems = editing.unit_problems(&u);
                let notes = editing.unit_notes(&u);
                match (problems.is_empty(), notes.is_empty()) {
                    (true, true) => {}
                    (false, true) => out.push(json!({ "id": u.id, "problems": problems })),
                    _ => out.push(json!({ "id": u.id, "problems": problems, "notes": notes })),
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
            let moved = editing.move_units(&ids, [by[0], up, by[1]], -turn).map_err(msg)?;
            saved(editing, clockwise::units(serde_json::to_value(moved)?))
        }
        UnitCommand::Change {
            land,
            among,
            ids,
            set,
            group,
            flow,
            size,
        } => {
            let mut editing = opened_among(&land, &among)?;
            editing.pick_flow(flow.as_deref()).map_err(msg)?;
            let mut changed = Vec::new();
            if let Some(set) = set {
                let Value::Object(changes) = serde_json::from_str(&set).context("--set")? else {
                    anyhow::bail!("--set is a JSON object");
                };
                changed = editing
                    .change_units(&ids, &clockwise::unit_changes(changes))
                    .map_err(msg)?;
            }
            if let Some(group) = group {
                changed = editing.group_units(&ids, &group).map_err(msg)?;
            }
            if let Some(size) = size {
                changed = editing.size_units(&ids, size).map_err(msg)?;
            }
            saved(editing, clockwise::units(serde_json::to_value(changed)?))
        }
        UnitCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_units(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

/// Runs a `structure` command.
pub(super) fn structure(command: StructureCommand) -> Result<Printed> {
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
            let inside = clockwise::objects(serde_json::to_value(
                editing.objects_inside(&placed).map_err(msg)?,
            )?);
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
            Printed::json(&clockwise::objects(serde_json::to_value(
                editing.objects_inside(&p).map_err(msg)?,
            )?))
        }
        StructureCommand::Remove { land, ids } => {
            let mut editing = editing(&land)?;
            editing.remove_structures(&ids).map_err(msg)?;
            saved(editing, json!({ "count": ids.len() }))
        }
    }
}

/// Runs a `loot` command.
pub(super) fn loot(command: LootCommand) -> Result<Printed> {
    match command {
        LootCommand::Tables { land, among } => {
            Printed::json(&serde_json::to_value(opened_among(&land, &among)?.loot_tables())?)
        }
        LootCommand::Items { land, among, like } => Printed::json(&serde_json::to_value(
            opened_among(&land, &among)?.items_like(&like),
        )?),
    }
}
