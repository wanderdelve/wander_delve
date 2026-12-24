//! The passes a frame draws, in order.

use crate::budget::Budget;
use crate::ground::loader::Shared;
use crate::{Camera, Gpu, Settings};

pub mod caves;
pub mod characters;
pub mod clutter;
pub mod far_ground;
pub mod ground;
pub mod ground_bake;
pub mod ground_paint;
pub mod ground_ways;
pub mod marks;
pub mod moving;
pub mod objects;
pub mod overhead;
pub mod particles;
pub mod scenery;
pub mod sea;
pub mod shapes;
pub mod sky;
pub mod skyline;
pub mod slabs;
pub mod stretch;

/// What a pass needs to build its pipelines: the device, the frame's bind group layout (group 0
/// in every pass) and the targets' formats.
pub struct Context<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    /// Samples a pixel, for smooth edges.
    pub samples: u32,
    /// Where the pipelines built are kept, to build them faster next time.
    pub cache: Option<&'a wgpu::PipelineCache>,
}

/// What a pass may look at as a frame's made, before it's drawn.
pub struct Prepare<'a> {
    pub gpu: &'a Gpu,
    pub camera: &'a Camera,
    pub settings: &'a Settings,
    /// The parts of the ground's shading left out, as bits (`ground::SHADING`).
    pub ground_left_out: u32,
    /// The farthest objects are drawn, in feet, whatever their own reach.
    pub object_reach_ft: f32,
    /// Whether there's fog, hiding what's past sight.
    pub fogged: bool,
    /// Whether work no frame should wait on is done on threads of its own (`Renderer::behind`).
    pub behind: bool,
    /// What the camera's in.
    pub within: crate::Within,
    /// Where the ground comes from, or None for no ground.
    pub ground: Option<&'a Shared>,
    /// Ability effects' particles, or None for none.
    pub particles: Option<&'a crate::particles::SharedParticles>,
    /// Ability effects' shapes, or None for none.
    pub shapes: Option<&'a crate::shapes::SharedShapes>,
    /// The marks over NPCs' heads.
    pub marks: &'a [marks::Mark],
    /// Characters to draw, or None for none.
    pub figures: Option<&'a crate::characters::figures::SharedFigures>,
    /// The light through caves' air, and a key that changes when it does.
    pub caves_light: (&'a std::sync::Arc<Vec<crate::lighting::window::CaveShine>>, u64),
    /// The scenery round a dungeon under its sky, or None for none.
    pub backdrop: Option<&'a crate::scenery::Backdrop>,
    /// The frame's time for making what's drawn.
    pub budget: &'a mut Budget,
    /// When it's drawn, in seconds on the frame's clock; or None while settling for a picture,
    /// when what's new is drawn as if it had been there all along.
    pub seconds: Option<f32>,
}

/// One pass of a frame. It builds its pipelines when it's made, so drawing never waits on a
/// shader. Each frame it prepares what it draws, then draws into the frame's main color and depth
/// targets with the frame's uniforms bound as group 0.
pub trait Pass: Send {
    fn name(&self) -> &'static str;
    fn prepare(&mut self, _prepare: &mut Prepare<'_>) {}
    /// Draws what it needs of its own before the frame's picture, with `frame` the frame's group 0, as
    /// it is for the frame.
    fn draw_ahead(&self, _encoder: &mut wgpu::CommandEncoder, _frame: &wgpu::BindGroup) {}
    /// Whether it's still making ready what it would draw.
    fn busy(&self) -> bool {
        false
    }
    /// Whether it's waiting on its threads for what it would draw, which takes as long as they
    /// take, however many frames.
    fn reading(&self) -> bool {
        false
    }
    /// Whether what it draws around (x, z), the place someone stands, is ready to draw.
    fn ready_around(&self, _x: f64, _z: f64) -> bool {
        true
    }
    /// Whether it's drawn with the camera in the rock under the ground.
    fn in_rock(&self) -> bool {
        false
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
    /// The parts it's timed in, by name, in the order they draw: itself whole, unless it splits.
    fn parts(&self) -> Vec<&'static str> {
        vec![self.name()]
    }
    /// Draws part `part` of `parts`. Drawing each in turn draws the pass.
    fn draw_part(&self, _part: usize, pass: &mut wgpu::RenderPass<'_>) {
        self.draw(pass);
    }
}

/// The frame's shared shader code, then a pass's own.
pub fn source(own: &str) -> String {
    format!("{}\n{own}", include_str!("frame.wgsl"))
}

/// Every shader's source by name, for checking them without a GPU.
pub fn sources() -> Vec<(&'static str, String)> {
    vec![
        ("sky", source(include_str!("sky.wgsl"))),
        ("skyline", source(include_str!("skyline.wgsl"))),
        ("sea", source(include_str!("sea.wgsl"))),
        ("scenery", source(include_str!("scenery.wgsl"))),
        ("ground", source(include_str!("ground.wgsl"))),
        ("far ground", source(include_str!("far.wgsl"))),
        ("caves", source(include_str!("caves.wgsl"))),
        ("overhead", source(include_str!("overhead.wgsl"))),
        ("characters", source(include_str!("characters.wgsl"))),
        ("slabs", source(include_str!("slabs.wgsl"))),
        ("objects", source(objects::SHADER)),
        ("flowing", source(moving::FLOWING)),
        ("clouds", source(moving::CLOUDS)),
        ("clutter", source(clutter::SHADER)),
        ("water", source(include_str!("water.wgsl"))),
        ("particles", source(include_str!("particles.wgsl"))),
        ("shapes", source(include_str!("shapes.wgsl"))),
        ("portals", source(shapes::PORTALS)),
        ("linkstones", source(shapes::LINKSTONES)),
        ("halos", source(include_str!("halos.wgsl"))),
        ("marks", source(include_str!("marks.wgsl"))),
        ("stretch", include_str!("stretch.wgsl").to_owned()),
    ]
}

/// A pass's shader: the frame's shared code, then its own.
pub fn shader(context: &Context<'_>, name: &str, own: &str) -> wgpu::ShaderModule {
    let source = source(own);
    context.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// A picture's levels, each half the last down to a pixel, averaging fours.
pub(crate) fn halved(rgba: &[u8], mut w: usize, mut h: usize) -> Vec<Vec<u8>> {
    let mut levels = vec![rgba.to_vec()];
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let last = levels.last().expect("one at least");
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                        sum += u32::from(last[(sy * w + sx) * 4 + c]);
                    }
                    next[(y * nw + x) * 4 + c] = (sum / 4) as u8;
                }
            }
        }
        levels.push(next);
        (w, h) = (nw, nh);
    }
    levels
}
