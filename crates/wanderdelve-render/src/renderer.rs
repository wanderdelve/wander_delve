//! Draws a frame: the passes in order, over the frame's uniforms.

use wgpu::util::DeviceExt;

use crate::budget::Budget;
use crate::frame::FrameUniforms;
use crate::ground::loader::Shared;
use crate::lighting::gpu::Lights;
use crate::lighting::halos::Halos;
use crate::passes::caves::CavePass;
use crate::passes::characters::CharacterPass;
use crate::passes::clutter::ClutterPass;
use crate::passes::ground::GroundPass;
use crate::passes::objects::ObjectPass;
use crate::passes::particles::ParticlePass;
use crate::passes::sea::SeaPass;
use crate::passes::shapes::ShapePass;
use crate::passes::sky::SkyPass;
use crate::passes::skyline::SkylinePass;
use crate::passes::slabs::SlabPass;
use crate::passes::stretch::Stretch;
use crate::passes::{Context, Pass, Prepare};
use crate::sky::Sky;
use crate::{Camera, Fog, Gpu, Settings};

/// What the renderer draws into. Not sRGB: colors are worked out in sRGB as the old client works
/// them out, and written as they are.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Depth, reversed: 1 at the near plane, 0 at infinity, nearer things greater.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples a pixel, for smooth edges.
pub const SAMPLES: u32 = 4;

/// The renderer: its passes, in the order they draw, and what they share.
pub struct Renderer {
    pub settings: Settings,
    /// Whether there's fog: without it, everything's drawn as clear as near.
    pub fogged: bool,
    pub sky: Sky,
    /// Where the ground comes from, or None for none.
    pub ground: Option<Shared>,
    /// Ability effects' particles, or None for none.
    pub particles: Option<crate::particles::SharedParticles>,
    /// Ability effects' shapes, or None for none.
    pub shapes: Option<crate::shapes::SharedShapes>,
    /// Characters, each frame's figures, or None for none.
    pub figures: Option<crate::characters::figures::SharedFigures>,
    /// The frame's time for making what's drawn. The frame loop begins each frame in it; outside
    /// one, as in tools and tests, there's no limit.
    pub budget: Budget,
    uniforms: wgpu::Buffer,
    frame: wgpu::BindGroup,
    passes: Vec<Box<dyn Pass>>,
    /// The placed lights, which every pass may take.
    pub lights: Lights,
    halos: Halos,
    stretch: Stretch,
    targets: Option<Targets>,
    /// When it started, for the clouds' drift.
    started: std::time::Instant,
}

/// The frame's own targets, many samples a pixel, resolved into what it's drawn for, or into a
/// smaller picture stretched over it at a lower render scale.
struct Targets {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    smaller: Option<wgpu::TextureView>,
}

