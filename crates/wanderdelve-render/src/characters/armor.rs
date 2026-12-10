//! Armor over a body, as the old client's `character/armor.js` puts it on, so it fits any body
//! shape: each piece recolors parts of the body, adds shells (copies of the body's own rings
//! pushed out, with the same bone weights, so they bend as the body does), or adds pieces built
//! round a bone, sized from the body under them.
//!
//! Each type has a fixed pattern in its piece's two colors: cloth is a robe, leather strapped
//! hide, chain mail (its faces marked for the mail texture), plate segmented steel. The style
//! wears any of them: tattered is faded, patched, holed and torn at the hem; savage is dented and
//! grimy, spiked with bone at the shoulders, head and hands.

use std::f64::consts::PI;
use std::rc::Rc;

use super::body::{ColorFn, Frame, Part, Parts, TRUNK_SIDES, sided};
use super::look::{ARMOR_SLOTS, ARMOR_STYLES, ARMOR_TYPES, Look};
use super::math::{V3, add, hash_at, hex, js_max, mul, sub};
use super::mesh::{Bones, MeshOut, Paint, PathOpts, Ring, TubeOpts, Wear, bone, worn};

/// What armor needs of the body: its scale, trunk and limb thickness, shoulder and hip widths,
/// its bones, and how far the trunk reaches at a height and angle round it.
pub(super) struct Ctx {
    pub s: f64,
    pub trunk: f64,
    pub limb: f64,
    pub shoulders: f64,
    pub hips: f64,
    pub frame: Rc<Frame>,
    pub trunk_reach: Rc<dyn Fn(f64, f64) -> f64>,
}

/// The two sides, left and right.
const SIDES: [&str; 2] = ["l", "r"];
/// The knee's height, in feet for a 6ft body.
const KNEE_FT: f64 = 1.68;
/// How deep the dome over a helmet, cap or hood is, as a share of its top ring's radius: low, as
/// the head's own is, so it rounds over rather than peaking.
const HELM_DOME: f64 = 0.4;

/// A color that's always the same.
fn fixed(c: &Paint) -> ColorFn {
    let c = c.clone();
    Rc::new(move |_, _| c.clone())
}

/// One of two colors, by band and angle.
fn either(main: &Paint, trim: &Paint, is_trim: impl Fn(usize, f64) -> bool + 'static) -> ColorFn {
    let (main, trim) = (main.clone(), trim.clone());
    Rc::new(move |band, angle| {
        if is_trim(band, angle) {
            trim.clone()
        } else {
            main.clone()
        }
    })
}

/// Puts the look's armor on: recolors `parts` and adds shells and pieces to `out`.
pub(super) fn dress_armor(out: &mut MeshOut, parts: &mut Parts, look: &Look, ctx: &Ctx) {
    for (slot_index, slot) in ARMOR_SLOTS.iter().enumerate() {
        let Some(piece) = look.armor_in(slot) else {
            continue;
        };
        if !ARMOR_TYPES.contains(&piece.kind.as_str()) {
            continue;
        }
        // Built to be written to a file, the piece's colors are areas its painter knows.
        let (main, trim) = if look.steady {
            (
                Paint::area(&format!("armor:{slot}:main")),
                Paint::area(&format!("armor:{slot}:trim")),
            )
        } else {
            (
                Paint::Rgb(hex(&piece.colors[0])),
                Paint::Rgb(hex(&piece.colors[1])),
            )
        };
        let style = if ARMOR_STYLES.contains(&piece.style.as_str()) {
            piece.style.as_str()
        } else {
            "fine"
        };
        let seed = slot_index as i64 * 7919 + 17;
        let wearing = (style != "fine").then(|| Wear {
            style: style.into(),
            seed,
            jitter: if style == "savage" {
                0.012 * ctx.s
            } else {
                0.004 * ctx.s
            },
            holes: if style == "tattered" { 0.1 } else { 0.0 },
            spikes: if style == "savage" && ["shoulders", "head", "hands"].contains(slot) {
                0.22 * ctx.s
            } else {
                0.0
            },
            only: None,
        });
        out.wear = wearing.clone();
        let before = out.label(&format!("armor:{slot}"));
        let d = Dress {
            ctx,
            main: &main,
            trim: &trim,
            wearing: &wearing,
        };
        let skull = parts.get("head").and_then(|h| h.skull.clone());
        match (*slot, piece.kind.as_str()) {
            ("head", kind) if skull.is_some() => {
                skull_helm(out, parts.get("head").unwrap(), ctx, &main, &trim, kind)
            }
            ("chest", kind) => d.chest(out, parts, kind),
            ("shoulders", kind) => d.shoulders(out, parts, kind),
            ("hands", kind) => d.hands(out, parts, kind),
            ("legs", kind) => d.legs(out, parts, kind),
            ("feet", kind) => d.feet(out, parts, kind),
            ("head", kind) => d.head(out, parts, kind),
            _ => {}
        }
        out.label(&before);
        out.wear = None;
    }
}

