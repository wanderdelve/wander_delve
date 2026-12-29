//! Movement checks: each report a client sends has to follow from the one before, at the speeds a
//! character can move, by the clocks of both, as the Go server checks them (game/movement.go).
//! Where the world's ground is known, the character also has to keep to it: not under it, not
//! floating over it or over deep water, not swimming out of water, and not up slopes too steep to
//! climb. In deep water it can be anywhere from the bottom up to the swimming depth under the
//! surface, and swims up and down as fast as across. Slabs and caves' floors are ground too, to
//! stand on, and it can't move into what the ground says is in the way.

use wanderdelve_ground::{Ground, Sample, max_climb};
use wanderdelve_protocol::messages::Move;

/// The ground a character moves on, as the checks ask it: wanderdelve_ground's, or a stand-in in tests.
pub trait Terrain {
    /// The ground at (x, z), or None off the land.
    fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<Sample>>;
    /// What the straight move from a to b runs into, or None.
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> wanderdelve_ground::Result<Option<String>>;
}

impl Terrain for Ground {
    fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<Sample>> {
        Ground::at(self, x, z).map(Some) // off the tiles is sea
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        Ground::enters(self, a, b)
    }
}

/// Ground as paths find it, checking moves, as a sim's arena does.
pub struct NavTerrain<'a>(pub &'a dyn wanderdelve_nav::NavGround);

impl Terrain for NavTerrain<'_> {
    fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<Sample>> {
        self.0.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
        self.0.enters(a, b)
    }
}

// Speeds and jumping, feet and seconds, as client/src/play/walker.js moves characters.
pub const RUN_FT: f64 = 21.0;
pub const WALK_FT: f64 = 7.5;
/// Backing up at a run.
pub const BACK_FT: f64 = 13.5;
pub const SWIM_FT: f64 = 14.2;
/// Wading through a cave's lava.
pub const LAVA_FT: f64 = 10.5;
/// Upward speed at takeoff: a jump rises about 5 ft.
pub const JUMP_FT: f64 = 22.0;
pub const GRAVITY: f64 = 48.0;

// Leeway for what a client reports, for timing between its frames and its reports.
/// On top of the speed it's moving at.
const SPEED_LEEWAY: f64 = 1.15;
/// On top of any distance.
const SLACK_FT: f64 = 4.0;
/// Feet up or down a foot across, walking up or down the steepest ground.
const SLOPE_RISE: f64 = 1.5;
/// Seconds a client's clock can run ahead of the server's.
const CLOCK_AHEAD: f64 = 0.5;
/// Seconds after entering that the client's clock is measured against the server's.
const CALIBRATE: f64 = 5.0;
/// Seconds after a jump that a character can still be rising.
const AIR_AFTER_JUMP: f64 = 1.5;
/// On top of the steepest ground that counts as too steep, for where it's judged.
const STEEP_LEEWAY: f64 = 1.1;
/// A second, down ground too steep to walk on, as the walker slides.
const SLIDE_FT: f64 = 30.0;
/// How far below the ground the feet can be.
const UNDER_FT: f64 = 2.0;
/// Seconds off the ground before it has to be falling.
const ALOFT_GRACE: f64 = 0.5;
/// How far round a reported spot something that could hold the feet is looked for, before they're
/// taken to be unheld or to have climbed too steeply. At an edge, a little disagreement across is a
/// lot up or down, so there the client's word on whether it's standing is taken.
const EDGE_FT: f64 = 1.0;

/// A client corrected more than this many times in CORRECTION_WINDOW seconds is dropped.
pub const MAX_CORRECTIONS: usize = 10;
const CORRECTION_WINDOW: f64 = 60.0;
/// How long to wait for a client to take a correction, seconds.
const CORRECT_WAIT: f64 = 2.0;

/// How high a jump goes.
fn jump_rise() -> f64 {
    JUMP_FT * JUMP_FT / (2.0 * GRAVITY)
}

/// A report: the client's time in ms (0 when it doesn't send one), where it says it is, and how it
/// moves now, which only a `move` says.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub t: f64,
    pub at: [f64; 3],
    pub mv: Option<Move>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accept,
    /// A report sent before the client took a correction.
    Ignore,
    /// Put the character back where it was.
    Correct,
    /// Too many corrections.
    Drop,
}

/// A fall that ended: how far down from where it started, and how long it took.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub ft: f64,
    pub s: f64,
}

/// How a report stood on the ground.
#[derive(Debug, Clone, Copy, Default)]
struct Footing {
    /// The ground was known there.
    known: bool,
    /// The ground's height.
    ground: f64,
    /// Where the feet rest: the ground, a swimming depth in deep water, a slab or a cave's floor.
    stand: f64,
    /// They rest on a slab or a cave's floor.
    slab: bool,
    /// Water too deep to stand in.
    deep: bool,
    /// The feet were where they rest.
    on: bool,
    /// On a face too steep to walk on, the ground's or a cave floor's, not in deep water.
    steep: bool,
    /// In a cave's lava.
    lava: bool,
}

/// What a player's movement checks remember. Times are seconds: the server's by its clock, the
/// client's by its own.
#[derive(Debug, Clone)]
pub struct Motion {
    /// When the character entered.
    joined: f64,
    started: bool,
    /// Where the last report it took put the character, and that report's client time.
    pub at: [f64; 3],
    t: f64,
    /// How the character was moving since then.
    mv: Move,
    /// How fast it goes by what it holds, on land and on top of that swimming.
    pace: Pace,
    swim_pace: Pace,
    /// When the first report came, and server time less client time, the least seen calibrating.
    entered: f64,
    lag: f64,
    /// Client time of the last jump.
    jumped: f64,
    /// How far it's climbed, net, over reports on ground too steep to walk, since it last stood on
    /// ground that isn't, never under 0.
    steep_climb: f64,
    /// Where the last report it took stood, and since when it's been off the ground without a jump,
    /// and how high it was then.
    footing: Footing,
    aloft: bool,
    aloft_t: f64,
    aloft_y: f64,
    descending: bool,
    /// Where a descent started.
    peak: [f64; 3],
    peak_t: f64,
    pub last_fall: Option<Fall>,
    /// Waiting for the client to take a correction.
    correcting: bool,
    corrected_at: f64,
    corrections: Vec<f64>,
    /// Put somewhere by a move effect, and no report has come from there yet.
    arriving: bool,
}

/// How fast something goes by what it holds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pace {
    /// How far from plain speed it goes, as a share: -0.15 is 85%.
    pub slowed: f64,
    /// The same that reports are held to, lagging behind as it slows down.
    leeway: f64,
    /// When the client's had time to hear it's slowed down, by the server's clock.
    leeway_ends: f64,
}

impl Pace {
    fn settled(&self) -> bool {
        self.slowed == 0.0 && self.leeway == 0.0
    }

    /// Changes the share of plain speed, and says whether it changed. Slowed down, reports are
    /// still allowed the old speed till the client's had time to hear of it.
    fn set(&mut self, share: f64, now: f64) -> bool {
        let slowed = share - 1.0;
        let changed = slowed != self.slowed;
        if slowed < self.slowed {
            self.leeway_ends = now + CORRECT_WAIT;
        }
        if slowed >= self.leeway || now > self.leeway_ends {
            self.leeway = slowed;
        }
        self.slowed = slowed;
        changed
    }
}

