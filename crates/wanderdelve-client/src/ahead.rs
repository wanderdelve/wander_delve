//! What's ahead of you, for the actions that pick it without a click: target ahead, talk ahead
//! and use ahead. Ahead is the half circle in front of you, as the game server has facing.

use wanderdelve_protocol::messages::Character;

/// How near something you use has to be, and someone you talk to.
pub const NEAR_FT: f64 = crate::talk::TALK_REACH_FT;

/// Whether `spot` (x, z) is in front of you, at `at` facing `yaw`.
pub fn in_front(at: [f64; 3], yaw: f64, spot: [f64; 2]) -> bool {
    yaw.sin() * (spot[0] - at[0]) + yaw.cos() * (spot[1] - at[2]) >= 0.0
}

/// How far `spot` (x, z) is from `at`, across the ground.
fn gap(at: [f64; 3], spot: [f64; 2]) -> f64 {
    (spot[0] - at[0]).hypot(spot[1] - at[2])
}

/// The nearest of `spots`, each something and where it is, in front of you within `reach`.
pub fn nearest<T>(
    spots: impl IntoIterator<Item = (T, [f64; 2])>,
    at: [f64; 3],
    yaw: f64,
    reach: f64,
) -> Option<T> {
    spots
        .into_iter()
        .map(|(t, spot)| (t, gap(at, spot), spot))
        .filter(|(_, g, spot)| *g <= reach && in_front(at, yaw, *spot))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _, _)| t)
}

/// The enemy to target ahead: the nearest you can fight in front of you within targeting reach.
pub fn enemy<'a>(units: impl IntoIterator<Item = &'a Character>, at: [f64; 3], yaw: f64) -> Option<i64> {
    let fighting = units
        .into_iter()
        .filter(|c| crate::targeting::can_fight(c) && !c.untargetable)
        .map(|c| (c.id, [c.at[0], c.at[2]]));
    nearest(fighting, at, yaw, crate::targeting::TARGET_FT)
}

/// The one to talk to ahead: the nearest living NPC that talks, in front of you and near.
pub fn friend<'a>(units: impl IntoIterator<Item = &'a Character>, at: [f64; 3], yaw: f64) -> Option<i64> {
    let talking = units
        .into_iter()
        .filter(|c| c.talk.is_some() && !c.dead)
        .map(|c| (c.id, [c.at[0], c.at[2]]));
    nearest(talking, at, yaw, NEAR_FT)
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;
