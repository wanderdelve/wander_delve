//! Triangles for a character, as the old client's `character/body.js` collects them (its
//! MeshOut): each corner with its own position, color and bone weights, so each face keeps its
//! own flat color. Tubes of rings round bones make limbs and the trunk, paths of points make hair,
//! horns and the like, and wear fades, dents and holes what's made while it's on.

use std::collections::HashMap;
use std::rc::Rc;

use super::math::{V3, add, cross, dot, hash_at, js_max, js_min, middle, mul, norm, sub, to_fixed3};

/// Bones and how much each carries, strongest first where it matters.
pub type Bones = Vec<(String, f64)>;

/// One bone, carrying all.
pub fn bone(name: &str) -> Bones {
    vec![(name.to_string(), 1.0)]
}

/// A face's color: numbers from 0 to 1, or an area of the body and the tone it's painted at
/// (paint.rs), for the look's coloration to fill.
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Rgb(V3),
    Area(String, f64),
    /// An area's color times each channel's own share, none past 1: the skin's, darkened for
    /// lips or a scar.
    Tinted(String, V3),
}

impl Paint {
    /// An area at its own tone.
    pub fn area(name: &str) -> Self {
        Self::Area(name.to_string(), 1.0)
    }

    /// Made lighter or darker by `f`; an area gets the tone to paint it with, to the thousandth.
    pub fn shade(&self, f: f64) -> Self {
        match self {
            Self::Rgb(c) => Self::Rgb(c.map(|v| v * f)),
            Self::Area(a, tone) => Self::Area(a.clone(), to_fixed3(tone * f)),
            Self::Tinted(a, shares) => Self::Tinted(a.clone(), shares.map(|v| v * f)),
        }
    }

    /// As `shade`, but no channel past 1.
    pub fn shade_clamped(&self, f: f64) -> Self {
        match self {
            Self::Rgb(c) => Self::Rgb(c.map(|v| js_min(v * f, 1.0))),
            other => other.shade(f),
        }
    }
}

/// A ring of a tube: its middle, the way the tube runs through it, its half-widths across (to
/// its side) and deep (to its front), and the bones its corners follow. `push` moves each corner
/// out by its angle round the ring (0 its front), and `weights` gives each corner its own bones.
#[derive(Clone)]
pub struct Ring {
    pub center: V3,
    pub dir: V3,
    pub rx: f64,
    pub rz: f64,
    pub bones: Option<Bones>,
    pub push: Option<Rc<dyn Fn(f64) -> f64>>,
    pub weights: Option<Rc<dyn Fn(f64) -> Bones>>,
}

impl Ring {
    /// A ring with no push or weights of its own.
    pub fn new(center: V3, dir: V3, rx: f64, rz: f64, bones: Bones) -> Self {
        Self {
            center,
            dir,
            rx,
            rz,
            bones: Some(bones),
            push: None,
            weights: None,
        }
    }

    /// How far its push moves it out at an angle.
    pub fn push_at(&self, angle: f64) -> f64 {
        self.push.as_ref().map_or(0.0, |p| p(angle))
    }
}

/// Rings along a line of points, `radii` round each (or `depth` deep where given), following
/// bones(i).
pub fn path_rings(
    points: &[V3],
    radii: &[f64],
    bones: &dyn Fn(usize) -> Bones,
    depth: Option<&[f64]>,
) -> Vec<Ring> {
    let last = points.len() - 1;
    (0..points.len())
        .map(|i| {
            let (before, after) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
            Ring::new(
                points[i],
                norm(sub(after, before)),
                radii[i],
                depth.map_or(radii[i], |d| d[i]),
                bones(i),
            )
        })
        .collect()
}

/// How what's being made is worn: tattered faces are faded and patched, and `holes` of them left
/// out; savage and crude ones are dented (each corner moved by up to `jitter`, the same wherever
/// it's shared) and grimy or rusted; flesh wears its own way. `spikes` puts bone spikes that long
/// out of a tube's widest ring, and `only` keeps the wear to those areas.
#[derive(Debug, Clone, PartialEq)]
pub struct Wear {
    pub style: String,
    pub seed: i64,
    pub jitter: f64,
    pub holes: f64,
    pub spikes: f64,
    pub only: Option<Vec<String>>,
}