impl Motion {
    pub fn new(joined: f64) -> Motion {
        Motion {
            joined,
            started: false,
            at: [0.0; 3],
            t: 0.0,
            mv: Move::default(),
            pace: Pace::default(),
            swim_pace: Pace::default(),
            entered: 0.0,
            lag: 0.0,
            jumped: f64::NEG_INFINITY,
            steep_climb: 0.0,
            footing: Footing::default(),
            aloft: false,
            aloft_t: 0.0,
            aloft_y: 0.0,
            descending: false,
            peak: [0.0; 3],
            peak_t: 0.0,
            last_fall: None,
            correcting: false,
            corrected_at: 0.0,
            corrections: Vec::new(),
            arriving: false,
        }
    }

    /// Starts the checks over from where the server has just put the character, for when it gets
    /// there at `arrives`, server time.
    pub fn teleported(&mut self, arrives: f64) {
        let corrections = std::mem::take(&mut self.corrections);
        *self = Motion {
            arriving: true,
            corrections,
            ..Motion::new(arrives)
        };
    }

    /// Whether the character goes at plain speed and reports are held to that.
    pub fn settled(&self) -> bool {
        self.pace.settled() && self.swim_pace.settled()
    }

    /// Changes the character's speed from what it holds, as a share of plain speed, and its
    /// swimming speed on top of that, and says whether either changed.
    pub fn set_speed(&mut self, share: f64, swim: f64, now: f64) -> bool {
        let a = self.pace.set(share, now);
        let b = self.swim_pace.set(swim, now);
        a || b
    }

    /// The `pace` others are told a move `mv` of the character's goes at: its share of the usual
    /// speed, swimming or not, or 0 at about the usual.
    pub fn pace_shown(&self, mv: &Move) -> f64 {
        let mut pace = 1.0 + self.pace.slowed;
        if mv.swim {
            pace *= 1.0 + self.swim_pace.slowed;
        }
        if (pace - 1.0).abs() < 0.01 {
            0.0
        } else {
            pace.max(0.0)
        }
    }

    /// Whether what it holds slows it.
    pub fn slowed(&self) -> bool {
        self.pace.slowed < 0.0
    }

    /// Whether it's off the ground without a jump.
    pub fn aloft(&self) -> bool {
        self.aloft
    }

    /// Decides what to do with a report that came at server time `now`, from a character at `from`
    /// (where the server last had it), on ground `g` (None where it isn't known). The string says
    /// why, for a correction or a drop.
    pub fn check(
        &mut self,
        r: &Report,
        from: [f64; 3],
        now: f64,
        g: Option<&dyn Terrain>,
    ) -> (Verdict, String) {
        if now < self.joined {
            return (Verdict::Ignore, String::new()); // an effect is still carrying it there
        }
        // A client that doesn't send its time is timed by the server's clock.
        let t = if r.t == 0.0 { now } else { r.t / 1000.0 };
        if !self.started {
            self.started = true;
            self.entered = now;
            self.lag = now - t;
            self.jumped = f64::NEG_INFINITY;
            self.at = from;
            self.t = t;
            self.peak = from;
            self.peak_t = t;
            // Before its first report, the client may have started moving, as fast as anyone can.
            let allowed = SLACK_FT + RUN_FT * (now - self.joined) * SPEED_LEEWAY;
            let moved = horizontal(from, r.at);
            if moved > allowed {
                // Reports sent before the client heard of the move don't count against it.
                if self.arriving && now - self.joined < CORRECT_WAIT {
                    self.started = false;
                    return (Verdict::Ignore, String::new());
                }
                return self.violation(
                    now,
                    format!("first report is {moved:.0} ft from where you entered"),
                );
            }
            // The client knows the height best; the ground checks hold it to what's there.
            self.at[1] = r.at[1];
            self.peak[1] = r.at[1];
            let (f, why) = self.on_ground(r, t, g);
            if !why.is_empty() {
                return self.violation(now, why);
            }
            return (self.take(r, t, f), String::new());
        }

        if self.correcting {
            // Reports sent before the client took the correction don't count against it.
            if horizontal(self.at, r.at) > SLACK_FT + self.speed(r) * (t - self.t).max(0.0) {
                if now - self.corrected_at < CORRECT_WAIT {
                    return (Verdict::Ignore, String::new());
                }
                return self.violation(now, "didn't take a correction".into());
            }
            self.correcting = false;
        }

        let lag = now - t;
        if now - self.entered < CALIBRATE {
            self.lag = self.lag.min(lag);
        } else if lag < self.lag - CLOCK_AHEAD {
            let why = format!("clock ran {:.1} s ahead of the server's", self.lag - lag);
            self.lag = lag; // so one jump ahead is one correction, not one a report
            return self.violation(now, why);
        }
        let dt = t - self.t;
        if dt < 0.0 {
            return self.violation(now, "clock went backward".into());
        }

        let across = horizontal(self.at, r.at);
        let mut speed = self.speed(r);
        // Lava's waded through slower than water's swum.
        if self.footing.lava {
            speed = speed.min(LAVA_FT * (1.0 + self.pace.leeway) * (1.0 + self.swim_pace.leeway));
        }
        if self.footing.steep {
            speed += SLIDE_FT;
        }
        let allowed = speed * dt * SPEED_LEEWAY + SLACK_FT;
        if across > allowed {
            return self.violation(
                now,
                format!("moved {across:.0} ft in {dt:.2} s, more than {allowed:.0} ft"),
            );
        }

        let rise = r.at[1] - self.at[1];
        let jumping = r.mv.as_ref().is_some_and(|m| m.jump);
        let airborne = t - self.jumped < AIR_AFTER_JUMP;
        // In deep water it swims up and down as fast as it swims across.
        let swum = if self.footing.deep || r.mv.as_ref().is_some_and(|m| m.swim) || self.mv.swim {
            self.swim_speed() * dt * SPEED_LEEWAY
        } else {
            0.0
        };
        if rise > 0.0 {
            let mut allowed = across * SLOPE_RISE + SLACK_FT + swum;
            if airborne || jumping {
                allowed += jump_rise();
            }
            if rise > allowed {
                return self.violation(now, format!("rose {rise:.0} ft without jumping that high"));
            }
        } else if rise < 0.0 {
            // Falling, it can't go down faster than gravity takes it, unless it's walking down a slope.
            let start = if self.descending { self.peak_t } else { self.t };
            let v = GRAVITY * (self.t - start);
            let allowed = v * dt + GRAVITY * dt * dt / 2.0 + across * SLOPE_RISE + SLACK_FT + swum;
            if -rise > allowed {
                return self.violation(
                    now,
                    format!("fell {:.0} ft in {dt:.2} s, faster than falling", -rise),
                );
            }
        }
        if let Some(why) = self.runs_into(r, g) {
            return self.violation(now, why);
        }
        let (f, why) = self.on_ground(r, t, g);
        if !why.is_empty() {
            return self.violation(now, why);
        }
        (self.take(r, t, f), String::new())
    }

