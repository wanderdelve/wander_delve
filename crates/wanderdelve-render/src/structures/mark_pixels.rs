//! The looks of marks (the old client's `render/wallMarks.js` `markPixels`), painted a pixel at a
//! time from the mark itself, so the same mark always looks the same and two marks of a kind
//! differ. On a wall's side, a fresco, blood, scrawl, cracks, soot, damp, moss or cobwebs; on a
//! floor, cracks, stains, a scorch, a pool of blood or straw; under a ceiling, cracks, soot, damp,
//! a web or paint.
//!
//! What they copy from the real things:
//! - a fresco is paint on plaster: earth colours in a bordered field, figures and bands on it, the
//!   paint flaked off in patches;
//! - blood splashes out from where it struck, droplets thrown past its edge, and runs down in drips
//!   that end in a bead;
//! - scrawl is charcoal or chalk: tally marks, crude signs and scribbled lines;
//! - cracks branch out from where the wall gave, thinning as they go;
//! - soot rises from what burned below it, darkest at its foot, widening and fading as it climbs;
//! - rising damp darkens a wall from its foot to a wavering tide line crusted pale with salt;
//! - moss grows in clumps, thickest where it's wettest, low down;
//! - a cobweb is spun across a corner, threads out from it and rings of thread across them;
//! - a stain dries with its edge darker than its middle, where what spilled carried out to it;
//! - a scorch is blackest where it burned, browning and fading out raggedly;
//! - blood on a floor pools, thick and dark, with drops round it;
//! - straw lies strewn in short stalks at every angle, in drifts;
//! - soot over a lamp or a fire spreads round from above it, darkest there;
//! - damp through a ceiling spreads in a blot, ringed with tide lines where it dried back;
//! - a web under a ceiling is spun round from its middle;
//! - a painted ceiling's a bordered field round a rosette, flaking like a fresco;
//! - a lava seam is a crack through crusted rock with molten rock showing in it, hottest and
//!   yellowest along its middle;
//! - runes are cut or painted in rows of angular signs, each a few straight strokes;
//! - glowing fungus grows in clusters of round caps, a few big ones ringed by small;
//! - embers lie in a scatter of coals over a patch of ash, the biggest still glowing.

use std::f64::consts::PI;

/// How finely a mark's drawn, pixels a foot, and the most pixels it has on a side.
pub const MARK_PX_PER_FT: f64 = 12.0;
const MARK_MAX_PX: f64 = 128.0;

/// A mark's pixels, `rgba` top row first.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

/// What a mark's look is worked out from: its kind, side, place and size.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkSpec {
    pub kind: String,
    pub side: String,
    pub along: f64,
    pub up: f64,
    pub width: f64,
    pub height: f64,
}

type Rgb = [u8; 3];

/// Each kind's colours.
pub fn mark_colours(kind: &str) -> Vec<Rgb> {
    let hexes: &[&str] = match kind {
        "fresco" => &["#b5552e", "#c99a3c", "#3d5e8c", "#e6d8b8", "#4f6b3a"],
        "blood" => &["#6e0d0d", "#4a0707", "#8c1a14"],
        "scrawl" => &["#2b2724", "#d9d4c8", "#5a1e14"],
        "cracks" => &["#2d2925", "#4a443d"],
        "soot" => &["#141210", "#2a2622"],
        "damp" => &["#3b3a2e", "#d8d2bc", "#4c4a36"],
        "moss" => &["#3f5a24", "#5d7a2e", "#2c4019"],
        "cobwebs" => &["#dcdcd6", "#b4b4ac"],
        "stains" => &["#3a2a1c", "#4a1f2a", "#2c2a22"],
        "scorch" => &["#110f0d", "#3b2a1a"],
        "straw" => &["#c9a85a", "#ad8c42", "#dcc27a"],
        "painted" => &["#28406e", "#c9a24a", "#8a2a22", "#e6dcc2"],
        "seams" => &["#2a1611", "#ff6a1a", "#ffd25a"],
        "runes" => &["#8a5cff", "#dccbff"],
        "fungus" => &["#1f6e5c", "#3fe0c0", "#b8fff0"],
        "embers" => &["#3b3532", "#c2361a", "#ff9a3a"],
        _ => &[],
    };
    hexes.iter().map(|h| hex(h)).collect()
}

fn hex(c: &str) -> Rgb {
    let at = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0);
    [at(1), at(3), at(5)]
}

/// JS's Math.round.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// A number as a byte, as a Uint8ClampedArray stores it: clamped, rounded half to even.
fn clamped(v: f64) -> u8 {
    if v.is_nan() {
        0
    } else {
        v.clamp(0.0, 255.0).round_ties_even() as u8
    }
}

/// A number as JS writes it into a string.
fn js_number(v: f64) -> String {
    if v == 0.0 { "0".into() } else { format!("{v}") }
}

/// A mark's pixels, `surface` "walls", "floors" or "ceilings", whose kinds each have their own
/// look. A kind with no look on its surface is left clear.
pub fn mark_pixels(mark: &MarkSpec, surface: &str) -> Pixels {
    let big = MARK_MAX_PX.min(8f64.max(round(mark.width.max(mark.height) * MARK_PX_PER_FT)));
    mark_pixels_across(mark, surface, big as usize)
}

