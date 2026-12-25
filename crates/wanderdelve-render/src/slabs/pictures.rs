//! The pictures slabs wear, painted as the old client paints them (`render/slabTextures.js`): one
//! for each preset, in its own colour or another, each repeating every so many feet. Two borrow the
//! ground's rock and dirt patterns (`render/groundMaterial.js`). Colours are kept in 32 bits as the
//! old client keeps them, so the pictures match it pixel for pixel.

use std::f64::consts::PI;

use crate::ground::noise::{hash, value_noise};

/// The presets, in the old client's order, which seeds their pictures, with their own colours and
/// the feet each picture spans.
pub const PRESETS: [(&str, &str, f64); 20] = [
    ("woodgrain", "#8a6440", 4.0),
    ("floorboards", "#7a5636", 8.0),
    ("logs", "#6b4a2e", 8.0),
    ("shingles", "#5e4632", 4.0),
    ("stone", "#8c8a84", 8.0),
    ("stoneBlocks", "#918d84", 8.0),
    ("brick", "#9a4a36", 4.0),
    ("roughRock", "#77736c", 12.0),
    ("dirtyStone", "#6a6258", 8.0),
    ("cobblestone", "#7d7a74", 6.0),
    ("flagstones", "#8a857a", 12.0),
    ("marble", "#e4e0d8", 8.0),
    ("sandstone", "#c8a878", 8.0),
    ("thatch", "#b49452", 4.0),
    ("slateTiles", "#4e5258", 4.0),
    ("clayTiles", "#a85a3e", 4.0),
    ("plaster", "#e2dccb", 8.0),
    ("packedEarth", "#806648", 14.0),
    ("ironPlate", "#5a5e62", 8.0),
    ("rustyIronPlate", "#7a4a32", 8.0),
];

/// A picture's side, in pixels, but for those painted from a ground pattern.
const SIZE: usize = 128;
const PATTERN_PX: usize = 256;
/// How much of a preset's light and shade its picture keeps.
const PRESET_CONTRAST: f64 = 0.55;

/// A preset's picture: its side in pixels, its pixels as sRGB bytes, four a pixel, and the feet it
/// spans.
#[derive(Clone)]
pub struct Picture {
    pub size: usize,
    pub rgba: Vec<u8>,
    pub feet: f64,
}

/// The index of preset `name`, or None for none.
pub fn preset_index(name: &str) -> Option<usize> {
    PRESETS.iter().position(|p| p.0 == name)
}

/// A colour's "#rrggbb" as 0 to 1, or None where it isn't one.
pub fn rgb_of(hex: &str) -> Option<[f64; 3]> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, v) in out.iter_mut().enumerate() {
        *v = f64::from(u8::from_str_radix(hex.get(k * 2..k * 2 + 2)?, 16).ok()?) / 255.0;
    }
    Some(out)
}

/// Preset `index`'s picture, painted from `color`, or from its own where that's None.
pub fn preset_picture(index: usize, color: Option<[f64; 3]>) -> Picture {
    let (name, own, feet) = PRESETS[index];
    let base = color.unwrap_or_else(|| rgb_of(own).expect("a preset's colour reads"));
    let size = if matches!(name, "roughRock" | "packedEarth") {
        PATTERN_PX
    } else {
        SIZE
    };
    let mut c = Canvas::new(size, index as u32 + 1);
    let rgb = paint_preset(name, &mut c, base);
    Picture {
        size,
        rgba: to_bytes(&calmed(&rgb)),
        feet,
    }
}

/// A square of colours that wraps at its edges, to paint on, kept in 32 bits.
struct Canvas {
    size: usize,
    rgb: Vec<f32>,
    seed: u32,
    n: u32,
}

/// The distances to the nearest and second nearest of a canvas's scattered points, and which is
/// nearest, at each pixel.
struct Cells {
    near: Vec<f32>,
    second: Vec<f32>,
    id: Vec<u16>,
}

impl Canvas {
    fn new(size: usize, seed: u32) -> Canvas {
        Canvas {
            size,
            rgb: vec![1.0; size * size * 3],
            seed: seed * 7919,
            n: 0,
        }
    }

    /// A steady random number, 0 to 1.
    fn random(&mut self) -> f64 {
        self.n += 1;
        hash(self.n - 1, self.seed)
    }

