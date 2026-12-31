//! A stretch of river: water at one level within reach of a line drawn downstream, running along it,
//! with its bed dug first if it's asked for; a port of the old browser editor's `riverOps.js` and
//! `riverTool.js`. A 64 ft square has one level, so a stretch stops at the edge of each square with
//! other water or the sea, where it meets the lake it leaves, the stretch below or the sea. A river's
//! made of stretches, each a little lower than the one before, and a fall can stand at a drop.

use serde::{Deserialize, Serialize};
use wanderdelve_ground::CELL_FT;
use wanderdelve_ground::plate::MAX_FLOW;

use crate::channel::Channel;
use crate::draft::{Draft, SEA, cell_at};
use crate::wetting::{Area, KINDS, Mask, Point, Wetting};

/// The number of the river kind of water.
pub const RIVER: u8 = 5;
pub const REACH_FT: f64 = 40.0;
pub const SPEED: f64 = 4.0;
/// The deepest a bed's dug under the ground, feet.
pub const MOST_CUT_FT: f64 = 40.0;
/// How far over the lowest ground within reach it stands where no level's given, feet.
pub const OVER_LOWEST_FT: f64 = 4.0;
/// How far past its reach, at its ends, the water it meets is looked for, feet.
const ENDS_FT: f64 = 64.0;
/// How far apart it's measured along its line, feet.
const ALONG_FT: f64 = 16.0;
/// The step its width's measured in, feet.
const ACROSS_FT: f64 = CELL_FT / 2.0;
/// The least drop a fall stands at, feet.
pub const LEAST_FALL_FT: f64 = 1.0;
/// How far past its last water the water at its foot is looked for, feet.
const LANDING_FT: f64 = 200.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct River {
    /// Down its middle, from upstream.
    pub points: Vec<Point>,
    /// How far from the line its water can be, feet.
    #[serde(default = "reach")]
    pub reach: f64,
    /// Its surface, feet; a little over the lowest ground within reach without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    /// How fast it runs in the middle, feet a second.
    #[serde(default = "speed")]
    pub speed: f64,
    /// Digs its bed along the line first, this far under its level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bed: Option<f64>,
    /// Where its water starts from; the lowest ground within reach without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Dries the river within reach in place of setting it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry: bool,
}

fn reach() -> f64 {
    REACH_FT
}

fn speed() -> f64 {
    SPEED
}

/// Water a stretch meets at an end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Meets {
    pub kind: &'static str,
    /// Feet.
    pub level: f64,
}

/// Where a fall stands at a stretch's foot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FallSpot {
    /// Where it lands, on the water below.
    pub at: Point,
    /// That water's level, feet.
    pub level: f64,
    /// The way the river runs there, degrees, as placed objects turn.
    pub turn: f64,
    /// How far it falls, feet.
    pub drop: f64,
    /// How far the stretch's water reaches across its foot, feet from its line to its left and to
    /// its right, looking downstream: its left is the way a placed object's -x points.
    pub across: [f64; 2],
}

/// How a stretch measures up, feet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measured {
    pub level: f64,
    /// The cells it wets.
    pub cells: usize,
    /// How wide it runs along its line, where it's wet.
    pub narrowest: Option<f64>,
    pub widest: Option<f64>,
    /// How much of its line has no water, and how much of that's before its first.
    pub dry: f64,
    pub starts_after: f64,
    /// The lake, pond or swamp it leaves, and the water it ends in; None where there's none there.
    pub head: Option<Meets>,
    pub foot: Option<Meets>,
    /// How far it stands over the water at its foot.
    pub drop: Option<f64>,
    /// How far under the ground its bed's dug at the most.
    pub cut: Option<f64>,
    pub fall: Option<FallSpot>,
}

