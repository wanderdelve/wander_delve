//! Arranging your action bars: carrying an ability from the spellbook or off a slot, and what
//! dropping it does to the bars.

/// What you're carrying: an ability, from a slot or from the spellbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carry {
    pub id: String,
    /// The slot it came off, as bar and slot, or None from the spellbook.
    pub from: Option<(usize, usize)>,
}

/// What dragging the item at `place` out of your bags carries to the bars: its use, if it has one.
pub fn from_bags(inventory: &crate::items::Inventory, place: &str) -> Option<Carry> {
    let item = inventory.at(place)?;
    (!item.r#use.is_empty()).then(|| Carry {
        id: item.r#use.clone(),
        from: None,
    })
}

/// Whether you can pick an ability up off a slot: always, unless you've locked the bars, and
/// then while the spellbook's open.
pub fn can_pick_up(locked: bool, spellbook_open: bool) -> bool {
    !locked || spellbook_open
}

/// The bars with `id` put in a slot.
pub fn placed(bars: &[Vec<String>], (bar, slot): (usize, usize), id: &str) -> Vec<Vec<String>> {
    let mut out = bars.to_vec();
    if let Some(s) = out.get_mut(bar).and_then(|b| b.get_mut(slot)) {
        *s = id.to_string();
    }
    out
}

/// The bars with two slots' abilities swapped, so moving onto an empty slot leaves the first
/// empty.
pub fn swapped(bars: &[Vec<String>], a: (usize, usize), b: (usize, usize)) -> Vec<Vec<String>> {
    let first = bars
        .get(a.0)
        .and_then(|bar| bar.get(a.1))
        .cloned()
        .unwrap_or_default();
    let second = bars
        .get(b.0)
        .and_then(|bar| bar.get(b.1))
        .cloned()
        .unwrap_or_default();
    placed(&placed(bars, a, &second), b, &first)
}

/// The bars after dropping what's carried on a slot, or off the bars with `onto` None: a slot
/// moves or swaps, an ability from the spellbook takes the slot, and a slot dropped off the bars
/// empties. None when nothing changes.
pub fn dropped(
    bars: &[Vec<String>],
    carry: &Carry,
    onto: Option<(usize, usize)>,
) -> Option<Vec<Vec<String>>> {
    match (carry.from, onto) {
        (Some(from), Some(to)) if from == to => None,
        (Some(from), Some(to)) => Some(swapped(bars, from, to)),
        (Some(from), None) => Some(placed(bars, from, "")),
        (None, Some(to)) => Some(placed(bars, to, &carry.id)),
        (None, None) => None,
    }
}

/// What a tap on slot `at` does while you arrange a phone's bars, with `chosen` picked in the
/// spellbook and `held` a slot tapped before: puts what's chosen there; or else holds the slot;
/// or else moves the held slot's to it, swapping, or clears it, tapped twice. Gives the bars,
/// when they change.
pub fn tapped(
    bars: &[Vec<String>],
    chosen: &mut Option<String>,
    held: &mut Option<(usize, usize)>,
    at: (usize, usize),
) -> Option<Vec<Vec<String>>> {
    if let Some(id) = chosen.take() {
        return Some(placed(bars, at, &id));
    }
    match held.take() {
        Some(from) if from == at => Some(placed(bars, at, "")),
        Some(from) => Some(swapped(bars, from, at)),
        None => {
            let filled = bars
                .get(at.0)
                .and_then(|b| b.get(at.1))
                .is_some_and(|id| !id.is_empty());
            *held = filled.then_some(at);
            None
        }
    }
}
