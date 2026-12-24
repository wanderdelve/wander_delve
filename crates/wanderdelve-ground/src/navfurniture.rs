//! Furniture in a structure's rooms: its navmesh leaves out the things standing on its floors, so a
//! way through it is looked along for them, and where one stands in a leg's way a search on a fine
//! grid over just the rooms that leg crosses goes round it. A doorway that search can't get a
//! walker through is closed to walkers that wide or wider, and the way is found again without it. A
//! port of the Go server's navfurniture.go.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::{LazyLock, Mutex};

use crate::navsearch::{Ranked, Way};
use crate::structures::PlacedStructure;
use crate::things::Thing;
use crate::{Ground, Result};

/// The fine grid's cells.
const NAV_FURN_FT: f64 = 1.0;
/// The most cells a search round furniture looks at, at least,
const NAV_FURN_WORK: usize = 4000;
/// and at most, however much of the rooms it crosses there is: as many cells as they cover.
const NAV_FURN_MOST_WORK: usize = 64000;
/// How closely a line is looked along for things in the way.
const NAV_FURN_LOOK: f64 = 0.25;
/// The most doorways closed for one way before it gives up.
const NAV_MOST_TRIES: usize = 6;
/// How far from a doorway's piece the things that might fill it are looked for.
const NAV_FURN_DOOR_FT: f64 = 12.0;

/// The doorways furniture closes, by placement, room and the narrowest walker it stops.
#[derive(Debug, Default)]
pub(crate) struct NavShut {
    pub(crate) by: Mutex<HashMap<(String, i32), f64>>,
}

impl NavShut {
    /// Whether the doorway a placement's room is closes to walkers of the radius.
    pub(crate) fn shut(&self, placement: &str, room: i32, radius: f64) -> bool {
        let by = self.by.lock().unwrap_or_else(|e| e.into_inner());
        by.get(&(placement.to_string(), room))
            .is_some_and(|&narrowest| radius >= narrowest)
    }

    /// Closes the doorway a placement's room is to walkers of the radius and wider.
    pub(crate) fn close(&self, placement: &str, room: i32, radius: f64) {
        let mut by = self.by.lock().unwrap_or_else(|e| e.into_inner());
        let narrowest = by.entry((placement.to_string(), room)).or_insert(radius);
        if radius < *narrowest {
            *narrowest = radius;
        }
    }
}

fn horizontal3(a: [f64; 3], b: [f64; 3]) -> f64 {
    (b[0] - a[0]).hypot(b[2] - a[2])
}

/// The directions round a walker's middle its body's edge is looked at in.
static NAV_ROUND: LazyLock<[[f64; 2]; 8]> = LazyLock::new(|| {
    let mut out = [[0.0; 2]; 8];
    for (k, d) in out.iter_mut().enumerate() {
        *d = [(k as f64 * PI / 4.0).cos(), (k as f64 * PI / 4.0).sin()];
    }
    out
});

/// Whether a walker of the radius standing at (x, z) is in the thing.
fn nav_touches(t: &Thing, x: f64, z: f64, radius: f64) -> bool {
    let reach = t.reach();
    if (t.x - x).abs() > reach + radius || (t.z - z).abs() > reach + radius {
        return false;
    }
    if t.inside(x, z) {
        return true;
    }
    NAV_ROUND
        .iter()
        .any(|d| radius > 0.0 && t.inside(x + d[0] * radius, z + d[1] * radius))
}

/// The things a walker of the radius standing at p isn't in.
fn nav_apart(things: Vec<Thing>, p: [f64; 3], radius: f64) -> Vec<Thing> {
    things
        .into_iter()
        .filter(|t| !nav_touches(t, p[0], p[2], radius))
        .collect()
}

/// Whether a walker of the radius going from a to b in a straight line runs into one of the things,
/// other than those it starts in.
fn nav_blocked(things: &[Thing], a: [f64; 3], b: [f64; 3], radius: f64) -> bool {
    let steps = 1.max((horizontal3(a, b) / NAV_FURN_LOOK).ceil() as i64);
    for t in things {
        if nav_touches(t, a[0], a[2], radius) {
            continue;
        }
        if t.crosses(a[0], a[2], b[0], b[2]) {
            return true;
        }
        for n in 1..=steps {
            let u = n as f64 / steps as f64;
            if nav_touches(t, a[0] + (b[0] - a[0]) * u, a[2] + (b[2] - a[2]) * u, radius) {
                return true;
            }
        }
    }
    false
}