    /// Whether a report's move from the last one runs into something in the way. Going down, it
    /// counts as clear where it's clear going on at the last report's height and then dropping: a
    /// walker that steps off a stair's side or a floor's edge and falls between reports goes round
    /// the edge's corner, which the straight line between them cuts through.
    fn runs_into(&self, r: &Report, g: Option<&dyn Terrain>) -> Option<String> {
        let g = g?;
        let found = (|| -> wanderdelve_ground::Result<Option<String>> {
            let into = g.enters(self.at, r.at)?;
            if into.is_some() && r.at[1] < self.at[1] {
                let over = [r.at[0], self.at[1], r.at[2]];
                if g.enters(self.at, over)?.is_none() && g.enters(over, r.at)?.is_none() {
                    return Ok(None);
                }
            }
            Ok(into)
        })();
        match found {
            Ok(into) => into.map(|what| format!("walked into {what}")),
            Err(e) => {
                tracing::error!(err = %e, "movement: reading the ground");
                None
            }
        }
    }

    /// Checks a report against the ground, and says how it stood.
    fn on_ground(&self, r: &Report, t: f64, g: Option<&dyn Terrain>) -> (Footing, String) {
        let Some(g) = g else {
            return (Footing::default(), String::new());
        };
        let s = match g.at(r.at[0], r.at[2]) {
            Ok(Some(s)) => s,
            Ok(None) => return (Footing::default(), "went off the land".into()),
            Err(e) => {
                tracing::error!(err = %e, "movement: reading the ground");
                return (Footing::default(), String::new());
            }
        };
        let y = r.at[1];
        let mut f = Footing {
            known: true,
            ground: s.ground,
            stand: s.ground,
            ..Default::default()
        };
        f.deep = s.deep_for(y);
        f.lava = s.lava_for(y).is_some();
        if f.deep {
            f.stand = s.swim_top(y);
        }
        // Swimming in a cave's pool, the water holds the feet over its floors.
        let pool = s.pool_for(y).copied().filter(|_| f.deep);
        let under_pool = |h: f64| pool.is_some_and(|w| h >= w.bottom - UNDER_FT * 2.0 && h < f.stand);
        // The highest slab or cave floor within reach of the feet holds them, when it's over the
        // ground or they're under it. Where a cave's mouth opens the ground, the ground holds nothing.
        let best = s
            .footholds
            .iter()
            .chain(&s.floors)
            .copied()
            .filter(|&top| top <= y + SLACK_FT && !under_pool(top))
            .fold(f64::NEG_INFINITY, f64::max);
        if best > f.stand || (pool.is_none() && best.is_finite() && (y < s.ground - UNDER_FT || s.open)) {
            f.stand = best;
            f.slab = true;
            f.deep = false;
        } else if pool.is_some() {
            f.slab = true;
        }
        f.on = y <= f.stand + SLACK_FT;
        f.steep = !f.deep && s.slope_of(f.stand) > max_climb() * STEEP_LEEWAY;
        let jumping = r.mv.as_ref().is_some_and(|m| m.jump) || t - self.jumped < AIR_AFTER_JUMP;
        let swimming = r.mv.as_ref().map_or(self.mv.swim, |m| m.swim);
        let last = self.footing;

        if y < s.ground - UNDER_FT && !f.slab && !s.open {
            return (f, format!("went {:.0} ft under the ground", s.ground - y));
        }
        if swimming && !f.deep && (!last.known || !last.deep) {
            return (f, "swam where there's no deep water".into());
        }
        // At an edge, where something within reach holds the feet, it's standing on that.
        if !f.on
            && !jumping
            && !f.deep
            && let Some(held) = self.held_near(g, r.at, None)
        {
            f.stand = held;
            f.slab = true;
            f.on = true;
        }
        // Off the ground without a jump, it has to be falling: from where it left the ground, as far
        // as it would have fallen from standing still, after a moment's grace.
        if !f.on && !jumping {
            let (t0, y0) = if self.aloft {
                (self.aloft_t, self.aloft_y)
            } else {
                (self.t, self.at[1].max(y))
            };
            let fall = (t - t0 - ALOFT_GRACE).max(0.0);
            if y > y0 - GRAVITY * fall * fall / 2.0 + SLACK_FT && fall > 0.0 {
                if f.deep {
                    return (f, "walked on water".into());
                }
                return (f, format!("floated {:.0} ft over the ground", y - f.stand));
            }
        }
        // Walking, from ground to ground, it can't climb more steeply than the walker lets it.
        if last.known && last.on && f.on && !f.deep && !last.deep && !jumping {
            let across = horizontal(self.at, r.at);
            let climb = if f.slab || last.slab {
                f.stand - last.stand
            } else {
                f.ground - last.ground
            };
            let steeper = |climb: f64| climb > max_climb() * across * 1.25 + UNDER_FT;
            if steeper(climb) {
                // At an edge, it may be standing on what's beside the spot, nearer where it was.
                match self.held_near(g, r.at, Some(last.stand)) {
                    Some(held) if !steeper(held - last.stand) => {
                        f.stand = held;
                        f.slab = true;
                    }
                    _ => {
                        return (
                            f,
                            format!("climbed {climb:.0} ft in {across:.0} ft, steeper than you can walk"),
                        );
                    }
                }
            }
            // Nor up ground whose face is too steep, however gently it slants across it.
            if last.steep && f.steep && self.steep_climb + climb > UNDER_FT {
                return (
                    f,
                    format!(
                        "climbed {:.0} ft up ground too steep to walk",
                        self.steep_climb + climb
                    ),
                );
            }
        }
        (f, String::new())
    }

    /// At an edge, where within `EDGE_FT` round `at` something would hold feet at its height (a
    /// slab, a cave's floor or the ground) and somewhere nothing would, the height of what holds
    /// them: of those, the one nearest `toward`, or else the feet. None away from an edge.
    fn held_near(&self, g: &dyn Terrain, at: [f64; 3], toward: Option<f64>) -> Option<f64> {
        let y = at[1];
        let aim = toward.unwrap_or(y);
        let (mut best, mut unheld): (Option<f64>, bool) = (None, false);
        for k in 0..17 {
            let (ring, turn) = match k {
                0 => (0.0, 0),
                1..=8 => (EDGE_FT, k),
                _ => (EDGE_FT / 2.0, k - 8),
            };
            let angle = turn as f64 * std::f64::consts::FRAC_PI_4;
            let (x, z) = (at[0] + ring * angle.cos(), at[2] + ring * angle.sin());
            let Ok(Some(s)) = g.at(x, z) else {
                continue;
            };
            let ground = (!s.open).then_some(s.ground);
            let mut held = false;
            for h in s.footholds.iter().chain(&s.floors).copied().chain(ground) {
                if h > y + SLACK_FT || y > h + SLACK_FT {
                    continue;
                }
                held = true;
                if best.is_none_or(|b| (h - aim).abs() < (b - aim).abs()) {
                    best = Some(h);
                }
            }
            unheld |= !held;
        }
        best.filter(|_| unheld)
    }

