//! Ability effects made of simple shapes with a repeating texture scrolling across them, a port
//! of the old client's `abilities/shapeStock.js` and `visuals.js`: the stock shape effects, the
//! shapes' meshes, and each frame's shapes to draw, which the shape pass draws
//! (`passes/shapes.rs`). Each layer of an effect is one shape. Colours are a main and a trim; a
//! layer's brightest parts go toward trim.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use serde_json::{Map, Value};

use crate::particles::stock_sheet;

/// What the shape pass draws this frame.
pub type SharedShapes = Arc<Mutex<Vec<Shape>>>;

/// The repeating textures, as the game ships them, in the stock sheet list's order.
pub const REPEATING_PNGS: [(&str, &[u8]); 8] = [
    ("plain", include_bytes!("../../../data/stock/effects/plain.png")),
    ("energy", include_bytes!("../../../data/stock/effects/energy.png")),
    (
        "streaks",
        include_bytes!("../../../data/stock/effects/streaks.png"),
    ),
    ("bands", include_bytes!("../../../data/stock/effects/bands.png")),
    ("swirl", include_bytes!("../../../data/stock/effects/swirl.png")),
    ("ripple", include_bytes!("../../../data/stock/effects/ripple.png")),
    ("motes", include_bytes!("../../../data/stock/effects/motes.png")),
    ("hex", include_bytes!("../../../data/stock/effects/hex.png")),
];

/// Which repeating texture a name is, or energy's for one that isn't.
pub fn repeating_layer(name: &str) -> u32 {
    let list = &stock_sheet().repeating;
    list.iter()
        .position(|t| t == name)
        .or_else(|| list.iter().position(|t| t == "energy"))
        .unwrap_or(0) as u32
}

/// A shape with a radius of 1. A cylinder stands up y from its foot, a cone reaches along z from
/// its point, a ring lies flat starting `inner` of the way out, and an arc stands facing z from
/// `start` round `sweep` radians.
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    /// A mesh of its own, such as a decal laid over the ground.
    Mesh(Arc<Mesh>),
    Sphere,
    Cylinder,
    Cone,
    Ring {
        inner: f32,
    },
    Arc {
        inner: f32,
        start: f32,
        sweep: f32,
    },
}

impl Geometry {
    /// A key that's the same for the same mesh.
    pub fn key(&self) -> [u32; 4] {
        match *self {
            Geometry::Mesh(ref mesh) => {
                let at = Arc::as_ptr(mesh) as usize as u64;
                [5, at as u32, (at >> 32) as u32, 0]
            }
            Geometry::Sphere => [0, 0, 0, 0],
            Geometry::Cylinder => [1, 0, 0, 0],
            Geometry::Cone => [2, 0, 0, 0],
            Geometry::Ring { inner } => [3, inner.to_bits(), 0, 0],
            Geometry::Arc { inner, start, sweep } => [4, inner.to_bits(), start.to_bits(), sweep.to_bits()],
        }
    }

