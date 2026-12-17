//! Water that hangs in the air: a waterfall whose lip has no water meeting it or no ground under it,
//! and the edges of lakes and rivers that stand over a drop with nothing holding them. A zone's
//! review lists them (`review.rs`).

use std::collections::BTreeSet;

use wanderdelve_ground::{CELL_FT, KindEntry};
use wanderdelve_source::edit::SQUARE_CELLS;
use wanderdelve_source::placements::{CHUNK_FT, Placement};

use crate::Editing;
use crate::draft::{Cell, Draft, SEA, beside, cell_at, middle, square_of};
use crate::growing::Objects;
use crate::outlines::{bounds, inside};
use crate::ready::Found;

/// How far the water that feeds a fall can stand over or under its lip, feet.
const MEETS_FT: f64 = 4.0;
/// How far behind its lip that water can begin, and the ground under it, feet.
const BEHIND_FT: f64 = CELL_FT;
/// How far under its lip the ground behind it can be, feet: a river's deep at most there.
const UNDER_FT: f64 = 30.0;
/// How far over the ground an edge of water can stand, feet, before it shows as hanging.
const OVER_FT: f64 = 4.0;
/// How far before the back of a fall's lip its water can begin, feet: past the lip itself.
const PAST_FT: f64 = 2.0 * CELL_FT;
/// How far apart two edges can be and still be one thing wrong, in cells.
const ONE_CELLS: i64 = 4;

/// A fall as it stands.
struct Standing {
    name: String,
    foot: [f64; 2],
    /// The way it faces, out from its cliff.
    way: [f64; 2],
    /// Its lip's height, how far behind its foot the back of it is, and how far it reaches each
    /// side, feet.
    lip: f64,
    back: f64,
    side: f64,
}

/// How far behind its foot and how far to either side a kind's solid reaches, at scale 1.
fn reaches(entry: &KindEntry) -> Option<(f64, f64)> {
    let pieces = &entry.solid.as_ref()?.pieces;
    let back = pieces.iter().map(|p| p.size[2] / 2.0 - p.at[2]);
    let side = pieces.iter().map(|p| p.size[0] / 2.0 + p.at[0].abs());
    Some((back.reduce(f64::max)?, side.reduce(f64::max)?))
}

impl Standing {
    /// Placement `p` as a fall, or None where it's no whole fall or its kind has no solid.
    fn of(objects: &Objects, slug: &str, p: &Placement, ground: &Draft) -> Option<Standing> {
        let (of, id) = wanderdelve_source::names::split(slug, &p.kind);
        let kind = format!("{of}:{id}");
        if !objects.is_fall(&kind) {
            return None;
        }
        let scale = objects.scale_of(&kind, p);
        let (back, side) = reaches(objects.entry(&kind)?)?;
        let foot = [p.x(), p.z()];
        let (sin, cos) = p.turn.to_radians().sin_cos();
        let stands = p.y().or_else(|| ground.height_at(foot).map(|h| h + p.lift))?;
        Some(Standing {
            name: objects.name(&kind).to_string(),
            foot,
            way: [sin, cos],
            lip: stands + objects.height(&kind) * scale,
            back: back * scale,
            side: side * scale,
        })
    }

    /// The point `back` ft behind its foot.
    fn behind(&self, back: f64) -> [f64; 2] {
        [
            self.foot[0] - self.way[0] * back,
            self.foot[1] - self.way[1] * back,
        ]
    }

    /// Whether water's edge at `at`, `level` ft up, is where it pours over the lip.
    fn pours(&self, at: [f64; 2], level: f64) -> bool {
        let (x, z) = (at[0] - self.foot[0], at[1] - self.foot[1]);
        let back = -(x * self.way[0] + z * self.way[1]);
        let side = (x * self.way[1] - z * self.way[0]).abs();
        (level - self.lip).abs() <= MEETS_FT
            && back >= self.back - PAST_FT
            && back <= self.back + BEHIND_FT
            && side <= self.side + CELL_FT
    }

    /// What's wrong at its lip, if anything is: in a word, in a sentence, and what to do about it.
    fn wrong(&self, ground: &Draft) -> Option<(&'static str, String, &'static str)> {
        let steps = (BEHIND_FT / 2.0) as usize;
        let behind: Vec<[f64; 2]> = (0..=steps)
            .map(|n| self.behind(self.back + n as f64 * 2.0))
            .collect();
        let fed = behind.iter().any(|&at| {
            ground
                .wet(cell_at(at))
                .is_some_and(|w| (f64::from(w.level) / 4.0 - self.lip).abs() <= MEETS_FT)
        });
        let highest = behind
            .iter()
            .filter_map(|&at| ground.height_at(at))
            .fold(f64::MIN, f64::max);
        let lip = self.lip.round();
        if highest < self.lip - UNDER_FT {
            let say = format!(
                "its lip is at {lip} ft with nothing behind it: the ground there's {} ft",
                highest.round()
            );
            return Some((
                "hangs",
                say,
                "bring the cliff's edge out to its lip, or move it back to the cliff",
            ));
        }
        (!fed).then(|| {
            (
                "unfed",
                format!("no water meets its lip, at {lip} ft"),
                "bring the river to its lip, at its height",
            )
        })
    }
}

/// An edge of water over a drop: the cell of water, the edge's middle, and how far it stands over
/// the ground there, feet.
struct Edge {
    cell: Cell,
    at: [f64; 2],
    level: f64,
    over: f64,
}

