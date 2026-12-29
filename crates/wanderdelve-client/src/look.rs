//! What a new character looks like (`wanderdelve_world::person_look`), and its colors as egui
//! draws them.

pub use wanderdelve_world::person_look::*;

/// A `#rrggbb` color as egui draws it, grey when it isn't one.
pub fn color_of(hex: &str) -> egui::Color32 {
    let hex = hex.trim_start_matches('#');
    let channel = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    match (hex.len(), channel(0), channel(2), channel(4)) {
        (6, Some(r), Some(g), Some(b)) => egui::Color32::from_rgb(r, g, b),
        _ => egui::Color32::GRAY,
    }
}

/// A colour as a hex code, `#rrggbb`.
pub fn hex_of(c: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
