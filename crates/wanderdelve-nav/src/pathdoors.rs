//! Ways into and through structures, for a path search: the grid's cells go round a structure's
//! footprint, and its entrances join the grid to its navmesh. From the ground outside an entrance a
//! search goes through the structure to the ground outside each of its other entrances, or to the
//! end, where that's in it; from inside one, out by each of its entrances. A port of the Go server's
//! pathdoors.go.

use std::cell::RefCell;
use std::collections::HashMap;

use wanderdelve_ground::Entrance;

use crate::ground::{NavGround, StructureGround, Wrap};
use crate::moves::{distance, horizontal};
use crate::pathing::{Here, PATH_CELL_FT, PATH_LEVEL_FT, PathKey, PathPush, cell_of, reaches};

/// How near a cell's place is to the ground outside an entrance to go to it.
pub(crate) const PATH_DOOR_FT: f64 = 1.5 * PATH_CELL_FT;

/// An entrance as a key: its fields, the numbers by their bits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct EntranceKey(String, [u64; 3], [u64; 3], u64);

impl EntranceKey {
    pub(crate) fn of(e: &Entrance) -> EntranceKey {
        EntranceKey(
            e.structure.clone(),
            e.outside.map(f64::to_bits),
            e.inside.map(f64::to_bits),
            e.width.to_bits(),
        )
    }
}

/// The structures a search goes into and through, for a walker of a radius, and the entrances it's
/// come across, each its own place to search from (PathKey's door, less one). Where the ground has no
/// structures, it has none, and goes nowhere.
pub(crate) struct PathDoors<'a> {
    /// The ground as the walker walks it.
    ground: &'a dyn NavGround,
    pub(crate) g: Option<&'a dyn StructureGround>,
    radius: f64,
    known: RefCell<Vec<Entrance>>,
    index: RefCell<HashMap<EntranceKey, i64>>,
}

/// The structures on ground for its walker, or none for ground that has none.
pub(crate) fn doors_of(ground: &dyn NavGround) -> PathDoors<'_> {
    let (mut radius, mut g) = (0.0, ground);
    loop {
        match g.wraps() {
            Some((inner, Wrap::Stride { radius: r, .. })) => (radius, g) = (r, inner),
            Some((inner, _)) => g = inner,
            None => {
                return PathDoors {
                    ground,
                    g: g.structures(),
                    radius,
                    known: RefCell::default(),
                    index: RefCell::default(),
                };
            }
        }
    }
}

/// How far a search counts a place as from where it's going (PathDoors::aim).
pub(crate) enum Aim {
    /// As the crow flies.
    Plain([f64; 3]),
    /// To the ground outside the nearest entrance that leads in to it, then in by that way: each
    /// entrance's outside, and how far it is from there on.
    Goals(Vec<([f64; 3], f64)>),
}

impl Aim {
    pub(crate) fn of(&self, at: [f64; 3]) -> f64 {
        match self {
            Aim::Plain(to) => horizontal(at, *to),
            Aim::Goals(goals) => goals.iter().fold(f64::INFINITY, |best, &(outside, left)| {
                best.min(horizontal(at, outside) + left)
            }),
        }
    }
}