/// A cell a search round furniture has come to.
struct NavCell {
    key: (i64, i64),
    at: [f64; 3],
    cost: f64,
    from: Option<usize>,
}

impl Ground {
    /// The trees and objects within `by` feet of (x, z) in the way of a walker whose feet are at y
    /// (things_between).
    pub(crate) fn things_near(&self, x: f64, z: f64, by: f64, y: f64) -> Result<Vec<Thing>> {
        self.things_between(x, z, by, y, y)
    }

    /// The way a walker of the radius goes from piece a at `from` to piece b at `to` through ps, all
    /// in continent feet, round the things standing in it: ending at `to`, or None for none. Where
    /// furniture stops it in a doorway, that doorway's closed and it looks again.
    pub(crate) fn furnished_way(
        &self,
        ps: &PlacedStructure,
        a: i32,
        b: i32,
        from: [f64; 3],
        to: [f64; 3],
        radius: f64,
    ) -> Result<Way> {
        let m = ps.mesh();
        let shut = |p: i32| {
            let pc = &m.pieces[p as usize];
            pc.doorway && self.shut.shut(&ps.id, pc.room, radius)
        };
        // One standing in a doorway furniture fills, like an entrance's inside, is in it, not past it.
        for end in [a, b] {
            let pc = &m.pieces[end as usize];
            if !pc.doorway {
                continue;
            }
            if self.shut.shut(&ps.id, pc.room, radius) {
                return Ok(None);
            }
            let c = pc.corners;
            let (x, z) = ps.world(
                (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                (c[0][1] + c[1][1] + c[2][1]) / 3.0,
            );
            let (lx, lz) = ps.local(x, z);
            let things =
                self.things_near(x, z, NAV_FURN_DOOR_FT + radius, pc.floor.at(lx, lz) + ps.at()[1])?;
            if nav_filled(ps, pc.room, &things, radius) {
                self.shut.close(&ps.id, pc.room, radius);
                return Ok(None);
            }
        }
        for _ in 0..NAV_MOST_TRIES {
            let Some(local) = m.way(a, b, ps.local3(from), ps.local3(to), radius, Some(&shut)) else {
                return Ok(None);
            };
            let mut way = Vec::new();
            for pt in &local[..local.len() - 1] {
                let (x, z) = ps.world(pt[0], pt[2]);
                way.push([x, pt[1] + ps.at()[1], z]);
            }
            way.push(to);
            let (round, room) = self.furnished(ps, from, &way, radius)?;
            if round.is_some() {
                return Ok(round);
            }
            if room < 0 || self.shut.shut(&ps.id, room, radius) {
                return Ok(None);
            }
            self.shut.close(&ps.id, room, radius);
        }
        Ok(None)
    }

    /// A way through ps from `from` round the things standing in it, a walker of the radius wide,
    /// ending as the way does; or None and the room of a doorway furniture blocks outright on the
    /// way, or -1 where what stops it isn't one.
    fn furnished(
        &self,
        ps: &PlacedStructure,
        from: [f64; 3],
        way: &[[f64; 3]],
        radius: f64,
    ) -> Result<(Way, i32)> {
        let mut out = Vec::new();
        let mut at = from;
        for (k, &p) in way.iter().enumerate() {
            let mut things = self.things_near(
                (at[0] + p[0]) / 2.0,
                (at[2] + p[2]) / 2.0,
                horizontal3(at, p) / 2.0 + radius,
                at[1].min(p[1]),
            )?;
            let last = k == way.len() - 1;
            if last {
                things = nav_apart(things, p, radius); // it may end against one, as it may start in one
            }
            if !nav_blocked(&things, at, p, radius) {
                out.push(p);
                at = p;
                continue;
            }
            let (round, room) = self.round_furniture(ps, at, p, radius, last)?;
            let Some(round) = round else {
                return Ok((None, room));
            };
            out.extend(round);
            at = p;
        }
        Ok((Some(out), -1))
    }

    /// The way a walker of the radius goes from a to b in ps, both continent feet, round the things
    /// in the rooms the straight line between them crosses, without leaving those rooms: the places
    /// it goes through, ending at b. Where there's none, it's None, with the room of the first
    /// doorway the line crosses that furniture blocks outright, or -1 for none. Where b is the end,
    /// it may end against a thing.
    fn round_furniture(
        &self,
        ps: &PlacedStructure,
        a: [f64; 3],
        b: [f64; 3],
        radius: f64,
        end: bool,
    ) -> Result<(Way, i32)> {
        let m = ps.mesh();
        let mut rooms = HashSet::new();
        let mut doorways = Vec::new(); // the rooms of the doorways it crosses, in turn
        let steps = 1.max((horizontal3(a, b) / NAV_FURN_LOOK).ceil() as i64);
        let mut y = a[1];
        for n in 0..=steps {
            let u = n as f64 / steps as f64;
            let pt = [a[0] + (b[0] - a[0]) * u, y, a[2] + (b[2] - a[2]) * u];
            let i = ps.piece_at(pt);
            if i < 0 {
                continue;
            }
            let pc = &m.pieces[i as usize];
            let (lx, lz) = ps.local(pt[0], pt[2]);
            y = pc.floor.at(lx, lz) + ps.at()[1];
            if rooms.insert(pc.room) && pc.doorway {
                doorways.push(pc.room);
            }
        }
        // The things in the box round the rooms' pieces it crossed, and a walker's width more.
        let (mut x0, mut z0, mut x1, mut z1) =
            (a[0].min(b[0]), a[2].min(b[2]), a[0].max(b[0]), a[2].max(b[2]));
        for pc in &m.pieces {
            if !rooms.contains(&pc.room) {
                continue;
            }
            for c in pc.corners {
                let (x, z) = ps.world(c[0], c[1]);
                (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
            }
        }
        let near = self.things_near(
            (x0 + x1) / 2.0,
            (z0 + z1) / 2.0,
            (x1 - x0).max(z1 - z0) / 2.0 + radius,
            a[1].min(b[1]),
        )?;
        let mut things = nav_apart(near, a, radius); // it may walk out of those it starts in
        if end {
            things = nav_apart(things, b, radius);
        }
        // Where a walker stands in a cell's middle, or nowhere it may: off the rooms, or in a thing.
        let stand = |x: f64, z: f64, y: f64| -> Option<[f64; 3]> {
            let mut pt = [x, y, z];
            let i = ps.piece_at(pt);
            if i < 0 || !rooms.contains(&m.pieces[i as usize].room) {
                return None;
            }
            let (lx, lz) = ps.local(x, z);
            pt[1] = m.pieces[i as usize].floor.at(lx, lz) + ps.at()[1];
            if things.iter().any(|t| nav_touches(t, x, z, radius)) {
                return None;
            }
            Some(pt)
        };
        let cell_of = |x: f64, z: f64| ((x / NAV_FURN_FT).floor() as i64, (z / NAV_FURN_FT).floor() as i64);
        let goal = cell_of(b[0], b[2]);
        let mut cells = vec![NavCell {
            key: cell_of(a[0], a[2]),
            at: a,
            cost: 0.0,
            from: None,
        }];
        let mut best: HashMap<(i64, i64), usize> = HashMap::from([(cells[0].key, 0)]);
        let mut open = BinaryHeap::from([Ranked {
            rank: horizontal3(a, b),
            node: 0,
        }]);
        let covered = ((x1 - x0) / NAV_FURN_FT + 1.0) * ((z1 - z0) / NAV_FURN_FT + 1.0);
        let most = (covered as usize).clamp(NAV_FURN_WORK, NAV_FURN_MOST_WORK);
        let mut work = 0;
        while work < most {
            let Some(Ranked { node: n, .. }) = open.pop() else {
                break;
            };
            work += 1;
            let (key, at, cost) = (cells[n].key, cells[n].at, cells[n].cost);
            if cost > cells[best[&key]].cost {
                continue;
            }
            if key == goal || horizontal3(at, b) <= 1.5 * NAV_FURN_FT && !nav_blocked(&things, at, b, radius)
            {
                let mut path = Vec::new();
                let mut c = n;
                while let Some(from) = cells[c].from {
                    path.push(cells[c].at);
                    c = from;
                }
                path.reverse();
                path.push(b);
                return Ok((Some(nav_taut(ps, &rooms, &things, a, &path, radius)), -1));
            }
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let k = (key.0 + dx, key.1 + dz);
                    let Some(pt) = stand(
                        (k.0 as f64 + 0.5) * NAV_FURN_FT,
                        (k.1 as f64 + 0.5) * NAV_FURN_FT,
                        at[1],
                    ) else {
                        continue;
                    };
                    if nav_blocked(&things, at, pt, radius) {
                        continue;
                    }
                    let next_cost = cost + horizontal3(at, pt);
                    if let Some(&seen) = best.get(&k)
                        && cells[seen].cost <= next_cost
                    {
                        continue;
                    }
                    cells.push(NavCell {
                        key: k,
                        at: pt,
                        cost: next_cost,
                        from: Some(n),
                    });
                    best.insert(k, cells.len() - 1);
                    open.push(Ranked {
                        rank: next_cost + horizontal3(pt, b),
                        node: cells.len() - 1,
                    });
                }
            }
        }
        for room in doorways {
            if nav_filled(ps, room, &things, radius) {
                return Ok((None, room));
            }
        }
        Ok((None, -1))
    }
}

