//! The water tools' settings and what they make of the line or outline laid: a lake inside an
//! outline, a river or a channel along a line, shallows in an outline, pools scattered in a ring,
//! and water touched up by hand. The operations are `wanderdelve_edit`'s; what's here is which one
//! the settings ask for, and what's said of how it measures up.

use wanderdelve_edit::ops::{DIG_DEPTH_FT, DIG_MOST_FT, DIG_WIDTH_FT, Op};
use wanderdelve_edit::river::{LEAST_FALL_FT, Measured as RiverMeasured, REACH_FT, River, SPEED};
use wanderdelve_edit::water::{Kind, Lake};
use wanderdelve_edit::wetting::Measured;
use wanderdelve_edit::{pools, shallows};
use wanderdelve_source::placements::Placement;

use super::brush::Tool;
use super::polygon::Polygon;

/// The least a level slider runs over, feet, so flat ground has one too.
const LEAST_RANGE_FT: f64 = 8.0;
/// How far a drag goes before it sets which way water runs, feet.
const RUN_STEP_FT: f64 = 4.0;
const ACRE_SQ_FT: f64 = 43560.0;

/// What touching up water does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Touch {
    #[default]
    Wet,
    Dry,
    Run,
    Still,
}

impl Touch {
    pub const ALL: [Touch; 4] = [Touch::Wet, Touch::Dry, Touch::Run, Touch::Still];

    pub fn name(self) -> &'static str {
        match self {
            Touch::Wet => "Wet",
            Touch::Dry => "Dry",
            Touch::Run => "Make it run",
            Touch::Still => "Make it still",
        }
    }
}

/// The water tools' state. The line or outline is the tool's that's chosen, and the rest is kept
/// from one to the next.
#[derive(Clone, Debug)]
pub struct WaterTool {
    pub shape: Polygon,
    /// The points what's on the ground was worked out for.
    pub worked: Vec<[f64; 2]>,
    /// The surface, feet, the least and most it can be set to, and whether it's been set by hand,
    /// so it stays as the shape changes.
    pub level: f64,
    pub range: [f64; 2],
    pub level_set: bool,
    pub kind: Kind,
    /// The hollow a lake fills, if it's picked, and whether the next click picks it.
    pub hollow: Option<[f64; 2]>,
    pub picking: bool,
    pub reach: f64,
    pub speed: f64,
    pub digs_bed: bool,
    pub bed: f64,
    pub width: f64,
    pub depth: f64,
    pub shelf_width: f64,
    pub shelf_depth: f64,
    pub shelf_fade: f64,
    pub pools: u32,
    pub pool_size: f64,
    /// None for what suits the biome.
    pub pool_kind: Option<Kind>,
    pub seed: u32,
    pub touch: Touch,
    pub touch_radius: f64,
    pub touch_speed: f64,
    /// Where a touching drag last touched, and whether it's changed anything.
    touched: Option<[f64; 2]>,
    pub did: bool,
    /// What's said of it, and whether that's why it can't be.
    pub says: String,
    pub refused: bool,
    /// A river's line has no water to start in, or to end in.
    pub headless: bool,
    pub footless: bool,
    /// The shape of fall to place, and the fall as it would stand at the river's foot: one object,
    /// or a row of them for a fall that repeats across the river; none for no fall.
    pub fall_shape: Option<String>,
    pub fall: Vec<Placement>,
}

impl Default for WaterTool {
    fn default() -> WaterTool {
        WaterTool {
            shape: Polygon::default(),
            worked: Vec::new(),
            level: 0.0,
            range: [0.0, LEAST_RANGE_FT],
            level_set: false,
            kind: Kind::Lake,
            hollow: None,
            picking: false,
            reach: REACH_FT,
            speed: SPEED,
            digs_bed: false,
            bed: 4.0,
            width: DIG_WIDTH_FT,
            depth: DIG_DEPTH_FT,
            shelf_width: shallows::WIDTH_FT,
            shelf_depth: shallows::DEPTH_FT,
            shelf_fade: shallows::FADE_FT,
            pools: pools::COUNT,
            pool_size: pools::SIZE_FT,
            pool_kind: None,
            seed: 0,
            touch: Touch::Wet,
            touch_radius: 16.0,
            touch_speed: SPEED,
            touched: None,
            did: false,
            says: String::new(),
            refused: false,
            headless: false,
            footless: false,
            fall_shape: None,
            fall: Vec::new(),
        }
    }
}