    /// Its mesh: each corner's place, the way it faces and where it is on the texture, and the
    /// triangles.
    pub fn mesh(&self) -> (Vec<ShapeVertex>, Vec<u32>) {
        if let Geometry::Mesh(mesh) = self {
            return (mesh.corners.clone(), mesh.triangles.clone());
        }
        let mut v = Vec::new();
        let mut ix = Vec::new();
        // A grid of `across` by `up` steps, each corner made by `at`.
        let mut grid = |across: u32, up: u32, at: &dyn Fn(f32, f32) -> ([f32; 3], [f32; 3])| {
            let base = v.len() as u32;
            for j in 0..=up {
                for i in 0..=across {
                    let (u, w) = (i as f32 / across as f32, j as f32 / up as f32);
                    let (place, normal) = at(u, w);
                    v.push(ShapeVertex {
                        place,
                        normal,
                        uv: [u, w],
                    });
                }
            }
            for j in 0..up {
                for i in 0..across {
                    let a = base + j * (across + 1) + i;
                    let b = a + across + 1;
                    ix.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        };
        let tau = std::f32::consts::TAU;
        match *self {
            Geometry::Sphere => grid(24, 16, &|u, w| {
                let (a, b) = (u * tau, (1.0 - w) * std::f32::consts::PI);
                let n = [-a.cos() * b.sin(), b.cos(), a.sin() * b.sin()];
                (n, n)
            }),
            Geometry::Cylinder => grid(32, 1, &|u, w| {
                let a = u * tau;
                ([a.sin(), w, a.cos()], [a.sin(), 0.0, a.cos()])
            }),
            // Its point at w = 1, its open base a foot along z at w = 0.
            Geometry::Cone => grid(24, 1, &|u, w| {
                let a = u * tau;
                let r = 1.0 - w;
                ([a.sin() * r, -a.cos() * r, r], [a.sin(), -a.cos(), -1.0])
            }),
            Geometry::Ring { inner } => grid(48, 1, &|u, w| {
                let a = u * tau;
                let r = inner + (1.0 - inner) * w;
                ([a.cos() * r, 0.0, -a.sin() * r], [0.0, 1.0, 0.0])
            }),
            Geometry::Mesh(_) => {}
            Geometry::Arc { inner, start, sweep } => grid(48, 1, &|u, w| {
                let a = start + sweep * u;
                let r = inner + (1.0 - inner) * w;
                ([a.cos() * r, a.sin() * r, 0.0], [0.0, 0.0, 1.0])
            }),
        }
        (v, ix)
    }
}

/// A mesh of a shape's own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub corners: Vec<ShapeVertex>,
    pub triangles: Vec<u32>,
}

/// How far apart a decal's points that follow the ground are, and how far over it it lies, in
/// feet.
const STEP_FT: f32 = 1.5;
const LIFT_FT: f32 = 0.2;

/// A disc laid over the ground round `center`, turned `turn` round up, its texture running across
/// round it and up out from its middle: `radius` feet across, starting `inner` of the way out, or
/// a slice from `start` for `sweep` radians. A whole disc's texture starts half way up in its
/// middle, so only its rim fades. `height_at` gives the ground's height, or None where it doesn't
/// know, where it lies at the center's.
pub fn disc(
    radius: f32,
    inner: f32,
    start: f32,
    sweep: f32,
    center: Vec3,
    turn: f32,
    height_at: &dyn Fn(f32, f32) -> Option<f32>,
) -> Mesh {
    let columns = ((sweep * radius / STEP_FT).ceil() as u32).clamp(48, 96);
    let rows = ((radius * (1.0 - inner) / STEP_FT).ceil() as u32).max(1);
    let (cos, sin) = (turn.cos(), turn.sin());
    let mut mesh = Mesh::default();
    for row in 0..=rows {
        for column in 0..=columns {
            let (u, w) = (column as f32 / columns as f32, row as f32 / rows as f32);
            let r = radius * (inner + (1.0 - inner) * w);
            let angle = start + sweep * u;
            let (x, z) = (r * angle.cos(), -r * angle.sin());
            let ground =
                height_at(center.x + x * cos + z * sin, center.z - x * sin + z * cos).unwrap_or(center.y);
            mesh.corners.push(ShapeVertex {
                place: [x, ground - center.y + LIFT_FT, z],
                normal: [0.0, 1.0, 0.0],
                uv: [u, if inner == 0.0 { 0.5 + 0.5 * w } else { w }],
            });
            if row < rows && column < columns {
                let here = row * (columns + 1) + column;
                mesh.triangles.extend_from_slice(&[
                    here,
                    here + columns + 1,
                    here + 1,
                    here + 1,
                    here + columns + 1,
                    here + columns + 2,
                ]);
            }
        }
    }
    mesh
}

/// How opaque an effect area's shown at first, and for how long, in seconds.
pub const AREA_OPACITY: f32 = 0.35;
pub const AREA_S: f64 = 0.8;

/// What an area effect covers, `mesh` from `disc` at `center` turned `turn`, in `color`, as
/// opaque as `opacity`.
pub fn area(mesh: Arc<Mesh>, center: Vec3, turn: f32, color: [f32; 3], opacity: f32) -> Shape {
    Shape {
        geometry: Geometry::Mesh(mesh),
        look: ShapeLook {
            model: (Mat4::from_translation(center) * Mat4::from_rotation_y(turn)).to_cols_array_2d(),
            color: [color[0], color[1], color[2], opacity],
            hot: [color[0], color[1], color[2], 1.0],
            repeat_scroll: [1.0, 1.0, 0.0, 0.0],
            play: [0.0; 4],
            misc: [0.0, 0.0, 1.0, 0.0],
        },
    }
}

/// A corner of a shape's mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ShapeVertex {
    pub place: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// One shape to draw: its mesh and how it's drawn (`passes/shapes.wgsl`).
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub geometry: Geometry,
    pub look: ShapeLook,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ShapeLook {
    /// From the shape's mesh to the world.
    pub model: [[f32; 4]; 4],
    /// Its colour, sRGB, and how opaque.
    pub color: [f32; 4],
    /// The colour its brightest parts go toward, and how much it covers what's behind.
    pub hot: [f32; 4],
    /// How many times the texture goes across and up it, and how fast it scrolls each way.
    pub repeat_scroll: [f32; 4],
    /// Seconds it's played, how much fades at its edges, how much shows only where it turns
    /// away, and 1 to fade toward its start.
    pub play: [f32; 4],
    /// 1 to lay the texture flat, the texture's layer, 1 for none, all one colour, and 1 to draw it
    /// as a portal's light (`passes/portals.wgsl`) or 2 as a Linkstone's (`passes/linkstones.wgsl`),
    /// which say what the rest mean for them.
    pub misc: [f32; 4],
}

/// A layer of a shape effect. Radii are in feet, or shares of what it's on's height for a body's.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub shape: String,
    pub trim: bool,
    /// From and to, as it plays.
    pub radius: (f32, f32),
    pub bodies: bool,
    pub tall: Option<f32>,
    pub long: Option<f32>,
    pub inner: f32,
    pub start: f32,
    pub sweep: f32,
    pub texture: String,
    pub repeat: [f32; 2],
    pub scroll: [f32; 2],
    pub edge: f32,
    pub rim: f32,
    pub trail: bool,
    pub opacity: f32,
    pub solid: f32,
    pub flat: bool,
}

