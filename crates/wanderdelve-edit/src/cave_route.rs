//! Finds the way a cave passage goes between two spots through the rock, after the old editor's
//! `cavePath.js`: an A* search over floors 8 ft across and 4 ft up and the way the passage heads
//! there. Its moves turn no tighter than about the passage's width and climb no steeper than its
//! style lets it.
use crate::cave_ops::Point;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
};

pub(crate) const CELL: f64 = 8.;
pub(crate) const LAYER: f64 = 4.;

/// A passage's look: how it bends, how steeply it climbs and how big it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// 40-48 ft wide, in S-curves.
    #[default]
    Winding,
    /// 56-72 ft wide.
    Wide,
    /// 8-10 ft wide, a tight spot to pass, best no more than 64 ft long.
    Squeeze,
    /// Climbing straight at it, at up to 1 in 2.
    Ramped,
    /// A mine's drift, square-cut and gently inclined.
    Hewn,
}
impl Style {
    pub const ALL: [Style; 5] = [
        Style::Winding,
        Style::Wide,
        Style::Squeeze,
        Style::Ramped,
        Style::Hewn,
    ];
    /// How steeply it climbs at most, rise over run.
    pub(crate) fn grade(self) -> f64 {
        match self {
            Style::Winding | Style::Squeeze => 0.36,
            Style::Wide => 0.26,
            Style::Ramped => 0.5,
            Style::Hewn => 0.25,
        }
    }
    /// What each foot climbed costs, in feet of passage.
    fn climb(self) -> f64 {
        match self {
            Style::Winding | Style::Squeeze | Style::Hewn => 2.,
            Style::Wide => 3.,
            Style::Ramped => 0.5,
        }
    }
    /// How many cells a turn of 45° runs on in its new heading.
    fn turn(self) -> i32 {
        match self {
            Style::Squeeze => 2,
            Style::Wide => 4,
            _ => 3,
        }
    }
}

/// The eight ways a passage heads, round from +x.
const HEADINGS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const MARGIN: f64 = 128.; // how far round its ends a passage may wander, at least
const MARGIN_SHARE: f64 = 0.4; // and as a share of how far apart they are
const DEPTH: f64 = 64.; // how far under and over its ends it may go
const MOST_OPENED: usize = 2_000_000; // how many floors and headings it looks at before giving up

pub(crate) struct Way {
    /// The passage's floor, from one end to the other.
    pub points: Vec<Point>,
    /// Feet along it.
    pub length: f64,
}

type Spot = (i32, i32, i32);

struct Open {
    guess: f64,
    spot: Spot,
    heading: u8,
}
impl Open {
    /// What settles a tie, so a way is always the same one.
    fn order(&self) -> (i32, i32, i32, u8) {
        let (i, j, k) = self.spot;
        (k, j, i, self.heading)
    }
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .guess
            .total_cmp(&self.guess)
            .then_with(|| other.order().cmp(&self.order()))
    }
}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Open {}

struct Seen {
    cost: f64,
    back: Option<(Spot, u8)>,
    done: bool,
}