/// A coordinate a file kept as a float, back as the builder's number: snapped to a millionth.
pub fn unfloat(v: f32) -> f64 {
    (f64::from(v) * 1e6).round() / 1e6
}

/// A face's corners dented by `wear` as it's put on a mesh read from a file, each moved by up to
/// its jitter (the same wherever a corner's shared), its corners swapped back where the dent
/// turned it round.
pub fn dent(corners: [V3; 3], wear: &Wear) -> [V3; 3] {
    if wear.jitter == 0.0 {
        return corners;
    }
    let moved = corners
        .map(|q| [0, 1, 2].map(|i| q[i] + (hash_at(&q, wear.seed + 2 + i as i64) - 0.5) * 2.0 * wear.jitter));
    let facing = |c: &[V3; 3]| cross(sub(c[1], c[0]), sub(c[2], c[0]));
    if dot(facing(&corners), facing(&moved)) < 0.0 {
        [moved[0], moved[2], moved[1]]
    } else {
        moved
    }
}

/// A color as wear leaves it: faded and patched, grimy, or rusted, or as a flesh marks it, by
/// `h` (0 to 1).
pub fn worn(color: V3, style: &str, h: f64) -> V3 {
    // Elements: each face a color of its own from the element's palette.
    let pick = |palette: &[V3]| palette[((h * palette.len() as f64).floor() as usize).min(palette.len() - 1)];
    let shade = |f: f64| color.map(|v| v * f);
    // Elements of any color: the palette made from the coloration's own color, so acid, ice,
    // blue fire or poison are just colorations.
    let white = |t: f64| super::math::lerp(color, [1.0, 1.0, 1.0], t);
    match style {
        "flame" => pick(&[white(0.6), white(0.3), color, shade(0.8), shade(0.6)]),
        "liquid" => pick(&[white(0.35), shade(1.1).map(|v| js_min(v, 1.0)), color, shade(0.8)]),
        "vapor" => pick(&[white(0.7), white(0.5), white(0.3), color]),
        "stone" => {
            if h < 0.08 {
                [0.3, 0.38, 0.2]
            } else {
                shade(0.7 + 0.45 * h)
            }
        }
        "fire" => pick(&[
            [1.0, 0.92, 0.45],
            [1.0, 0.75, 0.2],
            [1.0, 0.55, 0.12],
            [0.95, 0.35, 0.08],
            [0.75, 0.18, 0.05],
        ]),
        "water" => pick(&[
            [0.55, 0.8, 0.95],
            [0.3, 0.6, 0.85],
            [0.2, 0.45, 0.75],
            [0.15, 0.35, 0.65],
        ]),
        "air" => pick(&[
            [0.95, 0.97, 1.0],
            [0.85, 0.9, 0.95],
            [0.75, 0.82, 0.9],
            [0.65, 0.72, 0.82],
        ]),
        // Fur, shell, chitin, bark and fungus: the flesh's own color, varied, with what marks each.
        "fur" => shade(0.72 + 0.45 * h),
        "shell" => {
            if h < 0.12 {
                shade(0.45)
            } else if h > 0.9 {
                shade(1.25)
            } else {
                shade(0.85 + 0.25 * h)
            }
        }
        "chitin" => {
            if h > 0.85 {
                color.map(|v| js_min(v * 1.2 + 0.18, 1.0))
            } else {
                shade(0.7 + 0.3 * h)
            }
        }
        "bark" => {
            if h < 0.22 {
                shade(0.45)
            } else if h > 0.92 {
                [0.32, 0.45, 0.2]
            } else {
                shade(0.8 + 0.3 * h)
            }
        }
        "fungal" => {
            if h > 0.86 {
                [0.93, 0.9, 0.8]
            } else {
                shade(0.85 + 0.25 * h)
            }
        }
        // Wrapped in old linen: pale strips, yellowed, with dark gaps between.
        "wrapped" => {
            if h < 0.1 {
                [0.22, 0.18, 0.14]
            } else {
                pick(&[
                    [0.86, 0.82, 0.7],
                    [0.8, 0.75, 0.6],
                    [0.74, 0.68, 0.52],
                    [0.66, 0.6, 0.46],
                ])
            }
        }
        // A spirit is pale and see-through, a shadow dark; both waver.
        "spirit" => color.map(|v| js_min(v * (0.75 + 0.35 * h) + 0.2, 1.0)),
        "shadow" if js_max(&color) < 0.8 => pick(&[
            [0.16, 0.1, 0.24],
            [0.12, 0.07, 0.2],
            [0.2, 0.12, 0.3],
            [0.08, 0.05, 0.14],
        ]),
        // Molten: dark rock split by glowing cracks.
        "molten" => {
            if h < 0.18 {
                [1.0, 0.6, 0.15]
            } else {
                shade(0.45 + 0.35 * h)
            }
        }
        // Rotting flesh: grey-green patches and dark sores.
        "rot" | "stitched" => {
            if h < 0.25 {
                let g = [0.48, 0.52, 0.32];
                [0, 1, 2].map(|i| color[i] * 0.5 + g[i] * 0.5)
            } else if h > 0.95 {
                [0.3, 0.14, 0.12]
            } else {
                shade(0.88 + 0.2 * h)
            }
        }
        "tattered" => {
            if h < 0.15 {
                [
                    color[0] * 0.55 + 0.06,
                    color[1] * 0.55 + 0.05,
                    color[2] * 0.55 + 0.03,
                ]
            } else {
                shade(0.72 + 0.33 * h)
            }
        }
        _ => {
            let rust = if style == "savage" { 0.25 } else { 0.35 };
            let dim = 0.7 + 0.3 * h;
            let r = [0.42, 0.28, 0.18];
            [0, 1, 2].map(|i| (color[i] * (1.0 - rust) + r[i] * rust) * dim)
        }
    }
}