impl Default for Layer {
    fn default() -> Layer {
        Layer {
            shape: "sphere".into(),
            trim: false,
            radius: (1.0, 1.0),
            bodies: false,
            tall: None,
            long: None,
            inner: 0.7,
            start: 0.0,
            sweep: std::f32::consts::TAU,
            texture: "energy".into(),
            repeat: [1.0, 1.0],
            scroll: [0.0, 0.0],
            edge: 0.0,
            rim: 0.0,
            trail: false,
            opacity: 1.0,
            solid: 0.3,
            flat: false,
        }
    }
}

/// A shape effect: how long it lasts, how it fades (out, pulse, hold or none), how high it
/// stands, as a share of what it's on's height (rise) or in feet (raise), how much of it it takes
/// to grow full size, and its layers.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeSpec {
    pub name: String,
    pub duration: f64,
    pub fade: String,
    pub rise: Option<f32>,
    pub raise: Option<f32>,
    pub grow: Option<f32>,
    /// A decal's radius, in feet, and its own colours, if it keeps them.
    pub radius: Option<f32>,
    pub colors: Option<[[f32; 3]; 2]>,
    pub layers: Vec<Layer>,
}

/// The stock shape effects' names.
pub const SHAPE_EFFECTS: [&str; 9] = [
    "bolt", "burst", "ring", "glow", "swirl", "beam", "slash", "cone", "shield",
];