impl Renderer {
    /// A renderer with every pass's pipeline built.
    pub fn new(gpu: &Gpu) -> Renderer {
        let sky = Sky::day();
        let settings = Settings::default();
        let fog = settings.fog();
        let camera = Camera {
            at: glam::Vec3::ZERO,
            heading: 0.0,
            tilt: 0.0,
            fov: 60.0,
            aspect: 1.0,
        };
        let uniforms = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame"),
            contents: bytemuck::bytes_of(&FrameUniforms::new(&camera, fog, &sky, 0.0)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let frame_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frame"),
                entries: &[
                    &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    }][..],
                    &crate::lighting::gpu::layout_entries(),
                ]
                .concat(),
            });
        let lights = Lights::new(gpu);
        let frame = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[
                &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                }][..],
                &lights.bind_entries(),
            ]
            .concat(),
        });
        let context = Context {
            device: &gpu.device,
            queue: &gpu.queue,
            frame_layout: &frame_layout,
        };
        let passes: Vec<Box<dyn Pass>> = vec![
            Box::new(SkyPass::new(&context)),
            Box::new(SkylinePass::new(&context)),
            Box::new(CavePass::new(&context)),
            Box::new(SlabPass::new(&context)),
            Box::new(ObjectPass::new(&context)),
            Box::new(CharacterPass::new(&context)),
            Box::new(ClutterPass::new(&context)),
            // After the slabs' lids, which hide it inside boats.
            Box::new(SeaPass::new(&context)),
            Box::new(GroundPass::new(&context)),
            // Over everything, writing no depth.
            Box::new(ShapePass::new(&context)),
            Box::new(ParticlePass::new(&context)),
        ];
        let halos = Halos::new(&context);
        Renderer {
            settings,
            fogged: true,
            sky,
            ground: None,
            particles: None,
            shapes: None,
            figures: None,
            budget: Budget::default(),
            uniforms,
            frame,
            passes,
            lights,
            halos,
            stretch: Stretch::new(&gpu.device),
            targets: None,
            started: std::time::Instant::now(),
        }
    }

    /// The passes' names, in the order they draw.
    pub fn passes(&self) -> Vec<&'static str> {
        self.passes.iter().map(|pass| pass.name()).collect()
    }

    /// The fog, as the settings have it.
    pub fn fog(&self) -> Fog {
        if self.fogged {
            self.settings.fog()
        } else {
            Fog::NONE
        }
    }

    /// Makes ready what `camera` sees, as a frame does.
    fn prepare(&mut self, gpu: &Gpu, camera: &Camera, settling: bool) {
        let seconds = (!settling).then(|| self.started.elapsed().as_secs_f32());
        self.lights.prepare(
            gpu,
            self.ground.as_ref(),
            camera.at,
            self.settings.lights as usize,
            self.settings.sight_ft,
        );
        let mut prepare = Prepare {
            seconds,
            gpu,
            camera,
            settings: &self.settings,
            ground: self.ground.as_ref(),
            particles: self.particles.as_ref(),
            shapes: self.shapes.as_ref(),
            figures: self.figures.as_ref(),
            caves_light: (&self.lights.caves, self.lights.caves_key),
            budget: &mut self.budget,
        };
        for each in &mut self.passes {
            each.prepare(&mut prepare);
        }
    }

    /// Whether any pass is still making ready what it would draw.
    pub fn busy(&self) -> bool {
        self.lights.busy() || self.passes.iter().any(|pass| pass.busy())
    }

    /// Waits till everything `camera` sees is ready to draw, as tools do before a picture.
    pub fn settle(&mut self, gpu: &Gpu, camera: &Camera) {
        self.prepare(gpu, camera, true);
        while self.busy() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.prepare(gpu, camera, true);
        }
        // What finished as the last look was taken.
        self.prepare(gpu, camera, true);
    }

    /// Draws what `camera` sees into `target`, `size` pixels, of `COLOR_FORMAT`.
    pub fn draw(&mut self, gpu: &Gpu, camera: &Camera, target: &wgpu::TextureView, size: (u32, u32)) {
        self.prepare(gpu, camera, false);
        let seconds = self.started.elapsed().as_secs_f32();
        let uniforms = FrameUniforms::new(camera, self.fog(), &self.sky, seconds);
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.lights.write(gpu, seconds, self.sky.darkness, camera.at);
        let drawn = self.settings.drawn(size);
        self.halos.prepare(
            &gpu.device,
            &gpu.queue,
            &self.lights.halos,
            camera,
            drawn.1,
            seconds,
        );
        let smaller = drawn != size;
        if self
            .targets
            .as_ref()
            .is_none_or(|targets| targets.size != drawn || targets.smaller.is_some() != smaller)
        {
            self.targets = Some(Targets::new(gpu, drawn, smaller));
        }
        let targets = self.targets.as_ref().expect("just made");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.color,
                    depth_slice: None,
                    resolve_target: Some(targets.smaller.as_ref().unwrap_or(target)),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame, &[]);
            for each in &self.passes {
                each.draw(&mut pass);
            }
            // Last, added over everything.
            self.halos.draw(&mut pass);
        }
        if let Some(smaller) = &targets.smaller {
            self.stretch.draw(&gpu.device, &mut encoder, smaller, target);
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

impl Targets {
    fn new(gpu: &Gpu, size: (u32, u32), smaller: bool) -> Targets {
        let texture = |label, format, samples, usage| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        Targets {
            size,
            color: texture("color", COLOR_FORMAT, SAMPLES, attachment),
            depth: texture("depth", DEPTH_FORMAT, SAMPLES, attachment),
            smaller: smaller.then(|| {
                let usage = attachment | wgpu::TextureUsages::TEXTURE_BINDING;
                texture("smaller", COLOR_FORMAT, 1, usage)
            }),
        }
    }
}
