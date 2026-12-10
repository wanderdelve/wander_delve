//! The chat filter: bad words in what other players say to you show as asterisks, on your screen
//! only. It's on at first, and /filter or the Options checkbox changes it. It catches words in
//! their usual disguises, letters swapped for look-alikes and numbers, spaced out or repeated, and
//! leaves mild ones be.

use rustrict::{Censor, Type};

/// `text` with its bad words masked.
pub fn censored(text: &str) -> String {
    Censor::from_str(text)
        .with_censor_threshold(Type::MODERATE_OR_HIGHER)
        .censor()
}

/// What `/filter` with `args` after it does while the filter's `on`: the line to show, and the
/// new choice to keep, or `None` to keep it as it is.
pub fn command(args: &str, on: bool) -> (String, Option<bool>) {
    let words: Vec<String> = args.split_whitespace().map(str::to_lowercase).collect();
    match words.as_slice() {
        [] => (
            format!(
                "The chat filter is {}. Use /filter on or /filter off.",
                if on { "on" } else { "off" }
            ),
            None,
        ),
        [w] if w == "on" => (
            "The chat filter is on: bad words others say show as asterisks.".into(),
            Some(true),
        ),
        [w] if w == "off" => ("The chat filter is off.".into(), Some(false)),
        _ => ("Use /filter on or /filter off.".into(), None),
    }
}