/// The stock effects laid over the ground.
pub const DECALS: [&str; 2] = ["decal", "scorch"];

fn hex(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    ]
}

fn layer(shape: &str, texture: &str) -> Layer {
    Layer {
        shape: shape.into(),
        texture: texture.into(),
        ..Layer::default()
    }
}

impl ShapeSpec {
    /// A stock shape effect, or None for a name that isn't one.
    pub fn stock(name: &str) -> Option<ShapeSpec> {
        let spec = |duration, fade: &str, layers| ShapeSpec {
            name: name.into(),
            duration,
            fade: fade.into(),
            rise: None,
            raise: None,
            grow: None,
            radius: None,
            colors: None,
            layers,
        };
        Some(match name {
            "bolt" => spec(
                1.0,
                "none",
                vec![
                    Layer {
                        radius: (0.6, 0.6),
                        repeat: [2.0, 1.0],
                        scroll: [1.5, 2.0],
                        opacity: 0.85,
                        ..layer("sphere", "energy")
                    },
                    Layer {
                        radius: (0.3, 0.3),
                        trim: true,
                        ..layer("sphere", "plain")
                    },
                ],
            ),
            "burst" => ShapeSpec {
                rise: Some(0.5),
                ..spec(
                    0.45,
                    "out",
                    vec![
                        Layer {
                            radius: (0.6, 3.8),
                            repeat: [2.0, 1.0],
                            scroll: [0.3, 0.8],
                            opacity: 0.9,
                            ..layer("sphere", "energy")
                        },
                        Layer {
                            radius: (0.5, 2.5),
                            repeat: [3.0, 2.0],
                            scroll: [-0.4, 0.6],
                            trim: true,
                            opacity: 0.8,
                            ..layer("sphere", "energy")
                        },
                    ],
                )
            },
            "ring" => ShapeSpec {
                raise: Some(0.15),
                ..spec(
                    0.7,
                    "out",
                    vec![
                        Layer {
                            inner: 0.6,
                            radius: (1.0, 8.0),
                            repeat: [4.0, 0.5],
                            scroll: [0.3, -0.5],
                            edge: 0.3,
                            ..layer("ring", "energy")
                        },
                        Layer {
                            inner: 0.75,
                            radius: (0.8, 6.5),
                            edge: 0.5,
                            trim: true,
                            opacity: 0.8,
                            ..layer("ring", "plain")
                        },
                    ],
                )
            },
            "glow" => ShapeSpec {
                rise: Some(0.5),
                ..spec(
                    0.9,
                    "pulse",
                    vec![
                        Layer {
                            bodies: true,
                            radius: (0.45, 0.55),
                            repeat: [2.0, 1.0],
                            scroll: [0.15, 0.4],
                            rim: 1.2,
                            opacity: 0.9,
                            ..layer("sphere", "energy")
                        },
                        Layer {
                            bodies: true,
                            radius: (0.3, 0.36),
                            repeat: [3.0, 2.0],
                            scroll: [-0.2, 0.6],
                            trim: true,
                            opacity: 0.8,
                            ..layer("sphere", "motes")
                        },
                    ],
                )
            },
            "swirl" => spec(
                1.1,
                "pulse",
                vec![
                    Layer {
                        radius: (1.8, 1.1),
                        tall: Some(1.0),
                        repeat: [2.0, 1.0],
                        scroll: [0.9, -0.6],
                        edge: 0.35,
                        ..layer("cylinder", "swirl")
                    },
                    Layer {
                        radius: (1.3, 0.8),
                        tall: Some(1.0),
                        scroll: [-1.3, -0.8],
                        edge: 0.35,
                        trim: true,
                        opacity: 0.8,
                        ..layer("cylinder", "swirl")
                    },
                ],
            ),
            "beam" => spec(
                0.5,
                "pulse",
                vec![
                    Layer {
                        radius: (0.42, 0.42),
                        repeat: [1.0, 0.25],
                        scroll: [0.0, 1.0],
                        rim: 0.6,
                        opacity: 0.9,
                        ..layer("cylinder", "streaks")
                    },
                    Layer {
                        radius: (0.14, 0.14),
                        repeat: [1.0, 0.25],
                        scroll: [0.5, 1.6],
                        trim: true,
                        ..layer("cylinder", "energy")
                    },
                ],
            ),
            "slash" => ShapeSpec {
                rise: Some(0.6),
                ..spec(
                    0.28,
                    "out",
                    vec![
                        Layer {
                            inner: 0.55,
                            radius: (3.0, 3.0),
                            start: -0.6,
                            sweep: 2.4,
                            scroll: [-2.0, 0.0],
                            edge: 0.35,
                            trail: true,
                            ..layer("arc", "bands")
                        },
                        Layer {
                            inner: 0.78,
                            radius: (2.8, 2.8),
                            start: -0.6,
                            sweep: 2.4,
                            edge: 0.5,
                            trail: true,
                            trim: true,
                            ..layer("arc", "plain")
                        },
                    ],
                )
            },
            "cone" => ShapeSpec {
                rise: Some(0.65),
                grow: Some(0.34),
                ..spec(
                    0.55,
                    "out",
                    vec![
                        Layer {
                            radius: (3.0, 3.0),
                            long: Some(12.0),
                            repeat: [3.0, 1.0],
                            scroll: [0.1, -2.0],
                            edge: 0.2,
                            opacity: 0.75,
                            ..layer("cone", "streaks")
                        },
                        Layer {
                            radius: (1.4, 1.4),
                            long: Some(12.0),
                            repeat: [2.0, 1.0],
                            scroll: [-0.2, -3.0],
                            edge: 0.2,
                            trim: true,
                            opacity: 0.85,
                            ..layer("cone", "streaks")
                        },
                    ],
                )
            },
            "shield" => ShapeSpec {
                rise: Some(0.5),
                ..spec(
                    1.2,
                    "hold",
                    vec![
                        Layer {
                            bodies: true,
                            radius: (0.66, 0.66),
                            repeat: [2.0, 1.0],
                            scroll: [0.03, 0.06],
                            rim: 1.1,
                            ..layer("sphere", "hex")
                        },
                        Layer {
                            bodies: true,
                            radius: (0.64, 0.64),
                            repeat: [2.0, 1.0],
                            scroll: [-0.1, 0.2],
                            rim: 1.1,
                            trim: true,
                            opacity: 0.55,
                            ..layer("sphere", "energy")
                        },
                    ],
                )
            },
            "decal" => ShapeSpec {
                radius: Some(5.0),
                ..spec(
                    2.0,
                    "hold",
                    vec![
                        Layer {
                            inner: 0.0,
                            repeat: [3.0, 0.5],
                            scroll: [0.25, 0.0],
                            edge: 0.2,
                            opacity: 0.35,
                            ..layer("decal", "swirl")
                        },
                        Layer {
                            inner: 0.68,
                            repeat: [6.0, 1.0],
                            scroll: [-0.3, 0.0],
                            edge: 0.35,
                            opacity: 0.6,
                            ..layer("decal", "streaks")
                        },
                        Layer {
                            inner: 0.92,
                            edge: 0.5,
                            trim: true,
                            opacity: 0.9,
                            ..layer("decal", "plain")
                        },
                    ],
                )
            },
            "scorch" => ShapeSpec {
                radius: Some(3.0),
                colors: Some([hex(0x100c08), hex(0x1c130c)]),
                ..spec(
                    6.0,
                    "hold",
                    vec![Layer {
                        inner: 0.0,
                        flat: true,
                        edge: 0.4,
                        solid: 1.0,
                        opacity: 0.9,
                        ..layer("decal", "energy")
                    }],
                )
            },
            _ => return None,
        })
    }