/// A mark's pixels as `mark_pixels` draws them, `big` pixels on its longer side.
pub fn mark_pixels_across(mark: &MarkSpec, surface: &str, big: usize) -> Pixels {
    let ratio = mark.width / mark.height;
    let big = big as f64;
    let (w, h) = if ratio >= 1.0 {
        (big, 4f64.max(round(big / ratio)))
    } else {
        (4f64.max(round(big * ratio)), big)
    };
    let mut c = Canvas::new(w as usize, h as usize, seed_of(mark));
    let kind = mark.kind.as_str();
    match (surface, kind) {
        ("floors", "cracks") | ("ceilings", "cracks") => cracks(&mut c),
        ("floors", "stains") => stains(&mut c),
        ("floors", "scorch") => scorch(&mut c),
        ("floors", "blood") => pool(&mut c),
        ("floors", "straw") => straw(&mut c),
        ("floors", "embers") => embers(&mut c),
        ("floors", "seams") => seams(&mut c),
        ("floors", "runes") => runes(&mut c),
        ("floors", _) => {}
        ("ceilings", "soot") => soot_above(&mut c),
        ("ceilings", "damp") => damp_above(&mut c),
        ("ceilings", "cobwebs") => web(&mut c),
        ("ceilings", "painted") => painted(&mut c),
        ("ceilings", "fungus") => fungus(&mut c),
        ("ceilings", _) => {}
        (_, "fresco") => fresco(&mut c),
        (_, "blood") => blood(&mut c),
        (_, "scrawl") => scrawl(&mut c),
        (_, "cracks") => cracks(&mut c),
        (_, "soot") => soot(&mut c),
        (_, "damp") => damp(&mut c),
        (_, "moss") => moss(&mut c),
        (_, "cobwebs") => cobwebs(&mut c),
        (_, "seams") => seams(&mut c),
        (_, "runes") => runes(&mut c),
        (_, "fungus") => fungus(&mut c),
        _ => {}
    }
    Pixels {
        w: c.w,
        h: c.h,
        rgba: c.rgba,
    }
}

/// A number from the mark's kind, place and size, so each mark is its own and keeps its look.
fn seed_of(m: &MarkSpec) -> u32 {
    let text = format!(
        "{}|{}|{}|{}|{}|{}",
        m.kind,
        m.side,
        js_number(m.along),
        js_number(m.up),
        js_number(m.width),
        js_number(m.height)
    );
    let mut s: u32 = 2166136261;
    for unit in text.encode_utf16() {
        s = (s ^ unit as u32).wrapping_mul(16777619);
    }
    s
}

/// Pixels to paint on, x along the mark and y up it from its bottom left, with a steady random
/// and a smooth noise.
struct Canvas {
    w: usize,
    h: usize,
    fw: f64,
    fh: f64,
    rgba: Vec<u8>,
    state: u32,
    lattice: Vec<f64>,
}

type Paint = Option<(Rgb, f64)>;

impl Canvas {
    fn new(w: usize, h: usize, seed: u32) -> Canvas {
        let mut c = Canvas {
            w,
            h,
            fw: w as f64,
            fh: h as f64,
            rgba: vec![0; w * h * 4],
            state: if seed == 0 { 1 } else { seed },
            lattice: Vec::new(),
        };
        c.lattice = (0..256).map(|_| c.random()).collect();
        c
    }

    /// mulberry32.
    fn random(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random()
    }

    /// Smooth noise from 0 to 1 at [u, v], about one bump a unit.
    fn noise(&self, u: f64, v: f64) -> f64 {
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let (i, j) = (i as i64, j as i64);
        let at = |a: i64, b: i64| {
            self.lattice[(a.wrapping_mul(57).wrapping_add(b.wrapping_mul(131))).rem_euclid(256) as usize]
        };
        let (su, sv) = (fu * fu * (3.0 - 2.0 * fu), fv * fv * (3.0 - 2.0 * fv));
        let top = at(i, j) + (at(i + 1, j) - at(i, j)) * su;
        let bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * su;
        top + (bottom - top) * sv
    }

    /// The index of pixel [x, y], or None off the canvas.
    fn index(&self, x: f64, y: f64) -> Option<usize> {
        let (x, y) = (x.floor(), y.floor());
        if x.is_nan() || y.is_nan() || x < 0.0 || y < 0.0 || x >= self.fw || y >= self.fh {
            return None;
        }
        Some(((self.h - 1 - y as usize) * self.w + x as usize) * 4)
    }

    /// Lays colour c at pixel [x, y] (bottom row 0), `alpha` 0 to 1 over what's there.
    fn dot(&mut self, x: f64, y: f64, c: Rgb, alpha: f64) {
        let Some(i) = self.index(x, y) else {
            return;
        };
        if alpha <= 0.0 || alpha.is_nan() {
            return;
        }
        let was = self.rgba[i + 3] as f64 / 255.0;
        let a = alpha.min(1.0);
        let out = a + was * (1.0 - a);
        let mix = |k: usize, v: u8| {
            if out != 0.0 {
                (v as f64 * a + self.rgba[i + k] as f64 * was * (1.0 - a)) / out
            } else {
                0.0
            }
        };
        let px = [
            clamped(mix(0, c[0])),
            clamped(mix(1, c[1])),
            clamped(mix(2, c[2])),
            clamped(out * 255.0),
        ];
        self.rgba[i..i + 4].copy_from_slice(&px);
    }

    /// Every pixel, through paint(canvas, u, v, x, y), u and v 0 to 1 across and up it.
    fn each(&mut self, paint: impl Fn(&Canvas, f64, f64, f64, f64) -> Paint) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (fx, fy) = (x as f64, y as f64);
                let got = paint(self, (fx + 0.5) / self.fw, (fy + 0.5) / self.fh, fx, fy);
                if let Some((c, a)) = got {
                    self.dot(fx, fy, c, a);
                }
            }
        }
    }

    /// A line from [x0, y0] to [x1, y1] in pixels, `width` pixels thick.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: Rgb, width: f64, alpha: f64) {
        let steps = 1f64.max(((x1 - x0).hypot(y1 - y0) * 2.0).ceil());
        let r = width / 2.0;
        let reach = r.ceil() as i64;
        let mut n = 0.0;
        while n <= steps {
            let (x, y) = (x0 + (x1 - x0) * n / steps, y0 + (y1 - y0) * n / steps);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if ((dx * dx + dy * dy) as f64) <= r * r + 0.25 {
                        self.set(x + dx as f64, y + dy as f64, c, alpha);
                    }
                }
            }
            n += 1.0;
        }
    }

    /// A disc at [x, y] in pixels: a dot, or a square of four, where it's too small to be round.
    fn disc(&mut self, x: f64, y: f64, r: f64, c: Rgb, alpha: f64) {
        if r < 1.0 {
            return self.set(x, y, c, alpha);
        }
        if r < 1.6 {
            for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                self.set(x - 0.5 + dx, y - 0.5 + dy, c, alpha);
            }
            return;
        }
        let reach = r.ceil() as i64;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if ((dx * dx + dy * dy) as f64) <= r * r {
                    self.set(x + dx as f64, y + dy as f64, c, alpha);
                }
            }
        }
    }

    /// Sets a pixel outright, so a stroke crossing itself doesn't build up.
    fn set(&mut self, x: f64, y: f64, c: Rgb, alpha: f64) {
        if let Some(i) = self.index(x, y) {
            self.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], clamped(alpha * 255.0)]);
        }
    }
}

