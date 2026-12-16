//! Making ids for what's new: letters and digits that come out the same each time from what the
//! thing is and where, or the words of its name.

use std::collections::BTreeSet;

/// An id from `seed`, the same each time: `start` and `letters` base-36 characters, none of those
/// `taken`, which it joins.
pub(crate) fn from_seed(seed: &str, start: &str, letters: usize, taken: &mut BTreeSet<String>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    loop {
        let mut v = h;
        let mut id = start.to_string();
        for _ in 0..letters {
            id.push(DIGITS[(v % 36) as usize] as char);
            v /= 36;
        }
        if taken.insert(id.clone()) {
            return id;
        }
        h = h.wrapping_mul(0x0100_0000_01b3).wrapping_add(1);
    }
}

/// The words of `name` in lowercase joined by dashes: empty where it has no plain letters or digits.
pub(crate) fn dashed(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words.join("-")
}

/// The words of `name` joined by dashes, or `nameless` where it has none, with a number after it
/// when it's one of `taken`.
pub(crate) fn from_name(name: &str, nameless: &str, taken: &BTreeSet<&str>) -> String {
    let mut base = dashed(name);
    if base.is_empty() {
        base = nameless.to_string();
    }
    if !taken.contains(base.as_str()) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken.contains(id.as_str()))
        .expect("a free id")
}