    /// A decal's meshes, a layer each, laid over the ground round `center`, `scale` times its
    /// size.
    pub fn decal_meshes(
        &self,
        scale: f32,
        center: Vec3,
        height_at: &dyn Fn(f32, f32) -> Option<f32>,
    ) -> Vec<Arc<Mesh>> {
        let radius = self.radius.unwrap_or(5.0) * scale;
        self.layers
            .iter()
            .map(|l| {
                Arc::new(disc(
                    radius,
                    l.inner,
                    0.0,
                    std::f32::consts::TAU,
                    center,
                    0.0,
                    height_at,
                ))
            })
            .collect()
    }

    /// A decal's shapes `time` seconds in, as much seen as `seen`, on its meshes from
    /// `decal_meshes`, in its own colours if it keeps them, or else `colors`.
    pub fn decal_draws(
        &self,
        time: f32,
        seen: f32,
        center: Vec3,
        meshes: &[Arc<Mesh>],
        colors: [[f32; 3]; 2],
    ) -> Vec<Shape> {
        let colors = self.colors.unwrap_or(colors);
        self.layers
            .iter()
            .zip(meshes)
            .map(|(l, mesh)| {
                let color = if l.trim { colors[1] } else { colors[0] };
                Shape {
                    geometry: Geometry::Mesh(mesh.clone()),
                    look: ShapeLook {
                        model: Mat4::from_translation(center).to_cols_array_2d(),
                        color: [color[0], color[1], color[2], l.opacity * seen],
                        hot: [colors[1][0], colors[1][1], colors[1][2], l.solid],
                        repeat_scroll: [l.repeat[0], l.repeat[1], l.scroll[0], l.scroll[1]],
                        play: [time, l.edge, l.rim, if l.trail { 1.0 } else { 0.0 }],
                        misc: [
                            if l.flat { 1.0 } else { 0.0 },
                            repeating_layer(&l.texture) as f32,
                            0.0,
                            0.0,
                        ],
                    },
                }
            })
            .collect()
    }

