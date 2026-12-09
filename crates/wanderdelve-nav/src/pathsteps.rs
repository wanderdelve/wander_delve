//! The steps a search has walked, kept for a continent's ground: the ground and what stands on it
//! don't change while the game runs, so a step walked once needn't be walked again, by that walker or
//! another that walks the same way. A port of the Go server's pathsteps.go.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use crate::ground::{NavGround, Wrap};
use crate::pathing::walk_line;

/// How many steps a ground's PathSteps keeps before it forgets them all.
pub(crate) const PATH_STEPS_MOST: usize = 200_000;

/// Where each step a search takes between cells gets to, for one continent's ground.
pub(crate) struct PathSteps {
    pub(crate) kept: Mutex<HashMap<PathStep, PathStepTo>>,
    pub(crate) most: usize,
}

/// A step a walker takes from a place to a cell's middle, at its height.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PathStep {
    pub(crate) from: [f64; 3],
    pub(crate) to_x: f64,
    pub(crate) to_z: f64,
    /// How far it strides across dips (StrideGround).
    pub(crate) stride: f64,
    /// 0, or 1 kept out of deep water, 2 kept in it (KeptGround).
    pub(crate) water: i8,
    /// Whether it climbs as a mob (StrideGround).
    pub(crate) mob: bool,
}

impl PathStep {
    fn bits(&self) -> ([u64; 3], u64, u64, u64, i8, bool) {
        (
            self.from.map(f64::to_bits),
            self.to_x.to_bits(),
            self.to_z.to_bits(),
            self.stride.to_bits(),
            self.water,
            self.mob,
        )
    }
}

impl PartialEq for PathStep {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for PathStep {}

impl Hash for PathStep {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bits().hash(state);
    }
}

/// Where a step gets to, as walk_line says.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathStepTo {
    end: [f64; 3],
    ok: bool,
    cost: f64,
}

impl PathSteps {
    pub(crate) fn new(most: usize) -> PathSteps {
        PathSteps {
            kept: Mutex::new(HashMap::new()),
            most,
        }
    }

    /// walk_line's way from a to b, the step k, walked the first time it's asked for.
    pub(crate) fn walk(
        &self,
        g: &dyn NavGround,
        k: PathStep,
        a: [f64; 3],
        b: [f64; 3],
    ) -> ([f64; 3], bool, f64) {
        if let Some(to) = self.kept.lock().unwrap_or_else(|e| e.into_inner()).get(&k) {
            return (to.end, to.ok, to.cost);
        }
        let (end, walked, cost) = walk_line(g, a, b);
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() >= self.most {
            kept.clear();
        }
        kept.insert(
            k,
            PathStepTo {
                end,
                ok: walked,
                cost,
            },
        );
        (end, walked, cost)
    }
}

/// The steps kept for the ground under g's walker, and the step g's walker takes, with no places
/// yet; or None where the ground isn't one that keeps them, or the walker's watched for dips, which
/// kept steps don't say.
pub(crate) fn steps_of(g: &dyn NavGround) -> (Option<Arc<PathSteps>>, PathStep) {
    let mut step = PathStep::default();
    let mut g = g;
    loop {
        match g.wraps() {
            Some((inner, Wrap::Stride { stride, mob, .. })) => {
                (step.stride, step.mob, g) = (stride, mob, inner);
            }
            Some((inner, Wrap::Kept { aquatic })) => {
                (step.water, g) = (if aquatic { 2 } else { 1 }, inner);
            }
            Some((_, Wrap::DipWatch(_))) => return (None, step),
            None => {
                let Some(k) = g.keeper() else {
                    return (None, step);
                };
                let kept = k.keep("pathSteps", &mut || Arc::new(PathSteps::new(PATH_STEPS_MOST)));
                return (kept.downcast::<PathSteps>().ok(), step);
            }
        }
    }
}

/// Where a walker gets to from a toward the cell's middle at (x, z), at a's height, as walk_line
/// says, by the kept steps where they're given.
pub(crate) fn step_to(
    g: &dyn NavGround,
    steps: Option<&PathSteps>,
    mut step: PathStep,
    a: [f64; 3],
    x: f64,
    z: f64,
) -> ([f64; 3], bool, f64) {
    let b = [x, a[1], z];
    let Some(steps) = steps else {
        return walk_line(g, a, b);
    };
    (step.from, step.to_x, step.to_z) = (a, x, z);
    steps.walk(g, step, a, b)
}

#[cfg(test)]
mod tests;