/// How a shell is made: mail or not, faces left out, closed over its end, and the color of its
/// edges where they fold back onto the body.
#[derive(Default)]
struct ShellOpts {
    mail: bool,
    skip: Option<Rc<dyn Fn(usize, f64) -> bool>>,
    cap_end: bool,
    cap_depth: Option<f64>,
    edge: Option<Paint>,
}

/// A shell over `rings`: each pushed out by `thick`, closed at either end back down onto the body
/// so there's no gap to see into. color(band, angle) colors its bands.
fn shell(out: &mut MeshOut, rings: &[Ring], sides: usize, thick: f64, color: ColorFn, opts: ShellOpts) {
    let pushed = rings.iter().map(|r| Ring {
        rx: r.rx + thick,
        rz: r.rz + thick,
        ..r.clone()
    });
    let close = |r: &Ring, toward: f64| Ring {
        center: add(r.center, mul(r.dir, toward * thick * 0.4)),
        rx: r.rx * 0.98,
        rz: r.rz * 0.98,
        ..r.clone()
    };
    let mut all = vec![close(&rings[0], -1.0)];
    all.extend(pushed);
    if !opts.cap_end {
        all.push(close(&rings[rings.len() - 1], 1.0));
    }
    let last = rings.len() - 1;
    out.mail = opts.mail;
    let edge = opts.edge.clone();
    let c = color.clone();
    let band_color = move |band: usize, angle: f64| {
        if band == 0 || band > last {
            edge.clone().unwrap_or_else(|| c(0, angle))
        } else {
            c(band - 1, angle)
        }
    };
    let skip = opts.skip.map(|skip| -> Rc<dyn Fn(usize, f64) -> bool> {
        Rc::new(move |band, angle| band > 0 && band <= last && skip(band - 1, angle))
    });
    out.tube(
        &all,
        sides,
        &band_color,
        &TubeOpts {
            cap_start: false,
            cap_end: opts.cap_end,
            cap_depth: opts.cap_depth.unwrap_or(0.7),
            end_color: opts.cap_end.then(|| color(last.saturating_sub(1), PI)),
            skip,
            ..TubeOpts::default()
        },
    );
    out.mail = false;
}

/// A trunk ring's height, in the 6ft body's feet.
fn height_of(ring: &Ring, s: f64) -> f64 {
    ring.center[1] / s
}

/// The trunk's rings from y0 to y1, in the 6ft body's feet.
fn trunk_between(parts: &Parts, s: f64, y0: f64, y1: f64) -> Vec<Ring> {
    let trunk = parts.get("trunk").unwrap();
    trunk
        .rings
        .iter()
        .filter(|r| height_of(r, s) >= y0 - 0.001 && height_of(r, s) <= y1 + 0.001)
        .cloned()
        .collect()
}

/// Recolors a part's bands with the color which(band, angle) gives, keeping the rest where it
/// gives none, worn as the piece being put on is.
fn recolor(part: &mut Part, wearing: &Option<Wear>, which: impl Fn(usize, f64) -> Option<Paint> + 'static) {
    let before = part.color.clone();
    let wear = wearing.clone();
    part.color = Rc::new(move |band, angle| {
        let Some(color) = which(band, angle) else {
            return before(band, angle);
        };
        match (&wear, &color) {
            (Some(w), Paint::Rgb(rgb)) => {
                Paint::Rgb(worn(*rgb, &w.style, hash_at(&[band as f64, angle], w.seed)))
            }
            _ => color,
        }
    });
}

