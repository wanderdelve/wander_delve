//! How a bot keeping off harm (keep_off_harm) gets out of it: out of a harmful area as any bot
//! does, and out of a cave's lava to the nearest dry ground it can stand on, using a dash, blink
//! or glide of its own on the way, aimed the way out. Its controls keep it from stepping into
//! either.

use wanderdelve_rules::combat::Ability;

use super::controls::{Controls, STEP_FT};
use super::fight::Fight;
use super::state::State;

/// How far round it looks for dry ground, in feet, and how many ways.
const LOOK_FT: [f64; 6] = [3.0, 6.0, 10.0, 15.0, 22.0, 30.0];
const WAYS: usize = 16;

impl Fight {
    /// Has the bot use a move of its own that carries it ahead, facing `dir` (a unit [x, z]),
    /// when one's ready, saying whether it did.
    pub(super) fn escape(&mut self, s: &State, c: &mut Controls, dir: [f64; 2], now: f64) -> bool {
        let Some(class) = s.class.clone() else {
            return false;
        };
        if !self.may_press(s, now) {
            return false;
        }
        let Some(id) = self
            .any_of(s, &class)
            .into_iter()
            .find(|a| carries_ahead(a) && self.ready(s, a, now))
            .map(|a| a.id.clone())
        else {
            return false;
        };
        c.face(c.at[0] + dir[0], c.at[2] + dir[1]);
        self.press(c, &id, 0, now);
        true
    }
}

/// Whether a use of `a` moves its user ahead, with no target: a dash, a blink or a glide.
fn carries_ahead(a: &Ability) -> bool {
    matches!(a.target.as_str(), "" | "self" | "none")
        && a.effects.iter().any(|e| {
            e.r#type == "move"
                && matches!(e.affects.as_str(), "" | "self")
                && e.to.is_empty()
                && matches!(e.kind.as_str(), "dash" | "blink" | "glide")
        })
}

/// The way out of a cave's lava the bot's standing in, to the nearest ground it can stand on
/// with none, and how far that is: None when it's not in lava or sees no way out.
pub(super) fn out_of_lava(c: &Controls) -> Option<([f64; 2], f64)> {
    let g = c.ground.as_ref()?;
    let at = c.at;
    let burning = matches!(g.at(at[0], at[2]), Ok(Some(s)) if s.lava_for(at[1]).is_some());
    if !burning {
        return None;
    }
    for far in LOOK_FT {
        for k in 0..WAYS {
            let turn = k as f64 / WAYS as f64 * std::f64::consts::TAU;
            let dir = [turn.sin(), turn.cos()];
            let (x, z) = (at[0] + dir[0] * far, at[2] + dir[1] * far);
            let Ok(Some(s)) = g.at(x, z) else { continue };
            let dry = s
                .stand(at[1], STEP_FT)
                .is_some_and(|st| s.lava_for(st.at).is_none());
            if dry {
                return Some((dir, far));
            }
        }
    }
    None
}

/// Whether the bot knows a move that carries it ahead, for tests.
#[cfg(test)]
pub(super) fn knows_escape(class: &wanderdelve_rules::combat::Class) -> bool {
    class.abilities.iter().any(carries_ahead)
}
