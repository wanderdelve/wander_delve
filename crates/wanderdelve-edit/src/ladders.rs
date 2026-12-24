//! Checking the ladders placed on a Land or in a dungeon: not too long or too flat, and with
//! somewhere to stand at each end.

use std::f64::consts::TAU;

use wanderdelve_ground::KindEntry;
use wanderdelve_ground::ladders::{LEAST_LADDER_STEEPNESS, LONGEST_LADDER_FT, Ladder};
use wanderdelve_ground::turned;
use wanderdelve_nav::ladder_landing;
use wanderdelve_source::placements::{MOST_SEGMENTS, Placement, Spots, TURN_STEP};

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

/// Where a placed ladder stands and puts climbers, in the Land's feet: its foot's middle and its
/// top's, past its last segment, and its spot by each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ends {
    pub foot: [f64; 3],
    pub top: [f64; 3],
    pub foot_spot: [f64; 3],
    pub top_spot: [f64; 3],
}

/// What placing a ladder needs of its kind: how far up each segment goes, as built, and where it
/// puts climbers.
struct LadderKind {
    step: [f64; 3],
    spots: Spots,
}

impl LadderKind {
    fn of(entry: &KindEntry, spots: Spots) -> LadderKind {
        LadderKind {
            step: entry.step.unwrap_or([0.0, entry.height, 0.0]),
            spots,
        }
    }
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
    pub fn place_ladder(&mut self, p: Placement, top: [f64; 3]) -> Result<Placement, String> {
        let p = self.ladder_reaching(p, top)?;
        self.place_object(p)
    }

    /// Ladder `p` stood from where it is up to `top`, as `reaching` says, unplaced: as the
    /// editor shows it while its top's being chosen.
    pub fn ladder_reaching(&mut self, mut p: Placement, top: [f64; 3]) -> Result<Placement, String> {
        let kind = self.ladder_kind(&p.kind)?;
        let s = kind.step;
        let r = reaching(
            (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt(),
            self.ladder_foot(&p)?,
            top,
        )?;
        (p.turn, p.tilt, p.segments, p.scale) = (r.turn, r.tilt, r.segments, r.scale);
        Ok(p)
    }

    /// Whether object kind `kind`, as a placement names it, is a ladder. No kind is till the
    /// packages are read.
    pub fn is_ladder(&mut self, kind: &str) -> bool {
        self.ladder_kind(kind).is_ok()
    }

    /// Ladder kind `kind`, as a placement names it.
    fn ladder_kind(&mut self, kind: &str) -> Result<LadderKind, String> {
        let objects = self.objects()?;
        let entry = objects
            .entry(&self.kind_key(kind))
            .ok_or_else(|| format!("no package has {kind}"))?;
        let spots = entry.ladder.ok_or_else(|| format!("{kind} isn't a ladder"))?;
        Ok(LadderKind::of(entry, spots))
    }

    /// Where ladder `p`'s foot's middle is: at its own height, or on the ground under it.
    fn ladder_foot(&self, p: &Placement) -> Result<[f64; 3], String> {
        let ground = || self.terrain.height_at(p.x(), p.z()).map(|y| y + p.lift);
        let y = p.y().or_else(ground).ok_or("there's no ground under its foot")?;
        Ok([p.x(), y, p.z()])
    }

    /// Where ladder `p` stands and puts climbers, as the ground stands it.
    pub fn ladder_ends(&mut self, p: &Placement) -> Result<Ends, String> {
        let kind = self.ladder_kind(&p.kind)?;
        let spots = p.spots.unwrap_or(kind.spots);
        let foot = self.ladder_foot(p)?;
        let segments = f64::from(p.segments.max(1));
        let up = kind.step.map(|v| v * segments);
        let from = |at: [f64; 3], by: [f64; 3]| {
            let turned = own_to_land(p, by);
            [0, 1, 2].map(|k| at[k] + turned[k])
        };
        let top = from(foot, up);
        Ok(Ends {
            foot,
            top,
            foot_spot: from(foot, spots.foot),
            top_spot: from(top, spots.top),
        })
    }

    /// The spot by ladder `p`'s top, or its foot, that puts climbers at `at`, in the Land's feet:
    /// in its own axes at its scale, to a hundredth of a foot, as its `spots` keep it.
    pub fn ladder_spot_for(&mut self, p: &Placement, top: bool, at: [f64; 3]) -> Result<[f64; 3], String> {
        let ends = self.ladder_ends(p)?;
        let end = if top { ends.top } else { ends.foot };
        let d = [0, 1, 2].map(|k| at[k] - end[k]);
        // Its axes as the Land has them: a turn's inverse is its transpose.
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| own_to_land(p, e));
        Ok(axes.map(|a| {
            let along = (a[0] * d[0] + a[1] * d[1] + a[2] * d[2]) / (p.scale * p.scale);
            (along * 100.0).round() / 100.0
        }))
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

/// `by`, in placement `p`'s own axes at its size, as the Land has it: spun, tilted and turned as
/// the ground stands it.
fn own_to_land(p: &Placement, by: [f64; 3]) -> [f64; 3] {
    let yaw = (p.turn / TURN_STEP).round() / 64.0 * TAU;
    turned(
        by.map(|v| v * p.scale),
        yaw,
        p.tilt.to_radians(),
        p.spin.to_radians(),
    )
}