/// Gloves over a side's fingers and thumb: recolored, and made `thick` thicker.
fn glove_fingers(parts: &mut Parts, side: &str, color: &Paint, thick: f64) {
    let prefix = format!("hand_{side}_");
    for (name, part) in parts.0.iter_mut() {
        if !name.starts_with(&prefix) {
            continue;
        }
        part.color = fixed(color);
        for r in &mut part.rings {
            r.rx += thick;
            r.rz += thick;
        }
    }
}

/// A skirt hanging from the belt, `heights` down, its lower rings following the thigh on their
/// side so it sways with the legs without tearing, up to `follow` of the way from `full` down.
/// Below the knee it follows the shin more and more, so a bent knee bends the skirt too. Its
/// inside is shaded.
#[allow(clippy::too_many_arguments)]
fn skirt(
    out: &mut MeshOut,
    ctx: &Ctx,
    heights: &[f64],
    widths: &[[f64; 2]],
    color: ColorFn,
    mail: bool,
    follow: f64,
    full: Option<f64>,
) {
    let (s, trunk, hips) = (ctx.s, ctx.trunk, ctx.hips);
    let top = heights[0];
    let full = full.unwrap_or(heights[heights.len() - 1]);
    let rings: Vec<Ring> = heights
        .iter()
        .enumerate()
        .map(|(i, &y)| {
            let sway = ((top - y) / (top - full)).min(1.0) * follow;
            let shin = ((KNEE_FT - y) / (KNEE_FT - 0.62)).clamp(0.0, 1.0);
            let mut ring = ctx.frame.level(
                y,
                widths[i][0] * hips * trunk,
                widths[i][1] * trunk,
                bone("pelvis"),
            );
            ring.weights = Some(Rc::new(move |angle: f64| -> Bones {
                let left = 0.5 + 0.5 * angle.sin();
                let mut w: Bones = [
                    ("pelvis", 1.0 - sway),
                    ("thigh_l", sway * left * (1.0 - shin)),
                    ("thigh_r", sway * (1.0 - left) * (1.0 - shin)),
                    ("calf_l", sway * left * shin),
                    ("calf_r", sway * (1.0 - left) * shin),
                ]
                .iter()
                .filter(|(_, w)| *w > 0.0)
                .map(|(n, w)| (n.to_string(), *w))
                .collect();
                // A corner takes four bones at most: the strongest.
                w.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                w
            }));
            // Out over anything the trunk pushes past it (the rear) between the rings either side.
            let from = heights.get(i + 1).copied().unwrap_or(y) * s;
            let to = if i > 0 { heights[i - 1] } else { y } * s;
            let rz = ring.rz;
            let reach = ctx.trunk_reach.clone();
            ring.push = Some(Rc::new(move |angle| {
                let mut need = 0.0;
                for k in 0..=8 {
                    need = js_max(&[
                        need,
                        reach(from + ((to - from) * k as f64) / 8.0, angle) + 0.02 * s - rz,
                    ]);
                }
                need
            }));
            ring
        })
        .collect();
    out.mail = mail;
    out.tube(
        &rings,
        16,
        &|b, a| color(b, a),
        &TubeOpts {
            open: true,
            ..TubeOpts::default()
        },
    );
    let lining: Vec<Ring> = rings
        .iter()
        .map(|r| Ring {
            rx: r.rx - 0.01 * s,
            rz: r.rz - 0.01 * s,
            ..r.clone()
        })
        .collect();
    out.tube(
        &lining,
        16,
        &|b, a| match color(b, a) {
            Paint::Rgb(c) => Paint::Rgb(c.map(|v| v * 0.55)),
            Paint::Area(a, tone) if a.starts_with("armor:") => Paint::Area(a, tone).shade(0.55),
            other => other,
        },
        &TubeOpts {
            inward: true,
            ..TubeOpts::default()
        },
    );
    out.mail = false;
}

/// A cap over the top of each upper arm, its radii (by `t` along the bone) from the arm under it.
fn pauldrons(out: &mut MeshOut, ctx: &Ctx, shape: &[[f64; 2]], color: ColorFn) {
    let (limb, shoulders) = (ctx.limb, ctx.shoulders);
    for side in SIDES {
        let b = sided("upperarm_l", side);
        let weights: Bones = vec![(b.clone(), 0.75), ("spine_03".into(), 0.25)];
        let mut rings: Vec<Ring> = shape
            .iter()
            .map(|&[t, r]| {
                ctx.frame
                    .along(&b, t, r * limb * shoulders, r * limb, Some(weights.clone()))
            })
            .collect();
        // Closed underneath back onto the arm.
        let t = shape[shape.len() - 1][0];
        rings.push(
            ctx.frame
                .along(&b, t + 0.02, 0.17 * limb, 0.17 * limb, Some(weights.clone())),
        );
        out.tube(
            &rings,
            10,
            &|band, angle| color(band, angle),
            &TubeOpts::default(),
        );
    }
}

