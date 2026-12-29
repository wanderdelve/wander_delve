//! Whether an instanced Land can be walked: from where its portals and Linkstones bring you in to each of its rooms, and to
//! each mob and NPC in it.

use wanderdelve_combat::Patrolling;
use wanderdelve_ground::Ground;
use wanderdelve_nav::{find_path, ladder_landing, reaches};
use wanderdelve_world::dungeons::{End, Place, PortalEnd, Way};

use crate::Editing;
use crate::arriving::places_round;
use crate::ready::Found;
use crate::units::Unit;

/// The least floor a room has to be one someone should get to, square feet: not a shelf or the top
/// of a wall.
const ROOM_SQ_FT: f64 = 16.0;
/// How many places in a room are tried, as something may stand on one.
const SPOTS: usize = 4;
/// How far a way through a dungeon is looked for, and how far round a structure's anchor the
/// structure is, ft.
const FAR_FT: f64 = 4096.0;
const ROUND_FT: f64 = 64.0;

/// A mob's patrol as it walks it in a dungeon: its points on the floors it goes by, and the legs it
/// can't walk in a straight line, by the place of the point each starts from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Walked {
    pub points: Vec<[f64; 3]>,
    pub blocked: Vec<usize>,
}

/// Adds to `from` each ladder end in `ends` you can reach from it, walking and climbing, till no
/// more can be.
fn climb_from(ground: &Ground, from: &mut Vec<[f64; 3]>, ends: &[[[f64; 3]; 2]]) {
    let mut climbed = vec![false; ends.len()];
    loop {
        let mut more = false;
        for (n, pair) in ends.iter().enumerate() {
            if climbed[n] {
                continue;
            }
            let walks = |to: [f64; 3]| {
                from.iter()
                    .any(|&f| find_path(ground, f, to, 0.0, FAR_FT).is_some())
            };
            let [a, b] = *pair;
            let far = match (walks(a), walks(b)) {
                (true, true) => None,
                (true, false) => Some(b),
                (false, true) => Some(a),
                (false, false) => continue,
            };
            climbed[n] = true;
            more = true;
            from.extend(far);
        }
        if !more {
            return;
        }
    }
}

/// Unit `u`'s patrol walked over `ground`, from the height it stands at, floor by floor as the game
/// walks it.
fn walked_on(ground: &Ground, u: &Unit) -> Walked {
    let points = u.patrol_points();
    if points.is_empty() {
        return Walked::default();
    }
    let (x, y, z) = u.at;
    let y = y.unwrap_or(0.0);
    let mut patrol = Patrolling {
        points: points.iter().map(|&[px, pz]| [px, y, pz]).collect(),
        ..Patrolling::default()
    };
    patrol.find_floors(ground, [x, y, z]);
    let points = patrol.points;
    let blocked = (0..u.patrol_legs())
        .filter(|&k| !reaches(ground, points[k], points[(k + 1) % points.len()]))
        .collect();
    Walked { points, blocked }
}

impl Editing {
    /// Unit `u`'s patrol as it's walked on the instanced Land that's open, as it's edited; None on
    /// a Land played outside copies.
    pub fn patrol_walked(&self, u: &Unit) -> Result<Option<Walked>, String> {
        if !self.in_copies() {
            return Ok(None);
        }
        let (ground, _) = self.ground_as_edited()?;
        Ok(Some(walked_on(&ground, u)))
    }

