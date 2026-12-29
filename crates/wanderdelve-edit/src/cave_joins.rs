//! Joins between caves, and into a cave from a building's doorway or the open
//! (`wanderdelve_ground::joins`):
//! placing one, changing it, and keeping it right as the caves it joins change.
//!
//! You say where it starts and which way it goes, and it finds where the rock starts and where the
//! other cave is. Each end of its block stands a little way out of the wall, and the rock's cleared
//! in front of it, so nothing hangs over the way through.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_ground::joins::{COVER_FT, End, INTO_DOOR_FT, Into, Join, KIND, Piece, Style};
use wanderdelve_ground::{Doorway, place, prepare};
use wanderdelve_source::land::Land;

use crate::Editing;
use crate::cave_air::{Air, Cuts, insert, open, snap, unpack};
use crate::cave_ops::{Dig, air_of, clear_of, coord, near_by, number, only};
use crate::ready::Found;
use crate::terrain::Terrain;
use crate::walking::WALK_DEG;

/// How wide and tall a way through may be, and how much rock one may go through, feet.
pub const WIDTHS: std::ops::RangeInclusive<f64> = 6.0..=32.0;
pub const HEIGHTS: std::ops::RangeInclusive<f64> = 8.0..=32.0;
pub const MOST_ROCK_FT: f64 = 96.0;
/// The shortest block between two caves: what's cleared at its ends still leaves the rock caves keep
/// between them.
const LEAST_FT: f64 = 28.0;
/// The shortest from a doorway.
const LEAST_FROM_DOOR_FT: f64 = 12.0;
/// How far out of a cave's wall an end stands, at least.
const OUT_FT: f64 = 2.0;
/// How far in front of an end and behind its face the rock's cleared, and past the way's sides.
const CLEAR_FRONT_FT: f64 = 12.0;
const CLEAR_BEHIND_FT: f64 = 4.0;
const CLEAR_SIDE_FT: f64 = 4.0;
/// And over it, as a cave's rock is smoothed down into its corners.
const CLEAR_OVER_FT: f64 = 5.0;
/// The room a character needs, and how far a floor may be from where you say, feet.
const ROOM_FT: i32 = 6;
const NEAR_FLOOR_FT: f64 = 12.0;
/// How far apart that's looked at, feet.
const COVER_STEP_FT: f64 = 2.0;
/// How near a doorway has to be to where you say one is, feet.
const NEAR_DOOR_FT: f64 = 24.0;
/// How far in front of an end you stand to go in.
const FRONT_FT: f64 = 3.0;
/// How near a floor in the open has to be to where you say, and to an open end's, feet.
const NEAR_STAND_FT: f64 = 2.0;

/// Where a join starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// In cave `net`, near its floor at `at`.
    Cave { net: String, at: [f64; 3] },
    /// At structure `id`'s doorway nearest `at`, or its only one into the ground.
    Door { id: String, at: Option<[f64; 3]> },
    /// In the open, on the ground, a slab or a structure's floor near `at`.
    Open { at: [f64; 3] },
}

/// Which way a join goes. One from a doorway goes straight out of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// Degrees, 0 toward +z and 90 toward +x.
    Yaw(f64),
    /// To the cave at a point.
    To([f64; 3]),
    Out,
}

/// How a join's way through is made.
#[derive(Debug, Clone, PartialEq)]
pub struct Make {
    pub width: f64,
    pub height: f64,
    pub style: Style,
    pub theme: Option<String>,
}

impl Default for Make {
    fn default() -> Make {
        Make {
            width: 12.0,
            height: 12.0,
            style: Style::Crack,
            theme: None,
        }
    }
}

/// The Land's joins, in its records' order.
pub(crate) fn joins(land: &Land) -> Vec<Join> {
    let read = |(_, r): (&str, &serde_json::Map<String, Value>)| serde_json::from_value(json!(r)).ok();
    land.records.of(KIND).filter_map(read).collect()
}

pub(crate) fn pieces(land: &Land) -> Vec<Arc<Piece>> {
    joins(land)
        .into_iter()
        .filter_map(Piece::of)
        .map(Arc::new)
        .collect()
}

