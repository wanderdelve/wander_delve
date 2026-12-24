//! Checking the ladders placed on a Land or in a dungeon: not too long or too flat, and with
//! somewhere to stand at each end.

use wanderdelve_ground::ladders::{LEAST_LADDER_STEEPNESS, LONGEST_LADDER_FT, Ladder};
use wanderdelve_nav::ladder_landing;

use crate::Editing;
use crate::ready::Found;

impl Editing {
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