    /// What's wrong with the ways through the instanced Land that's open, if one is: no way in, or
    /// rooms, mobs and NPCs none of its ways in leads to.
    pub(crate) fn dungeon_not_ready(&mut self) -> Result<Vec<Found>, String> {
        if !self.in_copies() {
            return Ok(Vec::new());
        }
        let (ground, Some(dungeon)) = self.ground_as_edited()? else {
            return Ok(Vec::new());
        };
        let id = self.land().to_string();
        let portals = dungeon
            .ways
            .iter()
            .map(|Way::Portal { inside, .. }| inside.clear());
        // An open end is a way in once the World joins it.
        let slots = self
            .portals_seen()
            .into_iter()
            .filter(|e| e.portal.open && e.joined.is_none());
        let portals = portals.chain(slots.map(|e| End::new(e.portal.at, e.portal.yaw).clear()));
        // You come out anywhere round a Linkstone.
        let stones = self.linkstones_in();
        let mut from: Vec<[f64; 3]> = portals.collect();
        if from.is_empty() && stones.is_empty() {
            return Ok(vec![Found {
                kind: "dungeon",
                name: self.place_name().to_string(),
                id,
                why: "no-way-in".into(),
                say: "there's no way in".into(),
                fixes: vec![
                    "add a portal here, and its other end on a Land with the same name".into(),
                    "add a Linkstone here, and connect it to one somewhere else".into(),
                    "mark a portal or Linkstone here open, for a World to join".into(),
                ],
                ..Found::default()
            }]);
        }
        for at in stones.iter().flat_map(|s| places_round(&ground, s.at)) {
            // One that can be walked to from another says no more than it.
            if !from
                .iter()
                .any(|&f| find_path(&ground, f, at, 0.0, FAR_FT).is_some())
            {
                from.push(at);
            }
        }
        // A ladder takes you from where you stand by one end to where you stand by the other.
        let ladders = ground.ladders().map_err(|e| e.to_string())?;
        let ends: Vec<[[f64; 3]; 2]> = ladders
            .iter()
            .filter_map(|l| {
                Some([
                    ladder_landing(&ground, l, false)?,
                    ladder_landing(&ground, l, true)?,
                ])
            })
            .collect();
        climb_from(&ground, &mut from, &ends);
        let gets_to = |to: [f64; 3]| {
            from.iter()
                .any(|&from| find_path(&ground, from, to, 0.0, FAR_FT).is_some())
        };
        let mut out = Vec::new();
        for s in self.structures() {
            let plan = self.own_plan(&s.structure);
            let plan_name = plan
                .as_ref()
                .and_then(|p| p["name"].as_str())
                .unwrap_or(&s.structure)
                .to_string();
            let named = plan.map(|p| crate::plan_views::plans_of(&p, &plan_name, s.at, s.turn));
            let name_at = |[x, y, z]: [f64; 3]| {
                let floors = named.iter().flat_map(|n| &n.floors);
                let level = floors.filter(|f| (f.y - y).abs() < 3.0);
                let room = level
                    .flat_map(|f| &f.rooms)
                    .find(|r| crate::outlines::inside(&r.outline, [x, z]));
                match room {
                    Some(r) => format!("{} in {plan_name}", r.name),
                    None => format!("a room in {plan_name}"),
                }
            };
            let near = ground.rooms_near(s.at[0], s.at[2], ROUND_FT, SPOTS);
            let rooms = near.map_err(|e| e.to_string())?;
            let own = rooms.into_iter().filter(|r| r.structure == s.id);
            // Nobody's meant to stand on a roof.
            for room in own.filter(|r| r.area >= ROOM_SQ_FT && !r.roof) {
                if room.spots.iter().any(|&at| gets_to(at)) {
                    continue;
                }
                let [x, _, z] = room.spots[0];
                out.push(Found {
                    kind: "room",
                    id: s.id.clone(),
                    name: name_at(room.spots[0]),
                    why: "unreached".into(),
                    say: "you can't walk to it from any way in".into(),
                    fixes: vec!["join it to the rest with a doorway, stairs, a ramp or a ladder".into()],
                    at: Some([x, z]),
                    spots: vec![room.spots[0]],
                    ..Found::default()
                });
            }
        }
        for u in self.units() {
            let (x, Some(y), z) = u.at else { continue };
            let blocked = walked_on(&ground, &u).blocked;
            if !blocked.is_empty() {
                out.push(Found {
                    kind: "unit",
                    id: u.id.clone(),
                    name: self.unit_name(&u),
                    why: "patrol".into(),
                    say: format!("its patrol can't walk legs from points {blocked:?}"),
                    fixes: vec!["move its points so a mob walks straight from each to the next".into()],
                    at: Some([x, z]),
                    spots: vec![[x, y, z]],
                    ..Found::default()
                });
            }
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

    /// The ids of the ends here joined to an end in another package, among the packages read: one
    /// named for that package's end, or one the World joins to it.
    fn joined_across(&self) -> Vec<String> {
        let Ok(source) = self.source_as_edited() else {
            return Vec::new();
        };
        let all = wanderdelve_world::dungeons::portal_ends(&source);
        let place = Place::of_land(&source, self.land());
        let here = |e: &&PortalEnd| e.slug == self.slug() && e.place == place;
        let joined = |e: &&PortalEnd| {
            let shared: Vec<_> = all.iter().filter(|o| o.name == e.name).collect();
            let lands = shared
                .iter()
                .filter(|o| matches!(o.place, Place::Land(_)))
                .count();
            let across = shared.iter().any(|o| o.slug != e.slug);
            shared.len() == 2 && lands == 1 && across
        };
        all.iter()
            .filter(here)
            .filter(joined)
            .map(|e| e.id.clone())
            .collect()
    }

    /// The portals' ends here that aren't joined to one other end.
    pub(crate) fn portals_not_ready(&self) -> Vec<Found> {
        let others = |name: &str| {
            let all = self.package_portals();
            all.iter().filter(|e| e.portal.name == name).count() - 1
        };
        let across = self.joined_across();
        let alone = self.portals_seen().into_iter();
        let alone = alone.filter(|e| e.joined.is_none() && !(e.portal.open && others(&e.portal.name) == 0));
        let alone = alone.filter(|e| !across.contains(&e.portal.id));
        alone
            .map(|e| {
                let [x, y, z] = e.portal.at;
                let place = match self.in_copies() {
                    true => "on a Land",
                    false => "in a dungeon",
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