/// Network `net`'s joins.
pub(crate) fn of_net(land: &Land, net: &str) -> Vec<Join> {
    let mut all = joins(land);
    all.retain(|j| j.nets().any(|n| n == net));
    all
}

/// The join operation `op` names by its `id`, or None where it names none.
pub(crate) fn named(land: &Land, op: &Value) -> Option<Join> {
    let id = op["id"].as_str()?;
    serde_json::from_value(json!(land.records.get(KIND, id)?)).ok()
}

/// The columns `piece`'s block is in, as rock.
pub(crate) fn block(piece: &Piece) -> Cuts {
    let mut out = Cuts::new();
    let b = piece.bounds().map(|v| (v / 4.0).floor() as i32);
    for j in b[2]..=b[5] {
        for i in b[0]..=b[3] {
            if let Some([low, high]) = piece.block_at(f64::from(i * 4 + 2), f64::from(j * 4 + 2)) {
                let air = Air {
                    lo: low.floor() as i32,
                    hi: high.ceil() as i32,
                    open: false,
                };
                out.insert((i * 4, j * 4), vec![air]);
            }
        }
    }
    out
}

/// Takes out of `cols` the air a block's in, and what's over the block, where nobody goes.
pub(crate) fn without_blocks<'a>(cols: &mut Cuts, pieces: impl Iterator<Item = &'a Arc<Piece>>) {
    for piece in pieces {
        for (key, rock) in block(piece) {
            if let Some(col) = cols.get_mut(&key) {
                col.retain(|a| rock.iter().all(|r| a.hi <= r.lo || a.lo >= r.hi));
            }
        }
    }
}

/// The air of a column of `cols` at (x, z) whose floor's nearest `y`, with room to stand.
pub(crate) fn floor_near(cols: &Cuts, x: f64, z: f64, y: f64) -> Option<Air> {
    let key = ((x / 4.0).floor() as i32 * 4, (z / 4.0).floor() as i32 * 4);
    let room = cols.get(&key)?.iter().filter(|a| a.hi - a.lo >= ROOM_FT);
    let off = |a: &Air| (f64::from(a.lo) - y).abs();
    room.min_by(|a, b| off(a).total_cmp(&off(b))).copied()
}

/// Where to stand in front of end `n` of `join`, on its floor.
pub(crate) fn front(join: &Join, n: usize) -> [f64; 3] {
    let (at, other) = (join.ends[n].at, join.ends[1 - n].at);
    let (dx, dz) = (at[0] - other[0], at[2] - other[2]);
    let far = dx.hypot(dz).max(1e-9);
    [at[0] + dx / far * FRONT_FT, at[1], at[2] + dz / far * FRONT_FT]
}

/// Doorways of the structures placed in `t`, or only structure `id`'s, with their structures' ids.
fn doorways(t: &Terrain, id: Option<&str>) -> Vec<(String, Doorway)> {
    let all = t
        .structures()
        .into_iter()
        .filter(|(p, _)| id.is_none_or(|id| p.id == id));
    all.flat_map(|(p, plan)| {
        let placed = place(Arc::new(prepare(&plan)), p.at, p.turn);
        let doors = placed.doorways().into_iter();
        doors.map(move |d| (p.id.clone(), d)).collect::<Vec<_>>()
    })
    .collect()
}

/// The doorways that open into the ground, as a cellar's do, with their structures' ids, or only
/// structure `id`'s.
pub fn buried_doorways(t: &Terrain, id: Option<&str>) -> Vec<(String, Doorway)> {
    let mut all = doorways(t, id);
    all.retain(|(_, d)| {
        let [x, y, z] = d.at;
        let over = t.height_at(x + d.out[0] * OUT_FT, z + d.out[1] * OUT_FT);
        over.is_some_and(|h| h > y + *HEIGHTS.start())
    });
    all
}