/// The edges of `cell`'s water that stand more than OVER_FT over the ground, or the lower water,
/// beside them.
fn edges(ground: &Draft, cell: Cell) -> Vec<Edge> {
    let Some(water) = ground.wet(cell).filter(|w| w.kind != SEA) else {
        return Vec::new();
    };
    let level = f64::from(water.level) / 4.0;
    let here = middle(cell);
    beside(cell)
        .into_iter()
        .filter_map(|next| {
            // What stands between them: the ground along the side they share, or the next water.
            let [nw, ne, sw, se] = ground.corners(cell)?;
            let side = match (next.0 - cell.0, next.1 - cell.1) {
                (-1, _) => [nw, sw],
                (1, _) => [ne, se],
                (_, -1) => [nw, ne],
                _ => [sw, se],
            };
            let water = ground.wet(next).map_or(i32::MIN, |w| w.level);
            let top = f64::from(side[0].max(side[1]).max(water)) / 4.0;
            let there = middle(next);
            (level - top > OVER_FT).then(|| Edge {
                cell,
                at: [(here[0] + there[0]) / 2.0, (here[1] + there[1]) / 2.0],
                level,
                over: level - top,
            })
        })
        .collect()
}

/// `edges` in the groups that are near each other.
fn together(mut edges: Vec<Edge>) -> Vec<Vec<Edge>> {
    let mut groups = Vec::new();
    while let Some(first) = edges.pop() {
        let mut group = vec![first];
        let mut n = 0;
        while n < group.len() {
            let (x, z) = group[n].cell;
            let near = |e: &Edge| (e.cell.0 - x).abs() <= ONE_CELLS && (e.cell.1 - z).abs() <= ONE_CELLS;
            let (more, rest): (Vec<Edge>, Vec<Edge>) = edges.into_iter().partition(near);
            group.extend(more);
            edges = rest;
            n += 1;
        }
        groups.push(group);
    }
    groups
}

impl Editing {
    /// The water that hangs in the air within the outline `points`; nothing where the packages
    /// haven't been read, as its falls aren't known.
    pub fn hanging_water(&mut self, points: &[[f64; 2]]) -> Vec<Found> {
        let Ok(objects) = self.objects() else {
            return Vec::new();
        };
        let slug = self.slug().to_string();
        let [x0, z0, x1, z1] = bounds(points);
        let chunk = |v: f64| (v / CHUNK_FT).floor() as i32;
        let placed: Vec<Placement> = self.terrain().read_placed(|placed| {
            (chunk(z0) - 1..=chunk(z1) + 1)
                .flat_map(|cz| (chunk(x0) - 1..=chunk(x1) + 1).map(move |cx| (cx, cz)))
                .flat_map(|(cx, cz)| placed.chunk(cx, cz).to_vec())
                .collect()
        });
        self.terrain().read(|g| {
            let ground = Draft::new(g);
            let falls: Vec<Standing> = placed
                .iter()
                .filter_map(|p| Standing::of(&objects, &slug, p, &ground))
                .collect();
            let mut out: Vec<Found> = falls
                .iter()
                .filter(|f| inside(points, f.foot))
                .filter_map(|f| {
                    let (why, say, fix) = f.wrong(&ground)?;
                    let at = f.behind(f.back);
                    Some(Found {
                        kind: "fall",
                        name: f.name.clone(),
                        why: why.into(),
                        say,
                        fixes: vec![fix.into()],
                        at: Some(f.foot),
                        spots: vec![[at[0], f.lip, at[1]]],
                        ..Found::default()
                    })
                })
                .collect();
            let (low, _) = square_of(cell_at([x0, z0]));
            let (high, _) = square_of(cell_at([x1, z1]));
            let mut hanging = Vec::new();
            let squares = (low.1..=high.1).flat_map(|sz| (low.0..=high.0).map(move |sx| (sx, sz)));
            for square in squares {
                if matches!(ground.water(square).kind, 0 | SEA) {
                    continue;
                }
                for n in 0..SQUARE_CELLS * SQUARE_CELLS {
                    let cell = (
                        square.0 * SQUARE_CELLS + n % SQUARE_CELLS,
                        square.1 * SQUARE_CELLS + n / SQUARE_CELLS,
                    );
                    hanging.extend(
                        edges(&ground, cell).into_iter().filter(|e| {
                            inside(points, e.at) && !falls.iter().any(|f| f.pours(e.at, e.level))
                        }),
                    );
                }
            }
            out.extend(together(hanging).into_iter().map(|group| {
                let worst = group
                    .iter()
                    .max_by(|a, b| a.over.total_cmp(&b.over))
                    .expect("one");
                let cells: BTreeSet<Cell> = group.iter().map(|e| e.cell).collect();
                Found {
                    kind: "water",
                    name: "water".into(),
                    why: "over".into(),
                    say: format!(
                        "its edge stands up to {} ft over the ground, along {} ft",
                        worst.over.round(),
                        cells.len() as f64 * CELL_FT
                    ),
                    fixes: vec!["raise its bank, dry its edge, or put a fall where it drops".into()],
                    at: Some(worst.at),
                    spots: group.iter().map(|e| [e.at[0], e.level, e.at[1]]).collect(),
                    ..Found::default()
                }
            }));
            out
        })
    }
}
