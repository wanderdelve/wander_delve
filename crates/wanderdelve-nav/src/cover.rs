//! What an effect area covers: every surface facing up inside its shape, the ground, water, slabs'
//! and props' tops and caves' floors alike. The server hits those standing on what it covers and
//! the client draws a sheet over the same surfaces, so what's drawn is what hits.

use wanderdelve_ground::Sample;

use crate::NavGround;

/// The steepest a surface faces and is still covered, rise over run: 60° from straight up.
pub const COVER_STEEPEST: f64 = 1.732_050_807_568_877_2;

/// How far up and down a circle, line or cone reaches from its middle where it doesn't say, in feet.
pub const COVER_REACH_FT: f64 = 10.0;

/// The shape an effect area takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Form {
    /// Upright round its middle, `radius` across and `height` up and down.
    #[default]
    Circle,
    /// A strip from its middle `radius` long along `dir`, `width` wide, `height` up and down.
    Line,
    /// A ball `radius` round its middle.
    Sphere,
    /// Lying along `dir` from its middle, `radius` long, `width` thick.
    Tube,
    /// A slice of a circle opening along `dir`, `cone` degrees wide.
    Cone,
}

impl Form {
    /// The form an effect area names, or a circle for one it doesn't know.
    pub fn named(name: &str) -> Form {
        match name {
            "line" => Form::Line,
            "sphere" => Form::Sphere,
            "tube" => Form::Tube,
            "cone" => Form::Cone,
            _ => Form::Circle,
        }
    }
}

/// An effect area's shape where it is now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cover {
    pub form: Form,
    pub center: [f64; 3],
    pub radius: f64,
    pub width: f64,
    /// Which way a line, tube or cone runs, flat and a unit long.
    pub dir: [f64; 2],
    /// How far a circle, line or cone reaches up and down, or COVER_REACH_FT where it's 0.
    pub height: f64,
    /// How wide a cone opens, in degrees.
    pub cone: f64,
}

impl Cover {
    /// How far up and down it reaches from its middle.
    fn reach(&self) -> f64 {
        if self.height > 0.0 {
            self.height
        } else {
            COVER_REACH_FT
        }
    }

    /// Whether point p is inside it, or within `body` ft of it across the ground.
    pub fn holds(&self, p: [f64; 3], body: f64) -> bool {
        let c = self.center;
        let (dx, dy, dz) = (p[0] - c[0], p[1] - c[1], p[2] - c[2]);
        let along = dx * self.dir[0] + dz * self.dir[1];
        let across = dx * self.dir[1] - dz * self.dir[0];
        match self.form {
            Form::Circle => dx.hypot(dz) - body <= self.radius && dy.abs() <= self.reach(),
            Form::Line => {
                along >= -body
                    && along <= self.radius + body
                    && across.abs() <= self.width / 2.0 + body
                    && dy.abs() <= self.reach()
            }
            Form::Sphere => (dx.hypot(dz) - body).max(0.0).hypot(dy) <= self.radius,
            Form::Tube => {
                along >= -body
                    && along <= self.radius + body
                    && (across.abs() - body).max(0.0).hypot(dy) <= self.width / 2.0
            }
            Form::Cone => {
                let gap = dx.hypot(dz);
                if gap - body > self.radius || dy.abs() > self.reach() {
                    return false;
                }
                gap <= body || along / gap >= (self.cone / 2.0).to_radians().cos()
            }
        }
    }

    /// Where it sees p from, for one that needs to: the nearest point of a line's or tube's axis,
    /// or its middle, a sphere's centre or a cone's point.
    pub fn seen_from(&self, p: [f64; 3]) -> [f64; 3] {
        let c = self.center;
        if !matches!(self.form, Form::Line | Form::Tube) {
            return c;
        }
        let along = ((p[0] - c[0]) * self.dir[0] + (p[2] - c[2]) * self.dir[1]).clamp(0.0, self.radius);
        [c[0] + self.dir[0] * along, c[1], c[2] + self.dir[1] * along]
    }

    /// The corners of a box on the ground that holds it, least x and z first.
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        let c = [self.center[0], self.center[2]];
        let r = self.radius;
        match self.form {
            Form::Line | Form::Tube => {
                let end = [c[0] + self.dir[0] * r, c[1] + self.dir[1] * r];
                let half = self.width / 2.0;
                (
                    [c[0].min(end[0]) - half, c[1].min(end[1]) - half],
                    [c[0].max(end[0]) + half, c[1].max(end[1]) + half],
                )
            }
            _ => ([c[0] - r, c[1] - r], [c[0] + r, c[1] + r]),
        }
    }

    /// The lowest and highest it reaches.
    pub fn span(&self) -> (f64, f64) {
        let y = self.center[1];
        let up = match self.form {
            Form::Sphere => self.radius,
            Form::Tube => self.width / 2.0,
            _ => self.reach(),
        };
        (y - up, y + up)
    }
}

/// The heights of the surfaces facing up at a sample, lowest first: the ground, or the water over
/// it, slabs' and props' tops, and caves' floors, but none steeper than COVER_STEEPEST.
pub fn surfaces(s: &Sample) -> Vec<f64> {
    let mut out: Vec<f64> = s.footholds.clone();
    if !s.open && s.steep <= COVER_STEEPEST {
        out.push(s.ground);
    }
    if !s.open && !s.water.is_nan() && s.water > s.ground {
        out.retain(|h| *h != s.ground);
        out.push(s.water);
    }
    for (i, f) in s.floors.iter().enumerate() {
        if s.floor_slopes.get(i).is_none_or(|&m| m <= COVER_STEEPEST) {
            out.push(*f);
        }
    }
    for w in s.pools.iter().filter(|w| w.level < w.ceiling) {
        out.push(w.level);
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    out
}

/// Whether something `body` ft across standing with its feet at `at` stands on what an area covers:
/// the surface it stands on, or its feet where there's no ground to say, is inside it.
pub fn covers(cover: &Cover, ground: Option<&dyn NavGround>, at: [f64; 3], body: f64) -> bool {
    let on = match ground.map(|g| g.at(at[0], at[2])) {
        Some(Ok(Some(s))) => crate::standing_on(ground.expect("ground"), &s, at[1]),
        _ => at[1],
    };
    cover.holds([at[0], on, at[2]], body)
}