    /// Keeps a report that passed, and follows its falls and footing.
    fn take(&mut self, r: &Report, t: f64, f: Footing) -> Verdict {
        let jumping = r.mv.as_ref().is_some_and(|m| m.jump) || t - self.jumped < AIR_AFTER_JUMP;
        if !f.known || f.on || jumping {
            self.aloft = false;
        } else if !self.aloft {
            self.aloft = true;
            self.aloft_t = self.t;
            self.aloft_y = self.at[1].max(r.at[1]);
        }
        if self.footing.steep && f.steep && !jumping {
            self.steep_climb = (self.steep_climb + f.stand - self.footing.stand).max(0.0);
        } else {
            self.steep_climb = 0.0;
        }
        self.footing = f;
        if f.deep {
            self.descending = false; // going down in water isn't falling, and a fall into it doesn't land
        } else if r.at[1] < self.at[1] - 0.5 {
            if !self.descending {
                self.descending = true;
                self.peak = self.at;
                self.peak_t = self.t;
            }
        } else if self.descending {
            self.descending = false;
            // It landed by the last report that was still going down.
            self.last_fall = Some(Fall {
                ft: self.peak[1] - r.at[1],
                s: self.t - self.peak_t,
            });
        }
        if let Some(mv) = &r.mv {
            if mv.jump {
                self.jumped = t;
            }
            self.mv = clean(mv);
        }
        self.at = r.at;
        self.t = t;
        Verdict::Accept
    }

    /// Counts a correction, or drops the client when there have been too many.
    fn violation(&mut self, now: f64, why: String) -> (Verdict, String) {
        self.corrections.retain(|&at| now - at < CORRECTION_WINDOW);
        self.corrections.push(now);
        self.correcting = true;
        self.corrected_at = now;
        if self.corrections.len() > MAX_CORRECTIONS {
            return (Verdict::Drop, why);
        }
        (Verdict::Correct, why)
    }

    /// The fastest the character could have moved since the last report: as it was moving then, or
    /// as the report says it moves now.
    fn speed(&self, r: &Report) -> f64 {
        let s = self.speed_of(&self.mv);
        match &r.mv {
            Some(mv) => s.max(self.speed_of(&clean(mv))),
            None => s,
        }
    }

    fn speed_of(&self, mv: &Move) -> f64 {
        let mut s = speed_of(mv) * (1.0 + self.pace.leeway);
        if mv.swim {
            s *= 1.0 + self.swim_pace.leeway;
        }
        s
    }

    fn swim_speed(&self) -> f64 {
        SWIM_FT * (1.0 + self.pace.leeway) * (1.0 + self.swim_pace.leeway)
    }
}

/// A move held to what a client may say: each direction -1, 0 or 1, walk or run, and no sitting
/// while moving or swimming.
pub fn clean(m: &Move) -> Move {
    let step = |n: i64| n.clamp(-1, 1);
    let mut m = m.clone();
    m.forward = step(m.forward);
    m.strafe = step(m.strafe);
    m.turn = step(m.turn);
    if m.gait != "walk" {
        m.gait = "run".into();
    }
    if m.forward != 0 || m.strafe != 0 || m.turn != 0 || m.swim {
        m.sit = false;
    }
    m
}

/// How fast a character moving this way goes across the ground.
pub fn speed_of(mv: &Move) -> f64 {
    if mv.forward == 0 && mv.strafe == 0 {
        return 0.0;
    }
    if mv.swim {
        return SWIM_FT;
    }
    if mv.gait == "walk" {
        return WALK_FT;
    }
    if mv.forward < 0 { BACK_FT } else { RUN_FT }
}

