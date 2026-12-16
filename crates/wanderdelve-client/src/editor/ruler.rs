//! What the Measure tool says of a line or a circle laid on the ground: the marks along the line,
//! and how long, far across or big it is.

/// How far apart a ruler's marks can be, feet: a mile, a quarter of one, 500 ft, 100 ft and 10 ft.
const STEPS_FT: [f64; 5] = [5280.0, 1320.0, 500.0, 100.0, 10.0];
/// How long the marks are on the screen, points, the furthest apart first.
const MARKS_PX: [f32; 3] = [14.0, 9.0, 5.0];
/// The nearest marks are to each other on the screen, points.
const LEAST_PX: f64 = 5.0;
const MILE_FT: f64 = 5280.0;
const ACRE_SQ_FT: f64 = 43_560.0;

/// The marks along a ruler `ft` long that shows a foot as `px_per_ft` points: how far along each
/// is, feet, and how long its mark is, points. They're of the three widest steps that fit, and where
/// two fall together it's the longer.
pub fn marks(ft: f64, px_per_ft: f64) -> Vec<(f64, f32)> {
    let fits = |step: &f64| *step < ft && step * px_per_ft >= LEAST_PX;
    let mut out: Vec<(f64, f32)> = Vec::new();
    for (step, px) in STEPS_FT.into_iter().filter(fits).zip(MARKS_PX) {
        for n in 1..=(ft / step) as usize {
            let at = n as f64 * step;
            if !out.iter().any(|&(had, _)| had == at) {
                out.push((at, px));
            }
        }
    }
    out
}

/// "1320 ft · 0.25 mi".
pub fn length(ft: f64) -> String {
    format!("{ft:.0} ft · {:.2} mi", ft / MILE_FT)
}

/// A circle's radius and its area, as two lines, small ones in acres alone.
pub fn circle(radius: f64) -> String {
    let area = std::f64::consts::PI * radius * radius;
    let (miles, acres) = (area / (MILE_FT * MILE_FT), area / ACRE_SQ_FT);
    let area = if miles < 0.1 {
        format!("{acres:.1} acres")
    } else {
        format!("{miles:.2} sq mi · {acres:.0} acres")
    };
    format!("radius {}\narea {area}", length(radius))
}