/// How a tube is made: closed at each end with a rounded cap `cap_depth` deep unless `cap_start`
/// or `cap_end` is off or it's `open` (a shell over something, or a ring round it), its end cap
/// in `end_color` where given; `skip(band, angle)` leaves faces out; with `carry` each ring takes
/// its side from the ring before, so a tube that bends round doesn't turn its rings over; with
/// `inward` its faces look in, for the inside of something open.
#[derive(Clone)]
pub struct TubeOpts {
    pub cap_start: bool,
    pub cap_end: bool,
    pub cap_depth: f64,
    pub open: bool,
    pub end_color: Option<Paint>,
    pub skip: Option<Rc<dyn Fn(usize, f64) -> bool>>,
    pub carry: bool,
    pub inward: bool,
}

impl Default for TubeOpts {
    fn default() -> Self {
        Self {
            cap_start: true,
            cap_end: true,
            cap_depth: 0.7,
            open: false,
            end_color: None,
            skip: None,
            carry: false,
            inward: false,
        }
    }
}

/// How a path is made: as a tube's, and `depth` deep, square to its side, where given.
#[derive(Clone, Default)]
pub struct PathOpts {
    pub no_cap_start: bool,
    pub no_cap_end: bool,
    pub open: bool,
    pub depth: Option<Vec<f64>>,
    pub carry: bool,
}

impl PathOpts {
    /// Closed at both ends.
    pub fn capped() -> Self {
        Self::default()
    }

    /// Carried round its bends.
    pub fn carried() -> Self {
        Self {
            carry: true,
            ..Self::default()
        }
    }

    /// `depth` deep, square to its side.
    pub fn deep(depth: Vec<f64>) -> Self {
        Self {
            depth: Some(depth),
            ..Self::default()
        }
    }
}

/// Turns an area and its tone, at a face's middle, into its color.
pub type PaintFn = Box<dyn Fn(&str, f64, V3) -> V3>;

/// Collects triangles. Faces made while `mail` is on are marked for the mail texture.
pub struct MeshOut {
    index: HashMap<String, usize>,
    pub positions: Vec<f64>,
    pub colors: Vec<f64>,
    pub skin_index: Vec<u16>,
    pub skin_weight: Vec<f64>,
    pub marks: Vec<f64>,
    /// The corners painted a tinted area that the old client left with no color, by their place:
    /// it read the area's name for its color, so only a wear that sets a color of its own gave
    /// one.
    pub tinted: Vec<usize>,
    pub mail: bool,
    pub wear: Option<Wear>,
    /// The part of the body the faces being made are: "body" till something says otherwise.
    part: String,
    /// Each corner's part, as its place in `part_names`.
    pub parts: Vec<u16>,
    /// The parts' names, in the order their first faces were made.
    pub part_names: Vec<String>,
    /// Each corner's paint before any wear, as its place in `paint_list`, and the wear on it as
    /// it was made, as one more than its place in `wear_list` (0 for none).
    pub paints: Vec<u16>,
    pub paint_list: Vec<Paint>,
    pub wears: Vec<u16>,
    pub wear_list: Vec<Wear>,
    /// Built to be written to a file: wear is noted on each corner, not put on.
    pub steady: bool,
    /// What a creature frame's painter was made from besides the look.
    pub frame_painting: Option<super::paint::FramePainting>,
    /// Turns an area and its tone, at a face's middle, into its color.
    pub paint: PaintFn,
}