/// A bordered field of an earth colour, with figures standing on a band or a row of shapes, the
/// paint flaked off where a noise says.
fn fresco(c: &mut Canvas) {
    let k = mark_colours("fresco");
    let (red, ochre, blue, cream, green) = (k[0], k[1], k[2], k[3], k[4]);
    let field = [cream, ochre, blue][(c.random() * 3.0).floor() as usize];
    let ink = if field == cream {
        [red, blue, green]
    } else {
        [cream, red, green]
    };
    let border = 1f64.max(round(c.fw.min(c.fh) * 0.07));
    let edge_colour = if field == red { ochre } else { red };
    c.each(|c, _, _, x, y| {
        let edge = x < border || y < border || x >= c.fw - border || y >= c.fh - border;
        Some((if edge { edge_colour } else { field }, 1.0))
    });
    let inner = [
        border * 2.0,
        border * 2.0,
        c.fw - border * 2.0,
        c.fh - border * 2.0,
    ];
    let ground = inner[1] + (inner[3] - inner[1]) * 0.18;
    c.line(
        inner[0],
        ground,
        inner[2],
        ground,
        ink[2],
        1f64.max(border / 2.0),
        1.0,
    );
    let (iw, ih) = (inner[2] - inner[0], inner[3] - ground);
    if c.random() < 0.6 && ih > 8.0 {
        // Figures standing in a row: a body, a head, sometimes a staff.
        let count = 1f64.max(5f64.min(round(iw / (ih * 0.45))));
        let mut k = 0.0;
        while k < count {
            let x = inner[0] + iw * (k + 0.5) / count + c.between(-0.05, 0.05) * iw;
            let tall = ih * c.between(0.6, 0.85);
            let wide = 2f64.max(tall * 0.18);
            let colour = ink[(k as usize) % 2];
            let mut y = ground;
            while y < ground + tall * 0.75 {
                let half = wide * (1.0 - ((y - ground) / (tall * 0.75)) * 0.45);
                let mut dx = -half;
                while dx <= half {
                    c.set(x + dx, y, colour, 1.0);
                    dx += 1.0;
                }
                y += 1.0;
            }
            let skin = hex(if cream == field { "#c48e6a" } else { "#e8c9a0" });
            c.disc(x, ground + tall * 0.85, 1f64.max(wide * 0.5), skin, 1.0);
            if c.random() < 0.4 {
                c.line(
                    x + wide * 1.2,
                    ground,
                    x + wide * 1.2,
                    ground + tall,
                    ink[2],
                    1.0,
                    1.0,
                );
            }
            k += 1.0;
        }
    } else {
        // A band of rings and lozenges.
        let y = ground + ih * 0.5;
        let r = 1.5f64.max((ih * 0.3).min(iw / 10.0));
        let mut x = inner[0] + r * 1.5;
        while x < inner[2] - r {
            c.disc(x, y, r, ink[0], 1.0);
            c.disc(x, y, r * 0.5, field, 1.0);
            c.line(
                x + r * 1.5,
                y - r * 0.6,
                x + r * 1.5,
                y + r * 0.6,
                ink[1],
                1f64.max(r * 0.4),
                1.0,
            );
            x += r * 3.0;
        }
    }
    // Flaking: where the noise is high the paint's gone, showing the wall through.
    let scale = 4.0 / c.fw.max(c.fh);
    for y in 0..c.h {
        for x in 0..c.w {
            let (fx, fy) = (x as f64, y as f64);
            let lost = c.noise(fx * scale * 8.0, fy * scale * 8.0) * 0.7
                + c.noise(fx * scale * 30.0, fy * scale * 30.0) * 0.3;
            let i = ((c.h - 1 - y) * c.w + x) * 4;
            c.rgba[i + 3] = if lost > 0.68 {
                0
            } else if lost > 0.6 {
                150
            } else {
                c.rgba[i + 3].min(235)
            };
        }
    }
}

/// A splash round where it struck, its edge ragged, droplets thrown past it, and drips running down
/// from it, each ending in a bead.
fn blood(c: &mut Canvas) {
    let k = mark_colours("blood");
    let (wet, dry, bright) = (k[0], k[1], k[2]);
    let (cx, cy) = (c.fw * c.between(0.4, 0.6), c.fh * c.between(0.55, 0.75));
    let r = c.fw.min(c.fh) * c.between(0.22, 0.3);
    let lumps = c.between(0.0, 6.0);
    c.each(|c, _, _, x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let angle = dy.atan2(dx);
        let reach = r * (0.75 + 0.5 * c.noise(angle.cos() * 2.0 + lumps, angle.sin() * 2.0 + lumps));
        let d = dx.hypot(dy);
        if d > reach {
            return None;
        }
        Some((if d < reach * 0.5 { dry } else { wet }, 0.92))
    });
    // Droplets, thrown out from the middle, smaller the farther they went.
    for _ in 0..26 {
        let angle = c.between(0.0, PI * 2.0);
        let far = r * c.between(1.1, 2.4);
        let colour = if c.random() < 0.3 { bright } else { wet };
        c.disc(
            cx + angle.cos() * far,
            cy + angle.sin() * far,
            0.6f64.max((r * 0.18) / (far / r)),
            colour,
            0.9,
        );
    }
    // Drips run straight down from the splash's lower edge.
    let drips = 2 + (c.random() * 3.0).floor() as usize;
    for _ in 0..drips {
        let x = cx + c.between(-0.7, 0.7) * r;
        let top = cy - 0f64.max(r * r - (x - cx).powi(2)).sqrt() * 0.6;
        let bottom = 1f64.max(top - c.fh * c.between(0.2, 0.55));
        let width = 1f64.max(r * c.between(0.08, 0.16));
        c.line(x, top, x, bottom, wet, width, 0.9);
        c.disc(x, bottom, width * 0.9, wet, 0.9);
    }
}

