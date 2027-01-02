//! The placed mobs' and NPCs' bodies in the view, as they look in play, standing where they're put
//! and facing their way. They're built on a thread of their own, those in view and nearest first,
//! so a frame never waits on one, and only the nearest are drawn, so a busy Land doesn't stall.

use std::sync::Arc;

use serde_json::Value;
use wanderdelve_edit::Editing;
use wanderdelve_render::Camera;
use wanderdelve_render::characters::cast::{Cast, Kit, Stance, Unit};
use wanderdelve_render::characters::figures::Figure;

/// How far off a placed unit's body still shows, feet.
const BODIES_FT: f64 = 600.0;
/// The most bodies shown at once, the nearest.
const MOST_BODIES: usize = 120;

/// A placed unit as it's drawn: where it stands, its height None on the ground wherever that is.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Placed {
    pub id: i64,
    pub at: (f64, Option<f64>, f64),
    pub yaw: f64,
    pub look: Value,
    pub npc: bool,
    pub variants: i64,
}

/// What the units were last read for: the Land's record edits, and the dungeon size shown.
type ReadFor = (u64, Option<i64>);

/// The bodies, and the units as the Land's placed things last stood: the ground's edits don't
/// read them again, only where those standing on it stand.
#[derive(Default)]
pub(super) struct UnitBodies {
    cast: Option<Cast>,
    placed: Option<(ReadFor, Vec<Placed>)>,
}

/// A number for a unit's id that stays the same from frame to frame, for its body.
pub(super) fn body_id(id: &str) -> i64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    (h >> 1) as i64
}

/// Every placed unit whose kind is found.
fn placed_of(editing: &mut Editing, shown: Option<i64>) -> Vec<Placed> {
    let mut out = Vec::new();
    for u in editing.units() {
        if !super::sizes::shows(editing, shown, &u) {
            continue;
        }
        let Some((look, variants)) = editing.unit_look(&u) else {
            continue;
        };
        out.push(Placed {
            id: body_id(&u.id),
            at: u.at,
            yaw: u.yaw.to_radians(),
            look,
            npc: u.is_npc(),
            variants,
        });
    }
    out
}

/// Those of `placed` within BODIES_FT of `eye` across the ground, at most MOST_BODIES of them,
/// nearest first.
pub(super) fn nearest(placed: &[Placed], eye: [f64; 3]) -> Vec<&Placed> {
    let gap = |p: &Placed| (p.at.0 - eye[0]).hypot(p.at.2 - eye[2]);
    let mut near: Vec<(f64, &Placed)> = placed
        .iter()
        .map(|p| (gap(p), p))
        .filter(|(d, _)| *d <= BODIES_FT)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(MOST_BODIES).map(|(_, p)| p).collect()
}

impl UnitBodies {
    /// The figures of the placed units near `camera` in size `shown` of a dungeon, standing idle, as the Land's edits now
    /// stand: a unit dragged or turned moves with it.
    pub(super) fn frame(
        &mut self,
        editing: &mut Editing,
        kit: &Arc<Kit>,
        camera: &Camera,
        dt: f64,
        shown: Option<i64>,
    ) -> Vec<Figure> {
        let edits = (editing.edits()[1], shown);
        if self.placed.as_ref().is_none_or(|(at, _)| *at != edits) {
            self.placed = Some((edits, placed_of(editing, shown)));
        }
        let Some((_, placed)) = &self.placed else {
            return Vec::new();
        };
        let eye = camera.at.to_array().map(f64::from);
        let ground = |x: f64, z: f64| editing.height_before_stroke(x, z).unwrap_or(0.0);
        let mut units: Vec<Unit<'_>> = nearest(placed, eye)
            .into_iter()
            .map(|p| Unit {
                id: p.id,
                look: &p.look,
                npc: p.npc,
                variants: p.variants,
                at: [p.at.0, p.at.1.unwrap_or_else(|| ground(p.at.0, p.at.2)), p.at.2],
                yaw: p.yaw,
                stance: Stance::default(),
                act: None,
                hidden: false,
                stealthed: false,
                size: 0.0,
            })
            .collect();
        crate::cast::by_need(&mut units, None, camera);
        self.cast
            .get_or_insert_with(Cast::behind)
            .frame_shared(kit, &units, dt)
    }

    /// Lets go of the bodies, while they're hidden.
    pub(super) fn clear(&mut self) {
        self.cast = None;
        self.placed = None;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{BODIES_FT, MOST_BODIES, Placed, body_id, nearest};

    fn at(id: &str, x: f64) -> Placed {
        Placed {
            id: body_id(id),
            at: (x, None, 0.0),
            yaw: 0.0,
            look: Value::Null,
            npc: false,
            variants: 0,
        }
    }

    #[test]
    fn a_units_body_keeps_its_number_and_others_have_their_own() {
        assert_eq!(body_id("unit0001"), body_id("unit0001"));
        assert_ne!(body_id("unit0001"), body_id("unit0002"));
        assert!(body_id("unit0001") >= 0);
    }

    #[test]
    fn only_the_nearest_bodies_show_nearest_first() {
        let placed = vec![at("far", BODIES_FT + 10.0), at("b", 50.0), at("a", 10.0)];
        let near: Vec<i64> = nearest(&placed, [0.0; 3]).iter().map(|p| p.id).collect();
        assert_eq!(near, vec![body_id("a"), body_id("b")]);
        let crowd: Vec<Placed> = (0..MOST_BODIES + 30)
            .map(|i| at(&format!("u{i}"), i as f64))
            .collect();
        let near = nearest(&crowd, [0.0; 3]);
        assert_eq!(near.len(), MOST_BODIES);
        assert_eq!(near[0].id, body_id("u0"));
    }
}