fn fine(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

/// Lays a join `id` from `start` the way it's to go, made as `make` says.
pub fn lay(land: &Land, t: &Terrain, id: &str, start: &Start, way: Way, make: &Make) -> Result<Join, String> {
    let heading = |at: &[f64; 3]| -> Result<[f64; 2], String> {
        match way {
            Way::Yaw(yaw) => {
                let (s, c) = yaw.to_radians().sin_cos();
                Ok([s, c])
            }
            Way::To(to) => {
                let (dx, dz) = (to[0] - at[0], to[2] - at[2]);
                let far = dx.hypot(dz);
                if far < 1.0 {
                    return Err("give a point in the other cave, away from this one".into());
                }
                Ok([dx / far, dz / far])
            }
            Way::Out => Err("give to, a point in the other cave, or yaw".into()),
        }
    };
    let (from, into, [dx, dz]) = match start {
        Start::Open { at } => {
            let way = heading(at)?;
            let off = |h: &f64| (h - at[1]).abs();
            let stands = t.stands_at(at[0], at[2]);
            let y = stands
                .iter()
                .copied()
                .filter(|h| off(h) <= NEAR_STAND_FT)
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .ok_or("there's no ground, slab or floor to stand on there")?;
            ([at[0], y, at[2]], Into::Open(true), way)
        }
        Start::Cave { net, at } => {
            let way = heading(at)?;
            let air = land.caves.get(net).ok_or_else(|| format!("no cave {net}"))?;
            let here = floor_near(&unpack(&air.voxels), at[0], at[2], at[1])
                .filter(|a| (f64::from(a.lo) - at[1]).abs() <= NEAR_FLOOR_FT)
                .ok_or_else(|| format!("{net} has no floor there"))?;
            let at = [at[0], f64::from(here.lo), at[2]];
            (at, Into::Net(net.clone()), way)
        }
        Start::Door { id, at } => {
            let doors = buried_doorways(t, Some(id)).into_iter();
            let doors: Vec<_> = doors.map(|(_, d)| d).collect();
            let d = match at {
                Some(at) => {
                    let off = |d: &Doorway| {
                        let [x, y, z] = [0, 1, 2].map(|k| d.at[k] - at[k]);
                        x.hypot(y).hypot(z)
                    };
                    let nearest = doors.into_iter().min_by(|a, b| off(a).total_cmp(&off(b)));
                    nearest.filter(|d| off(d) <= NEAR_DOOR_FT)
                }
                None if doors.len() > 1 => {
                    return Err(format!("{id} has several doorways into the ground: give at"));
                }
                None => doors.into_iter().next(),
            }
            .ok_or_else(|| format!("{id} has no doorway into the ground there"))?;
            let at = [
                d.at[0] - d.out[0] * INTO_DOOR_FT,
                d.at[1],
                d.at[2] - d.out[1] * INTO_DOOR_FT,
            ];
            (at, Into::Structure(id.clone()), d.out)
        }
    };
    let on = |s: f64| [from[0] + dx * s, from[2] + dz * s];
    let cave = |net: &str| unpack(&land.caves.get(net).expect("a listed cave").voxels);

    // On over the cave's own floor to its last wall this way.
    let (mut wall, mut floor) = (0.0, from[1]);
    let own = match &into {
        Into::Net(net) => Some(cave(net)),
        Into::Structure(_) | Into::Open(_) => None,
    };
    let wanted = match way {
        Way::To(to) => {
            let there = |net: &&str| {
                let found = floor_near(&cave(net), to[0], to[2], to[1]);
                found.is_some_and(|a| (f64::from(a.lo) - to[1]).abs() <= NEAR_FLOOR_FT)
            };
            let mut nets = land.caves.nets().filter(|n| into != Into::Net(n.to_string()));
            Some(
                nets.find(there)
                    .ok_or("there's no other cave's floor at to")?
                    .to_string(),
            )
        }
        _ => None,
    };
    let others: Vec<(&str, Cuts)> = land
        .caves
        .nets()
        .filter(|n| into != Into::Net(n.to_string()))
        .filter(|n| wanted.as_deref().is_none_or(|w| w == *n))
        .map(|n| (n, cave(n)))
        .collect();
    let climb = WALK_DEG.to_radians().tan();
    let mut found = None;
    let mut s = 0.0;
    while s - wall <= MOST_ROCK_FT {
        let [x, z] = on(s);
        if let Some(own) = &own
            && let Some(air) = floor_near(own, x, z, floor)
            && (f64::from(air.lo) - floor).abs() <= 4.0
        {
            (wall, floor) = (s, f64::from(air.lo));
        } else {
            let reach = (s - wall).max(LEAST_FROM_DOOR_FT) * climb;
            let beyond = others.iter().filter_map(|(net, cols)| {
                let air = floor_near(cols, x, z, floor)?;
                let off = (f64::from(air.lo) - floor).abs();
                (off <= reach).then_some((off, *net, air))
            });
            if let Some((_, net, air)) = beyond.min_by(|a, b| a.0.total_cmp(&b.0)) {
                found = Some((s, net.to_string(), f64::from(air.lo)));
                break;
            }
        }
        s += 1.0;
    }
    let Some((far, net, there)) = found else {
        let to = wanted.map_or("another cave".into(), |w| format!("cave {w}"));
        return Err(format!(
            "there's no way to {to} straight on within {MOST_ROCK_FT} ft and no steeper than {WALK_DEG}°; run a passage nearer first"
        ));
    };
    let rock = far - wall;
    let (a, b) = match &into {
        Into::Net(_) => {
            let out = ((LEAST_FT - rock) / 2.0).max(OUT_FT);
            (wall - out, far + out)
        }
        Into::Structure(_) | Into::Open(_) => (0.0, (far + OUT_FT).max(LEAST_FROM_DOOR_FT)),
    };
    let level = |cols: &Cuts, s: f64, y: f64| {
        let [x, z] = on(s);
        floor_near(cols, x, z, y)
            .map(|a| f64::from(a.lo))
            .filter(|h| (h - y).abs() <= 8.0)
            .unwrap_or(y)
    };
    let near = own.as_ref().map_or(floor, |own| level(own, a, floor));
    let end = level(&cave(&net), b, there);
    let point = |s: f64, y: f64| {
        let [x, z] = on(s);
        [x, y, z].map(fine)
    };
    Ok(Join {
        id: id.into(),
        ends: [
            End {
                into,
                at: point(a, near),
            },
            End {
                into: Into::Net(net),
                at: point(b, end),
            },
        ],
        width: make.width,
        height: make.height,
        style: make.style,
        theme: make.theme.clone(),
    })
}

/// What's cleared in front of end `n` of `join`, or why there's no room.
fn cleared(t: &Terrain, join: &Join, n: usize) -> Result<Cuts, String> {
    let at = join.ends[n].at;
    let front = front(join, n);
    let way = [(front[0] - at[0]) / FRONT_FT, (front[2] - at[2]) / FRONT_FT];
    let (lo, hi) = (
        snap(at[1]),
        ((at[1] + join.height + CLEAR_OVER_FT) / 4.0).ceil() as i32 * 4,
    );
    let reach = CLEAR_FRONT_FT + join.width;
    let mut out = Cuts::new();
    let range = |v: f64| ((v - reach) / 4.0).floor() as i32..=((v + reach) / 4.0).ceil() as i32;
    for i in range(at[0]) {
        for j in range(at[2]) {
            let (x, z) = (f64::from(i * 4 + 2), f64::from(j * 4 + 2));
            let (dx, dz) = (x - at[0], z - at[2]);
            let (along, side) = (dx * way[0] + dz * way[1], dx * way[1] - dz * way[0]);
            if !(-CLEAR_BEHIND_FT..=CLEAR_FRONT_FT).contains(&along)
                || side.abs() > join.width / 2.0 + CLEAR_SIDE_FT
            {
                continue;
            }
            if t.height_at(x, z)
                .is_none_or(|ground| ground < f64::from(hi) + 4.0)
            {
                return Err("it needs more ground over its end".into());
            }
            insert(
                out.entry((i * 4, j * 4)).or_default(),
                Air { lo, hi, open: false },
            );
        }
    }
    Ok(out)
}

/// What `join` clears in each cave it opens into, by the caves' names, or why it can't go there.
pub(crate) fn fits(land: &Land, t: &Terrain, join: &Join) -> Result<Vec<(String, Cuts)>, String> {
    if !WIDTHS.contains(&join.width) || !HEIGHTS.contains(&join.height) {
        return Err(format!(
            "a join is {}-{} ft wide and {}-{} ft tall",
            WIDTHS.start(),
            WIDTHS.end(),
            HEIGHTS.start(),
            HEIGHTS.end()
        ));
    }
    let piece = Piece::of(join.clone()).ok_or("its ends are in one place")?;
    if piece.slope() > WALK_DEG.to_radians().tan() {
        return Err(format!("it's steeper than {WALK_DEG}°"));
    }
    let rock = block(&piece);
    let piece = piece.laid_bare(|x, z| t.height_at(x, z));
    for [x, top, z] in piece.top(COVER_STEP_FT) {
        // By an open end it may stand bare of the ground, which gives way round it.
        if piece.bare_at(x, z) {
            continue;
        }
        let ground = t.height_at(x, z).ok_or("no ground over it")?;
        let short = top + COVER_FT - ground;
        if short > 1e-6 {
            return Err(format!("it needs {} ft more ground over it", short.ceil()));
        }
    }
    let nets: Vec<&str> = join.nets().collect();
    clear_of(land, &nets, &rock)?;
    for other in pieces(land) {
        let same = other.join.id == join.id;
        let meets = |(key, col): (&(i32, i32), &Vec<Air>)| {
            let here = rock.get(key).into_iter().flatten();
            here.into_iter()
                .any(|a| col.iter().any(|b| a.lo < b.hi && b.lo < a.hi))
        };
        if !same && block(&other).iter().any(meets) {
            return Err(format!("it runs into join {}", other.join.id));
        }
    }
    let mut out = Vec::new();
    for (n, end) in join.ends.iter().enumerate() {
        let Into::Net(net) = &end.into else { continue };
        let cuts = cleared(t, join, n)?;
        let mut mine = air_of(land, net);
        // Only what it opens counts, not the cave that's there.
        let opened = crate::cave_brush::less(&cuts, &mine);
        for other in nets.iter().filter(|n| *n != net) {
            if near_by(&air_of(land, other), &opened) {
                return Err(format!(
                    "clearing its end in {net} would come within 12 ft of {other}; start it somewhere the rock's thicker"
                ));
            }
        }
        clear_of(land, &nets, &opened)?;
        open(&mut mine, cuts);
        out.push((net.clone(), mine));
    }
    Ok(out)
}

/// What's wrong with `join` in the Land as it stands, or None where you can walk through it.
pub(crate) fn broken(land: &Land, t: &Terrain, join: &Join) -> Option<String> {
    for (n, end) in join.ends.iter().enumerate() {
        match &end.into {
            Into::Net(net) => {
                if land.caves.get(net).is_none() {
                    return Some(format!("there's no cave {net} for it to open into"));
                }
                let [x, y, z] = front(join, n);
                let found = floor_near(&air_of(land, net), x, z, y);
                if found.is_none_or(|a| (f64::from(a.lo) - y).abs() > 2.0) {
                    return Some(format!("its end in {net} opens onto rock, or over a drop"));
                }
            }
            Into::Open(_) => {
                let [x, y, z] = front(join, n);
                if !t.stands_at(x, z).iter().any(|h| (h - y).abs() <= NEAR_STAND_FT) {
                    return Some("its open end opens onto nothing to stand on".into());
                }
            }
            Into::Structure(id) => {
                let meets = |(_, d): &(String, Doorway)| {
                    let [x, y, z] = [0, 1, 2].map(|k| d.at[k] - end.at[k]);
                    x.hypot(z) < 2.0 && y.abs() < 1.0
                };
                if !doorways(t, Some(id)).iter().any(meets) {
                    return Some(format!("its end isn't at a doorway of {id}"));
                }
            }
        }
    }
    None
}

fn make_of(op: &Value, was: Make) -> Result<Make, String> {
    let style = match op.get("style") {
        None => was.style,
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|_| "a join's style is crack, arch or timbered")?
        }
    };
    let theme = match op.get("theme") {
        None => was.theme,
        Some(Value::Null) => None,
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        _ => return Err("give theme, a cave theme's name, or null for its style's own look".into()),
    };
    Ok(Make {
        width: number(op, "width", was.width)?,
        height: number(op, "height", was.height)?,
        style,
        theme,
    })
}