/// Charcoal or chalk: tally marks in fives, crude signs, and a scribbled line.
fn scrawl(c: &mut Canvas) {
    let k = mark_colours("scrawl");
    let (charcoal, chalk, ochre) = (k[0], k[1], k[2]);
    let ink = [charcoal, charcoal, chalk, ochre][(c.random() * 4.0).floor() as usize];
    let width = 1f64.max(round(c.fw.min(c.fh) / 28.0));
    let wobble = |c: &mut Canvas, x: f64, y: f64| (x + c.between(-0.6, 0.6), y + c.between(-0.6, 0.6));
    let rows = 1f64.max(round(c.fh / 10f64.max(c.fw / 3.0)));
    let mut row = 0.0;
    while row < rows {
        let y0 = (c.fh * (row + 0.2)) / rows;
        let tall = (c.fh / rows) * 0.6;
        let mut x = c.fw * c.between(0.05, 0.15);
        while x < c.fw * 0.9 {
            let what = c.random();
            if what < 0.4 {
                // A tally: four up, one across.
                let gap = tall * 0.22;
                for k in 0..4 {
                    let k = k as f64;
                    let a = wobble(c, x + k * gap, y0);
                    let b = wobble(c, x + k * gap + gap * 0.2, y0 + tall);
                    c.line(a.0, a.1, b.0, b.1, ink, width, 0.85);
                }
                let a = wobble(c, x - gap * 0.4, y0 + tall * 0.2);
                let b = wobble(c, x + gap * 3.4, y0 + tall * 0.8);
                c.line(a.0, a.1, b.0, b.1, ink, width, 0.85);
                x += gap * 5.5;
            } else if what < 0.75 {
                // A sign: a few strokes from a little set of points.
                let pts: Vec<(f64, f64)> = (0..4)
                    .map(|_| {
                        let px = x + c.between(0.0, tall * 0.8);
                        (px, y0 + c.between(0.0, tall))
                    })
                    .collect();
                for k in 1..pts.len() {
                    c.line(pts[k - 1].0, pts[k - 1].1, pts[k].0, pts[k].1, ink, width, 0.85);
                }
                x += tall * 1.1;
            } else {
                // A scribbled run.
                let (mut px, mut py) = (x, y0 + tall * 0.5);
                let end = (c.fw * 0.95).min(x + tall * 2.5);
                while px < end {
                    let nx = px + c.between(0.5, 2.0) * width;
                    let ny = y0 + tall * c.between(0.15, 0.85);
                    c.line(px, py, nx, ny, ink, width, 0.8);
                    (px, py) = (nx, ny);
                }
                x = end + tall * 0.4;
            }
        }
        row += 1.0;
    }
}

/// Cracks branching from where the wall gave, thinning and turning a little as they go.
fn cracks(c: &mut Canvas) {
    let k = mark_colours("cracks");
    let (dark, edge) = (k[0], k[1]);
    let start = (c.fw * c.between(0.3, 0.7), c.fh * c.between(0.3, 0.7));
    let reach = c.fw.max(c.fh) * 0.45;
    #[allow(clippy::too_many_arguments)]
    fn grow(
        c: &mut Canvas,
        [dark, edge]: [Rgb; 2],
        mut x: f64,
        mut y: f64,
        mut angle: f64,
        mut width: f64,
        mut left: f64,
        depth: u32,
    ) {
        while left > 0.0 {
            let step = 1f64.max(c.fw.min(c.fh) / 24.0);
            angle += c.between(-0.5, 0.5);
            let (nx, ny) = (x + angle.cos() * step, y + angle.sin() * step);
            if width > 1.2 {
                c.line(x + 1.0, y - 1.0, nx + 1.0, ny - 1.0, edge, width, 0.5);
            }
            c.line(x, y, nx, ny, dark, width, 0.95);
            (x, y) = (nx, ny);
            left -= step;
            width = 1f64.max(width * 0.96);
            if depth < 3 && c.random() < 0.12 {
                let turn = c.between(0.5, 1.1);
                let sign = if c.random() < 0.5 { -1.0 } else { 1.0 };
                grow(
                    c,
                    [dark, edge],
                    x,
                    y,
                    angle + turn * sign,
                    width * 0.7,
                    left * 0.6,
                    depth + 1,
                );
            }
        }
    }
    let arms = 3 + (c.random() * 3.0).floor() as usize;
    for k in 0..arms {
        let angle = (k as f64 / arms as f64) * PI * 2.0 + c.between(-0.4, 0.4);
        let width = 1f64.max(c.fw.min(c.fh) / 30.0);
        let left = reach * c.between(0.5, 1.0);
        grow(c, [dark, edge], start.0, start.1, angle, width, left, 0);
    }
}

/// A plume of soot, darkest at its foot in the middle, widening as it rises and fading out, ragged
/// where a noise says.
fn soot(c: &mut Canvas) {
    let k = mark_colours("soot");
    let (black, smoke) = (k[0], k[1]);
    let lean = c.between(-0.08, 0.08);
    c.each(|c, u, v, _, _| {
        let middle = 0.5 + lean * v;
        let half = 0.18 + 0.32 * v;
        let across = (u - middle).abs() / half;
        let ragged = c.noise(u * 6.0, v * 5.0) * 0.6 + c.noise(u * 17.0, v * 13.0) * 0.4;
        let alpha = (1.0 - across * across) * (1.0 - v * 0.8) * (0.75 + ragged * 0.7);
        if alpha <= 0.02 {
            return None;
        }
        Some((if alpha > 0.5 { black } else { smoke }, 0.9f64.min(alpha)))
    });
}

