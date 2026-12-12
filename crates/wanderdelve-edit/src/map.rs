//! Top-down maps of a Land: its dry ground coloured by height, low green to high white, and
//! hill-shaded as relief maps are, lit from the northwest at 45°, so slopes facing the light are
//! bright and those facing away dark. Water is blue, darker the deeper it is. Off the ground is
//! left clear.

use image::{Rgba, RgbaImage};

/// The most pixels a map is a side.
pub const MOST_PIXELS: u32 = 8192;

/// The colours heights go through, low to high, each at its share of the way.
const RAMP: [(f64, [f64; 3]); 5] = [
    (0.0, [70.0, 110.0, 60.0]),
    (0.3, [130.0, 150.0, 80.0]),
    (0.6, [150.0, 120.0, 85.0]),
    (0.85, [150.0, 150.0, 150.0]),
    (1.0, [245.0, 245.0, 245.0]),
];

/// An area to map: its northwest and southeast corners, x and z in feet, and feet a pixel.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub ft_per_px: f64,
}

impl Area {
    /// Its size in pixels, or why it can't be drawn.
    pub fn pixels(&self) -> Result<(u32, u32), String> {
        if self.ft_per_px.is_nan() || self.ft_per_px <= 0.0 {
            return Err("give feet a pixel over 0".into());
        }
        let w = ((self.to[0] - self.from[0]) / self.ft_per_px).round();
        let h = ((self.to[1] - self.from[1]) / self.ft_per_px).round();
        if w < 1.0 || h < 1.0 {
            return Err("--to has to be east and south of --from, by a pixel at least".into());
        }
        if w > f64::from(MOST_PIXELS) || h > f64::from(MOST_PIXELS) {
            return Err(format!(
                "that's {w} x {h} pixels, more than {MOST_PIXELS} a side: give more feet a pixel"
            ));
        }
        Ok((w as u32, h as u32))
    }
}

/// What a map found: its picture, and the lowest and highest ground in it, feet.
pub struct Map {
    pub picture: RgbaImage,
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
}

/// How deep water is when it's darkest, feet.
const DEEP_FT: f64 = 60.0;

/// The map of `area`, where `height` gives the ground's height at (x, z), or None off it, and
/// `water` the water's level there, or None where it's dry.
pub fn draw(
    area: Area,
    height: impl Fn(f64, f64) -> Option<f64>,
    water: impl Fn(f64, f64) -> Option<f64>,
) -> Result<Map, String> {
    let (w, h) = area.pixels()?;
    let at = |i: i64, j: i64| {
        let x = area.from[0] + (i as f64 + 0.5) * area.ft_per_px;
        let z = area.from[1] + (j as f64 + 0.5) * area.ft_per_px;
        height(x, z)
    };
    // A pixel's border all round, for the shading at the edges.
    let (gw, gh) = (w as i64 + 2, h as i64 + 2);
    let grid: Vec<Option<f64>> = (0..gh)
        .flat_map(|j| (0..gw).map(move |i| (i, j)))
        .map(|(i, j)| at(i - 1, j - 1))
        .collect();
    let cell = |i: i64, j: i64| grid[((j + 1) * gw + i + 1) as usize];
    let inside: Vec<f64> = (0..h as i64)
        .flat_map(|j| (0..w as i64).map(move |i| (i, j)))
        .filter_map(|(i, j)| cell(i, j))
        .collect();
    let lowest = inside.iter().copied().reduce(f64::min);
    let highest = inside.iter().copied().reduce(f64::max);
    let level = |i: i64, j: i64| {
        let x = area.from[0] + (i as f64 + 0.5) * area.ft_per_px;
        let z = area.from[1] + (j as f64 + 0.5) * area.ft_per_px;
        water(x, z)
    };
    let levels: Vec<Option<f64>> = (0..h as i64)
        .flat_map(|j| (0..w as i64).map(move |i| (i, j)))
        .map(|(i, j)| level(i, j))
        .collect();
    let wet =
        |i: i64, j: i64| levels[(j * w as i64 + i) as usize].filter(|&l| cell(i, j).is_some_and(|g| l > g));
    // Dry ground's heights set the colours, so the sea floor doesn't take the low ones.
    let dry: Vec<f64> = (0..h as i64)
        .flat_map(|j| (0..w as i64).map(move |i| (i, j)))
        .filter(|&(i, j)| wet(i, j).is_none())
        .filter_map(|(i, j)| cell(i, j))
        .collect();
    let (low, high) = (
        dry.iter().copied().reduce(f64::min),
        dry.iter().copied().reduce(f64::max),
    );
    let span = match (low, high) {
        (Some(lo), Some(hi)) if hi > lo => hi - lo,
        _ => 1.0,
    };
    let mut picture = RgbaImage::new(w, h);
    for j in 0..h as i64 {
        for i in 0..w as i64 {
            let Some(here) = cell(i, j) else { continue };
            if let Some(level) = wet(i, j) {
                let deep = ((level - here) / DEEP_FT).clamp(0.0, 1.0);
                let [r, g, b] = [90.0, 150.0, 200.0].map(|c: f64| (c * (1.0 - 0.6 * deep)) as u8);
                picture.put_pixel(i as u32, j as u32, Rgba([r, g, b, 255]));
                continue;
            }
            let near = |di: i64, dj: i64| cell(i + di, j + dj).unwrap_or(here);
            let share = (here - low.unwrap_or(here)) / span;
            let light = shade(&near, area.ft_per_px);
            let [r, g, b] = colour(share).map(|c| (c * (0.35 + 0.65 * light)).clamp(0.0, 255.0) as u8);
            picture.put_pixel(i as u32, j as u32, Rgba([r, g, b, 255]));
        }
    }
    Ok(Map {
        picture,
        lowest,
        highest,
    })
}

/// The colour of ground `share` of the way from the lowest to the highest.
fn colour(share: f64) -> [f64; 3] {
    let share = share.clamp(0.0, 1.0);
    for pair in RAMP.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if share <= b {
            let t = (share - a) / (b - a);
            return [0, 1, 2].map(|k| ca[k] + (cb[k] - ca[k]) * t);
        }
    }
    RAMP[RAMP.len() - 1].1
}

/// How lit the ground is, 0 to 1, from the heights `near` gives round it (di, dj from it), a
/// pixel `ft` feet apart: Horn's slope and aspect, lit from the northwest (azimuth 315°) at 45°.
fn shade(near: &impl Fn(i64, i64) -> f64, ft: f64) -> f64 {
    let z = |di, dj| near(di, dj);
    let dx = ((z(1, -1) + 2.0 * z(1, 0) + z(1, 1)) - (z(-1, -1) + 2.0 * z(-1, 0) + z(-1, 1))) / (8.0 * ft);
    let dz = ((z(-1, 1) + 2.0 * z(0, 1) + z(1, 1)) - (z(-1, -1) + 2.0 * z(0, -1) + z(1, -1))) / (8.0 * ft);
    // The ground's normal, y up, and the light's way: from the northwest (-x, -z) and 45° up.
    let normal = [-dx, 1.0, -dz];
    let length = (normal[0] * normal[0] + 1.0 + normal[2] * normal[2]).sqrt();
    let up = std::f64::consts::FRAC_1_SQRT_2;
    let light = [
        -up * std::f64::consts::FRAC_1_SQRT_2,
        up,
        -up * std::f64::consts::FRAC_1_SQRT_2,
    ];
    ((normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]) / length).clamp(0.0, 1.0)
}