/// A piece being put on: the body, its colors, and how it's worn.
struct Dress<'a> {
    ctx: &'a Ctx,
    main: &'a Paint,
    trim: &'a Paint,
    wearing: &'a Option<Wear>,
}

impl Dress<'_> {
    /// The trunk below the belt, recolored for armored legs.
    fn lower_trunk(&self, parts: &mut Parts, color: Paint) {
        let s = self.ctx.s;
        let trunk = parts.get_mut("trunk").unwrap();
        let rings = trunk.rings.clone();
        recolor(trunk, self.wearing, move |band, _| {
            (height_of(&rings[band], s) < 3.3).then(|| color.clone())
        });
    }

    fn chest(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (ctx, s, main, trim) = (self.ctx, self.ctx.s, self.main, self.trim);
        match kind {
            "cloth" => {
                // A robe: the shirt and sleeves recolored, a sash at the belt, and a skirt to the
                // ankles. The legs go above the shins, so a stride can't push them out through the
                // skirt.
                let trunk = parts.get_mut("trunk").unwrap();
                let rings = trunk.rings.clone();
                let (m, t) = (main.clone(), trim.clone());
                recolor(trunk, self.wearing, move |band, _| {
                    let y = height_of(&rings[band], s);
                    if (3.3..3.44).contains(&y) {
                        Some(t.clone())
                    } else if (3.44..4.95).contains(&y) {
                        Some(if y >= 4.85 { t.clone() } else { m.clone() })
                    } else {
                        None
                    }
                });
                for side in SIDES {
                    let (m, t) = (main.clone(), trim.clone());
                    recolor(
                        parts.get_mut(&format!("arm_{side}")).unwrap(),
                        self.wearing,
                        move |band, _| match band {
                            6 => Some(t.clone()),
                            b if b < 6 => Some(m.clone()),
                            _ => None,
                        },
                    );
                }
                // It follows the thighs wholly from just below the hips, and bends at the knee, so
                // a stride lifts its front the way it lifts a bare knee.
                skirt(
                    out,
                    ctx,
                    &[3.36, 2.9, 2.2, 1.7, 1.4, 0.62, 0.55],
                    &[
                        [0.66, 0.46],
                        [0.7, 0.5],
                        [0.78, 0.56],
                        [0.83, 0.6],
                        [0.86, 0.62],
                        [0.92, 0.66],
                        [0.9, 0.64],
                    ],
                    either(main, trim, |band, _| band >= 4),
                    false,
                    1.0,
                    Some(2.6),
                );
                for side in SIDES {
                    if let Some(leg) = parts.get_mut(&format!("leg_{side}")) {
                        leg.opts.skip = Some(Rc::new(|band, _| band < 6));
                    }
                }
            }
            "leather" => {
                // A jerkin with a strap across the chest, front and back.
                let rings = trunk_between(parts, s, 3.18, 4.8);
                let heights: Vec<f64> = rings.iter().map(|r| height_of(r, s)).collect();
                shell(
                    out,
                    &rings,
                    TRUNK_SIDES,
                    0.035 * s,
                    either(main, trim, move |band, angle| {
                        let y = heights[band];
                        (y - (4.15 + 0.45 * angle.sin())).abs() < 0.12 || (3.3..3.44).contains(&y)
                    }),
                    ShellOpts::default(),
                );
            }
            "chain" => {
                // A hauberk: mail from the hips to the neck, a hem below the belt, and short
                // sleeves.
                let rings = trunk_between(parts, s, 3.18, 4.9);
                shell(
                    out,
                    &rings,
                    TRUNK_SIDES,
                    0.03 * s,
                    fixed(main),
                    ShellOpts {
                        mail: true,
                        edge: Some(trim.clone()),
                        ..ShellOpts::default()
                    },
                );
                skirt(
                    out,
                    ctx,
                    &[3.25, 2.95, 2.7],
                    &[[0.7, 0.5], [0.74, 0.53], [0.74, 0.53]],
                    either(main, trim, |band, _| band == 1),
                    true,
                    0.45,
                    None,
                );
                for side in SIDES {
                    let arm = parts.get(&format!("arm_{side}")).unwrap().rings[1..4].to_vec();
                    shell(
                        out,
                        &arm,
                        10,
                        0.025 * s,
                        fixed(main),
                        ShellOpts {
                            mail: true,
                            edge: Some(trim.clone()),
                            ..ShellOpts::default()
                        },
                    );
                }
            }
            _ => {
                // A breastplate over lames at the belly, a gorget at the neck, and tassets over the
                // hips.
                let rings = trunk_between(parts, s, 3.32, 4.8);
                let heights: Vec<f64> = rings.iter().map(|r| height_of(r, s)).collect();
                shell(
                    out,
                    &rings,
                    TRUNK_SIDES,
                    0.06 * s,
                    either(main, trim, move |band, _| {
                        let y = heights[band];
                        y < 3.44 || (3.65..3.92).contains(&y)
                    }),
                    ShellOpts::default(),
                );
                shell(
                    out,
                    &trunk_between(parts, s, 4.8, 4.97),
                    TRUNK_SIDES,
                    0.05 * s,
                    fixed(trim),
                    ShellOpts::default(),
                );
                skirt(
                    out,
                    ctx,
                    &[3.4, 3.1, 2.75],
                    &[[0.72, 0.52], [0.78, 0.56], [0.8, 0.57]],
                    either(main, trim, |band, _| band == 1),
                    false,
                    0.45,
                    None,
                );
            }
        }
    }

    fn shoulders(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (ctx, s, main, trim) = (self.ctx, self.ctx.s, self.main, self.trim);
        match kind {
            "cloth" => {
                let rings = trunk_between(parts, s, 4.55, 4.97);
                shell(
                    out,
                    &rings,
                    TRUNK_SIDES,
                    0.05 * s,
                    either(main, trim, |band, _| band == 0),
                    ShellOpts::default(),
                );
            }
            "leather" => pauldrons(
                out,
                ctx,
                &[[-0.13, 0.12], [0.02, 0.27], [0.22, 0.27], [0.3, 0.25]],
                either(main, trim, |band, _| band == 2),
            ),
            "chain" => {
                let rings = trunk_between(parts, s, 4.42, 4.97);
                shell(
                    out,
                    &rings,
                    TRUNK_SIDES,
                    0.04 * s,
                    either(main, trim, |band, _| band == 0),
                    ShellOpts {
                        mail: true,
                        ..ShellOpts::default()
                    },
                );
            }
            _ => pauldrons(
                out,
                ctx,
                &[[-0.2, 0.1], [-0.06, 0.3], [0.12, 0.35], [0.28, 0.34], [0.36, 0.3]],
                either(main, trim, |band, _| band == 1 || band == 3),
            ),
        }
    }

    fn hands(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (s, main, trim) = (self.ctx.s, self.main, self.trim);
        for side in SIDES {
            let arm_name = format!("arm_{side}");
            match kind {
                "cloth" => {
                    let arm = parts.get_mut(&arm_name).unwrap();
                    let (m, t) = (main.clone(), trim.clone());
                    recolor(arm, self.wearing, move |band, _| match band {
                        6 => Some(t.clone()),
                        b if b >= 7 => Some(m.clone()),
                        _ => None,
                    });
                    arm.opts.end_color = Some(main.clone());
                    glove_fingers(parts, side, main, 0.0);
                }
                "leather" => {
                    let rings = parts.get(&arm_name).unwrap().rings[5..].to_vec();
                    shell(
                        out,
                        &rings,
                        10,
                        0.025 * s,
                        either(main, trim, |band, _| band == 0),
                        ShellOpts {
                            cap_end: true,
                            ..ShellOpts::default()
                        },
                    );
                    glove_fingers(parts, side, main, 0.008 * s);
                }
                "chain" => {
                    let rings = parts.get(&arm_name).unwrap().rings[6..].to_vec();
                    shell(
                        out,
                        &rings,
                        10,
                        0.025 * s,
                        either(main, trim, |band, _| band == 0),
                        ShellOpts {
                            cap_end: true,
                            mail: true,
                            ..ShellOpts::default()
                        },
                    );
                    glove_fingers(parts, side, &main.shade(0.7), 0.008 * s);
                }
                _ => {
                    // A gauntlet, its cuff flaring over the forearm.
                    let rings: Vec<Ring> = parts.get(&arm_name).unwrap().rings[5..]
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            if i == 0 {
                                Ring {
                                    rx: r.rx * 1.5,
                                    rz: r.rz * 1.5,
                                    ..r.clone()
                                }
                            } else {
                                r.clone()
                            }
                        })
                        .collect();
                    shell(
                        out,
                        &rings,
                        10,
                        0.045 * s,
                        either(main, trim, |band, _| band == 3),
                        ShellOpts {
                            cap_end: true,
                            ..ShellOpts::default()
                        },
                    );
                    glove_fingers(parts, side, main, 0.018 * s);
                }
            }
        }
    }

    fn legs(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (s, main, trim) = (self.ctx.s, self.main, self.trim);
        match kind {
            "cloth" => {
                self.lower_trunk(parts, main.clone());
                for side in SIDES {
                    let (m, t) = (main.clone(), trim.clone());
                    recolor(
                        parts.get_mut(&format!("leg_{side}")).unwrap(),
                        self.wearing,
                        move |band, _| match band {
                            0 => Some(t.clone()),
                            b if b < 5 => Some(m.clone()),
                            _ => None,
                        },
                    );
                }
            }
            "leather" => {
                self.lower_trunk(parts, main.shade(0.8));
                for side in SIDES {
                    let rings = parts.get(&format!("leg_{side}")).unwrap().rings[0..6].to_vec();
                    shell(
                        out,
                        &rings,
                        8,
                        0.03 * s,
                        either(main, trim, |band, _| band == 3),
                        ShellOpts::default(),
                    );
                }
            }
            "chain" => {
                self.lower_trunk(parts, main.shade(0.8));
                for side in SIDES {
                    let rings = parts.get(&format!("leg_{side}")).unwrap().rings[0..7].to_vec();
                    shell(
                        out,
                        &rings,
                        8,
                        0.025 * s,
                        fixed(main),
                        ShellOpts {
                            mail: true,
                            edge: Some(trim.clone()),
                            ..ShellOpts::default()
                        },
                    );
                }
            }
            _ => {
                self.lower_trunk(parts, main.shade(0.6));
                for side in SIDES {
                    let leg = parts.get(&format!("leg_{side}")).unwrap().rings.clone();
                    shell(out, &leg[0..4], 8, 0.05 * s, fixed(main), ShellOpts::default());
                    shell(out, &leg[3..5], 8, 0.08 * s, fixed(trim), ShellOpts::default());
                    shell(out, &leg[4..8], 8, 0.05 * s, fixed(main), ShellOpts::default());
                }
            }
        }
    }

    fn feet(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (s, main, trim) = (self.ctx.s, self.main, self.trim);
        for side in SIDES {
            let (leg_name, foot_name) = (format!("leg_{side}"), format!("foot_{side}"));
            let boot = |parts: &mut Parts, color: &Paint| {
                let c = color.clone();
                recolor(parts.get_mut(&leg_name).unwrap(), self.wearing, move |band, _| {
                    (band >= 5).then(|| c.clone())
                });
            };
            match kind {
                "cloth" => {
                    parts.get_mut(&foot_name).unwrap().color = fixed(main);
                    boot(parts, trim);
                }
                "leather" => {
                    parts.get_mut(&foot_name).unwrap().color = fixed(main);
                    boot(parts, main);
                    // A cuff turned over at the top of the boot.
                    let rings = parts.get(&leg_name).unwrap().rings[5..7].to_vec();
                    shell(out, &rings, 8, 0.04 * s, fixed(trim), ShellOpts::default());
                }
                "chain" => {
                    boot(parts, main);
                    let rings = parts.get(&foot_name).unwrap().rings.clone();
                    shell(
                        out,
                        &rings,
                        8,
                        0.025 * s,
                        either(main, trim, |band, _| band == 1),
                        ShellOpts {
                            mail: true,
                            cap_end: true,
                            ..ShellOpts::default()
                        },
                    );
                }
                _ => {
                    boot(parts, main);
                    // Sabatons in overlapping plates.
                    let rings = parts.get(&foot_name).unwrap().rings.clone();
                    shell(
                        out,
                        &rings,
                        8,
                        0.04 * s,
                        either(main, trim, |band, _| band % 2 == 1),
                        ShellOpts {
                            cap_end: true,
                            ..ShellOpts::default()
                        },
                    );
                }
            }
        }
    }

    fn head(&self, out: &mut MeshOut, parts: &mut Parts, kind: &str) {
        let (s, main, trim) = (self.ctx.s, self.main, self.trim);
        let head_rings = parts.get("head").unwrap().rings.clone();
        match kind {
            // A hood, open at the face, over a cowl on the shoulders.
            "cloth" => hood(out, &head_rings, self.ctx, main, trim, false),
            // A cap from the brow up.
            "leather" => shell(
                out,
                &head_rings[3..],
                10,
                0.05 * s,
                either(main, trim, |band, _| band == 0),
                ShellOpts {
                    cap_end: true,
                    cap_depth: Some(HELM_DOME),
                    ..ShellOpts::default()
                },
            ),
            // A coif: a mail hood.
            "chain" => hood(out, &head_rings, self.ctx, main, trim, true),
            _ => {
                // A helm open at the face, with a brow band and a nasal.
                let rings = &head_rings[1..];
                shell(
                    out,
                    rings,
                    10,
                    0.08 * s,
                    either(main, trim, |band, _| band == 2),
                    ShellOpts {
                        cap_end: true,
                        cap_depth: Some(HELM_DOME),
                        skip: Some(Rc::new(|band, angle: f64| band <= 1 && angle.abs() < 0.8)),
                        ..ShellOpts::default()
                    },
                );
                let brow = &rings[2];
                let front = |dy: f64| add(brow.center, [0.0, dy * s, brow.rz + 0.1 * s]);
                let t = trim.clone();
                out.path(
                    &[front(0.08), front(-0.05), front(-0.2)],
                    &[0.035 * s, 0.03 * s, 0.022 * s],
                    4,
                    &move |_, _| t.clone(),
                    &|_| bone("head"),
                    &PathOpts::capped(),
                );
            }
        }
    }
}

