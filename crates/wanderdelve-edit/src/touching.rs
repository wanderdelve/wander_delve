//! Water touched up by hand, but never the sea: which cells are wet, and how they run. Ports of the
//! old browser editor's `wet` and `waterFlow` ops (`waterOps.js`).

use std::collections::BTreeMap;

use wanderdelve_ground::plate::{MAX_FLOW, flow_code};
use wanderdelve_source::edit::Square;
use wanderdelve_source::grid::Water;

use crate::draft::{Draft, SEA, square_of};
use crate::wetting::Area;

/// The squares of `area` with water in them that's not the sea, and which of their cells are in it.
fn touched(draft: &Draft, area: &Area) -> BTreeMap<Square, u64> {
    let mut out: BTreeMap<Square, u64> = BTreeMap::new();
    for cell in area.cells().cells() {
        if draft.corners(cell).is_some() {
            let (square, bit) = square_of(cell);
            *out.entry(square).or_default() |= 1 << bit;
        }
    }
    out.retain(|&square, _| {
        let w = draft.water(square);
        w.wet != 0 && w.kind != SEA
    });
    out
}

/// Wets the dry cells in `area` at their square's level, where it has water, or dries the wet ones.
pub fn wet(draft: &mut Draft, area: &Area, wet: bool) {
    for (square, bits) in touched(draft, area) {
        let was = draft.water(square);
        let now = if wet { was.wet | bits } else { was.wet & !bits };
        if now != was.wet {
            draft.set_water(square, Water { wet: now, ..was });
        }
    }
}

/// Runs the water in `area` `direction` degrees from east toward south at `speed` ft/s, 0 for
/// still.
pub fn run(draft: &mut Draft, area: &Area, direction: f64, speed: f64) -> Result<(), String> {
    let angle = direction.to_radians();
    let code = flow_code(speed * angle.cos(), speed * angle.sin());
    let mut any = false;
    for (square, bits) in touched(draft, area) {
        let bits = bits & draft.water(square).wet;
        if bits == 0 {
            continue;
        }
        any = true;
        let mut runs = draft.flows(square).unwrap_or([0; 64]);
        for (k, run) in runs.iter_mut().enumerate() {
            if bits >> k & 1 == 1 {
                *run = code;
            }
        }
        draft.set_flows(square, Some(runs));
    }
    if any {
        Ok(())
    } else {
        Err("there's no water there but the sea".into())
    }
}

/// Why water can't run so, if it can't.
pub fn check_run(direction: f64, speed: f64) -> Result<(), String> {
    if !direction.is_finite() {
        return Err("give the direction it runs, in degrees from east toward south".into());
    }
    if !(0.0..=MAX_FLOW).contains(&speed) {
        return Err(format!(
            "give a speed from 0, for still, to {MAX_FLOW} ft a second"
        ));
    }
    Ok(())
}