/// Rising damp: a dark stain up from the wall's foot to a wavering tide line, a pale crust of salt
/// along the line, the stain darkest low down and patchy where a noise says.
fn damp(c: &mut Canvas) {
    let k = mark_colours("damp");
    let (stain, salt, deep) = (k[0], k[1], k[2]);
    c.each(|c, u, v, _, _| {
        let line = 0.45 + 0.3 * (c.noise(u * 3.0, 0.5) - 0.5) + 0.12 * (c.noise(u * 9.0, 2.5) - 0.5);
        if v > line + 0.03 {
            return None;
        }
        if v > line - 0.03 {
            return Some((salt, 0.55 * (1.0 - (v - line).abs() / 0.03)));
        }
        let patchy = 0.7 + 0.5 * c.noise(u * 7.0, v * 7.0);
        Some((
            if v < line * 0.4 { deep } else { stain },
            0.6f64.min((0.25 + 0.35 * (1.0 - v / line)) * patchy),
        ))
    });
}

/// Moss in clumps, thickest low down and thinning as it climbs, its tips lighter.
fn moss(c: &mut Canvas) {
    let k = mark_colours("moss");
    let (green, tip, shade) = (k[0], k[1], k[2]);
    c.each(|c, u, v, _, _| {
        let grow = c.noise(u * 5.0, v * 5.0) * 0.6 + c.noise(u * 14.0, v * 14.0) * 0.4 - v * 0.5 + 0.12;
        if grow < 0.45 {
            return None;
        }
        let colour = if grow > 0.68 {
            shade
        } else if c.noise(u * 31.0, v * 31.0) > 0.55 {
            tip
        } else {
            green
        };
        Some((colour, 0.9f64.min(0.35 + (grow - 0.45) * 2.5)))
    });
}

/// A web spun in a top corner: threads out from the corner, and threads across between them in
/// rings, each sagging a little, broken here and there.
fn cobwebs(c: &mut Canvas) {
    let k = mark_colours("cobwebs");
    let (thread, old) = (k[0], k[1]);
    let right = c.random() < 0.5;
    let corner = (if right { c.fw - 1.0 } else { 0.0 }, c.fh - 1.0);
    let reach = c.fw.min(c.fh) * c.between(0.75, 1.0);
    let spokes = 5 + (c.random() * 4.0).floor() as usize;
    // Each spoke's angle, from along the top to down the side.
    let angles: Vec<f64> = (0..spokes)
        .map(|k| (k as f64 / (spokes - 1) as f64) * (PI / 2.0) + c.between(-0.06, 0.06))
        .collect();
    let sign = if right { -1.0 } else { 1.0 };
    let point = |angle: f64, r: f64| (corner.0 + sign * angle.cos() * r, corner.1 - angle.sin() * r);
    for &a in &angles {
        let p = point(a, reach * c.between(0.85, 1.0));
        c.line(corner.0, corner.1, p.0, p.1, thread, 1.0, 0.6);
    }
    let mut r = reach * 0.15;
    while r < reach * 0.95 {
        for k in 0..spokes - 1 {
            if c.random() < 0.12 {
                continue;
            }
            let (a, b) = (point(angles[k], r), point(angles[k + 1], r));
            let sag = r * 0.06;
            let mid = (
                (a.0 + b.0) / 2.0 + (if right { sag } else { -sag }) * 0.5,
                (a.1 + b.1) / 2.0 - sag,
            );
            c.line(a.0, a.1, mid.0, mid.1, old, 1.0, 0.45);
            c.line(mid.0, mid.1, b.0, b.1, old, 1.0, 0.45);
        }
        r += reach * c.between(0.09, 0.14);
    }
}

/// Thins what's drawn where a noise says, as feet wear a floor or paint flakes.
fn worn(c: &mut Canvas, at: f64) {
    for y in 0..c.h {
        for x in 0..c.w {
            let (fx, fy) = (x as f64, y as f64);
            let wear = c.noise(fx / 9.0, fy / 9.0) * 0.7 + c.noise(fx / 3.0, fy / 3.0) * 0.3;
            let i = ((c.h - 1 - y) * c.w + x) * 4;
            if c.rgba[i + 3] != 0 && wear > at {
                c.rgba[i + 3] = clamped(110f64.max(235.0 - (wear - at) * 500.0));
            }
        }
    }
}

/// A ragged blob round the middle, its edge wandering by `ragged`.
struct Blob {
    cx: f64,
    cy: f64,
    hw: f64,
    hh: f64,
    lumps: f64,
    ragged: f64,
}

impl Blob {
    fn new(c: &mut Canvas, ragged: f64) -> Blob {
        Blob {
            cx: c.fw / 2.0,
            cy: c.fh / 2.0,
            hw: c.fw / 2.0,
            hh: c.fh / 2.0,
            lumps: c.between(0.0, 8.0),
            ragged,
        }
    }

    /// How far out from the middle pixel [x, y] is, 0 in the middle and 1 at the edge.
    fn out(&self, c: &Canvas, x: f64, y: f64) -> f64 {
        let (dx, dy) = ((x - self.cx) / self.hw, (y - self.cy) / self.hh);
        let angle = dy.atan2(dx);
        let reach = 1.0 - self.ragged * 0.5
            + self.ragged * 0.5 * c.noise(angle.cos() * 2.0 + self.lumps, angle.sin() * 2.0 + self.lumps);
        dx.hypot(dy) / reach
    }
}