/// What a `caveJoin` operation asks for, but its id.
pub(crate) fn asked(op: &Value) -> Result<(Start, Way, Make), String> {
    let at = op.get("at").map(coord).transpose()?;
    let open = match op.get("open") {
        None => false,
        Some(Value::Bool(true)) => true,
        _ => return Err("give open true, or leave it out".into()),
    };
    let start = match (op["net"].as_str(), op["structure"].as_str(), open) {
        (Some(net), None, false) => Start::Cave {
            net: net.into(),
            at: at.ok_or("give at, [x, y, z] near the cave's floor")?,
        },
        (None, Some(id), false) => Start::Door { id: id.into(), at },
        (None, None, true) => Start::Open {
            at: at.ok_or("give at, [x, y, z] on the ground, a slab or a floor")?,
        },
        _ => {
            return Err(
                "give net, the cave it starts in, structure, the building, or open true, for the open".into(),
            );
        }
    };
    let way = match (op.get("to"), op["yaw"].as_f64()) {
        (Some(to), None) => Way::To(coord(to)?),
        (None, Some(yaw)) => Way::Yaw(yaw),
        (None, None) => Way::Out,
        _ => return Err("give to or yaw, not both".into()),
    };
    if matches!(start, Start::Door { .. }) && matches!(way, Way::Yaw(_)) {
        return Err("a join from a doorway goes straight out of it: leave out yaw".into());
    }
    Ok((start, way, make_of(op, Make::default())?))
}

