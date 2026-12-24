//! Ladders: placed objects of a kind that's a ladder, climbed by using one, and where each puts
//! you at its ends.

use wanderdelve_source::placements::Spots;

use crate::placements::Placement;
use crate::{Ground, KindEntry, Result, Thing, turned};

/// What a ladder's key starts with, before its placement's id or where it stands.
pub const LADDER_PREFIX: &str = "ladder:";

/// The least a ladder puts you from its foot's or its top's middle, feet, so you stand clear of it.
pub const LADDER_CLEAR_FT: f64 = 1.5;
/// The longest a ladder can be, feet, from foot to top.
pub const LONGEST_LADDER_FT: f64 = 256.0;
/// The least steep a ladder can stand, degrees from level: any flatter is a slope to walk.
pub const LEAST_LADDER_STEEPNESS: f64 = 51.0;

/// A ladder as it stands, in continent feet.
#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    /// What the client uses it by: `ladder:` and its placement's id, or where it stands.
    pub key: String,
    /// Its foot's middle, and its top's: past its last segment.
    pub foot: [f64; 3],
    pub top: [f64; 3],
    /// Where it puts you at its foot and at its top, before the nearest standable ground's found.
    pub foot_spot: [f64; 3],
    pub top_spot: [f64; 3],
    /// Which way it faces, radians about the world's up, as its placement turns it.
    pub facing: f64,
}

impl Ladder {
    /// Placement `p` of a ladder of `kind`, standing as `t`, which puts you at `spots`.
    fn of(p: &Placement, kind: &KindEntry, t: &Thing, spots: Spots) -> Ladder {
        let segments = f64::from(p.segments.max(1));
        let up = kind.step.unwrap_or([0.0, kind.height, 0.0]).map(|v| v * segments);
        let foot = [t.x, t.bottom, t.z];
        let from = |at: [f64; 3], by: [f64; 3]| {
            let turned = turned(by.map(|v| v * t.scale), t.yaw, t.tilt, t.spin);
            [0, 1, 2].map(|k| at[k] + turned[k])
        };
        let top = from(foot, up);
        let key = match p.id.as_str() {
            "" => format!("{LADDER_PREFIX}{:.2},{:.2},{:.2}", foot[0], foot[1], foot[2]),
            id => format!("{LADDER_PREFIX}{id}"),
        };
        Ladder {
            key,
            foot,
            top,
            foot_spot: from(foot, spots.foot),
            top_spot: from(top, spots.top),
            facing: t.yaw,
        }
    }

    /// How long it is from foot to top, feet.
    pub fn length(&self) -> f64 {
        let d: [f64; 3] = [0, 1, 2].map(|k| self.top[k] - self.foot[k]);
        d.iter().map(|v| v * v).sum::<f64>().sqrt()
    }

    /// How steep it stands, degrees from level: 90 for upright.
    pub fn steepness(&self) -> f64 {
        let (dx, dy, dz) = (
            self.top[0] - self.foot[0],
            self.top[1] - self.foot[1],
            self.top[2] - self.foot[2],
        );
        dy.atan2(dx.hypot(dz)).to_degrees()
    }
}

impl Ground {
    /// The ladders placed in its tiles and caves, or a dungeon's: those of a kind that's a ladder.
    pub fn ladders(&self) -> Result<Vec<Ladder>> {
        let mut out = Vec::new();
        for p in self.tile_objects() {
            let Some(kind) = self.built_kind(&p.kind)? else {
                continue;
            };
            let Some(spots) = kind.ladder.map(|own| p.spots.unwrap_or(own)) else {
                continue;
            };
            if let Some(t) = self.stood(&p)? {
                out.push(Ladder::of(&p, &kind, &t, spots));
            }
        }
        Ok(out)
    }
}