impl MeshOut {
    /// A mesh on bones by name, `index` giving each bone's place, its areas painted by `painter`.
    pub fn painted(index: HashMap<String, usize>, painter: super::paint::Painter) -> Self {
        let mut out = Self::new(index);
        out.steady = painter.steady;
        out.frame_painting = painter.frame.clone();
        out.paint = Box::new(move |area, tone, at| painter.paint(area, tone, at));
        out
    }

    /// A mesh on bones by name, `index` giving each bone's place.
    pub fn new(index: HashMap<String, usize>) -> Self {
        Self {
            index,
            positions: Vec::new(),
            colors: Vec::new(),
            skin_index: Vec::new(),
            skin_weight: Vec::new(),
            marks: Vec::new(),
            tinted: Vec::new(),
            mail: false,
            wear: None,
            part: "body".into(),
            parts: Vec::new(),
            part_names: Vec::new(),
            paints: Vec::new(),
            paint_list: Vec::new(),
            wears: Vec::new(),
            wear_list: Vec::new(),
            steady: false,
            frame_painting: None,
            paint: Box::new(|_, _, _| [0.5, 0.5, 0.5]),
        }
    }

    /// Makes the faces from here on part `name` (hair, ears, armor:chest), giving back the part
    /// they were, to go back to.
    pub fn label(&mut self, name: &str) -> String {
        std::mem::replace(&mut self.part, name.to_string())
    }

    /// A triangle, turned to face away from `inside`, or toward it when `toward`, each corner on
    /// `corner_bones` where given, else `bones`.
    pub fn face(
        &mut self,
        corners: [V3; 3],
        color: &Paint,
        bones: &Bones,
        inside: V3,
        corner_bones: Option<[&Bones; 3]>,
        toward: bool,
    ) {
        // A wear `only` for some areas (as scaled skin is) leaves the rest, clothes and gear, as
        // they are.
        let area = match color {
            Paint::Area(a, _) => Some(a.as_str()),
            Paint::Rgb(_) | Paint::Tinted(..) => None,
        };
        let mut rgb = match color {
            Paint::Area(a, tone) => (self.paint)(a, *tone, middle(&corners)),
            Paint::Rgb(c) => *c,
            Paint::Tinted(a, shares) => {
                let c = (self.paint)(a, 1.0, middle(&corners));
                [0, 1, 2].map(|i| js_min(c[i] * shares[i], 1.0))
            }
        };
        let mut corners = corners;
        let mut uncolored = matches!(color, Paint::Tinted(..));
        let wear = self.wear.as_ref().filter(|wear| {
            wear.only
                .as_ref()
                .is_none_or(|only| area.is_some_and(|a| only.iter().any(|o| o == a)))
        });
        let worn_by = match wear {
            None => 0,
            Some(w) => match self.wear_list.iter().position(|x| x == w) {
                Some(i) => i + 1,
                None => {
                    self.wear_list.push(w.clone());
                    self.wear_list.len()
                }
            },
        };
        if let Some(wear) = wear.filter(|_| !self.steady) {
            let mid = middle(&corners);
            if wear.holes != 0.0 && hash_at(&mid, wear.seed) < wear.holes {
                return;
            }
            let h = hash_at(&mid, wear.seed + 1);
            rgb = worn(rgb, &wear.style, h);
            uncolored &= worn([f64::NAN; 3], &wear.style, h).iter().any(|v| v.is_nan());
            if wear.jitter != 0.0 {
                corners = corners.map(|q| {
                    [0, 1, 2]
                        .map(|i| q[i] + (hash_at(&q, wear.seed + 2 + i as i64) - 0.5) * 2.0 * wear.jitter)
                });
            }
        }
        let normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let mid = middle(&corners);
        let order = if (dot(normal, sub(mid, inside)) < 0.0) != toward {
            [0, 2, 1]
        } else {
            [0, 1, 2]
        };
        for k in order {
            if uncolored {
                self.tinted.push(self.positions.len() / 3);
            }
            let part = match self.part_names.iter().position(|p| *p == self.part) {
                Some(i) => i,
                None => {
                    self.part_names.push(self.part.clone());
                    self.part_names.len() - 1
                }
            };
            self.parts.push(part as u16);
            let paint = match self.paint_list.iter().position(|p| p == color) {
                Some(i) => i,
                None => {
                    self.paint_list.push(color.clone());
                    self.paint_list.len() - 1
                }
            };
            self.paints.push(paint as u16);
            self.wears.push(worn_by as u16);
            self.positions.extend(corners[k]);
            self.colors.extend(rgb);
            self.marks.push(if self.mail { 1.0 } else { 0.0 });
            let weights = corner_bones.map_or(bones, |c| c[k]);
            let weights = &weights[..weights.len().min(4)];
            let total: f64 = weights.iter().map(|(_, w)| w).sum();
            for n in 0..4 {
                match weights.get(n) {
                    Some((name, w)) => {
                        self.skin_index
                            .push(self.index.get(name).map_or(0, |&i| i as u16));
                        self.skin_weight.push(w / total);
                    }
                    None => {
                        self.skin_index.push(0);
                        self.skin_weight.push(0.0);
                    }
                }
            }
        }
    }