/// Whether the things leave nowhere in a doorway, a room of ps's navmesh, a walker of the radius
/// could stand.
fn nav_filled(ps: &PlacedStructure, room: i32, things: &[Thing], radius: f64) -> bool {
    let m = ps.mesh();
    for pc in &m.pieces {
        if pc.room != room {
            continue;
        }
        let (mut x0, mut z0, mut x1, mut z1) =
            (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for c in pc.corners {
            (x0, z0, x1, z1) = (x0.min(c[0]), z0.min(c[1]), x1.max(c[0]), z1.max(c[1]));
        }
        let mut x = x0;
        while x <= x1 {
            let mut z = z0;
            while z <= z1 {
                if pc.holds(x, z) {
                    let (wx, wz) = ps.world(x, z);
                    if !things.iter().any(|t| nav_touches(t, wx, wz, radius)) {
                        return false;
                    }
                }
                z += NAV_FURN_LOOK;
            }
            x += NAV_FURN_LOOK;
        }
    }
    true
}

/// Leaves out each place on a way round furniture the walker can go straight past from where it
/// is, keeping in the rooms and clear of the things: the places it goes through, from the first
/// after a, ending as the way does.
fn nav_taut(
    ps: &PlacedStructure,
    rooms: &HashSet<i32>,
    things: &[Thing],
    a: [f64; 3],
    way: &[[f64; 3]],
    radius: f64,
) -> Vec<[f64; 3]> {
    let m = ps.mesh();
    let on_rooms = |p: [f64; 3], q: [f64; 3]| {
        let steps = 1.max((horizontal3(p, q) / NAV_FURN_LOOK).ceil() as i64);
        (1..steps).all(|n| {
            let u = n as f64 / steps as f64;
            let i = ps.piece_at([p[0] + (q[0] - p[0]) * u, p[1].max(q[1]), p[2] + (q[2] - p[2]) * u]);
            i >= 0 && rooms.contains(&m.pieces[i as usize].room)
        })
    };
    let mut out = Vec::new();
    let mut at = a;
    let mut i = 0;
    while i < way.len() {
        let mut next = i;
        for j in (i + 1..way.len()).rev() {
            if on_rooms(at, way[j]) && !nav_blocked(things, at, way[j], radius) {
                next = j;
                break;
            }
        }
        out.push(way[next]);
        at = way[next];
        i = next + 1;
    }
    out
}

#[cfg(test)]
mod tests;