impl PathDoors<'_> {
    /// The way through the structure both ends stand in, where they do and it has one.
    pub(crate) fn inside(&self, from: [f64; 3], to: [f64; 3]) -> Option<Vec<[f64; 3]>> {
        match self.g?.way_inside(from, to, self.radius) {
            Ok((way, true)) => way,
            _ => None,
        }
    }

    /// Whether continent (x, z) is in a structure's footprint, where the grid doesn't go.
    pub(crate) fn covers(&self, x: f64, z: f64) -> bool {
        self.g.is_some_and(|g| matches!(g.in_structure(x, z), Ok(true)))
    }

    /// The entrance a door key stands for.
    pub(crate) fn known(&self, door: i64) -> Entrance {
        self.known.borrow()[door as usize - 1].clone()
    }

    /// The key of the place outside an entrance, the walker's, which it knows from then on.
    pub(crate) fn door(&self, e: &Entrance) -> PathKey {
        let key = EntranceKey::of(e);
        let found = self.index.borrow().get(&key).copied();
        let k = match found {
            Some(k) => k,
            None => {
                let mut known = self.known.borrow_mut();
                known.push(e.clone());
                let k = known.len() as i64;
                self.index.borrow_mut().insert(key, k);
                k
            }
        };
        PathKey {
            x: cell_of(e.outside[0]),
            z: cell_of(e.outside[2]),
            y: (e.outside[1] / PATH_LEVEL_FT).round() as i64,
            door: k,
            piece: 0,
        }
    }

    /// Pushes the places a search goes on to from `here` through structures: from a cell's place, the
    /// ground outside each entrance near it that it reaches; from outside one, the end if it's in
    /// there, and outside each of the structure's others it leads to; and from the start inside one,
    /// outside each entrance it leads out by.
    pub(crate) fn from(&self, here: Here, start: [f64; 3], to: [f64; 3], push: &mut PathPush<'_>) {
        let Some(g) = self.g else { return };
        let Ok(near) = g.entrances_near(here.at[0], here.at[2], PATH_DOOR_FT) else {
            return;
        };
        let inner: [f64; 3]; // where in the structure it goes on from
        if here.key.door > 0 {
            inner = self.known(here.key.door).inside;
            if let Some(way) = self.way(inner, to) {
                let mut via = vec![inner];
                via.extend_from_slice(&way[..way.len().saturating_sub(1)]);
                let end = PathKey {
                    door: -1,
                    ..Default::default()
                };
                push(end, to, way_length(here.at, inner, &way), via, None);
            }
        } else if here.first && self.covers(start[0], start[2]) {
            inner = start;
        } else {
            for e in &near {
                if e.width >= 2.0 * self.radius
                    && horizontal(here.at, e.outside) <= PATH_DOOR_FT
                    && reaches(self.ground, here.at, e.outside)
                {
                    push(
                        self.door(e),
                        e.outside,
                        distance(here.at, e.outside),
                        Vec::new(),
                        None,
                    );
                }
            }
            return;
        }
        for e in &near {
            if e.width < 2.0 * self.radius || e.inside == inner {
                continue;
            }
            if let Some(way) = self.way(inner, e.inside) {
                let leg = way_length(here.at, inner, &way) + distance(e.inside, e.outside);
                let mut via = way;
                if inner != here.at {
                    via.insert(0, inner);
                }
                push(self.door(e), e.outside, leg, via, None);
            }
        }
    }

    /// How far a search counts a place as from `to`: as the crow flies, or where `to` is in a
    /// structure, to the ground outside the nearest entrance that leads to it, then in by that way.
    /// It's None when `to` is in a structure but none of its entrances that the walker fits leads
    /// there.
    pub(crate) fn aim(&self, to: [f64; 3]) -> Option<Aim> {
        let Some(g) = self.g.filter(|_| self.covers(to[0], to[2])) else {
            return Some(Aim::Plain(to));
        };
        let Ok(near) = g.entrances_near(to[0], to[2], 0.0) else {
            return Some(Aim::Plain(to));
        };
        let mut goals = Vec::new();
        for e in &near {
            if e.width < 2.0 * self.radius {
                continue;
            }
            if let Some(way) = self.way(e.inside, to) {
                goals.push((e.outside, way_length(e.outside, e.inside, &way)));
            }
        }
        if goals.is_empty() {
            return None;
        }
        Some(Aim::Goals(goals))
    }

    /// The way through a structure from `from` to `to`, both in it, or None.
    pub(crate) fn way(&self, from: [f64; 3], to: [f64; 3]) -> Option<Vec<[f64; 3]>> {
        self.inside(from, to)
    }
}

/// How far it is from a to b, then through the places of a way in turn.
pub(crate) fn way_length(a: [f64; 3], b: [f64; 3], way: &[[f64; 3]]) -> f64 {
    let (mut total, mut at) = (distance(a, b), b);
    for &p in way {
        (total, at) = (total + distance(at, p), p);
    }
    total
}
