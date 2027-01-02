//! Whether an instanced Land can be walked: from where its portals and Linkstones bring you in to each of its rooms, and to
//! each mob and NPC in it.

use wanderdelve_combat::Patrolling;
use wanderdelve_ground::Ground;
use wanderdelve_nav::{NavGround, find_path, horizontal, ladder_landing, reaches, standing_on};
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

/// How many of the places already reached are tried, nearest first, for a way to one more, besides
/// the ways in.
const NEAREST_TRIED: usize = 6;

/// Which of `targets` can be got to from `from`, the ways in, where `walks` says whether there's a
/// way between two places. Each place got to is a place to go on from, so a long way through a
/// dungeon is found a room at a time, not in one search that runs out of looking.
pub(crate) fn reached(
    from: &[[f64; 3]],
    targets: &[[f64; 3]],
    walks: impl Fn([f64; 3], [f64; 3]) -> bool,
) -> Vec<bool> {
    let mut got = vec![false; targets.len()];
    let mut stepped: Vec<[f64; 3]> = Vec::new();
    loop {
        let mut more = false;
        for (n, &to) in targets.iter().enumerate() {
            if got[n] {
                continue;
            }
            let far = |p: &[f64; 3]| (p[0] - to[0]).hypot(p[2] - to[2]) + (p[1] - to[1]).abs();
            let mut near: Vec<[f64; 3]> = stepped.clone();
            near.sort_by(|a, b| far(a).total_cmp(&far(b)));
            near.truncate(NEAREST_TRIED);
            if near.iter().chain(from).any(|&f| walks(f, to)) {
                got[n] = true;
                stepped.push(to);
                more = true;
            }
        }
        if !more {
            return got;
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

/// The way a walker goes between two points, as `check path` prints it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PathProbe {
    /// Where it starts and ends, each on the floor nearest the height asked for.
    pub from: [f64; 3],
    pub to: [f64; 3],
    /// The places it goes through after `from`, ending at `to`; None when there's no way.
    pub way: Option<Vec<[f64; 3]>>,
    /// How far it walks across, ft, when there's a way.
    pub length: Option<f64>,
}

impl Editing {
    /// The way a walker takes from `from` to `to`, [x, y, z] ft, on the Land that's open as it's
    /// edited, its caves and what's placed on it too, walking, climbing, swimming and dropping off
    /// edges as play does, within FAR_FT. Each end stands on the floor within a step of its height,
    /// so a point in a cave picks one floor of the several under it. Ladders aren't climbed.
    pub fn path_between(&self, from: [f64; 3], to: [f64; 3]) -> Result<PathProbe, String> {
        let (ground, _) = self.ground_as_edited()?;
        let stand = |p: [f64; 3]| -> Result<[f64; 3], String> {
            let s = NavGround::at(&ground, p[0], p[2]).map_err(|e| e.to_string())?;
            let s = s.ok_or_else(|| format!("there's no ground at {},{}", p[0], p[2]))?;
            Ok([p[0], standing_on(&ground, &s, p[1]), p[2]])
        };
        let (from, to) = (stand(from)?, stand(to)?);
        let way = find_path(&ground, from, to, 0.0, FAR_FT);
        let length = way.as_ref().map(|w| {
            let mut at = from;
            w.iter().fold(0.0, |sum, &p| {
                let leg = horizontal(at, p);
                at = p;
                sum + leg
            })
        });
        Ok(PathProbe {
            from,
            to,
            way,
            length,
        })
    }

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
        let mut out = Vec::new();
        // Every room's places and every unit's, got to or not all together.
        let mut rooms = Vec::new();
        for s in self.structures() {
            let near = ground.rooms_near(s.at[0], s.at[2], ROUND_FT, SPOTS);
            let found = near.map_err(|e| e.to_string())?;
            // Nobody's meant to stand on a roof.
            let own = found.into_iter().filter(|r| r.structure == s.id);
            rooms.extend(
                own.filter(|r| r.area >= ROOM_SQ_FT && !r.roof)
                    .map(|r| (s.id.clone(), r)),
            );
        }
        let units = self.units();
        let mut targets: Vec<[f64; 3]> = rooms.iter().flat_map(|(_, r)| r.spots.iter().copied()).collect();
        targets.extend(units.iter().filter_map(|u| Some([u.at.0, u.at.1?, u.at.2])));
        let got = reached(&from, &targets, |f, to| {
            find_path(&ground, f, to, 0.0, FAR_FT).is_some()
        });
        let got_to = |at: [f64; 3]| targets.iter().zip(&got).any(|(&t, &g)| g && t == at);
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
            for (_, room) in rooms.iter().filter(|(id, _)| *id == s.id) {
                if room.spots.iter().any(|&at| got_to(at)) {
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
        for u in units {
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
            if got_to([x, y, z]) {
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