/// The way a passage of `style` goes from `from` to `to`, through floors where `free(x, y, z)`; None
/// where there's none. Its ends may be where it isn't free, as where it leaves a cavern.
pub(crate) fn route(from: Point, to: Point, style: Style, free: impl Fn(Point) -> bool) -> Option<Way> {
    let far = (to[0] - from[0]).hypot(to[2] - from[2]);
    let margin = MARGIN.max(far * MARGIN_SHARE);
    let low = |k: usize, by: f64, past: f64| ((from[k].min(to[k]) - past) / by).floor() * by;
    let (x0, y0, z0) = (low(0, CELL, margin), low(1, LAYER, DEPTH), low(2, CELL, margin));
    let many =
        |k: usize, by: f64, past: f64, low: f64| ((from[k].max(to[k]) + past - low) / by).ceil() as i32 + 1;
    let (w, h, layers) = (
        many(0, CELL, margin, x0),
        many(2, CELL, margin, z0),
        many(1, LAYER, DEPTH, y0),
    );
    let near = |v: f64| (v + 0.5).floor() as i32;
    let cell = |p: Point| {
        (
            near((p[0] - x0) / CELL),
            near((p[2] - z0) / CELL),
            near((p[1] - y0) / LAYER),
        )
    };
    let at = |(i, j, k): Spot| {
        [
            x0 + f64::from(i) * CELL,
            y0 + f64::from(k) * LAYER,
            z0 + f64::from(j) * CELL,
        ]
    };
    let within = |(i, j, k): Spot| i >= 0 && j >= 0 && k >= 0 && i < w && j < h && k < layers;
    let (start, goal) = (cell(from), cell(to));
    let mut known: HashMap<Spot, bool> = HashMap::new();
    let mut open_to =
        |s: Spot| s == start || s == goal || within(s) && *known.entry(s).or_insert_with(|| free(at(s)));
    let (grade, climb, turn) = (style.grade(), style.climb(), style.turn());
    // the least a way on can cost: it climbs at its steepest, and pays for the climb
    let least = |(i, j, k): Spot| {
        let across = f64::from(i - goal.0).hypot(f64::from(j - goal.1)) * CELL;
        let up = f64::from((k - goal.2).abs()) * LAYER;
        across.max(up / grade.min(LAYER / CELL)) + climb * up
    };
    let mut seen: HashMap<(Spot, u8), Seen> = HashMap::new();
    let mut open = BinaryHeap::new();
    for heading in 0..8 {
        seen.insert(
            (start, heading),
            Seen {
                cost: 0.,
                back: None,
                done: false,
            },
        );
        open.push(Open {
            guess: least(start),
            spot: start,
            heading,
        });
    }
    let mut reached = None;
    for _ in 0..MOST_OPENED {
        let Some(Open { spot, heading, .. }) = open.pop() else {
            break;
        };
        let here = seen.get_mut(&(spot, heading)).expect("opened");
        if std::mem::replace(&mut here.done, true) {
            continue;
        }
        let cost = here.cost;
        if spot == goal {
            reached = Some((spot, heading));
            break;
        }
        for (by, cells) in [(0, 1), (0, 2), (1, turn), (7, turn)] {
            let to = (heading + by) % 8;
            let (a, b) = HEADINGS[usize::from(to)];
            let length = f64::from(a).hypot(f64::from(b)) * f64::from(cells) * CELL;
            for dk in [0, 1, -1] {
                if dk != 0 && LAYER / length > grade + 1e-9 {
                    continue;
                }
                let next = (spot.0 + a * cells, spot.1 + b * cells, spot.2 + dk);
                let state = (next, to);
                let c = cost + length + climb * LAYER * f64::from(dk.abs());
                if seen.get(&state).is_some_and(|s| s.done || c >= s.cost) || !within(next) || !open_to(next)
                {
                    continue;
                }
                // the cells it goes through on the way, up or down by halfway
                let clear = (1..cells).all(|n| {
                    let k = if 2 * n < cells { spot.2 } else { next.2 };
                    open_to((spot.0 + a * n, spot.1 + b * n, k))
                });
                if !clear {
                    continue;
                }
                seen.insert(
                    state,
                    Seen {
                        cost: c,
                        back: Some((spot, heading)),
                        done: false,
                    },
                );
                open.push(Open {
                    guess: c + least(next),
                    spot: next,
                    heading: to,
                });
            }
        }
    }
    let mut points = vec![];
    let mut state = Some(reached?);
    while let Some(s) = state {
        points.push(at(s.0));
        state = seen[&s].back;
    }
    points.reverse();
    let last = points.len() - 1;
    points[0] = from;
    points[last] = to;
    let length = points
        .windows(2)
        .map(|p| {
            (p[1][0] - p[0][0])
                .hypot(p[1][1] - p[0][1])
                .hypot(p[1][2] - p[0][2])
        })
        .sum();
    Some(Way { points, length })
}
