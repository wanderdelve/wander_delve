//! What's wrong with a package's dungeons, for the compactor: settings no one could play, portals
//! that aren't joined, unless they're open, or come out nowhere, Linkstones that go nowhere, the
//! World's joins that can't be, and structures and objects there aren't.

use std::collections::{BTreeMap, BTreeSet};

use wanderdelve_ground::Ground;
use wanderdelve_source::{Dungeon, Package};
use wanderdelve_world::World;
use wanderdelve_world::dungeons::{
    Dungeon as Read, End, Place, PortalEnd, by_name, instanced_problem, portal_ends,
};
use wanderdelve_world::linkstones::{LINKSTONES, linkstones};
use wanderdelve_world::source::INSTANCED;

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
    instanced_lands(world, package, &mut out);
    portals(world, package, &mut out);
    stones(world, package, &mut out);
    if package.is_world() {
        let joins = wanderdelve_world::joins::problems(&world.source);
        out.extend(
            joins
                .into_iter()
                .map(|why| format!("records/world/settings.json: {why}")),
        );
    }
    out
}

/// The kinds of record an instanced Land refuses, since it's reached by portal and counts as one zone.
const NOT_INSTANCED: [&str; 4] = ["arrivals", "graveyards", "zones", "hubs"];

/// Adds to `out` what's wrong with the instanced Lands `package` holds: settings that don't read
/// or no one could play, no boundary, a name an old dungeon has, and records only a continent keeps.
fn instanced_lands(world: &World, package: &Package, out: &mut Vec<String>) {
    for (key, land) in &package.lands {
        let Some(instanced) = land.settings.get(INSTANCED) else {
            continue;
        };
        let continent = world.source.as_seen(&package.manifest.slug, key);
        let mut say = |file: &str, why: String| out.push(format!("lands/{key}/{file}: {why}"));
        match world.dungeons.get(&continent) {
            _ if !instanced.is_object() => say(LAND_SETTINGS, format!("{INSTANCED} has to be an object")),
            Some(dungeon) if dungeon.land => {
                settings(dungeon, &mut |why| say(LAND_SETTINGS, why));
                if dungeon.ways.is_empty() && !linked(world, &dungeon.id) {
                    say(LAND_SETTINGS, "it has no way in".into());
                }
                if dungeon.boundary.is_none() {
                    let why = match instanced.get("boundary") {
                        Some(_) => "its boundary needs 3 points or more",
                        None => "it has no boundary",
                    };
                    say(LAND_SETTINGS, why.into());
                }
            }
            Some(_) => say(LAND_SETTINGS, format!("a dungeon is named {continent} too")),
            None => {
                let why = instanced_problem(instanced).unwrap_or_default();
                say(
                    LAND_SETTINGS,
                    format!("its {INSTANCED} settings don't read: {why}"),
                );
            }
        }
        for kind in NOT_INSTANCED {
            for (id, _) in land.records.of(kind) {
                say(
                    &format!("records/{kind}/{id}.json"),
                    format!("an instanced Land has no {kind}"),
                );
            }
        }
    }
}

/// Adds to `out` what's wrong with the Linkstones `package` holds.
fn stones(world: &World, package: &Package, out: &mut Vec<String>) {
    let all = linkstones(&world.source);
    for s in all.iter().filter(|s| s.slug == package.manifest.slug) {
        let file = format!("{}/records/{LINKSTONES}/{}.json", folder(world, &s.place), s.id);
        if all.iter().filter(|o| o.name == s.name).count() > 1 {
            out.push(format!("{file}: another Linkstone is named {}", s.name));
        }
        for name in s.links.iter().filter(|l| !all.iter().any(|o| o.name == **l)) {
            out.push(format!(
                "{file}: it's connected to {name}, and no Linkstone is named that"
            ));
        }
        if !s.open && s.links.is_empty() && !all.iter().any(|o| o.links.contains(&s.name)) {
            out.push(format!(
                "{file}: it isn't connected to another, so it goes nowhere"
            ));
        }
    }
}

/// Whether a Linkstone brings you into dungeon `id` from somewhere else, or an open end or stone
/// in it is a slot another package's can be joined to.
fn linked(world: &World, id: &str) -> bool {
    let all = linkstones(&world.source);
    let inside = |place: &Place| matches!(place, Place::Dungeon(d) if d == id);
    let slot = portal_ends(&world.source)
        .iter()
        .any(|e| e.open && inside(&e.place));
    slot || all.iter().filter(|s| inside(&s.place)).any(|s| {
        let mut others = all.iter().filter(|o| !inside(&o.place));
        s.open || others.any(|o| s.links.contains(&o.name) || o.links.contains(&s.name))
    })
}