    /// Bands of faces between rings of `sides` corners, each colored by color(band, angle), angle
    /// 0 facing the ring's front.
    pub fn tube(
        &mut self,
        rings: &[Ring],
        sides: usize,
        color: &dyn Fn(usize, f64) -> Paint,
        opts: &TubeOpts,
    ) {
        let tau = |k: f64| (k / sides as f64) * std::f64::consts::PI * 2.0;
        let signed = |angle: f64| {
            if angle > std::f64::consts::PI {
                angle - std::f64::consts::PI * 2.0
            } else {
                angle
            }
        };
        let mut last: Option<V3> = None;
        let points: Vec<Vec<V3>> = rings
            .iter()
            .map(|r| {
                // The ring's side axis is +x where it can be; its front is square to that and the
                // bone.
                let from = match (opts.carry, last) {
                    (true, Some(l)) => l,
                    _ if r.dir[0].abs() > 0.9 => [0.0, 0.0, -1.0],
                    _ => [1.0, 0.0, 0.0],
                };
                let side = norm(sub(from, mul(r.dir, dot(from, r.dir))));
                last = Some(side);
                let front = cross(side, r.dir);
                (0..sides)
                    .map(|k| {
                        let angle = tau(k as f64);
                        let push = r.push_at(signed(angle));
                        add(
                            r.center,
                            add(
                                mul(side, angle.sin() * r.rx),
                                mul(front, angle.cos() * (r.rz + push)),
                            ),
                        )
                    })
                    .collect()
            })
            .collect();
        // Rings without bones of their own follow the nearest one before them that has some.
        let first_bones = rings.iter().find_map(|q| q.bones.clone()).unwrap_or_default();
        let mut ring_bones: Vec<Bones> = Vec::with_capacity(rings.len());
        for (i, r) in rings.iter().enumerate() {
            let b = match &r.bones {
                Some(b) => b.clone(),
                None if i > 0 => ring_bones[i - 1].clone(),
                None => first_bones.clone(),
            };
            ring_bones.push(b);
        }
        let corner_bones: Vec<Vec<Bones>> = rings
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (0..sides)
                    .map(|k| match &r.weights {
                        Some(w) => w(signed(tau(k as f64))),
                        None => ring_bones[i].clone(),
                    })
                    .collect()
            })
            .collect();
        // A tattered hem: the last band of something open is torn into teeth.
        let tattered = self.wear.as_ref().is_some_and(|w| w.style == "tattered");
        let torn =
            |i: usize, k: usize| tattered && (opts.open || opts.inward) && i + 2 == rings.len() && k % 2 == 1;
        for i in 0..rings.len().saturating_sub(1) {
            for k in 0..sides {
                let k1 = (k + 1) % sides;
                let mid = signed(tau(k as f64 + 0.5));
                if opts.skip.as_ref().is_some_and(|s| s(i, mid)) || torn(i, k) {
                    continue;
                }
                let col = color(i, mid);
                let (a, b, cc, d) = (points[i][k], points[i][k1], points[i + 1][k1], points[i + 1][k]);
                // Inside is back from the face's middle toward its rings' centers, so a band
                // between rings side by side, or one behind the other, still faces out.
                let (c0, c1) = (rings[i].center, rings[i + 1].center);
                let out = mul(
                    add(add(sub(a, c0), sub(b, c0)), add(sub(cc, c1), sub(d, c1))),
                    0.25,
                );
                let inside = sub(mul(add(add(a, b), add(cc, d)), 0.25), out);
                let (wa, wb, wc, wd) = (
                    &corner_bones[i][k],
                    &corner_bones[i][k1],
                    &corner_bones[i + 1][k1],
                    &corner_bones[i + 1][k],
                );
                // Each band is split corner to corner the same way, mirrored on the other side, so
                // a fold in a face is the same on both sides.
                if mid < 0.0 {
                    self.face([a, b, d], &col, wa, inside, Some([wa, wb, wd]), opts.inward);
                    self.face([b, cc, d], &col, wb, inside, Some([wb, wc, wd]), opts.inward);
                } else {
                    self.face([a, b, cc], &col, wa, inside, Some([wa, wb, wc]), opts.inward);
                    self.face([a, cc, d], &col, wa, inside, Some([wa, wc, wd]), opts.inward);
                }
            }
        }
        // A low dome over the end ring: one smaller ring out past it, then a point, as deep as
        // `cap_depth` of the ring's narrower radius.
        let cap = |this: &mut Self, i: usize, outward: f64, cap_color: Paint| {
            let r = &rings[i];
            let depth = outward * r.rx.min(r.rz) * opts.cap_depth;
            let other = i as i64 - outward as i64;
            let inside = if other >= 0 && (other as usize) < rings.len() {
                rings[other as usize].center
            } else {
                sub(r.center, mul(r.dir, outward))
            };
            let a = std::f64::consts::PI / 4.0;
            let dome: Vec<V3> = points[i]
                .iter()
                .map(|q| {
                    add(
                        add(r.center, mul(sub(*q, r.center), a.cos())),
                        mul(r.dir, depth * a.sin()),
                    )
                })
                .collect();
            let tip = add(r.center, mul(r.dir, depth));
            let w = &corner_bones[i];
            let rb = &ring_bones[i];
            for k in 0..sides {
                let k1 = (k + 1) % sides;
                let (p, q) = (points[i][k], points[i][k1]);
                let (c2, d) = (dome[k1], dome[k]);
                this.face(
                    [p, q, c2],
                    &cap_color,
                    rb,
                    inside,
                    Some([&w[k], &w[k1], &w[k1]]),
                    false,
                );
                this.face(
                    [p, c2, d],
                    &cap_color,
                    rb,
                    inside,
                    Some([&w[k], &w[k1], &w[k]]),
                    false,
                );
            }
            for k in 0..sides {
                let k1 = (k + 1) % sides;
                this.face(
                    [dome[k], dome[k1], tip],
                    &cap_color,
                    rb,
                    inside,
                    Some([&w[k], &w[k1], rb]),
                    false,
                );
            }
        };
        let pi = std::f64::consts::PI;
        if opts.cap_start && !opts.open && !opts.inward {
            let c = color(0, pi);
            cap(self, 0, -1.0, c);
        }
        if opts.cap_end && !opts.open && !opts.inward {
            let c = opts
                .end_color
                .clone()
                .unwrap_or_else(|| color(rings.len().saturating_sub(2), pi));
            cap(self, rings.len() - 1, 1.0, c);
        }
        // Savage spikes: bone points out of the widest ring, round its upper part.
        if let Some(wear) = self.wear.clone()
            && wear.spikes != 0.0
            && rings.len() >= 3
            && !opts.inward
        {
            let mut widest = 0;
            for (i, r) in rings.iter().enumerate() {
                if r.rx + r.rz > rings[widest].rx + rings[widest].rz {
                    widest = i;
                }
            }
            let r = &rings[widest];
            self.wear = Some(Wear {
                spikes: 0.0,
                holes: 0.0,
                jitter: 0.0,
                ..wear.clone()
            });
            for k in (0..sides).step_by(3) {
                let p = points[widest][k];
                let out = norm(sub(p, r.center));
                if out[1] < -0.3 {
                    continue;
                }
                let length = wear.spikes * (0.6 + 0.4 * hash_at(&p, wear.seed));
                let bones = corner_bones[widest][k].clone();
                self.path(
                    &[sub(p, mul(out, length * 0.2)), add(p, mul(out, length))],
                    &[length * 0.22, length * 0.02],
                    5,
                    &|_, _| Paint::Rgb([0.85, 0.8, 0.64]),
                    &|_| bones.clone(),
                    &PathOpts::capped(),
                );
            }
            self.wear = Some(wear);
        }
    }

    /// A tube along a line of points, `radii` round each, its rings following bones(i).
    pub fn path(
        &mut self,
        points: &[V3],
        radii: &[f64],
        sides: usize,
        color: &dyn Fn(usize, f64) -> Paint,
        bones: &dyn Fn(usize) -> Bones,
        opts: &PathOpts,
    ) {
        let rings = path_rings(points, radii, bones, opts.depth.as_deref());
        let tube = TubeOpts {
            cap_start: !opts.no_cap_start,
            cap_end: !opts.no_cap_end,
            open: opts.open,
            carry: opts.carry,
            ..TubeOpts::default()
        };
        self.tube(&rings, sides, color, &tube);
    }

    /// A small eight-faced gem.
    pub fn gem(&mut self, center: V3, r: f64, color: &Paint, bones: &Bones) {
        let p = [
            [r, 0.0, 0.0],
            [-r, 0.0, 0.0],
            [0.0, r * 1.4, 0.0],
            [0.0, -r * 1.4, 0.0],
            [0.0, 0.0, r],
            [0.0, 0.0, -r],
        ]
        .map(|d| add(center, d));
        for (a, b) in [(0, 4), (4, 1), (1, 5), (5, 0)] {
            self.face([p[a], p[b], p[2]], color, bones, center, None, false);
            self.face([p[a], p[b], p[3]], color, bones, center, None, false);
        }
    }
}