impl River {
    /// Why it can't be run, if it can't.
    pub fn check(&self) -> Result<(), String> {
        if !(CELL_FT..=400.0).contains(&self.reach) {
            return Err("give a reach from 8 to 400 ft, how far from its line its water can be".into());
        }
        Area::Line(&self.points, self.reach).check()?;
        if self.points.windows(2).all(|w| w[0] == w[1]) {
            return Err("a line needs 2 points or more, apart from each other".into());
        }
        if self.level.is_some_and(|l| !l.is_finite()) {
            return Err("give the water's level in feet".into());
        }
        if !(self.speed > 0.0 && self.speed <= MAX_FLOW) {
            return Err(format!("give a speed over 0 and at most {MAX_FLOW} ft a second"));
        }
        if self.bed.is_some_and(|b| !(b > 0.0 && b <= 20.0)) {
            return Err("give a bed over 0 and at most 20 ft deep".into());
        }
        if self.dry && (self.bed.is_some() || self.level.is_some()) {
            return Err("a river to dry takes no level or bed".into());
        }
        Ok(())
    }

    /// The level it stands at on `draft`, quarter feet.
    fn stands(&self, draft: &Draft) -> Result<i32, String> {
        if let Some(level) = self.level {
            return Ok((level * 4.0).round() as i32);
        }
        let cells = Area::Line(&self.points, self.reach).cells();
        let low = cells.cells().filter_map(|c| draft.lowest(c)).min();
        let low = low.ok_or("there's no ground along the line")?;
        Ok(low + (OVER_LOWEST_FT * 4.0) as i32)
    }

    fn wetting<'a>(&'a self, level: Option<i32>, arrows: &'a [Vec<Point>]) -> Wetting<'a> {
        Wetting {
            area: Area::Line(&self.points, self.reach),
            level,
            kind: RIVER,
            at: self.at,
            arrows,
            speed: self.speed,
            keep: false,
            yields: true,
        }
    }

    /// The bed it digs at `level`, quarter feet.
    fn channel(&self, draft: &Draft, level: i32) -> Option<Channel> {
        let floor = f64::from(level) / 4.0 - self.bed?;
        Some(Channel::level(draft, &self.points, floor))
    }

    /// Digs its bed and sets its water on `draft`, or dries it.
    pub fn set(&self, draft: &mut Draft) -> Result<(), String> {
        self.check()?;
        if self.dry {
            self.wetting(None, &[]).set(draft)?;
            return Ok(());
        }
        let level = self.stands(draft)?;
        if let Some(bed) = self.channel(draft, level) {
            bed.check(MOST_CUT_FT)?;
            bed.dig(draft, self.reach);
        }
        let arrows = [self.points.clone()];
        self.wetting(Some(level), &arrows).set(draft)?;
        // Once its water's in, which keeps the sea from running up its bed.
        draft.settle_sea();
        Ok(())
    }

    /// How it measures up once it's set on `draft`, which is left as it was but for its bed.
    pub fn measure(&self, draft: &mut Draft) -> Result<Measured, String> {
        self.check()?;
        if self.dry {
            return Err("there's nothing to measure of a river to dry".into());
        }
        let level = self.stands(draft)?;
        let bed = self.channel(draft, level);
        let cut = bed.as_ref().and_then(Channel::deepest).map(|s| s.cut.max(0.0));
        if let Some(bed) = bed {
            bed.check(MOST_CUT_FT)?;
            bed.dig(draft, self.reach);
        }
        let wet = self.wetting(Some(level), &[]).plan(draft)?.wet;
        let feet = f64::from(level) / 4.0;
        let (mut narrowest, mut widest) = (None::<f64>, None::<f64>);
        let (mut dry, mut starts_after, mut begun) = (0.0, 0.0, false);
        for w in self.points.windows(2) {
            let length = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if length == 0.0 {
                continue;
            }
            let way = [(w[1][0] - w[0][0]) / length, (w[1][1] - w[0][1]) / length];
            for n in 0..(length / ALONG_FT).ceil() as usize {
                let t = n as f64 * ALONG_FT;
                let at = [w[0][0] + way[0] * t, w[0][1] + way[1] * t];
                let step = ALONG_FT.min(length - t);
                if !wet.has(cell_at(at)) {
                    dry += step;
                    starts_after += if begun { 0.0 } else { step };
                    continue;
                }
                begun = true;
                let mut across = ACROSS_FT;
                for side in [1.0, -1.0] {
                    let mut s = ACROSS_FT;
                    while s <= 2.0 * self.reach
                        && wet.has(cell_at([at[0] - way[1] * s * side, at[1] + way[0] * s * side]))
                    {
                        across += ACROSS_FT;
                        s += ACROSS_FT;
                    }
                }
                narrowest = Some(narrowest.map_or(across, |v| v.min(across)));
                widest = Some(widest.map_or(across, |v| v.max(across)));
            }
        }
        let head = self.meets(draft, &wet, self.points[0], &[2, 3, 4]);
        let foot = self.meets(
            draft,
            &wet,
            self.points[self.points.len() - 1],
            &[SEA, 2, 3, 4, 5],
        );
        let drop = foot.map(|f| feet - f.level);
        let fall = match (foot, drop) {
            (Some(foot), Some(drop)) if drop >= LEAST_FALL_FT => {
                self.landing(draft, &wet).map(|(at, turn, across)| FallSpot {
                    at,
                    level: foot.level,
                    turn,
                    drop,
                    across,
                })
            }
            _ => None,
        };
        Ok(Measured {
            level: feet,
            cells: wet.count(),
            narrowest,
            widest,
            dry,
            starts_after,
            head,
            foot,
            drop,
            cut,
            fall,
        })
    }