/// Adds to `out` what's wrong with the ends of portals `package` holds.
fn portals(world: &World, package: &Package, out: &mut Vec<String>) {
    let ends = portal_ends(&world.source);
    let shared = by_name(&ends);
    let mut grounds: BTreeMap<String, Option<Ground>> = BTreeMap::new();
    for end in ends.iter().filter(|e| e.slug == package.manifest.slug) {
        let (Place::Land(key) | Place::Dungeon(key)) = &end.place;
        let on_land = matches!(end.place, Place::Land(_));
        let file = format!("{}/records/portals/{}.json", folder(world, &end.place), end.id);
        if let Some(why) = not_joined(end, &shared[end.name.as_str()]) {
            out.push(format!("{file}: {why}"));
        }
        let ground = grounds
            .entry(file_folder(&file))
            .or_insert_with(|| match on_land {
                true => Some(Ground::of(world.source.clone(), key)),
                false => Ground::of_dungeon(world.source.clone(), world.dungeons.get(key)?),
            });
        let Some(ground) = ground else { continue };
        let instanced = world.dungeons.get(key).is_some_and(|d| d.land);
        let stands = match (on_land, instanced) {
            (true, _) => no_ground(ground, &end.end),
            // On an instanced Land's ground or a floor over it.
            (false, true) => no_floor(ground, &end.end).and(no_ground(ground, &end.end)),
            (false, false) => no_floor(ground, &end.end),
        };
        if let Some(why) = stands.or_else(|| no_room(ground, &end.end)) {
            out.push(format!("{file}: it {why}"));
        }
    }
}

/// The folder of what stands at `place`: a Land's, an instanced Land's, or an old dungeon's.
fn folder(world: &World, place: &Place) -> String {
    match place {
        Place::Dungeon(key) if !world.dungeons.get(key).is_some_and(|d| d.land) => {
            format!("dungeons/{key}")
        }
        Place::Land(key) | Place::Dungeon(key) => format!("lands/{key}"),
    }
}

/// The Land's or dungeon's folder `file` is in.
fn file_folder(file: &str) -> String {
    file.splitn(3, '/').take(2).collect::<Vec<_>>().join("/")
}

/// Why `end`, among those of its name, `shared`, makes no portal, if it doesn't.
fn not_joined(end: &PortalEnd, shared: &[&PortalEnd]) -> Option<String> {
    let name = &end.name;
    let lands = shared
        .iter()
        .filter(|e| matches!(e.place, Place::Land(_)))
        .count();
    match (shared.len(), lands) {
        (1, _) if end.open => None,
        (1, _) => Some(format!("no other end is named {name}, so it goes nowhere")),
        (2, 1) => None,
        (2, 2) => Some(format!(
            "both ends named {name} are on Lands, and a portal goes between a Land and a dungeon"
        )),
        (2, _) => Some(format!(
            "both ends named {name} are in dungeons, and a portal goes between a Land and a dungeon"
        )),
        (many, _) => Some(format!("{many} ends are named {name}, and a portal has two")),
    }
}

fn check(
    world: &World,
    package: &Package,
    kept: &Dungeon,
    dungeon: &Read,
    say: &mut dyn FnMut(&str, String),
) {
    const SETTINGS: &str = "dungeon.json";
    settings(dungeon, &mut |why| say(SETTINGS, why));
    if dungeon.ways.is_empty() && !linked(world, &dungeon.id) {
        say(SETTINGS, "it has no way in".into());
    }
    for (id, placed) in world.source.dungeon_records(&dungeon.id, "placed-structures") {
        let file = format!("records/placed-structures/{id}.json");
        let plan = placed["structure"].as_str().unwrap_or_default();
        if world.source.record("structures", plan).is_none() {
            say(&file, format!("structure names {plan}, which isn't there"));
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
        for problem in super::present_problems(&world.source, &package.manifest.slug, p) {
            say("placements", format!("{} at {:?}: {problem}", p.kind, p.at));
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

/// An instanced Land's settings file.
const LAND_SETTINGS: &str = "land.json";

/// Says what's wrong with `dungeon`'s settings, where no one could play it.
fn settings(dungeon: &Read, say: &mut dyn FnMut(String)) {
    if dungeon.players < 1 {
        say("players has to be 1 or more".into());
    }
    if dungeon.levels[0] < 1 {
        say("levels start at 1".into());
    }
    if dungeon.sight_ft.is_some_and(|ft| ft <= 0.0) {
        say("sight has to be over 0 ft".into());
    }
    if !(dungeon.respawn.is_finite() && dungeon.respawn > 0.0) {
        say("respawn has to be over 0 seconds".into());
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