    fn noise(&self, periods: &[u32], salt: u32) -> Vec<f32> {
        value_noise(self.size, periods, self.seed + salt)
    }

    /// Multiplies every pixel by f(k).
    fn each(&mut self, mut f: impl FnMut(usize) -> [f64; 3]) {
        for k in 0..self.size * self.size {
            let v = f(k);
            for c in 0..3 {
                self.rgb[k * 3 + c] = (f64::from(self.rgb[k * 3 + c]) * v[c]) as f32;
            }
        }
    }

    /// Sets every pixel to f(x, y, k).
    fn paint(&mut self, mut f: impl FnMut(&Canvas, usize, usize, usize) -> [f64; 3]) -> Vec<f32> {
        for y in 0..self.size {
            for x in 0..self.size {
                let k = y * self.size + x;
                let v = f(self, x, y, k);
                self.set(k, v);
            }
        }
        self.rgb.clone()
    }

    fn set(&mut self, k: usize, v: [f64; 3]) {
        for c in 0..3 {
            self.rgb[k * 3 + c] = v[c] as f32;
        }
    }

    fn at(&self, x: f64, y: f64) -> usize {
        let n = self.size as i64;
        let wrap = |v: f64| ((round(v) as i64 % n) + n) % n;
        (wrap(y) * n + wrap(x)) as usize
    }

    /// Sets the pixels of an ellipse at (x, y), radii rx and ry, turned by `angle`, to `color`.
    fn blob(&mut self, x: f64, y: f64, rx: f64, ry: f64, angle: f64, color: [f64; 3]) {
        let reach = rx.max(ry).ceil() as i64;
        let (cos, sin) = (angle.cos(), angle.sin());
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (dx, dy) = (dx as f64, dy as f64);
                let u = (dx * cos + dy * sin) / rx;
                let v = (-dx * sin + dy * cos) / ry;
                if u * u + v * v > 1.0 {
                    continue;
                }
                let k = self.at(x + dx, y + dy);
                self.set(k, color);
            }
        }
    }

    /// Multiplies the pixels along a line from (x, y), `length` long at `angle`, by `color`.
    fn stroke(&mut self, x: f64, y: f64, length: f64, angle: f64, color: [f64; 3]) {
        let mut s = 0.0;
        while s <= length {
            let k = self.at(x + angle.cos() * s, y + angle.sin() * s);
            for c in 0..3 {
                self.rgb[k * 3 + c] = (f64::from(self.rgb[k * 3 + c]) * color[c]) as f32;
            }
            s += 0.5;
        }
    }

    fn cells(&mut self, count: usize) -> Cells {
        let n = self.size;
        let nf = n as f64;
        let points: Vec<[f64; 2]> = (0..count)
            .map(|_| {
                let x = self.random() * nf;
                [x, self.random() * nf]
            })
            .collect();
        let mut out = Cells {
            near: vec![0.0; n * n],
            second: vec![0.0; n * n],
            id: vec![0; n * n],
        };
        for y in 0..n {
            for x in 0..n {
                let (mut d1, mut d2, mut best) = (f64::INFINITY, f64::INFINITY, 0);
                for (p, [px, py]) in points.iter().enumerate() {
                    let dx = (x as f64 - px).abs().min(nf - (x as f64 - px).abs());
                    let dy = (y as f64 - py).abs().min(nf - (y as f64 - py).abs());
                    let d = dx.hypot(dy);
                    if d < d1 {
                        (d2, d1, best) = (d1, d, p);
                    } else if d < d2 {
                        d2 = d;
                    }
                }
                out.near[y * n + x] = d1 as f32;
                out.second[y * n + x] = d2 as f32;
                out.id[y * n + x] = best as u16;
            }
        }
        out
    }
}

/// Rounds as the old client does, halves up.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

fn times(rgb: [f64; 3], f: [f64; 3]) -> [f64; 3] {
    [rgb[0] * f[0], rgb[1] * f[1], rgb[2] * f[2]]
}