    /// A stock effect with a visual's parameters laid over it; those about the texture and shape
    /// go to each layer. None for a name that isn't one.
    pub fn of(name: &str, params: &Map<String, Value>) -> Option<ShapeSpec> {
        let mut spec = ShapeSpec::stock(name)?;
        let num = |k: &str| params.get(k).and_then(Value::as_f64);
        let text = |k: &str| params.get(k).and_then(Value::as_str);
        for l in &mut spec.layers {
            if let Some(s) = text("shape") {
                l.shape = s.into();
            }
            if let Some(t) = text("texture") {
                l.texture = t.into();
            }
            l.scroll = [
                num("scrollAcross").map_or(l.scroll[0], |v| v as f32),
                num("scroll").map_or(l.scroll[1], |v| v as f32),
            ];
            l.repeat = [
                num("repeatAcross").map_or(l.repeat[0], |v| v as f32),
                num("repeat").map_or(l.repeat[1], |v| v as f32),
            ];
            if let Some(o) = num("opacity") {
                l.opacity *= o as f32;
            }
        }
        if let Some(d) = num("duration") {
            spec.duration = d;
        }
        if let Some(f) = text("fade") {
            spec.fade = f.into();
        }
        if let Some(r) = num("radius") {
            spec.radius = Some(r as f32);
        }
        // A decal's spin turns it, in turns a second.
        if let Some(spin) = num("spin") {
            for l in &mut spec.layers {
                l.scroll[0] = spin as f32 * l.repeat[0];
            }
        }
        // It keeps its own colours unless the visual sets some.
        if params
            .get("colors")
            .and_then(Value::as_array)
            .is_some_and(|c| c.len() == 2)
        {
            spec.colors = None;
        }
        Some(spec)
    }

