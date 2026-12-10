//! Picking a target, as the old client's `play/combat.js` does: a click picks whoever's chest on
//! screen is nearest it, within PICK_PX; Tab goes through the living on screen within TARGET_FT,
//! nearest first, and back round.

use wanderdelve_protocol::messages::Character;
use wanderdelve_render::Camera;

/// How far from someone's chest on screen a click still picks them, in points.
pub const PICK_PX: f32 = 60.0;
/// How far away you can pick a target, by Tab or a click.
pub const TARGET_FT: f64 = 150.0;
/// How far away your target can go before it's let go, further than TARGET_FT so it doesn't
/// flicker at the edge. Your party is kept anywhere.
pub const DROP_TARGET_FT: f64 = 200.0;
/// How high over a unit's feet its chest is.
const CHEST_FT: f64 = 3.0;

/// A unit as it shows: where its chest is on screen, in points, how far it is from you, and
/// whether it's dead.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub id: i64,
    pub x: f32,
    pub y: f32,
    pub gap: f64,
    pub on_screen: bool,
    pub dead: bool,
}

/// How each of `units`, drawn where each says, shows from `camera` in a view `size` points across, its top left at
/// `corner`, with you at `you`: those that can be targeted and are in front of the camera.
pub fn seen<'a>(
    units: impl IntoIterator<Item = (&'a Character, [f64; 3])>,
    camera: &Camera,
    corner: [f32; 2],
    size: [f32; 2],
    you: [f64; 3],
) -> Vec<Seen> {
    units
        .into_iter()
        .filter(|(c, _)| !c.untargetable)
        .filter_map(|(c, at)| {
            let chest = glam::Vec3::new(at[0] as f32, (at[1] + CHEST_FT) as f32, at[2] as f32);
            let p = camera.to_screen(chest)?;
            let gap = (at[0] - you[0]).hypot(at[2] - you[2]).hypot(at[1] - you[1]);
            Some(Seen {
                id: c.id,
                x: corner[0] + (p.x + 1.0) / 2.0 * size[0],
                y: corner[1] + (1.0 - p.y) / 2.0 * size[1],
                gap,
                on_screen: p.x.abs() <= 1.0 && p.y.abs() <= 1.0,
                dead: c.dead,
            })
        })
        .collect()
}

/// Whether you can fight `unit`, as a right-click on it starts you doing: a living mob that isn't
/// friendly. NPCs and players never are.
pub fn can_fight(unit: &Character) -> bool {
    unit.id < 0 && !unit.npc && !unit.dead && unit.reaction != "friendly"
}

/// The unit within reach nearest a click at (x, y), within PICK_PX of its chest; or None.
pub fn pick_nearest(units: &[Seen], x: f32, y: f32) -> Option<i64> {
    units
        .iter()
        .filter(|u| u.gap <= TARGET_FT)
        .map(|u| (u, (u.x - x).hypot(u.y - y)))
        .filter(|(_, d)| *d <= PICK_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(u, _)| u.id)
}

/// The next to Tab to after `current`: the living on screen within reach, nearest to furthest,
/// and back round to the first after the last.
pub fn next_target(units: &[Seen], current: i64) -> Option<i64> {
    let mut ordered: Vec<&Seen> = units
        .iter()
        .filter(|u| u.on_screen && u.gap <= TARGET_FT && !u.dead)
        .collect();
    ordered.sort_by(|a, b| a.gap.total_cmp(&b.gap));
    let at = ordered.iter().position(|u| u.id == current);
    let next = at.map_or(0, |k| (k + 1) % ordered.len().max(1));
    ordered.get(next).map(|u| u.id)
}

/// Whether you let go of your target `target`, `gap` feet away, or None for one not near you; a
/// member of your party you keep anywhere.
pub fn drops_target(gap: Option<f64>, in_party: bool) -> bool {
    !in_party && gap.is_none_or(|g| g > DROP_TARGET_FT)
}