fn all(f: f64) -> [f64; 3] {
    [f; 3]
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn step(from: f64, to: f64, v: f64) -> f64 {
    smooth(clamp01((v - from) / (to - from)))
}

fn to_bytes(rgb: &[f32]) -> Vec<u8> {
    rgb.chunks(3)
        .flat_map(|p| {
            let b = |v: f32| round(clamp01(f64::from(v)) * 255.0) as u8;
            [b(p[0]), b(p[1]), b(p[2]), 255]
        })
        .collect()
}

/// A picture eased toward its average colour by PRESET_CONTRAST.
fn calmed(rgb: &[f32]) -> Vec<f32> {
    let pixels = (rgb.len() / 3) as f64;
    let mut mean = [0.0f64; 3];
    for (k, v) in rgb.iter().enumerate() {
        mean[k % 3] += f64::from(*v) / pixels;
    }
    rgb.iter()
        .enumerate()
        .map(|(k, &v)| (mean[k % 3] + (f64::from(v) - mean[k % 3]) * PRESET_CONTRAST) as f32)
        .collect()
}

fn tinted(factors: &[f32], base: [f64; 3]) -> Vec<f32> {
    factors
        .iter()
        .enumerate()
        .map(|(k, &v)| (f64::from(v) * base[k % 3]) as f32)
        .collect()
}

/// Where a block in courses of them falls (`courses`).
struct Block {
    row: usize,
    col: usize,
    fx: f64,
    fy: f64,
    side: f64,
    end: f64,
}

/// Where (x, y) falls in courses of blocks: `rows` courses, each `cols` blocks long, each slid
/// along by shift(row) blocks.
fn courses(size: usize, x: usize, y: usize, rows: usize, cols: usize, shift: impl Fn(usize) -> f64) -> Block {
    let s = size as f64;
    let (h, w) = (s / rows as f64, s / cols as f64);
    let row = (y as f64 / h).floor() as usize;
    let along = (((x as f64 + shift(row) * w) % s) + s) % s;
    let col = (along / w).floor() as usize;
    let (fx, fy) = ((along - col as f64 * w) / w, (y as f64 - row as f64 * h) / h);
    Block {
        row,
        col,
        fx,
        fy,
        side: fx.min(1.0 - fx) * w,
        end: fy.min(1.0 - fy) * h,
    }
}

/// A steady number in [0, 1) for a block.
fn shade(c: &Canvas, row: usize, col: usize, salt: u32) -> f64 {
    hash(row as u32 * 131 + col as u32 * 7 + salt, c.seed)
}

/// Wood grain running along x: rings that wander, fine streaks.
fn grain(c: &mut Canvas, salt: u32, rings: f64) -> impl Fn(usize, usize) -> f64 + use<> {
    let warp = c.noise(&[2, 4], salt);
    let fine = c.noise(&[32, 64], salt + 1);
    let streak: Vec<f64> = (0..c.size).map(|_| 0.94 + 0.12 * c.random()).collect();
    let size = c.size as f64;
    move |y, k| {
        let ring = (((y as f64 / size) * rings + f64::from(warp[k]) * 3.0) * PI * 2.0).sin();
        (0.92 + 0.08 * ring) * streak[y] * (0.92 + 0.16 * f64::from(fine[k]))
    }
}

fn paint_preset(name: &str, c: &mut Canvas, base: [f64; 3]) -> Vec<f32> {
    let size = c.size;
    match name {
        "woodgrain" => {
            let g = grain(c, 1, 9.0);
            c.paint(|_, _, y, k| times(base, all(g(y, k))))
        }
        "floorboards" => {
            let g = grain(c, 1, 24.0);
            let offsets: Vec<f64> = (0..8).map(|_| c.random()).collect();
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 8, 1, |row| offsets[row]);
                let joint = if b.end < 1.0 || b.side < 0.7 { 0.45 } else { 1.0 };
                times(
                    base,
                    all(g(y, k) * (0.85 + 0.3 * shade(c, b.row, b.col, 0)) * joint),
                )
            })
        }
        "logs" => {
            let bark = c.noise(&[16, 32, 64], 1);
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 8, 1, |_| 0.0);
                let round = 0.5 + 0.55 * (PI * b.fy).sin();
                let end = if b.end < 0.8 { 0.4 } else { 1.0 };
                let f = round * (0.8 + 0.4 * f64::from(bark[k])) * (0.9 + 0.2 * shade(c, b.row, 0, 0)) * end;
                times(base, all(f))
            })
        }
        "shingles" => {
            let g = grain(c, 1, 30.0);
            let offsets: Vec<f64> = (0..6)
                .map(|row| (row % 2) as f64 * 0.5 + 0.2 * c.random())
                .collect();
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 6, 5, |row| offsets[row]);
                let edge = if b.fy > 0.82 {
                    0.55
                } else if b.side < 0.8 {
                    0.5
                } else {
                    1.0
                };
                times(
                    base,
                    all(g(y, k) * (0.8 + 0.4 * shade(c, b.row, b.col, 0)) * edge),
                )
            })
        }
        "stone" => {
            let patches = c.noise(&[4, 8, 16], 1);
            let grit = c.noise(&[64, 128], 2);
            c.paint(|_, _, _, k| {
                times(
                    base,
                    all(0.8 + 0.25 * f64::from(patches[k]) + 0.15 * f64::from(grit[k])),
                )
            })
        }
        "stoneBlocks" => {
            let grit = c.noise(&[32, 64, 128], 1);
            let offsets: Vec<f64> = (0..4).map(|_| c.random()).collect();
            let mortar = mix(base, [0.75, 0.73, 0.68], 0.5);
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 4, 3, |row| offsets[row]);
                let gap = b.side.min(b.end);
                let g = f64::from(grit[k]);
                if gap < 1.5 {
                    return times(mortar, all(0.85 + 0.2 * g));
                }
                let chip = 0.82 + 0.18 * step(1.5, 5.0, gap);
                times(
                    base,
                    all((0.8 + 0.35 * shade(c, b.row, b.col, 0)) * (0.85 + 0.25 * g) * chip),
                )
            })
        }
        "brick" => {
            let grit = c.noise(&[64, 128], 1);
            let mortar = [0.72, 0.69, 0.63];
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 16, 6, |row| (row % 2) as f64 * 0.5);
                let g = f64::from(grit[k]);
                if b.side.min(b.end) < 1.0 {
                    return times(mortar, all(0.9 + 0.15 * g));
                }
                let tone = shade(c, b.row, b.col, 0);
                times(base, [0.8 + 0.4 * tone, 0.75 + 0.35 * tone, 0.75 + 0.3 * tone])
                    .map(|v| v * (0.88 + 0.2 * g))
            })
        }
        "roughRock" => tinted(&pattern_factors("rock"), base),
        "packedEarth" => tinted(&pattern_factors("dirt"), base),
        "dirtyStone" => {
            let patches = c.noise(&[4, 8, 16], 1);
            let grit = c.noise(&[64, 128], 2);
            let grime = c.noise(&[4, 8, 16], 3);
            let damp = c.noise(&[16, 32], 4);
            c.paint(|_, _, _, k| {
                let stone = times(
                    base,
                    all(0.8 + 0.25 * f64::from(patches[k]) + 0.2 * f64::from(grit[k])),
                );
                let dirt = step(0.45, 0.7, f64::from(grime[k]));
                times(
                    mix(stone, [0.3, 0.25, 0.19], 0.6 * dirt),
                    all(1.0 - 0.2 * step(0.6, 0.8, f64::from(damp[k]))),
                )
            })
        }
        "cobblestone" => {
            let cells = c.cells(36);
            let grit = c.noise(&[64, 128], 1);
            c.paint(|c, _, _, k| {
                let (near, second) = (f64::from(cells.near[k]), f64::from(cells.second[k]));
                if second - near < 2.5 {
                    return [0.22, 0.2, 0.17];
                }
                let dome = 1.0 - 0.35 * clamp01(near / 14.0);
                let f = dome
                    * (0.75 + 0.45 * hash(u32::from(cells.id[k]), c.seed + 9))
                    * (0.88 + 0.2 * f64::from(grit[k]));
                times(base, all(f))
            })
        }
        "flagstones" => {
            let cells = c.cells(16);
            let grit = c.noise(&[32, 64, 128], 1);
            c.paint(|c, _, _, k| {
                if f64::from(cells.second[k]) - f64::from(cells.near[k]) < 1.2 {
                    return [0.3, 0.28, 0.25];
                }
                let f = (0.82 + 0.3 * hash(u32::from(cells.id[k]), c.seed + 9))
                    * (0.85 + 0.25 * f64::from(grit[k]));
                times(base, all(f))
            })
        }
        "marble" => {
            let warp = c.noise(&[2, 4, 8], 1);
            let cloud = c.noise(&[4, 8], 2);
            let vein = [0.55, 0.56, 0.6];
            let s = size as f64;
            c.paint(|_, x, y, k| {
                let v = ((((x + y) as f64) / s + f64::from(warp[k]) * 2.5) * PI * 2.0)
                    .sin()
                    .abs();
                mix(
                    times(base, all(0.94 + 0.08 * f64::from(cloud[k]))),
                    vein,
                    0.7 * (1.0 - v).powi(14),
                )
            })
        }
        "sandstone" => {
            let warp = c.noise(&[2, 4], 1);
            let grit = c.noise(&[64, 128], 2);
            let s = size as f64;
            c.paint(|_, _, y, k| {
                let band = (((y as f64 / s) * 11.0 + f64::from(warp[k]) * 2.0) * PI * 2.0).sin();
                times(base, [0.95 + 0.07 * band, 0.94 + 0.08 * band, 0.92 + 0.1 * band])
                    .map(|v| v * (0.9 + 0.18 * f64::from(grit[k])))
            })
        }
        "thatch" => {
            let clumps = c.noise(&[4, 8], 1);
            c.each(|k| times(base, all(0.75 + 0.35 * f64::from(clumps[k]))));
            let s = size as f64;
            for _ in 0..4000 {
                let tint = if c.random() < 0.5 {
                    [1.07, 1.06, 1.02]
                } else {
                    [0.9, 0.88, 0.86]
                };
                let x = c.random() * s;
                let y = c.random() * s;
                let length = 12.0 + c.random() * 20.0;
                let angle = PI / 2.0 + (c.random() - 0.5) * 0.2;
                c.stroke(x, y, length, angle, tint);
            }
            c.rgb.clone()
        }
        "slateTiles" => {
            let grit = c.noise(&[32, 64, 128], 1);
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 8, 6, |row| (row % 2) as f64 * 0.5);
                let edge = if b.fy > 0.85 {
                    0.55
                } else if b.side < 0.8 {
                    0.6
                } else {
                    1.0
                };
                let tone = shade(c, b.row, b.col, 0);
                times(base, [0.85 + 0.3 * tone, 0.85 + 0.3 * tone, 0.9 + 0.3 * tone])
                    .map(|v| v * edge * (0.9 + 0.15 * f64::from(grit[k])))
            })
        }
        "clayTiles" => {
            let grit = c.noise(&[64, 128], 1);
            c.paint(|c, x, y, k| {
                let b = courses(size, x, y, 6, 8, |_| 0.0);
                let barrel = 0.6 + 0.5 * (PI * b.fx).sin();
                let lap = if b.fy > 0.85 { 0.6 } else { 1.0 };
                let tone = shade(c, b.row, b.col, 0);
                times(base, [0.85 + 0.3 * tone, 0.85 + 0.25 * tone, 0.85 + 0.2 * tone])
                    .map(|v| v * barrel * lap * (0.92 + 0.12 * f64::from(grit[k])))
            })
        }
        "plaster" => {
            let soft = c.noise(&[4, 8, 16], 1);
            let speck = c.noise(&[128], 2);
            c.paint(|_, _, _, k| {
                times(
                    base,
                    all(0.92 + 0.1 * f64::from(soft[k]) + 0.05 * f64::from(speck[k])),
                )
            })
        }
        "ironPlate" => plates(c, base, false),
        "rustyIronPlate" => plates(c, base, true),
        other => unreachable!("no preset {other}"),
    }
}

