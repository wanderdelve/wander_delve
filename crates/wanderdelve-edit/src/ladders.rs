//! Checking the ladders placed on a Land or in a dungeon: not too long or too flat, and with
//! somewhere to stand at each end.

use wanderdelve_ground::ladders::{LEAST_LADDER_STEEPNESS, LONGEST_LADDER_FT, Ladder};
use wanderdelve_nav::ladder_landing;
use wanderdelve_source::placements::{MOST_SEGMENTS, Placement, Spots};

use crate::Editing;
use crate::ready::Found;

/// How a ladder stands to reach from its foot to its top: its turn (degrees, as a placement keeps
/// it), its tilt (degrees, leaning back for less than 0), how many segments and its scale. Its
/// front, where climbers stand, faces away from where it leans.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub turn: f64,
    pub tilt: f64,
    pub segments: u16,
    pub scale: f64,
}

/// The least and most a ladder's scaled to fit a whole number of segments.
const FIT_SCALE: [f64; 2] = [0.25, 5.0];

/// How a ladder of a kind `step` ft a segment stands from `foot` to reach `top`: as many
/// segments as come nearest, scaled a little to fit them. Its turn is kept to 64ths of a turn, so
/// it leans toward `top` within 3°.
pub fn reaching(step: f64, foot: [f64; 3], top: [f64; 3]) -> Result<Reach, String> {
    let d: [f64; 3] = [0, 1, 2].map(|k| top[k] - foot[k]);
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if d[1] <= 0.0 {
        return Err("its top has to be higher than its foot".into());
    }
    if length > LONGEST_LADDER_FT {
        return Err(format!(
            "it'd be {length:.0} ft long, longer than {LONGEST_LADDER_FT} ft"
        ));
    }
    let segments = (length / step).round().clamp(1.0, f64::from(MOST_SEGMENTS));
    let scale = (length / (segments * step)).clamp(FIT_SCALE[0], FIT_SCALE[1]);
    let across = d[0].hypot(d[2]);
    // Its front faces away from its top, across the ground; an upright one faces south.
    let turn = if across > 1e-9 {
        (-d[0]).atan2(-d[2]).to_degrees().rem_euclid(360.0)
    } else {
        0.0
    };
    Ok(Reach {
        turn: crate::placing::turn_of(turn),
        tilt: crate::placing::ten_thousandth(-across.atan2(d[1]).to_degrees()),
        segments: segments as u16,
        scale: (scale * 100.0).round() / 100.0,
    })
}

impl Editing {
    /// Places ladder `p` from where it stands up to `top`, as `reaching` says, its spots its
    /// kind's unless it has its own. Gives it as placed.
    pub fn place_ladder(&mut self, mut p: Placement, top: [f64; 3]) -> Result<Placement, String> {
        let objects = self.objects()?;
        let key = self.kind_key(&p.kind);
        let kind = objects
            .entry(&key)
            .ok_or_else(|| format!("no package has {}", p.kind))?;
        if kind.ladder.is_none() {
            return Err(format!("{} isn't a ladder", p.kind));
        }
        let step = kind
            .step
            .map_or(kind.height, |s| (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt());
        let ground = || self.terrain.height_at(p.x(), p.z()).map(|y| y + p.lift);
        let foot_y = p.y().or_else(ground).ok_or("there's no ground under its foot")?;
        let r = reaching(step, [p.x(), foot_y, p.z()], top)?;
        (p.turn, p.tilt, p.segments, p.scale) = (r.turn, r.tilt, r.segments, r.scale);
        self.place_object(p)
    }

    /// Object kind `kind` as the packages' objects are keyed, `<slug>:<id>`: a bare id is the
    /// package's own.
    fn kind_key(&self, kind: &str) -> String {
        match kind.contains(':') {
            true => kind.to_string(),
            false => format!("{}:{kind}", self.slug()),
        }
    }

    /// Ladder `p`'s spots with `foot` or `top` in place of its own, or its kind's where it has
    /// none.
    pub fn ladder_spots(
        &mut self,
        p: &Placement,
        foot: Option<[f64; 3]>,
        top: Option<[f64; 3]>,
    ) -> Result<Spots, String> {
        let objects = self.objects()?;
        let key = self.kind_key(&p.kind);
        let own = p.spots.or_else(|| objects.entry(&key).and_then(|k| k.ladder));
        let own = own.ok_or_else(|| format!("{} isn't a ladder", p.kind))?;
        Ok(Spots {
            foot: foot.unwrap_or(own.foot),
            top: top.unwrap_or(own.top),
        })
    }

    /// The ladders that can't be climbed as they're placed, each once for each thing wrong. None
    /// till the packages are read, which say what kinds are ladders.
    pub(crate) fn ladders_not_ready(&self) -> Result<Vec<Found>, String> {
        if self.surface.as_ref().and_then(|s| s.set.as_ref()).is_none() {
            return Ok(Vec::new());
        }
        let (ground, _) = self.ground_as_edited()?;
        let ladders = ground.ladders().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for l in ladders {
            let mut say = |why: &str, say: String, fix: &str| out.push(found(&l, why, say, fix));
            if l.length() > LONGEST_LADDER_FT {
                say(
                    "long",
                    format!(
                        "it's {:.0} ft long, longer than {LONGEST_LADDER_FT} ft",
                        l.length()
                    ),
                    "take segments off it",
                );
            }
            if l.steepness() < LEAST_LADDER_STEEPNESS {
                say(
                    "flat",
                    format!(
                        "it leans to {:.0}°, flatter than {LEAST_LADDER_STEEPNESS}°",
                        l.steepness()
                    ),
                    "stand it more upright, or make it a ramp or stairs",
                );
            }
            for (end, top) in [("foot", false), ("top", true)] {
                if ladder_landing(&ground, &l, top).is_none() {
                    say(
                        "nowhere",
                        format!("there's nowhere to stand by its {end}"),
                        "move its spot there onto ground, or clear what's in the way",
                    );
                }
            }
        }
        Ok(out)
    }
}

/// What's wrong with ladder `l`, ringing its ends.
fn found(l: &Ladder, why: &str, say: String, fix: &str) -> Found {
    Found {
        kind: "ladder",
        id: l.key.clone(),
        name: "a ladder".into(),
        why: why.into(),
        say,
        fixes: vec![fix.into()],
        at: Some([l.foot[0], l.foot[2]]),
        spots: vec![l.foot, l.top],
        ..Found::default()
    }
}