/// A helmet for a whole head (a drake's): a shell over the top of its skull, from the back of the
/// head to the plate its eyes are in, open below for the jaw, with a hole for each horn ringed in
/// the trim and a slot down its middle for a crest, its brows under it. The armor's type sets how
/// thick it stands and whether it's mail; plate adds a ridge down its middle.
fn skull_helm(out: &mut MeshOut, head: &Part, ctx: &Ctx, main: &Paint, trim: &Paint, kind: &str) {
    let s = ctx.s;
    let skull = head.skull.as_ref().unwrap();
    // Its rings run from the front back, facing back, so the shell's end closes over the back of
    // the head; facing back, angle 0 is straight up. Behind the skull it runs on down over the
    // nape, so a crest's slot reaches nearly to its base.
    let back = &skull[0];
    let nape = [[-0.08, -0.05, 0.85, 0.85], [-0.12, -0.17, 0.6, 0.6]].map(|[dz, dy, kx, kz]| Ring {
        center: add(back.center, [0.0, dy * s, dz * s]),
        rx: back.rx * kx,
        rz: back.rz * kz,
        ..back.clone()
    });
    let rings: Vec<Ring> = skull
        .iter()
        .rev()
        .cloned()
        .chain(nape)
        .map(|r| Ring {
            dir: [0.0, 0.0, -1.0],
            ..r
        })
        .collect();
    let thick = match kind {
        "cloth" => 0.04,
        "leather" => 0.05,
        "chain" => 0.06,
        _ => 0.08,
    } * s;
    // Each horn's hole: the band its root is in and its angle round that band.
    let holes: Vec<(usize, f64)> = head
        .horn_roots
        .iter()
        .map(|root| {
            let found = rings
                .iter()
                .position(|r| r.center[2] < root.at[2])
                .map_or(-1, |i| i as i64);
            let band = (found - 1).max(0) as usize;
            let v = sub(root.at, rings[band].center);
            (band, (-v[0]).atan2(v[1]))
        })
        .collect();
    let near = |a: f64, b: f64| (((a - b + 3.0 * PI) % (2.0 * PI)) - PI).abs() < 0.22;
    // Open below, for the jaw; a narrow slot down the middle of the top for a crest; and the
    // horns' holes.
    let crested = head.crested;
    let skip: Rc<dyn Fn(usize, f64) -> bool> = Rc::new(move |band, angle: f64| {
        angle.abs() > PI - 1.45
            || (crested && angle.abs() < 0.14)
            || holes.iter().any(|&(b, a)| b == band && near(angle, a))
    });
    // The lower edge, over the cheeks, is the trim.
    let color = either(main, trim, |_, angle| angle.abs() > PI - 2.0);
    shell(
        out,
        &rings,
        48,
        thick,
        color,
        ShellOpts {
            mail: kind == "chain",
            skip: Some(skip),
            cap_end: true,
            cap_depth: Some(0.5),
            edge: None,
        },
    );
    let t = trim.clone();
    let trim_color = move |_: usize, _: f64| t.clone();
    let on_head = |_: usize| bone("head");
    // A bar of trim across the slot between the horns, holding the helmet's two sides together.
    if crested {
        let roots = &head.horn_roots;
        let z = if roots.is_empty() {
            skull[1].center[2]
        } else {
            roots.iter().fold(0.0, |sum, r| sum + r.at[2]) / roots.len() as f64
        };
        let mut ring = &skull[0];
        for r in &skull[1..] {
            if (r.center[2] - z).abs() < (ring.center[2] - z).abs() {
                ring = r;
            }
        }
        let over = |x: f64, up: f64| {
            add(
                ring.center,
                [x * ring.rx, ring.rz * up + thick, z - ring.center[2]],
            )
        };
        out.path(
            &[over(0.35, 0.94), over(0.0, 1.08), over(-0.35, 0.94)],
            &[0.035 * s; 3],
            6,
            &trim_color,
            &on_head,
            &PathOpts::capped(),
        );
    }
    // A ring of trim round each horn where it comes through.
    for root in &head.horn_roots {
        out.path(
            &[
                add(root.at, mul(root.dir, -0.02 * s)),
                add(root.at, mul(root.dir, thick + 0.02 * s)),
            ],
            &[root.r * 1.6, root.r * 1.5],
            8,
            &trim_color,
            &on_head,
            &PathOpts {
                no_cap_start: true,
                no_cap_end: true,
                ..PathOpts::default()
            },
        );
    }
    if kind == "plate" && !crested {
        let top: Vec<V3> = skull
            .iter()
            .map(|r| add(r.center, [0.0, r.rz + thick + 0.02 * s, 0.0]))
            .collect();
        out.path(
            &top,
            &vec![0.035 * s; top.len()],
            4,
            &trim_color,
            &on_head,
            &PathOpts::capped(),
        );
    }
}