/// A spill dried in: faint in the middle, darker at its edge.
fn stains(c: &mut Canvas) {
    let colours = mark_colours("stains");
    let colour = colours[(c.random() * colours.len() as f64).floor() as usize];
    let out = Blob::new(c, 0.6);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, x, y);
        if d > 1.0 {
            None
        } else {
            Some((colour, 0.18 + 0.35 * d.powf(4.0)))
        }
    });
}

/// A burn: black in the middle, browning out to a ragged edge.
fn scorch(c: &mut Canvas) {
    let k = mark_colours("scorch");
    let (black, brown) = (k[0], k[1]);
    let out = Blob::new(c, 0.7);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, x, y) + 0.2 * (c.noise(x / 2.0, y / 2.0) - 0.5);
        if d > 1.0 {
            None
        } else {
            Some((
                if d < 0.5 { black } else { brown },
                0.85f64.min(0.9 * (1.0 - d * d)),
            ))
        }
    });
}

/// A pool of blood, dried darker in the middle, with drops round it.
fn pool(c: &mut Canvas) {
    let k = mark_colours("blood");
    let (wet, dry, bright) = (k[0], k[1], k[2]);
    let out = Blob::new(c, 0.45);
    let (cx, cy) = (c.fw / 2.0, c.fh / 2.0);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, cx + (x - cx) * 1.5, cy + (y - cy) * 1.5);
        if d > 1.0 {
            None
        } else {
            Some((if d < 0.6 { dry } else { wet }, 0.9))
        }
    });
    for _ in 0..14 {
        let angle = c.between(0.0, PI * 2.0);
        let far = c.between(0.36, 0.47);
        let r = 0.6f64.max(c.fw.min(c.fh) * c.between(0.01, 0.025));
        let colour = if c.random() < 0.3 { bright } else { wet };
        c.disc(
            cx + angle.cos() * far * c.fw,
            cy + angle.sin() * far * c.fh,
            r,
            colour,
            0.9,
        );
    }
}

/// Straw strewn in short stalks at every angle, thickest where a noise drifts it.
fn straw(c: &mut Canvas) {
    let colours = mark_colours("straw");
    let stalk = 3f64.max(c.fw.min(c.fh) * 0.09);
    let out = Blob::new(c, 0.6);
    let n = round((c.fw * c.fh) / 6.0) as usize;
    for _ in 0..n {
        let x = c.between(0.0, c.fw);
        let y = c.between(0.0, c.fh);
        if out.out(c, x, y) > 1.0 || c.random() > c.noise(x / 8.0, y / 8.0) * 1.4 {
            continue;
        }
        let angle = c.between(0.0, PI);
        let long = stalk * c.between(0.5, 1.2);
        let colour = colours[(c.random() * colours.len() as f64).floor() as usize];
        c.line(
            x,
            y,
            x + angle.cos() * long,
            y + angle.sin() * long,
            colour,
            1.0,
            0.9,
        );
    }
}

/// Soot spread round over what burned below, darkest there.
fn soot_above(c: &mut Canvas) {
    let k = mark_colours("soot");
    let (black, smoke) = (k[0], k[1]);
    let out = Blob::new(c, 0.5);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, x, y);
        if d > 1.0 {
            return None;
        }
        let alpha = (1.0 - d).powf(1.5) * (0.75 + 0.5 * c.noise(x / 5.0, y / 5.0)) * 0.85;
        (alpha > 0.02).then_some((if alpha > 0.45 { black } else { smoke }, alpha))
    });
}

/// A blot of damp, ringed with tide lines where it dried back, a pale crust on the outer one.
fn damp_above(c: &mut Canvas) {
    let k = mark_colours("damp");
    let (stain, salt, deep) = (k[0], k[1], k[2]);
    let out = Blob::new(c, 0.6);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, x, y);
        if d > 1.04 {
            return None;
        }
        if d > 0.97 {
            return Some((salt, 0.5));
        }
        if d > 0.3 && (((d * 3.0) % 1.0) - 0.92).abs() < 0.05 {
            return Some((deep, 0.45));
        }
        Some((stain, 0.18 + 0.2 * c.noise(x / 6.0, y / 6.0)))
    });
}

/// A web spun round from its middle: spokes out, and rings of thread sagging between them.
fn web(c: &mut Canvas) {
    let k = mark_colours("cobwebs");
    let (thread, old) = (k[0], k[1]);
    let middle = (c.fw / 2.0, c.fh / 2.0);
    let reach = c.fw.min(c.fh) * 0.48;
    let spokes = 9 + (c.random() * 5.0).floor() as usize;
    let angles: Vec<f64> = (0..=spokes)
        .map(|k| {
            let wiggle = if k % spokes != 0 {
                c.between(-0.1, 0.1)
            } else {
                0.0
            };
            (k as f64 / spokes as f64) * PI * 2.0 + wiggle
        })
        .collect();
    let point = |angle: f64, r: f64| (middle.0 + angle.cos() * r, middle.1 + angle.sin() * r);
    for &a in &angles[..spokes] {
        let p = point(a, reach * c.between(0.8, 1.0));
        c.line(middle.0, middle.1, p.0, p.1, thread, 1.0, 0.6);
    }
    let mut r = reach * 0.12;
    while r < reach * 0.9 {
        for k in 0..spokes {
            if c.random() < 0.1 {
                continue;
            }
            let (a, b) = (point(angles[k], r), point(angles[k + 1], r));
            let mid = point((angles[k] + angles[k + 1]) / 2.0, r * 0.9);
            c.line(a.0, a.1, mid.0, mid.1, old, 1.0, 0.45);
            c.line(mid.0, mid.1, b.0, b.1, old, 1.0, 0.45);
        }
        r += reach * c.between(0.08, 0.13);
    }
}

