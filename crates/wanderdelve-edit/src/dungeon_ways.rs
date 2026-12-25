//! Whether a dungeon can be walked: from where its portals and Linkstones bring you in to each of its rooms, and to
//! each mob and NPC in it.

use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_nav::find_path;
use wanderdelve_world::dungeons::{Dungeon, Way, dungeons_in};

use crate::Editing;
use crate::arriving::places_round;
use crate::ready::Found;

/// The least floor a room has to be one someone should get to, square feet: not a shelf or the top
/// of a wall.
const ROOM_SQ_FT: f64 = 16.0;
/// How many places in a room are tried, as something may stand on one.
const SPOTS: usize = 4;
/// How far a way through a dungeon is looked for, and how far round a structure's anchor the
/// structure is, ft.
const FAR_FT: f64 = 4096.0;
const ROUND_FT: f64 = 64.0;

impl Editing {
    /// The dungeon that's open as the game reads it, its records and what's placed in it as they
    /// stand, and its ground.
    fn dungeon_as_edited(&self, id: &str) -> Result<(Dungeon, Ground), String> {
        let source = Arc::new(self.source_as_edited()?);
        let dungeon = dungeons_in(&source)
            .remove(id)
            .ok_or_else(|| format!("dungeon {id} doesn't read"))?;
        let placed = self
            .terrain()
            .read_placed(wanderdelve_source::placements::Placements::clone);
        let ground = Ground::of_dungeon_placed(source, &dungeon, placed)
            .ok_or_else(|| format!("there's no dungeon {id}"))?;
        Ok((dungeon, ground))
    }

    /// What's wrong with the ways through the dungeon that's open, if one is: no way in, or rooms,
    /// mobs and NPCs none of its ways in leads to.
    pub(crate) fn dungeon_not_ready(&mut self) -> Result<Vec<Found>, String> {
        let Some(id) = self.dungeon().map(String::from) else {
            return Ok(Vec::new());
        };
        let (dungeon, ground) = self.dungeon_as_edited(&id)?;
        let portals = dungeon
            .ways
            .iter()
            .map(|Way::Portal { inside, .. }| inside.clear());
        // You come out anywhere round a Linkstone.
        let stones = self.linkstones_in();
        if dungeon.ways.is_empty() && stones.is_empty() {
            return Ok(vec![Found {
                kind: "dungeon",
                name: self.place_name().to_string(),
                id,
                why: "no-way-in".into(),
                say: "there's no way in".into(),
                fixes: vec![
                    "add a portal here, and its other end on a Land with the same name".into(),
                    "add a Linkstone here, and connect it to one somewhere else".into(),
                ],
                ..Found::default()
            }]);
        }
        let mut from: Vec<[f64; 3]> = portals.collect();
        for at in stones.iter().flat_map(|s| places_round(&ground, s.at)) {
            // One that can be walked to from another says no more than it.
            if !from
                .iter()
                .any(|&f| find_path(&ground, f, at, 0.0, FAR_FT).is_some())
            {
                from.push(at);
            }
        }
        let gets_to = |to: [f64; 3]| {
            from.iter()
                .any(|&from| find_path(&ground, from, to, 0.0, FAR_FT).is_some())
        };
        let mut out = Vec::new();
        for s in self.structures() {
            let near = ground.rooms_near(s.at[0], s.at[2], ROUND_FT, SPOTS);
            let rooms = near.map_err(|e| e.to_string())?;
            let own = rooms.into_iter().filter(|r| r.structure == s.id);
            // There's no outside in a dungeon, so nobody's meant to stand on a roof.
            for room in own.filter(|r| r.area >= ROOM_SQ_FT && !r.roof) {
                if room.spots.iter().any(|&at| gets_to(at)) {
                    continue;
                }
                let [x, _, z] = room.spots[0];
                out.push(Found {
                    kind: "room",
                    id: s.id.clone(),
                    name: format!("a room in {}", s.structure),
                    why: "unreached".into(),
                    say: "you can't walk to it from any way in".into(),
                    fixes: vec!["join it to the rest with a doorway, stairs or a ramp".into()],
                    at: Some([x, z]),
                    spots: vec![room.spots[0]],
                    ..Found::default()
                });
            }
        }
        for u in self.units() {
            let (x, Some(y), z) = u.at else { continue };
            if gets_to([x, y, z]) {
                continue;
            }
            out.push(Found {
                kind: "unit",
                id: u.id.clone(),
                name: self.unit_name(&u),
                why: "unreached".into(),
                say: "you can't walk to it from any way in".into(),
                fixes: vec!["move it onto a floor you can walk to, or make a way there".into()],
                at: Some([x, z]),
                spots: vec![[x, y, z]],
                ..Found::default()
            });
        }
        Ok(out)
    }

    /// The portals' ends here that aren't joined to one other end.
    pub(crate) fn portals_not_ready(&self) -> Vec<Found> {
        let others = |name: &str| {
            let all = self.package_portals();
            all.iter().filter(|e| e.portal.name == name).count() - 1
        };
        let alone = self.portals_seen().into_iter().filter(|e| e.joined.is_none());
        alone
            .map(|e| {
                let [x, y, z] = e.portal.at;
                let place = match self.dungeon() {
                    Some(_) => "on a Land",
                    None => "in a dungeon",
                };
                let (why, say, fix) = match others(&e.portal.name) {
                    0 => (
                        "unjoined",
                        "it isn't joined to another end".to_string(),
                        format!("add an end {place} with the same name"),
                    ),
                    1 => (
                        "misjoined",
                        "its other end is the wrong kind of place".to_string(),
                        format!("put its other end {place}"),
                    ),
                    n => (
                        "crowded",
                        format!("{n} other ends have its name, and a portal has two"),
                        "give each portal a name of its own".to_string(),
                    ),
                };
                Found {
                    kind: "portal",
                    id: e.portal.id,
                    name: format!("portal {}", e.portal.name),
                    why: why.into(),
                    say,
                    fixes: vec![fix],
                    at: Some([x, z]),
                    spots: vec![[x, y, z]],
                    ..Found::default()
                }
            })
            .collect()
    }
}