/// The head's rings shelled from the jaw up, leaving the face open, plus a cowl down onto the
/// shoulders.
fn hood(out: &mut MeshOut, head_rings: &[Ring], ctx: &Ctx, main: &Paint, trim: &Paint, mail: bool) {
    let (s, trunk, shoulders) = (ctx.s, ctx.trunk, ctx.shoulders);
    let face: Rc<dyn Fn(usize, f64) -> bool> = Rc::new(|band, angle: f64| band <= 1 && angle.abs() < 1.0);
    let rim = |band: usize, angle: f64| (band <= 2 && angle.abs() < 1.35) || (band == 2 && angle.abs() < 1.0);
    shell(
        out,
        &head_rings[1..],
        10,
        0.07 * s,
        either(main, trim, rim),
        ShellOpts {
            cap_end: true,
            cap_depth: Some(HELM_DOME),
            skip: Some(face),
            mail,
            edge: None,
        },
    );
    let neck = &head_rings[0];
    let cowl = [
        Ring {
            rx: neck.rx + 0.12 * s,
            rz: neck.rz + 0.12 * s,
            center: add(neck.center, [0.0, 0.12 * s, 0.0]),
            ..neck.clone()
        },
        ctx.frame.level(
            4.97,
            0.42 * trunk,
            0.34 * trunk,
            vec![("neck_01".into(), 0.5), ("spine_03".into(), 0.5)],
        ),
        ctx.frame
            .level(4.78, 0.66 * shoulders * trunk, 0.4 * trunk, bone("spine_03")),
        ctx.frame
            .level(4.62, 0.7 * shoulders * trunk, 0.4 * trunk, bone("spine_03")),
    ];
    out.mail = mail;
    let color = either(main, trim, |band, _| band == 2);
    out.tube(
        &cowl,
        12,
        &|b, a| color(b, a),
        &TubeOpts {
            open: true,
            ..TubeOpts::default()
        },
    );
    out.mail = false;
}
