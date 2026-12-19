//! What's wrong with a package's dungeons, for the compactor: settings no one could play, ways to
//! places that aren't there, and structures and objects there aren't.

use std::collections::BTreeSet;

use wanderdelve_ground::Ground;
use wanderdelve_source::{Dungeon, Package};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{Dungeon as Read, End, Way};

/// What's wrong with `package`'s dungeons, as `world` reads them, each saying where. One that
/// didn't read is left to the warning it gave.
pub(crate) fn problems(world: &World, package: &Package) -> Vec<String> {
    let mut out = Vec::new();
    for (id, kept) in &package.dungeons {
        if let Some(dungeon) = world.dungeons.get(id) {
            let mut say = |file: &str, why: String| out.push(format!("dungeons/{id}/{file}: {why}"));
            check(world, package, kept, dungeon, &mut say);
        }
    }
    out
}

fn check(
    world: &World,
    package: &Package,
    kept: &Dungeon,
    dungeon: &Read,
    say: &mut dyn FnMut(&str, String),
) {
    const SETTINGS: &str = "dungeon.json";
    if dungeon.players < 1 {
        say(SETTINGS, "players has to be 1 or more".into());
    }
    if dungeon.levels[0] < 1 {
        say(SETTINGS, "levels start at 1".into());
    }
    if dungeon.sight_ft.is_some_and(|ft| ft <= 0.0) {
        say(SETTINGS, "sight has to be over 0 ft".into());
    }
    if dungeon.ways.is_empty() {
        say(SETTINGS, "it has no way in".into());
    }
    let mut ids = BTreeSet::new();
    for way in &dungeon.ways {
        if !ids.insert(way.id()) {
            say(SETTINGS, format!("two of its ways are {}", way.id()));
        }
    }
    for Way::Portal { id, world: end, .. } in &dungeon.ways {
        if world.source.land(&end.land).is_none() {
            say(
                SETTINGS,
                format!("portal {id} goes to Land {}, which isn't there", end.land),
            );
            continue;
        }
        let [x, _, z] = end.end.at;
        let ground = Ground::of(world.source.clone(), &end.land);
        if !matches!(ground.height_at(x, z), Ok(Some(_))) {
            say(
                SETTINGS,
                format!(
                    "portal {id} goes to [{x}, {z}] in {}, which has no ground there",
                    end.land
                ),
            );
        } else if let Some(why) = no_ground(&ground, &end.end).or_else(|| no_room(&ground, &end.end)) {
            say(SETTINGS, format!("portal {id}'s end in {} {why}", end.land));
        }
    }
    for (id, placed) in world.source.dungeon_records(&dungeon.id, "placed-structures") {
        let file = format!("records/placed-structures/{id}.json");
        let plan = placed["structure"].as_str().unwrap_or_default();
        if world.source.record("structures", plan).is_none() {
            say(&file, format!("structure names {plan}, which isn't there"));
        }
    }
    let Some(ground) = Ground::of_dungeon(world.source.clone(), dungeon) else {
        return;
    };
    for Way::Portal { id, inside, .. } in &dungeon.ways {
        if let Some(why) = no_floor(&ground, inside).or_else(|| no_room(&ground, inside)) {
            say(SETTINGS, format!("portal {id}'s end inside {why}"));
        }
    }
    let mut missing = BTreeSet::new();
    for p in kept.placements.all() {
        let key = world.source.object_key_from(&package.manifest.slug, &p.kind);
        if key.is_none() && missing.insert(&p.kind) {
            say(
                "placements",
                format!("{} names no object here, at {:?}", p.kind, p.at),
            );
        }
        if p.y().is_none() {
            say(
                "placements",
                format!(
                    "the {} at {:?} needs a height, since a dungeon has no ground",
                    p.kind, p.at
                ),
            );
        }
    }
}

/// How far from a floor's height a portal's end in a dungeon can be and still come out on it, in feet.
const FLOOR_WITHIN_FT: f64 = 4.0;

/// Why no one can come out of an end of a portal in the world for want of ground, if so.
fn no_ground(ground: &Ground, end: &End) -> Option<String> {
    let [x, _, z] = end.clear();
    let there = matches!(ground.height_at(x, z), Ok(Some(_)));
    (!there).then(|| "comes out where there's no ground".into())
}

/// Why no one can come out of an end of a portal in a dungeon for want of a floor, if so.
fn no_floor(ground: &Ground, end: &End) -> Option<String> {
    let [x, y, z] = end.clear();
    let floors = ground.at(x, z).map(|s| s.footholds).unwrap_or_default();
    let there = floors.iter().any(|f| (f - y).abs() <= FLOOR_WITHIN_FT);
    (!there).then(|| "comes out where there's no floor".into())
}

/// Why no one can come out of an end of a portal, or None when they can.
fn no_room(ground: &Ground, end: &End) -> Option<String> {
    if end.width <= 0.0 || end.height <= 0.0 {
        return Some("has to have a width and a height over 0 ft".into());
    }
    let out = end.clear();
    match ground.enters(end.at, out) {
        Ok(Some(what)) => Some(format!("comes out into {what}")),
        Ok(None) => None,
        Err(e) => Some(format!("comes out where the ground doesn't read: {e}")),
    }
}
