//! What's wrong with a package's dungeons, for the compactor: settings no one could play, ways to
//! places that aren't there, and structures and objects there aren't.

use std::collections::BTreeSet;

use wanderdelve_ground::Ground;
use wanderdelve_source::{Dungeon, Package};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{Dungeon as Read, Way};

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
    if world.source.land(&dungeon.land).is_none() {
        return say(
            SETTINGS,
            format!("land names {}, which isn't there", dungeon.land),
        );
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
        }
    }
    let lands: BTreeSet<String> = world
        .source
        .land_records(&dungeon.land, "placed-structures")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    for id in dungeon.replaces.iter().filter(|id| !lands.contains(*id)) {
        say(
            SETTINGS,
            format!(
                "replaces names placed structure {id}, which isn't in {}",
                dungeon.land
            ),
        );
    }
    for (id, placed) in world.source.dungeon_records(&dungeon.id, "placed-structures") {
        let file = format!("records/placed-structures/{id}.json");
        if lands.contains(&id) && !dungeon.replaces.contains(&id) {
            say(
                &file,
                format!(
                    "{} has a placed structure of that id, which it doesn't replace",
                    dungeon.land
                ),
            );
        }
        let plan = placed["structure"].as_str().unwrap_or_default();
        if world.source.record("structures", plan).is_none() {
            say(&file, format!("structure names {plan}, which isn't there"));
        }
    }
    let Some(ground) = Ground::of_dungeon(world.source.clone(), dungeon) else {
        return;
    };
    let mut missing = BTreeSet::new();
    for p in kept.placements.all() {
        let key = world.source.object_key_from(&package.manifest.slug, &p.kind);
        if key.is_none() && missing.insert(&p.kind) {
            say(
                "placements",
                format!("{} names no object here, at {:?}", p.kind, p.at),
            );
        }
        if !matches!(ground.height_at(p.x(), p.z()), Ok(Some(_))) {
            say(
                "placements",
                format!("the {} at {:?} is off its Land's ground", p.kind, p.at),
            );
        }
    }
}