impl Dig<'_> {
    /// Keeps `join`, and clears the rock at its ends.
    pub(crate) fn keep_join(&mut self, t: &Terrain, join: &Join) -> Result<(), String> {
        for (net, cols) in fits(self.land, t, join)? {
            if cols != air_of(self.land, &net) {
                self.air(&net, cols)?;
            }
        }
        let Value::Object(r) = json!(join) else {
            unreachable!("a join is an object")
        };
        self.row(KIND, &join.id, Some(r))
    }

    pub(crate) fn join(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(
            op,
            &[
                "id",
                "net",
                "structure",
                "open",
                "at",
                "to",
                "yaw",
                "width",
                "height",
                "style",
                "theme",
            ],
        )?;
        let id = match op.get("id") {
            None => next_id(self.land),
            Some(id) => {
                let id = id.as_str().unwrap_or_default();
                let number = id.strip_prefix('j').unwrap_or_default();
                if number.is_empty()
                    || !number.bytes().all(|c| c.is_ascii_digit())
                    || self.land.records.get(KIND, id).is_some()
                {
                    return Err("give an unused join id like j1".into());
                }
                id.to_string()
            }
        };
        let (start, way, make) = asked(op)?;
        let join = lay(self.land, t, &id, &start, way, &make)?;
        self.keep_join(t, &join)?;
        Ok(json!({"joined": id, "ends": join.ends}))
    }

    /// Changes a join's size and look where it stands.
    pub(crate) fn set_join(&mut self, t: &Terrain, op: &Value) -> Result<Value, String> {
        only(op, &["id", "fields"])?;
        let mut join = named(self.land, op).ok_or("give a join's id")?;
        let fields = op["fields"].as_object().ok_or("give fields to change")?;
        if let Some(k) = fields
            .keys()
            .find(|k| !["width", "height", "style", "theme"].contains(&k.as_str()))
        {
            return Err(format!(
                "a join has no {k} to change; take it away and place it again"
            ));
        }
        let was = Make {
            width: join.width,
            height: join.height,
            style: join.style,
            theme: join.theme,
        };
        let now = make_of(&op["fields"], was)?;
        (join.width, join.height, join.style, join.theme) = (now.width, now.height, now.style, now.theme);
        self.keep_join(t, &join)?;
        Ok(json!({"changed": join.id}))
    }

    pub(crate) fn remove_join(&mut self, op: &Value) -> Result<Value, String> {
        only(op, &["id"])?;
        let join = named(self.land, op).ok_or("no such join")?;
        self.row(KIND, &join.id, None)?;
        Ok(json!({"removed": join.id, "nets": join.nets().collect::<Vec<_>>()}))
    }

    /// Takes away network `net`'s joins: their ids.
    pub(crate) fn remove_joins_to(&mut self, net: &str) -> Result<Vec<String>, String> {
        let gone: Vec<String> = of_net(self.land, net).into_iter().map(|j| j.id).collect();
        for id in &gone {
            self.row(KIND, id, None)?;
        }
        Ok(gone)
    }

    /// Has network `net`'s joins name it `to`: their ids.
    pub(crate) fn rename_in_joins(&mut self, net: &str, to: &str) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        for mut join in of_net(self.land, net) {
            for end in &mut join.ends {
                if end.into == Into::Net(net.into()) {
                    end.into = Into::Net(to.into());
                }
            }
            let Value::Object(r) = json!(join) else {
                unreachable!("a join is an object")
            };
            self.row(KIND, &join.id, Some(r))?;
            ids.push(join.id);
        }
        Ok(ids)
    }

    /// Lays network `net`'s joins again, now it's moved `by`: those that still reach, and those taken
    /// away as they don't, each with why.
    pub(crate) fn move_joins(
        &mut self,
        t: &Terrain,
        net: &str,
        by: [f64; 3],
    ) -> Result<(Vec<String>, Vec<Value>), String> {
        let was = of_net(self.land, net);
        for join in &was {
            self.row(KIND, &join.id, None)?;
        }
        let (mut kept, mut gone) = (Vec::new(), Vec::new());
        for join in was {
            let place = |n: usize| {
                let at = front(&join, n);
                match &join.ends[n].into {
                    Into::Net(of) if of == net => std::array::from_fn(|k| at[k] + by[k]),
                    _ => at,
                }
            };
            let (start, way) = match &join.ends[0].into {
                Into::Net(of) => {
                    let cave = Start::Cave {
                        net: of.clone(),
                        at: place(0),
                    };
                    (cave, Way::To(place(1)))
                }
                Into::Structure(id) => {
                    let door = Start::Door {
                        id: id.clone(),
                        at: Some(join.ends[0].at),
                    };
                    (door, Way::Out)
                }
                Into::Open(_) => {
                    let start = Start::Open { at: join.ends[0].at };
                    (start, Way::To(place(1)))
                }
            };
            let make = Make {
                width: join.width,
                height: join.height,
                style: join.style,
                theme: join.theme.clone(),
            };
            let laid = lay(self.land, t, &join.id, &start, way, &make);
            match laid.and_then(|now| self.keep_join(t, &now)) {
                Ok(()) => kept.push(join.id),
                Err(why) => gone.push(json!({"id": join.id, "why": why})),
            }
        }
        Ok((kept, gone))
    }
}