/// A painted ceiling: a field inside a border, a rosette of petals in the middle and stars round
/// it, the paint flaking.
fn painted(c: &mut Canvas) {
    let k = mark_colours("painted");
    let (blue, gold, red, cream) = (k[0], k[1], k[2], k[3]);
    let field = if c.random() < 0.6 { blue } else { red };
    let border = 1f64.max(round(c.fw.min(c.fh) * 0.06));
    let (cx, cy) = (c.fw / 2.0, c.fh / 2.0);
    let r = c.fw.min(c.fh) * 0.3;
    let petals = 6.0 + 2.0 * (c.random() * 3.0).floor();
    c.each(|c, _, _, x, y| {
        let edge = x.min(y).min(c.fw - 1.0 - x).min(c.fh - 1.0 - y);
        if edge < border {
            return Some((gold, 1.0));
        }
        if edge < border * 1.5 {
            return Some((cream, 1.0));
        }
        let (dx, dy) = (x - cx, y - cy);
        let d = dx.hypot(dy) / r;
        let petal = 0.75 + 0.25 * (dy.atan2(dx) * petals).cos();
        if d < 0.2 {
            return Some((gold, 1.0));
        }
        if d < petal {
            return Some((if d < petal * 0.6 { cream } else { gold }, 1.0));
        }
        if d < 1.05 && d > 0.98 {
            return Some((gold, 1.0));
        }
        Some((field, 1.0))
    });
    for _ in 0..12 {
        let x = c.between(border * 2.0, c.fw - border * 2.0);
        let y = c.between(border * 2.0, c.fh - border * 2.0);
        if (x - cx).hypot(y - cy) > r * 1.2 {
            c.disc(x, y, 0.8f64.max(r * 0.05), gold, 1.0);
        }
    }
    worn(c, 0.62);
}

