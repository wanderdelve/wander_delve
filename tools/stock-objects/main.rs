//! Builds stock objects to the style guide (`.agents/style.md`) into an unpacked stock-objects
//! package: each collection's recipes (`collections.rs`) make its objects, and each replaces the
//! definition of the one there of the same collection and name, keeping its id, name, set and
//! tags. Its footprint, height and solid are worked out as the editor works them out.
//!
//!   cargo run -p wanderdelve-edit --bin stock-objects -- <package folder> [collection...] [--add]
//!
//! With no collections named, it builds every one it has recipes for. It prints what it wrote, and
//! what of each collection has no recipe yet. Nothing is written if any object fails to build, or
//! has no match and `--add` isn't given: with it, a new object gets a new id and its metadata. Only this tool lives in wander_delve: the package is worked on unpacked, as the
//! cluster's packages are.

mod arcane;
#[cfg(test)]
mod arcane_tests;
mod bandit;
#[cfg(test)]
mod bandit_tests;
mod bridge_town;
#[cfg(test)]
mod bridge_town_tests;
mod cave_mouths;
#[cfg(test)]
mod cave_mouths_tests;
mod clutter;
#[cfg(test)]
mod clutter_tests;
mod coast;
#[cfg(test)]
mod coast_tests;
mod collections;
mod dens;
#[cfg(test)]
mod dens_tests;
mod farmyard;
#[cfg(test)]
mod farmyard_tests;
mod fen;
#[cfg(test)]
mod fen_tests;
mod fire_cult;
#[cfg(test)]
mod fire_cult_tests;
mod fort;
#[cfg(test)]
mod fort_tests;
mod foundry;
#[cfg(test)]
mod foundry_tests;
mod fungal;
#[cfg(test)]
mod fungal_tests;
mod furniture;
#[cfg(test)]
mod furniture_tests;
mod goblin;
#[cfg(test)]
mod goblin_tests;
mod halfling;
#[cfg(test)]
mod halfling_tests;
mod harbour;
#[cfg(test)]
mod harbour_tests;
mod hive;
#[cfg(test)]
mod hive_tests;
mod household;
#[cfg(test)]
mod household_tests;
mod jungle;
#[cfg(test)]
mod jungle_tests;
// A kit: each collection uses the parts it needs, and some none uses yet.
#[allow(dead_code)]
mod kit;
#[cfg(test)]
mod kit_tests;
mod lair;
#[cfg(test)]
mod lair_tests;
mod lands;
#[cfg(test)]
mod lands_tests;
mod library;
#[cfg(test)]
mod library_tests;
mod manor;
#[cfg(test)]
mod manor_tests;
mod market;
#[cfg(test)]
mod market_tests;
mod mill;
#[cfg(test)]
mod mill_tests;
mod mines;
#[cfg(test)]
mod mines_tests;
mod natural;
#[cfg(test)]
mod natural_tests;
mod paintings;
#[cfg(test)]
mod paintings_tests;
mod plague;
#[cfg(test)]
mod plague_tests;
mod quest;
#[cfg(test)]
mod quest_tests;
mod rebuild;
#[cfg(test)]
mod rebuild_tests;
mod remains;
#[cfg(test)]
mod remains_tests;
mod roads;
#[cfg(test)]
mod roads_tests;
mod ruins;
#[cfg(test)]
mod ruins_tests;
mod sacred;
#[cfg(test)]
mod sacred_tests;
mod sails;
#[cfg(test)]
mod sails_tests;
mod street;
#[cfg(test)]
mod street_tests;
mod sunken;
#[cfg(test)]
mod sunken_tests;
mod tableware;
#[cfg(test)]
mod tableware_tests;
mod trades;
#[cfg(test)]
mod trades_tests;
mod treetop;
#[cfg(test)]
mod treetop_tests;
mod village;
#[cfg(test)]
mod village_tests;
mod volcanic;
#[cfg(test)]
mod volcanic_tests;
mod walls;
#[cfg(test)]
mod walls_tests;
mod war;
#[cfg(test)]
mod war_tests;
mod waterfalls;
#[cfg(test)]
mod waterfalls_tests;
mod woodland;
#[cfg(test)]
mod woodland_tests;

use anyhow::Result;
use clap::Parser;

/// Builds stock objects to the style guide into an unpacked stock-objects package.
#[derive(Parser)]
struct Args {
    /// The unpacked package's folder.
    folder: std::path::PathBuf,
    /// The collections to build; all those with recipes if none.
    collections: Vec<String>,
    /// Add the objects the package doesn't have yet, under new ids, rather than refusing.
    #[arg(long)]
    add: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let report = rebuild::rebuild(&args.folder, collections::ALL, &args.collections, args.add)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