    /// The water nearest `end` of one of `kinds`, past its own.
    fn meets(&self, draft: &Draft, wet: &Mask, end: Point, kinds: &[u8]) -> Option<Meets> {
        let near = Area::Circle(end, self.reach + ENDS_FT).cells();
        let along = Area::Line(&self.points, self.reach).cells();
        near.cells()
            .filter(|&c| !wet.has(c))
            .filter_map(|c| {
                let w = draft.wet(c).filter(|w| kinds.contains(&w.kind))?;
                // Its own water, as it's already set.
                let own = w.kind == RIVER && along.has(c);
                let m = crate::draft::middle(c);
                (!own).then(|| ((m[0] - end[0]).hypot(m[1] - end[1]), w))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, w)| Meets {
                kind: KINDS[usize::from(w.kind)],
                level: f64::from(w.level) / 4.0,
            })
    }

    /// Where a fall lands at its foot, on the water past its last, or a cell past that, the way it
    /// runs there, and how far its water reaches to its left and right there.
    fn landing(&self, draft: &Draft, wet: &Mask) -> Option<(Point, f64, [f64; 2])> {
        for w in self.points.windows(2).rev() {
            let length = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if length == 0.0 {
                continue;
            }
            let way = [(w[1][0] - w[0][0]) / length, (w[1][1] - w[0][1]) / length];
            let mut t = length;
            while t >= 0.0 {
                let last = [w[0][0] + way[0] * t, w[0][1] + way[1] * t];
                t -= ACROSS_FT;
                if !wet.has(cell_at(last)) {
                    continue;
                }
                let on = |s: f64| [last[0] + way[0] * s, last[1] + way[1] * s];
                let steps = (LANDING_FT / ACROSS_FT) as usize;
                let lands = (1..=steps).map(|n| n as f64 * ACROSS_FT).find(|&s| {
                    let cell = cell_at(on(s));
                    !wet.has(cell) && draft.wet(cell).is_some()
                });
                let turn = way[0].atan2(way[1]).to_degrees();
                // A placed object's +x, turned as the fall is.
                let side = [way[1], -way[0]];
                let reach = |sign: f64| {
                    let mut s = 0.0;
                    while s < 2.0 * self.reach
                        && wet.has(cell_at([
                            last[0] + side[0] * (s + ACROSS_FT) * sign,
                            last[1] + side[1] * (s + ACROSS_FT) * sign,
                        ]))
                    {
                        s += ACROSS_FT;
                    }
                    s + ACROSS_FT / 2.0
                };
                let across = [reach(-1.0), reach(1.0)];
                return Some((on(lands.map_or(CELL_FT, |s| s + CELL_FT)), turn, across));
            }
        }
        None
    }
}