pub fn horizontal(a: [f64; 3], b: [f64; 3]) -> f64 {
    (b[0] - a[0]).hypot(b[2] - a[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends reports as a client would, keeping its clock and the server's in step unless told.
    struct Reporter {
        m: Motion,
        /// Seconds since the start by the server's clock, the client's clock at the start in ms,
        /// and how far ahead the client's clock runs, seconds.
        s: f64,
        t0: f64,
        ahead: f64,
        at: [f64; 3],
        ground: Option<Fake>,
    }

    const START: f64 = 1_800_000_000.0;

    fn reporter() -> Reporter {
        Reporter {
            m: Motion::new(START),
            s: 0.0,
            t0: 5000.0,
            ahead: 0.0,
            at: [100.0, 50.0, 100.0],
            ground: None,
        }
    }

    impl Reporter {
        fn report(&mut self, dt: f64, x: f64, y: f64, z: f64, mv: Option<Move>) -> (Verdict, String) {
            self.s += dt;
            let r = Report {
                t: self.t0 + (self.s + self.ahead) * 1000.0,
                at: [x, y, z],
                mv,
            };
            let g = self.ground.as_ref().map(|g| g as &dyn Terrain);
            let (v, why) = self.m.check(&r, self.at, START + self.s, g);
            if v == Verdict::Accept {
                self.at = r.at;
            }
            (v, why)
        }

        #[track_caller]
        fn want(&mut self, want: Verdict, dt: f64, x: f64, y: f64, z: f64, mv: Option<Move>) -> String {
            let (v, why) = self.report(dt, x, y, z, mv);
            assert_eq!(v, want, "report at {:?} after {dt}s: {why}", [x, y, z]);
            why
        }
    }

    fn mv(forward: i64, gait: &str) -> Option<Move> {
        Some(Move {
            forward,
            gait: gait.into(),
            ..Default::default()
        })
    }
    fn running() -> Option<Move> {
        mv(1, "run")
    }
    fn still() -> Option<Move> {
        mv(0, "run")
    }
    fn swimming() -> Option<Move> {
        Some(Move {
            forward: 1,
            gait: "run".into(),
            swim: true,
            ..Default::default()
        })
    }

    use Verdict::*;

    type Blocks = dyn Fn([f64; 3], [f64; 3]) -> Option<String>;

    /// A stand-in ground: its height and water at each point, footholds and cave floors where it
    /// has them, and what's in the way. Off the land west of x = 0.
    struct Fake {
        at: Box<dyn Fn(f64, f64) -> Sample>,
        enters: Box<Blocks>,
    }

    impl Terrain for Fake {
        fn at(&self, x: f64, z: f64) -> wanderdelve_ground::Result<Option<Sample>> {
            Ok((x >= 0.0).then(|| (self.at)(x, z)))
        }
        fn enters(&self, a: [f64; 3], b: [f64; 3]) -> wanderdelve_ground::Result<Option<String>> {
            Ok((self.enters)(a, b))
        }
    }

    fn sample(ground: f64, water: f64) -> Sample {
        Sample {
            ground,
            water,
            ..Default::default()
        }
    }

    fn ground_of(f: impl Fn(f64, f64) -> (f64, f64) + 'static) -> Fake {
        Fake {
            at: Box::new(move |x, z| {
                let (g, w) = f(x, z);
                sample(g, w)
            }),
            enters: Box::new(|_, _| None),
        }
    }

    fn level() -> Fake {
        ground_of(|_, _| (50.0, f64::NAN))
    }

    /// 300 ft up west of x = 200, 50 ft below it.
    fn cliff() -> Fake {
        ground_of(|x, _| {
            if x < 200.0 {
                (300.0, f64::NAN)
            } else {
                (50.0, f64::NAN)
            }
        })
    }

    /// A lake 15 ft deep east of x = 300, with dry ground at 50 west of it.
    fn lake() -> Fake {
        ground_of(|x, _| if x < 300.0 { (50.0, f64::NAN) } else { (40.0, 55.0) })
    }

    /// Its bottom at 0 and its surface at 55, so a swimmer's feet can be from 0 to 50.5.
    fn deep_lake() -> Fake {
        ground_of(|_, _| (0.0, 55.0))
    }

    /// Level ground at 50 with a floor over it, its top at 60, from x = 100 to 200, and a wall
    /// standing across x = 300.
    fn slabbed() -> Fake {
        Fake {
            at: Box::new(|x, _| Sample {
                footholds: if (100.0..=200.0).contains(&x) {
                    vec![60.0]
                } else {
                    vec![]
                },
                ..sample(50.0, f64::NAN)
            }),
            enters: Box::new(|a, b| {
                ((a[0] < 300.0) != (b[0] < 300.0) && a[1].min(b[1]) < 70.0).then(|| "a slab".to_string())
            }),
        }
    }

    /// Level ground at 50 with a cave under it, its floor at 20 from x = 100 to 300, and a mouth from
    /// x = 70 sloping down to it, open to the sky.
    fn cave_floor(x: f64) -> f64 {
        50.0 - (x - 70.0).clamp(0.0, 30.0)
    }
    fn caved() -> Fake {
        Fake {
            at: Box::new(|x, _| {
                let mut s = sample(50.0, f64::NAN);
                if x > 70.0 && x < 100.0 {
                    s.floors = vec![cave_floor(x)];
                    s.open = true;
                } else if (100.0..=300.0).contains(&x) {
                    s.floors = vec![20.0];
                }
                s
            }),
            enters: Box::new(|_, _| None),
        }
    }

    fn on_ground(g: Fake, y: f64) -> Reporter {
        let mut r = reporter();
        r.ground = Some(g);
        r.at[1] = y;
        r
    }

    fn jump() -> Option<Move> {
        Some(Move {
            gait: "run".into(),
            jump: true,
            ..Default::default()
        })
    }

    #[test]
    fn under_the_ground() {
        let mut r = on_ground(level(), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, still());
        r.want(Accept, 0.5, 100.0, 48.5, 100.0, None);
        let why = r.want(Correct, 0.5, 100.0, 45.0, 100.0, None);
        assert!(why.contains("5 ft under the ground"), "{why}");
    }

    #[test]
    fn off_the_land() {
        let mut r = on_ground(level(), 50.0);
        r.at[0] = 5.0;
        r.want(Accept, 0.1, 5.0, 50.0, 100.0, running());
        assert_eq!(r.want(Correct, 0.5, -5.0, 50.0, 100.0, None), "went off the land");
    }

    #[test]
    fn floating() {
        let mut r = on_ground(level(), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, still());
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, jump());
        // It jumps, and stays up: a moment past the jump, it has to be coming down.
        r.want(Accept, 0.3, 100.0, 55.0, 100.0, None);
        for _ in 0..3 {
            r.want(Accept, 0.5, 100.0, 55.0, 100.0, None);
        }
        let why = r.want(Correct, 0.5, 100.0, 55.0, 100.0, None);
        assert!(why.contains("floated 5 ft over the ground"), "{why}");
    }

    #[test]
    fn off_a_cliff() {
        let mut r = on_ground(cliff(), 300.0);
        r.at[0] = 190.0;
        r.want(Accept, 0.1, 190.0, 300.0, 100.0, running());
        r.want(Accept, 0.5, 200.5, 300.0, 100.0, None);
        // Off the edge it falls as gravity takes it, and lands.
        let mut y = 300.0;
        for i in 1..=7 {
            y = (300.0 - GRAVITY * (0.5 * f64::from(i)).powi(2) / 2.0).max(50.0);
            r.want(Accept, 0.5, 200.5 + 10.5 * f64::from(i), y, 100.0, None);
        }
        assert_eq!(y, 50.0, "hasn't landed");
        r.want(Accept, 0.5, 200.5 + 10.5 * 8.0, 50.0, 100.0, None);
        assert_eq!(r.m.last_fall.map(|f| f.ft), Some(250.0));
    }

    #[test]
    fn water() {
        // Swimming, the feet are 4.5 ft under the surface.
        let mut r = on_ground(lake(), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 0.5, 110.5, 50.0, 100.0, None);
        let mut r = on_ground(lake(), 50.5);
        r.at[0] = 310.0;
        r.want(Accept, 0.1, 310.0, 50.5, 100.0, swimming());
        r.want(Accept, 0.5, 317.0, 50.5, 100.0, None);
        // Standing on the surface isn't.
        let mut r = on_ground(lake(), 55.0);
        r.at[0] = 310.0;
        r.want(Accept, 0.1, 310.0, 55.0, 100.0, still());
        r.want(Accept, 0.5, 310.0, 55.0, 100.0, None);
        assert_eq!(r.want(Correct, 0.5, 310.0, 55.0, 100.0, None), "walked on water");
        // Nor is swimming on dry land.
        let mut r = on_ground(lake(), 50.0);
        assert_eq!(
            r.want(Correct, 0.1, 100.0, 50.0, 100.0, swimming()),
            "swam where there's no deep water"
        );
    }

    #[test]
    fn diving() {
        let mut r = on_ground(deep_lake(), 50.5);
        r.want(Accept, 0.1, 100.0, 50.5, 100.0, swimming());
        // It swims straight down at swimming speed, and holds its depth there, as long as it likes.
        for i in 1..=3 {
            r.want(Accept, 1.0, 100.0, 50.5 - 14.0 * f64::from(i), 100.0, swimming());
        }
        let treading = Some(Move {
            gait: "run".into(),
            swim: true,
            ..Default::default()
        });
        r.want(Accept, 5.0, 100.0, 8.5, 100.0, treading);
        r.want(Accept, 5.0, 100.0, 8.5, 100.0, None);
        // Back up, and across while it's at it.
        r.want(Accept, 1.0, 110.0, 22.0, 100.0, swimming());
        assert_eq!(r.m.last_fall, None, "going down in water was a fall");
        // But not faster than it swims.
        let why = r.want(Correct, 1.0, 110.0, 50.0, 100.0, None);
        assert!(why.contains("rose 28 ft"), "{why}");
        // Nor under the bottom.
        let mut r = on_ground(deep_lake(), 2.0);
        r.want(Accept, 0.1, 100.0, 2.0, 100.0, swimming());
        let why = r.want(Correct, 0.5, 100.0, -3.0, 100.0, None);
        assert!(why.contains("under the ground"), "{why}");
    }

    /// A cave under ground at 50, its floor at -39, flooded to -30 east of x = 300.
    fn cave_pool() -> Fake {
        Fake {
            at: Box::new(|x, _| {
                let pools = if x >= 300.0 {
                    vec![wanderdelve_ground::cave_pools::Wet {
                        bottom: -40.0,
                        ceiling: -16.0,
                        level: -30.0,
                        liquid: wanderdelve_ground::cave_pools::Liquid::Water,
                        flow: None,
                        pool: 0,
                        light: Default::default(),
                    }]
                } else {
                    Vec::new()
                };
                Sample {
                    floors: vec![-39.0],
                    floor_slopes: vec![0.0],
                    pools,
                    ..sample(50.0, f64::NAN)
                }
            }),
            enters: Box::new(|_, _| None),
        }
    }

    #[test]
    fn a_caves_pool_is_swum_as_a_lake_is() {
        // Walking the cave's floor west of it, then swimming at its surface and diving in it.
        let mut r = on_ground(cave_pool(), -39.0);
        r.at[0] = 280.0;
        r.want(Accept, 0.1, 280.0, -39.0, 100.0, running());
        let mut r = on_ground(cave_pool(), -34.5);
        r.at[0] = 310.0;
        r.want(Accept, 0.1, 310.0, -34.5, 100.0, swimming());
        r.want(Accept, 0.5, 317.0, -34.5, 100.0, None);
        r.want(Accept, 0.5, 317.0, -38.0, 100.0, swimming());
        // Standing on its water isn't, nor swimming on the dry floor.
        let mut r = on_ground(cave_pool(), -30.0);
        r.at[0] = 310.0;
        r.want(Accept, 0.1, 310.0, -30.0, 100.0, still());
        r.want(Accept, 0.5, 310.0, -30.0, 100.0, None);
        assert_eq!(r.want(Correct, 0.5, 310.0, -30.0, 100.0, None), "walked on water");
        let mut r = on_ground(cave_pool(), -39.0);
        r.at[0] = 280.0;
        assert_eq!(
            r.want(Correct, 0.1, 280.0, -39.0, 100.0, swimming()),
            "swam where there's no deep water"
        );
    }

    /// `cave_pool`, with lava from -40 to -30 in place of its water.
    fn lava_pool() -> Fake {
        Fake {
            at: Box::new(|x, z| {
                let mut s = (cave_pool().at)(x, z);
                for w in &mut s.pools {
                    w.liquid = wanderdelve_ground::cave_pools::Liquid::Lava;
                }
                s.footholds.extend(wanderdelve_ground::lava_holds(&s));
                s
            }),
            enters: Box::new(|_, _| None),
        }
    }

    #[test]
    fn a_caves_lava_holds_you_up_in_it_and_slows_you() {
        let mut r = on_ground(lava_pool(), -33.0);
        r.at[0] = 310.0;
        r.want(Accept, 0.1, 310.0, -33.0, 100.0, running());
        r.want(Accept, 1.0, 320.0, -33.0, 100.0, None);
        let why = r.want(Correct, 1.0, 340.0, -33.0, 100.0, None);
        assert!(why.contains("more than"), "{why}");
        // There's no swimming down into it.
        let mut r = on_ground(lava_pool(), -33.0);
        r.at[0] = 310.0;
        assert_eq!(
            r.want(Correct, 0.1, 310.0, -33.0, 100.0, swimming()),
            "swam where there's no deep water"
        );
    }

    /// Swimming speed counts what changes running speed, and swimming speed on top of it.
    #[test]
    fn swim_speed() {
        let mut r = on_ground(deep_lake(), 50.5);
        r.m.set_speed(1.0, 2.0, START);
        r.want(Accept, 0.1, 100.0, 50.5, 100.0, swimming());
        r.want(Accept, 1.0, 128.0, 50.5, 100.0, None);
        r.want(Correct, 1.0, 168.0, 50.5, 100.0, None);
        let mut r = on_ground(level(), 50.0);
        r.m.set_speed(1.0, 2.0, START);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Correct, 1.0, 130.0, 50.0, 100.0, None); // it runs no faster for it
    }

    /// Slowed, a character's reports are held to the slower speed once the client's had time to
    /// hear of it; sped up, at once.
    #[test]
    fn slowing_and_speeding_up() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        assert!(r.m.set_speed(0.5, 1.0, START + r.s));
        assert!(r.m.slowed() && !r.m.settled());
        assert!(!r.m.set_speed(0.5, 1.0, START + r.s), "no change");
        r.want(Accept, 1.0, 121.0, 50.0, 100.0, None);
        r.want(Accept, 1.5, 131.5, 50.0, 100.0, None);
        // Combat sets it every tick, so the leeway catches up once the wait's over.
        assert!(!r.m.set_speed(0.5, 1.0, START + r.s));
        r.want(Correct, 1.0, 152.5, 50.0, 100.0, None);
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.m.set_speed(1.4, 1.0, START + r.s);
        r.want(Accept, 1.0, 129.0, 50.0, 100.0, None);
        r.m.set_speed(1.0, 1.0, START + r.s);
        assert!(!r.m.settled(), "it may still be going faster");
        r.m.set_speed(1.0, 1.0, START + r.s + 2.1);
        assert!(r.m.settled());
    }

    /// A move effect carries a character somewhere: reports from before the client heard of it
    /// are let go, and it carries on from where the effect left it (moves_test.go).
    #[test]
    fn checks_allow_for_a_move() {
        let now = START;
        let mut m = Motion::new(now);
        let from = [0.0, 0.0, 0.0];
        let report = |at: [f64; 3], t: f64| Report {
            t: (now - 100.0 + t) * 1000.0,
            at,
            mv: running(),
        };
        assert_eq!(m.check(&report(from, 100.0), from, now, None).0, Accept);
        let end = [60.0, 0.0, 0.0];
        m.teleported(now + 1.0);
        assert_eq!(
            m.check(&report(from, 100.5), end, now + 0.5, None).0,
            Ignore,
            "under way"
        );
        for at in [1.1, 1.2, 1.3] {
            assert_eq!(
                m.check(&report(from, 100.0 + at), end, now + at, None).0,
                Ignore,
                "from before it heard, at {at} s"
            );
        }
        let (v, why) = m.check(&report(end, 101.5), end, now + 1.5, None);
        assert_eq!(v, Accept, "arrived: {why}");
        let (v, why) = m.check(&report([65.0, 0.0, 0.0], 101.8), end, now + 1.8, None);
        assert_eq!(v, Accept, "carrying on: {why}");
    }

    #[test]
    fn too_steep() {
        // Ground rising 1.76 ft a foot east: within what the checks without ground allow, but
        // steeper than walking climbs.
        let mut r = on_ground(ground_of(|x, _| (50.0 + 1.76 * (x - 100.0), f64::NAN)), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        let why = r.want(Correct, 0.5, 110.5, 50.0 + 1.76 * 10.5, 100.0, None);
        assert!(why.contains("steeper than you can walk"), "{why}");
        // 1.2 is fine.
        let mut r = on_ground(ground_of(|x, _| (50.0 + 1.2 * (x - 100.0), f64::NAN)), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 0.5, 110.5, 50.0 + 1.2 * 10.5, 100.0, None);
    }

    /// Ground rising 2.75 ft a foot east, a 70° face.
    fn face() -> Fake {
        Fake {
            at: Box::new(|x, _| Sample {
                steep: 2.75,
                ..sample(50.0 + 2.75 * (x - 100.0), f64::NAN)
            }),
            enters: Box::new(|_, _| None),
        }
    }

    #[test]
    fn too_steep_slanting_across() {
        // Each report climbs gently, slanting across the face, but it adds up.
        let mut r = on_ground(face(), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 0.5, 100.5, 50.0 + 2.75 * 0.5, 108.0, None);
        let why = r.want(Correct, 0.9, 101.0, 50.0 + 2.75, 116.0, None);
        assert!(why.contains("too steep to walk"), "{why}");
        // Going along it, and sliding down it standing still, are fine.
        let mut r = on_ground(face(), 50.0);
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 0.5, 100.0, 50.0, 108.0, None);
        r.want(Accept, 0.6, 100.0, 50.0, 108.0, Some(Move::default()));
        r.want(Accept, 1.6, 90.0, 50.0 - 2.75 * 10.0, 100.0, None);
    }

    #[test]
    fn slabs_hold_you_up() {
        let mut r = on_ground(slabbed(), 60.0);
        r.at[0] = 150.0;
        r.want(Accept, 0.1, 150.0, 60.0, 100.0, still());
        for _ in 0..6 {
            r.want(Accept, 0.5, 150.0, 60.0, 100.0, None); // on the floor
        }
        // Off its edge, back on the ground.
        r.want(Accept, 0.1, 150.0, 60.0, 100.0, running());
        for x in [160.0, 170.0, 180.0, 190.0, 200.0] {
            r.want(Accept, 0.5, x, 60.0, 100.0, None);
        }
        let mut y = 60.0;
        let mut i = 1;
        while y > 50.0 {
            y = (60.0 - GRAVITY * (0.5 * f64::from(i)).powi(2) / 2.0).max(50.0);
            r.want(Accept, 0.5, 200.0 + 10.0 * f64::from(i), y, 100.0, None);
            i += 1;
        }
    }

    #[test]
    fn floating_over_a_slab() {
        let mut r = on_ground(slabbed(), 60.0);
        r.at[0] = 150.0;
        r.want(Accept, 0.1, 150.0, 60.0, 100.0, still());
        r.want(Accept, 0.1, 150.0, 60.0, 100.0, jump());
        r.want(Accept, 0.3, 150.0, 65.0, 100.0, None);
        for _ in 0..3 {
            r.want(Accept, 0.5, 150.0, 65.0, 100.0, None);
        }
        let why = r.want(Correct, 0.5, 150.0, 65.0, 100.0, None);
        assert!(why.contains("floated 5 ft"), "{why}");
    }

    #[test]
    fn walking_into_a_slab() {
        let mut r = on_ground(slabbed(), 50.0);
        r.at[0] = 290.0;
        r.want(Accept, 0.1, 290.0, 50.0, 100.0, running());
        r.want(Accept, 0.4, 298.0, 50.0, 100.0, None);
        assert_eq!(
            r.want(Correct, 0.2, 302.0, 50.0, 100.0, None),
            "walked into a slab"
        );
    }

    #[test]
    fn walking_into_a_cave() {
        let mut r = on_ground(caved(), 50.0);
        r.at[0] = 60.0;
        r.want(Accept, 0.1, 60.0, 50.0, 100.0, running());
        let mut x = 65.0;
        while x <= 150.0 {
            r.want(Accept, 0.25, x, cave_floor(x), 100.0, None);
            x += 5.0;
        }
        // Under the ground where there's no cave isn't.
        let mut r = on_ground(caved(), 20.0);
        r.at[0] = 290.0;
        r.want(Accept, 0.1, 290.0, 20.0, 100.0, running());
        r.want(Accept, 0.4, 298.0, 20.0, 100.0, None);
        let why = r.want(Correct, 0.25, 303.0, 20.0, 100.0, None);
        assert!(why.contains("under the ground"), "{why}");
    }

    #[test]
    fn running_at_speed_is_fine() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        for i in 1..=20 {
            r.want(Accept, 0.5, 100.0 + f64::from(i) * 10.5, 50.0, 100.0, None);
        }
        r.want(Accept, 0.5, 310.0, 50.0, 100.0, still());
        r.want(Accept, 5.0, 310.0, 50.0, 100.0, None);
    }

    #[test]
    fn too_fast() {
        let cases = [
            ("running", running(), 21.0, true),
            ("running too fast", running(), 30.0, false),
            ("walking at a run", mv(1, "walk"), 21.0, false),
            ("walking", mv(1, "walk"), 7.5, true),
            ("sprinting, which there isn't", mv(1, "sprint"), 42.0, false),
            ("swimming at a run", swimming(), 21.0, false),
            ("standing still, moving", still(), 10.0, false),
            ("backing up at a run", mv(-1, "run"), 21.0, false),
        ];
        for (name, m, ft, ok) in cases {
            let mut r = reporter();
            r.want(Accept, 0.1, 100.0, 50.0, 100.0, m);
            let (v, why) = r.report(1.0, 100.0 + ft, 50.0, 100.0, None);
            assert_eq!(v, if ok { Accept } else { Correct }, "{name}: {why}");
        }
    }

    #[test]
    fn teleporting() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        let why = r.want(Correct, 0.5, 600.0, 50.0, 100.0, None);
        assert!(why.contains("moved 500 ft"), "{why}");
        // Reports sent before the client took the correction are let go, then it goes on from there.
        r.want(Ignore, 0.1, 610.0, 50.0, 100.0, None);
        r.want(Accept, 0.3, 105.0, 50.0, 100.0, None);
        r.want(Accept, 0.5, 115.0, 50.0, 100.0, None);
    }

    #[test]
    fn a_correction_not_taken_in_time_counts() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Correct, 0.5, 600.0, 50.0, 100.0, None);
        let why = r.want(Correct, 3.0, 610.0, 50.0, 100.0, None);
        assert_eq!(why, "didn't take a correction");
    }

    #[test]
    fn the_first_report_starts_where_it_entered() {
        let mut r = reporter();
        r.want(Correct, 0.1, 300.0, 50.0, 100.0, running());

        // A moment in, it may have moved a little; the client says how high the ground is.
        let mut r = reporter();
        r.want(Accept, 0.2, 108.0, 12.0, 100.0, running());
        assert_eq!(r.m.at[1], 12.0);
    }

    #[test]
    fn a_report_before_it_entered_is_ignored() {
        let mut m = Motion::new(START);
        let r = Report {
            t: 1.0,
            at: [0.0; 3],
            mv: None,
        };
        assert_eq!(m.check(&r, [0.0; 3], START - 1.0, None).0, Ignore);
    }

    #[test]
    fn a_client_with_no_clock_is_timed_by_the_servers() {
        let mut m = Motion::new(START);
        let at = [100.0, 50.0, 100.0];
        assert_eq!(
            m.check(
                &Report {
                    t: 0.0,
                    at,
                    mv: running()
                },
                at,
                START + 0.1,
                None
            )
            .0,
            Accept
        );
        let ahead = [120.0, 50.0, 100.0];
        assert_eq!(
            m.check(
                &Report {
                    t: 0.0,
                    at: ahead,
                    mv: None
                },
                at,
                START + 1.1,
                None
            )
            .0,
            Accept
        );
    }

    #[test]
    fn clock_running_ahead() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 1.0, 121.0, 50.0, 100.0, None);
        // A report that's late arriving is from earlier, by the client's clock.
        r.ahead = -0.3;
        r.want(Accept, 1.0, 135.7, 50.0, 100.0, None);
        r.ahead = 0.0;
        for i in 0..6 {
            r.want(Accept, 1.0, 142.0 + 21.0 * f64::from(i + 1), 50.0, 100.0, None);
        }
        // Then a client whose clock runs fast gets more time to move in than the server gave it.
        r.ahead = 2.0;
        let why = r.want(Correct, 1.0, 142.0 + 21.0 * 7.0 + 42.0, 50.0, 100.0, None);
        assert!(why.contains("clock ran 2.0 s ahead"), "{why}");
    }

    #[test]
    fn clock_going_backward() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.ahead = -1.0;
        assert_eq!(
            r.want(Correct, 0.5, 100.0, 50.0, 100.0, None),
            "clock went backward"
        );
    }

    #[test]
    fn rising() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, still());
        // Standing still, it can't rise more than the slack, but a jump takes it higher.
        r.want(Accept, 0.5, 100.0, 53.0, 100.0, None);
        r.want(Correct, 0.5, 100.0, 60.0, 100.0, None);

        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, still());
        r.want(
            Accept,
            0.1,
            100.0,
            50.0,
            100.0,
            Some(Move {
                gait: "run".into(),
                jump: true,
                ..Default::default()
            }),
        );
        r.want(Accept, 0.3, 100.0, 56.0, 100.0, None);

        // Running uphill rises with the ground.
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, running());
        r.want(Accept, 0.5, 110.0, 60.0, 100.0, None);
        r.want(Correct, 0.5, 120.0, 90.0, 100.0, None);
    }

    #[test]
    fn swimming_rises_as_fast_as_it_swims() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, swimming());
        r.want(Accept, 1.0, 100.0, 66.0, 100.0, None);
    }

    #[test]
    fn falling() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 300.0, 100.0, still());
        // Off a cliff: down as fast as gravity takes it, and no faster.
        r.want(Accept, 0.5, 100.0, 300.0 - 6.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 300.0 - 24.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 300.0 - 54.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 300.0 - 96.0, 100.0, None);
        r.want(Correct, 0.5, 100.0, 0.0, 100.0, None);

        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 300.0, 100.0, still());
        r.want(Accept, 0.5, 100.0, 294.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 276.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 250.0, 100.0, None);
        r.want(Accept, 0.5, 100.0, 250.0, 100.0, None); // landed
        assert_eq!(r.m.last_fall, Some(Fall { ft: 50.0, s: 1.5 }));
    }

    #[test]
    fn too_many_corrections_drops() {
        let mut r = reporter();
        r.want(Accept, 0.1, 100.0, 50.0, 100.0, still());
        for _ in 0..MAX_CORRECTIONS {
            r.want(Correct, 3.0, 1000.0, 50.0, 100.0, None);
        }
        r.want(Drop, 3.0, 1000.0, 50.0, 100.0, None);
    }

    #[test]
    fn cleans_a_move() {
        let m = Move {
            forward: 5,
            strafe: -3,
            turn: 0,
            gait: "sprint".into(),
            sit: true,
            ..Default::default()
        };
        let c = clean(&m);
        assert_eq!(
            (c.forward, c.strafe, c.gait.as_str(), c.sit),
            (1, -1, "run", false)
        );
        let sitting = clean(&Move {
            gait: "walk".into(),
            sit: true,
            ..Default::default()
        });
        assert!(sitting.sit);
        assert_eq!(sitting.gait, "walk");
    }

    /// A structure from the Go server's testdata/structures.json, placed at the origin, as the
    /// ground: its footholds over ground far below, and its walls in the way at a body's heights.
    fn structure_case(name: &str) -> Fake {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let structure: wanderdelve_ground::Structure =
            serde_json::from_value(file["structures"][name].clone()).unwrap();
        let placed = std::sync::Arc::new(wanderdelve_ground::place(
            std::sync::Arc::new(wanderdelve_ground::prepare(&structure)),
            [0.0; 3],
            0.0,
        ));
        let walls = placed.clone();
        Fake {
            at: Box::new(move |x, z| Sample {
                footholds: placed.footholds(x, z, wanderdelve_ground::max_climb()),
                ..sample(-100.0, f64::NAN)
            }),
            enters: Box::new(move |a, b| {
                [2.0, 3.5, 5.0]
                    .iter()
                    .any(|up| {
                        walls.enters(
                            [a[0], a[1] + up, a[2]],
                            [b[0], b[1] + up, b[2]],
                            wanderdelve_ground::Through::Walking,
                        )
                    })
                    .then(|| "a structure".to_string())
            }),
        }
    }

    #[test]
    fn stepping_off_a_stairs_side() {
        // Stairs up 14 ft from z 20 to 4, x 25 to 29, with a wall past their side from x 30.5.
        let strafe = || {
            Some(Move {
                strafe: -1,
                gait: "run".into(),
                ..Default::default()
            })
        };
        let mut r = on_ground(structure_case("flanked"), 7.0);
        (r.at[0], r.at[2]) = (27.0, 12.0);
        r.want(Accept, 0.1, 27.0, 7.0, 12.0, strafe());
        // Off the side and falling, the straight line from the last report cuts the stair's corner.
        r.want(Accept, 0.5, 29.45, 2.67, 12.0, None);
        r.want(Accept, 0.5, 29.45, 0.0, 12.0, None);
        // Into the wall isn't clear either way.
        let mut r = on_ground(structure_case("flanked"), 7.0);
        (r.at[0], r.at[2]) = (27.0, 12.0);
        r.want(Accept, 0.1, 27.0, 7.0, 12.0, strafe());
        assert_eq!(
            r.want(Correct, 0.5, 31.5, 4.0, 12.0, None),
            "walked into a structure"
        );
    }

    #[test]
    fn dropping_through_a_floor() {
        // From the loft down through its floor, rather than down its stairwell.
        let mut r = on_ground(structure_case("flanked"), 14.0);
        (r.at[0], r.at[2]) = (10.0, 12.0);
        r.want(Accept, 0.1, 10.0, 14.0, 12.0, still());
        assert_eq!(
            r.want(Correct, 0.8, 11.0, 0.0, 12.0, None),
            "walked into a structure"
        );
    }

    #[test]
    fn at_a_stairs_edge_the_client_says_whether_it_stands() {
        // The stairs' east side is at x 29, 7 ft up at z 12. Just past it, by the server's
        // reckoning, the client still stands on the stair, report after report.
        let mut r = on_ground(structure_case("flanked"), 7.0);
        (r.at[0], r.at[2]) = (27.0, 12.0);
        r.want(Accept, 0.1, 27.0, 7.0, 12.0, still());
        for _ in 0..12 {
            r.want(Accept, 0.25, 29.3, 7.0, 12.0, still());
        }
        // Crossing back and forth over the edge is no climb.
        for x in [28.8, 29.4, 28.9, 29.5] {
            r.want(Accept, 0.25, x, 7.0, 12.0, still());
        }
    }

    #[test]
    fn away_from_an_edge_the_checks_stay_strict() {
        // Over a foot past the stairs' side, it's floating.
        let mut r = on_ground(structure_case("flanked"), 7.0);
        (r.at[0], r.at[2]) = (27.0, 12.0);
        r.want(Accept, 0.1, 27.0, 7.0, 12.0, still());
        let mut said = Vec::new();
        for _ in 0..8 {
            said.push(r.report(0.25, 30.2, 7.0, 12.0, still()).1);
        }
        assert!(said.iter().any(|why| why.starts_with("floated")), "{said:?}");
        // From the floor beside the stairs, up onto their side, is too steep a climb.
        let mut r = on_ground(structure_case("flanked"), 0.0);
        (r.at[0], r.at[2]) = (29.8, 12.0);
        r.want(Accept, 0.1, 29.8, 0.0, 12.0, still());
        let why = r.want(Correct, 0.25, 29.3, 7.0, 12.0, running());
        assert!(why.starts_with("climbed") || why.starts_with("rose"), "{why}");
    }
}