/// `v` to the quarter foot, as levels are kept.
fn quarter(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

fn ft(v: f64) -> String {
    format!("{v:.0} ft")
}

/// How big and deep still water is, or why there's none.
pub fn lake_says(m: &Measured) -> String {
    if m.cells == 0 {
        return "Nothing inside is under that level.".into();
    }
    let acres = m.area / ACRE_SQ_FT;
    let area = if acres >= 1.0 {
        format!("{acres:.1} acres")
    } else {
        format!("{:.0} sq ft", m.area)
    };
    format!(
        "{area}, {:.1} ft deep at most, {:.1} ft on average.",
        m.deepest, m.average
    )
}

/// How a river measures up, a sentence for each thing to know.
pub fn river_says(m: &RiverMeasured, digs: bool) -> String {
    let (Some(narrow), Some(wide)) = (m.narrowest, m.widest) else {
        return "Nothing along the line is under that level.".into();
    };
    let mut out = vec![if narrow == wide {
        format!("{} wide.", ft(wide))
    } else {
        format!("{} to {} wide.", ft(narrow), ft(wide))
    }];
    if let Some(cut) = m.cut {
        out.push(format!("Its bed cuts {} under the ground at most.", ft(cut)));
    }
    let along = m.dry - if m.head.is_some() { m.starts_after } else { 0.0 };
    if along > 0.0 {
        let fix = if digs { "" } else { ": dig its bed, or raise it" };
        out.push(format!("Dry along {} of its line{fix}.", ft(along)));
    }
    out.push(match &m.head {
        None => "NO WATER AT ITS HEAD: it should start in a lake, pond or swamp.".into(),
        Some(h) if m.starts_after > 0.0 => format!(
            "It leaves a {}, but it's dry for {} out of it: draw the {} out over its head.",
            h.kind,
            ft(m.starts_after),
            h.kind
        ),
        Some(h) => format!("It leaves a {}.", h.kind),
    });
    out.push(match (&m.foot, m.drop) {
        (Some(f), Some(d)) if d >= LEAST_FALL_FT => {
            format!("It drops {} to the {} at its foot.", ft(d), f.kind)
        }
        (Some(f), Some(d)) if d > 0.0 => format!("It drops {d:.1} ft to the {} at its foot.", f.kind),
        (Some(f), Some(d)) if d < 0.0 => format!("The {} at its foot is {:.1} ft over it.", f.kind, -d),
        (Some(f), _) => format!("It meets the {} at its foot at its level.", f.kind),
        _ => "NO WATER AT ITS FOOT: it should end in other water.".into(),
    });
    out.join("\n")
}

impl WaterTool {
    /// Starts over for `tool`, its settings kept.
    pub fn start_over(&mut self, tool: Tool) {
        let open = matches!(tool, Tool::River | Tool::Channel);
        self.shape.clear();
        self.shape.open = open;
        self.worked.clear();
        self.level_set = false;
        self.hollow = None;
        self.picking = false;
        self.touched = None;
        self.forget();
    }

    /// Forgets what was said of it.
    pub fn forget(&mut self) {
        self.says.clear();
        self.refused = false;
        (self.headless, self.footless) = (false, false);
        self.fall.clear();
    }

    pub fn refuse(&mut self, why: &str) {
        self.forget();
        self.says = format!("It can't: {why}.");
        self.refused = true;
    }

    /// Whether the shape has the points it needs.
    pub fn ready(&self) -> bool {
        self.shape.points.len() >= if self.shape.open { 2 } else { 3 }
    }

    /// Sets what the level runs over, from `low` to `high`, and the level at `start` unless it's
    /// been set by hand, within them.
    pub fn set_range(&mut self, low: f64, high: f64, start: f64) {
        let low = low.floor();
        self.range = [low, high.ceil().max(low + LEAST_RANGE_FT)];
        let level = if self.level_set { self.level } else { start };
        self.level = quarter(level.clamp(self.range[0], self.range[1]));
    }

    /// The lake the outline and settings ask for, at `level`, or drying what's inside.
    pub fn lake(&self, level: Option<f64>, dry: bool) -> Lake {
        Lake {
            points: self.shape.points.clone(),
            level,
            kind: self.kind,
            at: self.hollow,
            dry,
        }
    }

    /// The river the line and settings ask for, at `level`, or drying what's there.
    pub fn river(&self, level: Option<f64>, dry: bool) -> River {
        River {
            points: self.shape.points.clone(),
            reach: self.reach,
            level,
            speed: self.speed,
            bed: (self.digs_bed && !dry).then_some(self.bed),
            at: None,
            dry,
        }
    }

    pub fn channel(&self) -> Op {
        Op::Dig {
            points: self.shape.points.clone(),
            width: self.width,
            depth: self.depth,
            max_depth: DIG_MOST_FT,
        }
    }

    pub fn shallows(&self) -> Op {
        Op::Shallows {
            points: Some(self.shape.points.clone()),
            at: None,
            radius: None,
            width: self.shelf_width,
            depth: self.shelf_depth,
            fade: self.shelf_fade,
        }
    }

    /// The next scattering of pools, another way each time.
    pub fn scatter(&mut self, at: [f64; 2], radius: f64) -> Op {
        self.seed = self.seed.wrapping_add(1);
        Op::Pools {
            at,
            radius: radius.min(pools::MOST_RADIUS_FT),
            count: self.pools,
            size: self.pool_size,
            seed: self.seed,
            kind: self.pool_kind,
        }
    }

    /// What touching at `at` does, water running `direction` degrees from east toward south.
    fn touch_at(&self, at: [f64; 2], direction: f64) -> Op {
        let (at, radius) = (Some(at), Some(self.touch_radius));
        match self.touch {
            Touch::Wet | Touch::Dry => Op::Wet {
                points: None,
                at,
                radius,
                wet: self.touch == Touch::Wet,
            },
            Touch::Run | Touch::Still => Op::WaterFlow {
                points: None,
                at,
                radius,
                direction,
                speed: if self.touch == Touch::Run {
                    self.touch_speed
                } else {
                    0.0
                },
            },
        }
    }

    /// The pointer pressed at `at`: water that's to run waits for the drag to say which way.
    pub fn touch_down(&mut self, at: [f64; 2]) -> Option<Op> {
        self.touched = Some(at);
        self.did = false;
        (self.touch != Touch::Run).then(|| self.touch_at(at, 0.0))
    }

    /// The pointer dragged to `at`: touches every half of its radius along the way, so a quick
    /// drag leaves no gaps.
    pub fn touch_to(&mut self, at: [f64; 2]) -> Vec<Op> {
        let Some(from) = self.touched else { return vec![] };
        let way = [at[0] - from[0], at[1] - from[1]];
        let far = way[0].hypot(way[1]);
        if far == 0.0 || (self.touch == Touch::Run && far < RUN_STEP_FT) {
            return vec![];
        }
        self.touched = Some(at);
        let steps = (far / (self.touch_radius / 2.0)).ceil().max(1.0) as usize;
        let direction = way[1].atan2(way[0]).to_degrees();
        (1..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                self.touch_at([from[0] + way[0] * t, from[1] + way[1] * t], direction)
            })
            .collect()
    }

    /// Lets go: whether it was touching.
    pub fn touch_up(&mut self) -> bool {
        self.touched.take().is_some()
    }
}