/// How sharply two faces can meet and still be shaded as one smooth surface, in degrees. Sharper
/// edges stay hard, as a crease.
pub const CREASE_DEGREES: f64 = 60.0;

/// Each corner's normal: the average of the faces meeting where it is that turn less than
/// CREASE_DEGREES from its own face, weighted by their areas, corners nearer than a thousandth of
/// a foot being one. So gentle curves shade smooth and sharp edges stay hard.
pub fn smooth_normals(positions: &[f32]) -> Vec<[f32; 3]> {
    let corners = positions.len() / 3;
    let mut places: std::collections::HashMap<[i64; 3], usize> = std::collections::HashMap::new();
    let which: Vec<usize> = (0..corners)
        .map(|c| {
            let key = [0, 1, 2].map(|k| (f64::from(positions[c * 3 + k]) * 1000.0).round() as i64);
            let next = places.len();
            *places.entry(key).or_insert(next)
        })
        .collect();
    let mut faces = vec![[0.0f64; 3]; corners / 3];
    for (f, n) in faces.iter_mut().enumerate() {
        let p = |c: usize, k: usize| f64::from(positions[(f * 3 + c) * 3 + k]);
        let a = [0, 1, 2].map(|k| p(1, k) - p(0, k));
        let b = [0, 1, 2].map(|k| p(2, k) - p(0, k));
        *n = super::math::cross(a, b);
    }
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let unit = |v: [f64; 3]| {
        let l = length(v);
        if l > 1e-12 { v.map(|x| x / l) } else { [0.0; 3] }
    };
    let units: Vec<[f64; 3]> = faces.iter().map(|&n| unit(n)).collect();
    // The faces with a corner at each place.
    let mut at_place: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    for c in 0..corners {
        at_place[which[c]].push(c / 3);
    }
    let least = CREASE_DEGREES.to_radians().cos();
    (0..corners)
        .map(|c| {
            let own = units[c / 3];
            let mut s = [0.0f64; 3];
            for &f in &at_place[which[c]] {
                let u = units[f];
                if own[0] * u[0] + own[1] * u[1] + own[2] * u[2] >= least {
                    for k in 0..3 {
                        s[k] += faces[f][k];
                    }
                }
            }
            // A face with no size is turned up.
            let n = if length(s) > 1e-12 {
                unit(s)
            } else if length(own) > 0.5 {
                own
            } else {
                [0.0, 1.0, 0.0]
            };
            n.map(|v| v as f32)
        })
        .collect()
}