/// Iron plates, four to a picture, riveted round their edges; rusty ones streaked and blotched with
/// the base colour over dark iron.
fn plates(c: &mut Canvas, base: [f64; 3], rust: bool) -> Vec<f32> {
    let brushed = c.noise(&[8, 16, 128], 1);
    let blotch = c.noise(&[4, 8, 16], 2);
    let runs = c.noise(&[16, 32], 3);
    let iron = if rust { [0.3, 0.31, 0.32] } else { base };
    let size = c.size;
    let plate = (size / 2) as f64;
    let inset = 5.0;
    let spacing = (plate - 2.0 * inset) / 6.0;
    let rivet_at = |x: f64, y: f64| {
        let line = |v: f64| (v - inset).abs().min((v - (plate - inset)).abs());
        let along = |v: f64| {
            let t = (v - inset) / spacing;
            if !(-0.5..=6.5).contains(&t) {
                f64::INFINITY
            } else {
                (t - round(t)).abs() * spacing
            }
        };
        line(x).hypot(along(y)).min(line(y).hypot(along(x)))
    };
    c.paint(|c, x, y, k| {
        let b = courses(size, x, y, 2, 2, |_| 0.0);
        if b.side.min(b.end) < 1.0 {
            return [0.12, 0.12, 0.13];
        }
        let mut color = times(
            iron,
            all(0.85 + 0.2 * f64::from(brushed[k]) + 0.1 * shade(c, b.row, b.col, 0)),
        );
        let rivet = rivet_at((x as f64) % plate, (y as f64) % plate);
        if rivet < 1.8 {
            color = times(color, all(1.45 - 0.2 * rivet));
        } else if rivet < 2.6 {
            color = times(color, all(0.6));
        }
        if rust {
            let spread = step(
                0.35,
                0.65,
                f64::from(blotch[k]) * 0.7 + f64::from(runs[(k + size * 3) % (size * size)]) * 0.5,
            );
            color = mix(color, times(base, all(0.75 + 0.5 * f64::from(runs[k]))), spread);
        }
        color
    })
}