pub(crate) fn next_id(land: &Land) -> String {
    let free = |id: &String| land.records.get(KIND, id).is_none();
    (1..).map(|n| format!("j{n}")).find(free).expect("a free id")
}

impl Editing {
    /// The Land's joins.
    pub fn cave_joins(&self) -> Vec<Join> {
        joins(&self.package.lands[&self.land])
    }

    /// The join a `caveJoin` operation would lay, changing nothing, and why it can't go there.
    pub fn join_preview(&self, op: &Value) -> Result<(Join, Option<String>), String> {
        let land = &self.package.lands[&self.land];
        let (start, way, make) = asked(op)?;
        let join = lay(land, &self.terrain, &next_id(land), &start, way, &make)?;
        let problem = fits(land, &self.terrain, &join).err();
        Ok((join, problem))
    }

    /// The joins you can't walk through.
    pub(crate) fn joins_not_ready(&self) -> Vec<Found> {
        let land = &self.package.lands[&self.land];
        let wrong = |j: Join| {
            let say = broken(land, &self.terrain, &j)?;
            let [a, b] = [j.ends[0].at, j.ends[1].at];
            Some(Found {
                kind: "cave-join",
                id: j.id.clone(),
                name: format!("join {}", j.id),
                why: "broken".into(),
                say,
                fixes: vec!["take it away and place it again, or clear the rock in front of it".into()],
                at: Some([(a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0]),
                spots: vec![a, b],
                ..Found::default()
            })
        };
        joins(land).into_iter().filter_map(wrong).collect()
    }
}

#[cfg(test)]
#[path = "cave_joins_tests.rs"]
pub(crate) mod tests;
