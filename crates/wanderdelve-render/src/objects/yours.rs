//! What play draws that only you see: your quests' own objects and the gathering nodes near you,
//! which come and go as you use them, and the placed objects whose light is out till you light
//! them. None of them is in the way: the ground you walk on doesn't have them. It also leaves out
//! the placed objects that aren't there for a character with your flags.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use wanderdelve_ground::{Ground, ObjectPlacement, OnlyFor, TILE_FT, Thing};

use crate::ground::tiles::PlacedObject;

/// What's after its kind for an object whose light is out: a kind of its own to draw, without its
/// light and its flames (`Recipe::out`).
pub const OUT: &str = "~out";

/// How near where an object's said to be it has to stand to be the one meant, in feet.
const SAME_FT: f64 = 0.05;

/// An object whose light is out: its kind and where it stands.
pub type Out = (String, [f64; 2]);

/// What only you see on `ground`.
pub struct Yours {
    ground: Arc<Ground>,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    /// By the tile they stand in.
    shown: BTreeMap<(i64, i64), Vec<ObjectPlacement>>,
    out: BTreeMap<(i64, i64), Vec<Out>>,
    /// The character flags you have.
    flags: BTreeSet<String>,
    /// The tiles drawn so far that hold objects there only for some.
    for_some: BTreeSet<(i64, i64)>,
    /// The tiles whose objects have changed since the renderer asked, and whose lights have.
    objects_changed: BTreeSet<(i64, i64)>,
    lights_changed: BTreeSet<(i64, i64)>,
}

impl Seen {
    /// Keeps those of `all`, what's in `tile`, that are there for you.
    fn keep_yours<T>(&mut self, tile: (i64, i64), all: &mut Vec<T>, only: impl Fn(&T) -> Option<&OnlyFor>) {
        if all.iter().any(|t| only(t).is_some()) {
            self.for_some.insert(tile);
        }
        all.retain(|t| only(t).is_none_or(|o| o.present.for_one_with(&self.flags)));
    }
}

fn tile_of(x: f64, z: f64) -> (i64, i64) {
    let tile = |v: f64| (v / TILE_FT).floor() as i64;
    (tile(x), tile(z))
}

/// `things` by the tile each is in, where `at` says it is.
fn by_tile<T>(things: Vec<T>, at: impl Fn(&T) -> [f64; 2]) -> BTreeMap<(i64, i64), Vec<T>> {
    let mut out: BTreeMap<_, Vec<T>> = BTreeMap::new();
    for thing in things {
        let [x, z] = at(&thing);
        out.entry(tile_of(x, z)).or_default().push(thing);
    }
    out
}

/// The tiles that aren't the same in `was` and `now`.
fn differing<T: PartialEq>(
    was: &BTreeMap<(i64, i64), Vec<T>>,
    now: &BTreeMap<(i64, i64), Vec<T>>,
) -> BTreeSet<(i64, i64)> {
    was.keys()
        .chain(now.keys())
        .filter(|tile| was.get(tile) != now.get(tile))
        .copied()
        .collect()
}

impl Yours {
    pub fn on(ground: Arc<Ground>) -> Yours {
        Yours {
            ground,
            seen: Mutex::default(),
        }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().expect("what only you see")
    }

    /// Shows `shown`, and puts the lights of `out` out, in place of those before.
    pub fn set(&self, shown: Vec<ObjectPlacement>, out: Vec<Out>) {
        let shown = by_tile(shown, |p| [p.x, p.z]);
        let out = by_tile(out, |o| o.1);
        let mut seen = self.seen();
        let mut changed = differing(&seen.shown, &shown);
        changed.extend(differing(&seen.out, &out));
        (seen.shown, seen.out) = (shown, out);
        seen.objects_changed.extend(&changed);
        seen.lights_changed.extend(&changed);
    }

    /// Shows the placed objects there for a character with `flags`, in place of those before.
    pub fn set_flags(&self, flags: &BTreeSet<String>) {
        let mut seen = self.seen();
        if seen.flags == *flags {
            return;
        }
        seen.flags.clone_from(flags);
        let changed = seen.for_some.clone();
        seen.objects_changed.extend(&changed);
        seen.lights_changed.extend(&changed);
    }

    /// Takes out of `things`, what stands in tile (tx, tz), what isn't there for you.
    pub(super) fn there(&self, tx: i64, tz: i64, things: &mut Vec<Thing>) {
        self.seen()
            .keep_yours((tx, tz), things, |t| t.only_for.as_deref());
    }

    /// Adds what's shown in tile (tx, tz) to `placed`, the objects placed in it, puts out
    /// those whose light is, and takes away those that aren't there for you.
    pub(super) fn over(&self, tx: i64, tz: i64, placed: &mut Vec<PlacedObject>) {
        let (shown, out) = {
            let mut seen = self.seen();
            let of = (tx, tz);
            seen.keep_yours(of, placed, |o| o.only_for.as_deref());
            (
                seen.shown.get(&of).cloned().unwrap_or_default(),
                seen.out.get(&of).cloned().unwrap_or_default(),
            )
        };
        for (kind, [x, z]) in out {
            for object in placed.iter_mut().filter(|o| {
                o.kind == kind && (o.at[0] - x).abs() <= SAME_FT && (o.at[2] - z).abs() <= SAME_FT
            }) {
                object.kind.push_str(OUT);
            }
        }
        for p in &shown {
            match self.ground.stood(p) {
                Ok(thing) => placed.extend(thing.map(PlacedObject::from)),
                Err(e) => eprintln!("couldn't stand a {} at {}, {}: {e}", p.kind, p.x, p.z),
            }
        }
    }

    pub(super) fn objects_changed(&self) -> BTreeSet<(i64, i64)> {
        std::mem::take(&mut self.seen().objects_changed)
    }

    pub(super) fn lights_changed(&self) -> BTreeSet<(i64, i64)> {
        std::mem::take(&mut self.seen().lights_changed)
    }
}