/// The ground's pattern `name`, "rock" or "dirt", as factors about 1, its brightness averaging 1.
fn pattern_factors(name: &str) -> Vec<f32> {
    // Its seed is its place among the ground's patterns.
    let seed = if name == "rock" { 4 } else { 2 };
    let mut c = Canvas::new(PATTERN_PX, seed);
    if name == "rock" {
        let cells = c.cells(14);
        let patches = c.noise(&[4, 8, 16], 1);
        let grit = c.noise(&[64, 128], 2);
        let reach = c.noise(&[8, 16], 3);
        let lichen = c.noise(&[16, 32], 4);
        c.each(|k| {
            let gap = f64::from(cells.second[k]) - f64::from(cells.near[k]);
            let crack = (1.0 - smooth((gap / 2.5).min(1.0)))
                * smooth(((f64::from(reach[k]) - 0.5) * 5.0).clamp(0.0, 1.0));
            let spot = smooth(((f64::from(lichen[k]) - 0.66) * 6.0).clamp(0.0, 1.0));
            let tone = (0.7 + 0.5 * f64::from(patches[k]) + 0.25 * f64::from(grit[k])) * (1.0 - 0.45 * crack);
            [
                tone * (1.0 + 0.08 * spot),
                tone * (1.0 + 0.12 * spot),
                tone * (1.0 - 0.06 * spot),
            ]
        });
    } else {
        let lumps = c.noise(&[8, 16, 32], 1);
        let speck = c.noise(&[64, 128], 2);
        c.each(|k| all(0.75 + 0.35 * f64::from(lumps[k]) + 0.25 * f64::from(speck[k])));
        pebbles(&mut c, 260, 1.0, 3.0);
    }
    let mut sum = 0.0f64;
    for p in c.rgb.chunks(3) {
        sum += 0.3 * f64::from(p[0]) + 0.59 * f64::from(p[1]) + 0.11 * f64::from(p[2]);
    }
    let scale = (PATTERN_PX * PATTERN_PX) as f64 / sum;
    c.rgb.iter().map(|&v| (f64::from(v) * scale) as f32).collect()
}

fn pebbles(c: &mut Canvas, count: usize, small: f64, big: f64) {
    let s = c.size as f64;
    for _ in 0..count {
        let x = c.random() * s;
        let y = c.random() * s;
        let r = small + c.random() * (big - small);
        let tone = 0.7 + c.random() * 0.8;
        c.blob(x + r * 0.4, y + r * 0.4, r, r * 0.8, 0.0, [0.55, 0.55, 0.55]);
        let angle = c.random() * PI;
        c.blob(x, y, r, r * 0.8, angle, [tone, tone * 0.97, tone * 0.92]);
    }
}