/// A lava seam: a crack through crusted rock, branching as cracks do, wide and dark at its crust,
/// molten along its middle, and yellow-hot where it's widest.
fn seams(c: &mut Canvas) {
    let k = mark_colours("seams");
    let (crust, molten, hot) = (k[0], k[1], k[2]);
    let mut strokes: Vec<(f64, f64, f64, f64, f64)> = Vec::new();
    let start = (c.fw * c.between(0.2, 0.4), c.fh * c.between(0.3, 0.7));
    let step = 1f64.max(c.fw.min(c.fh) / 20.0);
    let mut grow = vec![(
        start.0,
        start.1,
        c.between(-0.4, 0.4),
        c.fw.min(c.fh) / 9.0,
        c.fw * 0.9,
        0,
    )];
    while let Some((mut x, mut y, mut angle, mut width, mut left, depth)) = grow.pop() {
        let mut grown = 0.0;
        while left > 0.0 && width > 0.8 {
            angle += c.between(-0.45, 0.45);
            let (nx, ny) = (x + angle.cos() * step, y + angle.sin() * step);
            // The first swells from a point, as it narrows to one at its end.
            let swell = if depth == 0 {
                (grown / (step * 5.0) + 0.15).min(1.0)
            } else {
                1.0
            };
            grown += step;
            strokes.push((x, y, nx, ny, width * swell));
            (x, y) = (nx, ny);
            left -= step;
            width *= 0.97;
            // Near the edge it turns back in and narrows to a point, its crust and all, so none
            // is cut off there.
            let edge = x.min(y).min(c.fw - x).min(c.fh - y);
            if edge < width * 4.0 + step * 2.0 {
                let inward = (c.fh / 2.0 - y).atan2(c.fw / 2.0 - x);
                let turn = (inward - angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                angle += turn * 0.35;
                width *= 0.7;
            }
            if depth < 2 && c.random() < 0.1 {
                let sign = if c.random() < 0.5 { -1.0 } else { 1.0 };
                grow.push((
                    x,
                    y,
                    angle + sign * c.between(0.5, 1.0),
                    width * 0.6,
                    left * 0.5,
                    depth + 1,
                ));
            }
        }
    }
    for &(x0, y0, x1, y1, w) in &strokes {
        c.line(x0, y0, x1, y1, crust, w * 2.2 + 1.0, 0.95);
    }
    for &(x0, y0, x1, y1, w) in &strokes {
        c.line(x0, y0, x1, y1, molten, w, 1.0);
    }
    for &(x0, y0, x1, y1, w) in strokes.iter().filter(|s| s.4 > 2.5) {
        c.line(x0, y0, x1, y1, hot, w * 0.4, 1.0);
    }
}

/// Runes in a row, or rows on a big mark: each sign a stem and a few straight strokes off it, on
/// a grid of its own, cut thin with a paler glow along them.
fn runes(c: &mut Canvas) {
    let k = mark_colours("runes");
    let (cut, pale) = (k[0], k[1]);
    let tall = c.fh.min(c.fw * 0.5).max(6.0);
    let rows = (c.fh / (tall * 1.4)).floor().max(1.0) as usize;
    let wide = tall * 0.6;
    let width = 1f64.max(tall / 10.0);
    for row in 0..rows {
        let y0 = (c.fh - rows as f64 * tall * 1.4) / 2.0 + row as f64 * tall * 1.4 + tall * 0.2;
        let signs = ((c.fw - wide * 0.5) / (wide * 1.5)).floor().max(1.0) as usize;
        let x_start = (c.fw - signs as f64 * wide * 1.5 + wide * 0.5) / 2.0;
        for n in 0..signs {
            let x0 = x_start + n as f64 * wide * 1.5;
            let at = |i: f64, j: f64| (x0 + i * wide, y0 + j * tall);
            let mut lines = vec![(at(0.5, 0.0), at(0.5, 1.0))];
            for _ in 0..(2 + (c.random() * 3.0).floor() as usize) {
                let from = at(0.5, (c.random() * 4.0).floor() / 4.0);
                let to = at((c.random() * 2.0).floor(), (c.random() * 5.0).floor() / 4.0);
                lines.push((from, to));
            }
            for &((ax, ay), (bx, by)) in &lines {
                c.line(ax, ay, bx, by, cut, width * 2.0, 0.55);
            }
            for &((ax, ay), (bx, by)) in &lines {
                c.line(ax, ay, bx, by, pale, width, 1.0);
            }
        }
    }
}

/// Glowing fungus: a few clusters, each a big cap or two ringed by smaller ones, dark gills round
/// a bright cap and a paler spot at its middle.
fn fungus(c: &mut Canvas) {
    let k = mark_colours("fungus");
    let (gill, cap, spot) = (k[0], k[1], k[2]);
    let small = c.fw.min(c.fh);
    for _ in 0..(2 + (c.random() * 3.0).floor() as usize) {
        let (cx, cy) = (c.fw * c.between(0.2, 0.8), c.fh * c.between(0.2, 0.8));
        for n in 0..(5 + (c.random() * 7.0).floor() as usize) {
            let r = small
                * if n < 2 {
                    c.between(0.07, 0.11)
                } else {
                    c.between(0.025, 0.06)
                };
            let far = if n < 2 {
                c.between(0.0, 0.05)
            } else {
                c.between(0.08, 0.22)
            } * small;
            let angle = c.between(0.0, PI * 2.0);
            let (x, y) = (cx + angle.cos() * far, cy + angle.sin() * far);
            c.disc(x, y, r + 1.0, gill, 0.9);
            c.disc(x, y, r, cap, 1.0);
            c.disc(x, y, r * 0.4, spot, 1.0);
        }
    }
}

/// Embers: a patch of ash, coals scattered over it thickest in its middle, the biggest still
/// glowing with a hot heart.
fn embers(c: &mut Canvas) {
    let k = mark_colours("embers");
    let (ash, coal, hot) = (k[0], k[1], k[2]);
    let out = Blob::new(c, 0.6);
    c.each(|c, _, _, x, y| {
        let d = out.out(c, x, y) + 0.25 * (c.noise(x / 3.0, y / 3.0) - 0.5);
        (d <= 1.0).then(|| (ash, 0.8f64.min(0.85 * (1.0 - d * d))))
    });
    let (cx, cy) = (c.fw / 2.0, c.fh / 2.0);
    for _ in 0..(18 + (c.random() * 14.0).floor() as usize) {
        let angle = c.between(0.0, PI * 2.0);
        let far = c.random().powf(1.6) * 0.42;
        let (x, y) = (cx + angle.cos() * far * c.fw, cy + angle.sin() * far * c.fh);
        let r = 0.6f64.max(c.fw.min(c.fh) * c.between(0.012, 0.04));
        c.disc(x, y, r, coal, 1.0);
        if r > 1.5 {
            c.disc(x, y, r * 0.5, hot, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(kind: &str, side: &str, along: f64, width: f64, height: f64) -> MarkSpec {
        MarkSpec {
            kind: kind.into(),
            side: side.into(),
            along,
            up: 0.0,
            width,
            height,
        }
    }

    const KINDS: [(&str, &[&str]); 3] = [
        (
            "walls",
            &[
                "fresco", "blood", "scrawl", "cracks", "soot", "damp", "moss", "cobwebs",
            ],
        ),
        ("floors", &["cracks", "stains", "scorch", "blood", "straw"]),
        ("ceilings", &["cracks", "soot", "damp", "cobwebs", "painted"]),
    ];

    #[test]
    fn a_marks_size_follows_its_feet() {
        let p = mark_pixels(&mark("fresco", "left", 0.0, 5.0, 3.5), "walls");
        assert_eq!((p.w, p.h, p.rgba.len()), (60, 42, 60 * 42 * 4));
        let tall = mark_pixels(&mark("soot", "left", 0.0, 3.0, 5.0), "walls");
        assert_eq!((tall.w, tall.h), (36, 60));
        let huge = mark_pixels(&mark("damp", "left", 0.0, 20.0, 2.0), "walls");
        assert_eq!((huge.w, huge.h), (128, 13));
        let tiny = mark_pixels(&mark("cracks", "left", 0.0, 0.2, 0.2), "walls");
        assert_eq!((tiny.w, tiny.h), (8, 8));
    }

    #[test]
    fn the_same_mark_looks_the_same_and_two_differ() {
        for (surface, kinds) in KINDS {
            for kind in kinds {
                let a = mark_pixels(&mark(kind, surface, 0.0, 4.0, 3.0), surface);
                assert_eq!(a, mark_pixels(&mark(kind, surface, 0.0, 4.0, 3.0), surface));
                assert_ne!(
                    a,
                    mark_pixels(&mark(kind, surface, 1.0, 4.0, 3.0), surface),
                    "{surface} {kind}"
                );
            }
        }
    }

    #[test]
    fn each_kind_paints_some_of_its_canvas() {
        for (surface, kinds) in KINDS {
            for kind in kinds {
                let p = mark_pixels(&mark(kind, surface, 2.0, 5.0, 4.0), surface);
                let alphas: Vec<u8> = p.rgba.iter().skip(3).step_by(4).copied().collect();
                let opaque = alphas.iter().filter(|&&a| a > 0).count();
                assert!(opaque > 0, "{surface} {kind} painted nothing");
                // A painted field covers it, flaking aside; everything else leaves some clear.
                if *kind != "painted" {
                    assert!(opaque < alphas.len(), "{surface} {kind} covered everything");
                }
            }
        }
    }

    #[test]
    fn an_unknown_kind_is_left_clear() {
        for surface in ["walls", "floors", "ceilings"] {
            let p = mark_pixels(&mark("graffiti", "left", 0.0, 3.0, 3.0), surface);
            assert!(p.rgba.iter().all(|&b| b == 0));
        }
        // Moss grows only on walls.
        let p = mark_pixels(&mark("moss", "floors", 0.0, 3.0, 3.0), "floors");
        assert!(p.rgba.iter().all(|&b| b == 0));
    }

    #[test]
    fn bytes_are_stored_as_a_clamped_array_stores_them() {
        assert_eq!(clamped(2.5), 2);
        assert_eq!(clamped(3.5), 4);
        assert_eq!(clamped(-4.0), 0);
        assert_eq!(clamped(300.0), 255);
        assert_eq!(clamped(f64::NAN), 0);
        assert_eq!(js_number(2.5), "2.5");
        assert_eq!(js_number(-0.0), "0");
    }
}