    /// The shapes it draws `u` of the way through, 0 to 1, `time` seconds in, as much seen as
    /// `seen`: standing at `at` on something `height` feet tall, turned by `turn`, `scale` times
    /// its size, in `colors`, main then trim, sRGB. A beam reaches from `at` to `to`.
    #[allow(clippy::too_many_arguments)]
    pub fn draws(
        &self,
        u: f32,
        time: f32,
        seen: f32,
        at: Vec3,
        to: Option<Vec3>,
        turn: Quat,
        height: f32,
        scale: f32,
        colors: [[f32; 3]; 2],
    ) -> Vec<Shape> {
        let grown = self.grow.map_or(1.0, |g| 0.4 + 0.6 * (u / g).min(1.0));
        let up = self.raise.unwrap_or(self.rise.map_or(0.0, |r| r * height));
        let beam = self.name == "beam" && to.is_some();
        let (mut holder, reach) = match to.filter(|_| beam) {
            Some(end) => {
                let way = end - at;
                (
                    Mat4::from_rotation_translation(
                        Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y)),
                        at,
                    ),
                    way.length(),
                )
            }
            None => (
                Mat4::from_translation(at + Vec3::Y * up) * Mat4::from_quat(turn),
                0.0,
            ),
        };
        if self.name == "slash" {
            holder *= Mat4::from_rotation_z(-1.2 + 2.4 * u);
        }
        if self.name == "bolt" {
            holder *= Mat4::from_scale(Vec3::splat(1.0 + 0.12 * (u * 40.0).sin()));
        }
        self.layers
            .iter()
            .map(|l| {
                let geometry = match l.shape.as_str() {
                    "cylinder" => Geometry::Cylinder,
                    "cone" => Geometry::Cone,
                    "ring" => Geometry::Ring { inner: l.inner },
                    "arc" => Geometry::Arc {
                        inner: l.inner,
                        start: l.start,
                        sweep: l.sweep,
                    },
                    _ => Geometry::Sphere,
                };
                let across = (l.radius.0 + (l.radius.1 - l.radius.0) * u)
                    * if l.bodies { height } else { 1.0 }
                    * scale
                    * grown;
                let length = if beam {
                    Some(reach)
                } else {
                    l.long
                        .map(|v| v * scale)
                        .or(l.tall.map(|v| v * height))
                        .map(|v| v * grown)
                };
                let size = match geometry {
                    Geometry::Cylinder => Vec3::new(across, length.unwrap_or(across * 2.0), across),
                    Geometry::Cone => Vec3::new(across, across, length.unwrap_or(across * 4.0)),
                    _ => Vec3::splat(across),
                };
                let repeat_up = if beam { l.repeat[1] * reach } else { l.repeat[1] };
                let color = if l.trim { colors[1] } else { colors[0] };
                Shape {
                    geometry,
                    look: ShapeLook {
                        model: (holder * Mat4::from_scale(size)).to_cols_array_2d(),
                        color: [color[0], color[1], color[2], l.opacity * seen],
                        hot: [colors[1][0], colors[1][1], colors[1][2], l.solid],
                        repeat_scroll: [l.repeat[0], repeat_up, l.scroll[0], l.scroll[1]],
                        play: [time, l.edge, l.rim, if l.trail { 1.0 } else { 0.0 }],
                        misc: [
                            if l.flat { 1.0 } else { 0.0 },
                            repeating_layer(&l.texture) as f32,
                            0.0,
                            0.0,
                        ],
                    },
                }
            })
            .collect()
    }
}

/// How much of a shape's seen `u` of the way through, 0 to 1.
pub fn fade_at(fade: &str, u: f32) -> f32 {
    match fade {
        "pulse" => (u * std::f32::consts::PI).sin(),
        "hold" => (u * 5.0).min((1.0 - u) * 3.0).clamp(0.0, 1.0),
        "none" => 1.0,
        _ => 1.0 - u,
    }
}
