//! Draws a frame: the passes in order, over the frame's uniforms.

use wgpu::util::DeviceExt;

use crate::budget::Budget;
use crate::frame::{Air, FrameUniforms};
use crate::ground::loader::Shared;
use crate::lighting::gpu::Lights;
use crate::lighting::halos::Halos;
use crate::passes::caves::CavePass;
use crate::passes::characters::CharacterPass;
use crate::passes::clutter::ClutterPass;
use crate::passes::ground::{self, GroundPass};
use crate::passes::ground_paint::PaintTextures;
use crate::passes::marks::MarkPass;
use crate::passes::moving::MovingPass;
use crate::passes::objects::ObjectPass;
use crate::passes::overhead::OverheadPass;
use crate::passes::particles::ParticlePass;
use crate::passes::sea::SeaPass;
use crate::passes::shapes::ShapePass;
use crate::passes::sky::SkyPass;
use crate::passes::skyline::SkylinePass;
use crate::passes::slabs::SlabPass;
use crate::passes::stretch::Stretch;
use crate::passes::{Context, Pass, Prepare};
use crate::sky::Sky;
use crate::{Camera, Fog, Gpu, Settings, Within};
use glam::Vec3;

/// What the renderer draws into. Not sRGB: colors are worked out in sRGB as the old client works
/// them out, and written as they are.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Depth, reversed: 1 at the near plane, 0 at infinity, nearer things greater.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples a pixel, for smooth edges.
pub const SAMPLES: u32 = 4;
/// What the lights' halos, drawn after every pass, are called.
const HALOS: &str = "halos";

/// The renderer: its passes, in the order they draw, and what they share.
pub struct Renderer {
    pub settings: Settings,
    /// Whether there's fog: without it, everything's drawn as clear as near.
    pub fogged: bool,
    /// Whether work no frame should wait on is done on threads of its own, as in play, so a
    /// figure's drawn from a frame or so later: else everything's ready the frame it's given.
    pub behind: bool,
    /// What the camera's in.
    pub within: Within,
    /// The atmospheres it's drawn in.
    pub air: Air,
    pub sky: Sky,
    /// The scenery round a dungeon under a sky, or None: a dungeon without is in the dark.
    pub backdrop: Option<crate::scenery::Backdrop>,
    /// Where the ground comes from, or None for none.
    pub ground: Option<Shared>,
    /// Ability effects' particles, or None for none.
    pub particles: Option<crate::particles::SharedParticles>,
    /// Ability effects' shapes, or None for none.
    pub shapes: Option<crate::shapes::SharedShapes>,
    /// The marks over NPCs' heads, set each frame.
    pub marks: Vec<crate::passes::marks::Mark>,
    /// Characters, each frame's figures, or None for none.
    pub figures: Option<crate::characters::figures::SharedFigures>,
    /// The frame's time for making what's drawn. The frame loop begins each frame in it; outside
    /// one, as in tools and tests, there's no limit.
    pub budget: Budget,
    /// Passes not drawn, by name, for finding what each costs; none, usually.
    pub left_out: Vec<&'static str>,
    /// Parts of the ground's shading left out, as bits (`ground::SHADING`); none, usually.
    pub ground_left_out: u32,
    /// Whether lamps, fires and the rest light what's near them; without, only the sun, moon and sky
    /// do.
    pub placed_lights: bool,
    /// The farthest objects are drawn, in feet, whatever their own reach.
    pub object_reach_ft: f32,
    uniforms: wgpu::Buffer,
    frame_layout: wgpu::BindGroupLayout,
    /// Samples a pixel, which every pass's pipelines are made for.
    samples: u32,
    frame: wgpu::BindGroup,
    passes: Vec<Box<dyn Pass>>,
    /// The placed lights, which every pass may take.
    pub lights: Lights,
    halos: Halos,
    stretch: Stretch,
    targets: Option<Targets>,
    /// When it started, for the clouds' drift.
    started: std::time::Instant,
    /// The moment everything's drawn at, in seconds, as for pictures to compare, where lights would
    /// flicker from one to the next; none, and time goes on.
    pub held_at: Option<f32>,
    /// Each pass's time on the GPU, while it's timing them.
    times: Option<crate::gpu_times::GpuTimes>,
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
        Renderer::drawing(gpu, Settings::default())
    }

    /// A renderer drawing as `settings` say, with every pass's pipeline built for them, so none
    /// is built twice as the first frame sets them.
    pub fn drawing(gpu: &Gpu, settings: Settings) -> Renderer {
        let _timed = crate::timing::part("building the passes");
        let sky = Sky::day();
        let samples = if settings.smooth_edges { SAMPLES } else { 1 };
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
            contents: bytemuck::bytes_of(&FrameUniforms::new(
                &camera,
                None,
                fog,
                &sky,
                &Air::default(),
                0.0,
            )),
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
            samples,
            cache: gpu.pipeline_cache(),
        };
        let (passes, halos) = Renderer::passes_for(&context);
        Renderer {
            settings,
            fogged: true,
            behind: false,
            within: Within::Air,
            air: Air::default(),
            sky,
            backdrop: None,
            ground: None,
            particles: None,
            shapes: None,
            marks: Vec::new(),
            figures: None,
            budget: Budget::default(),
            left_out: Vec::new(),
            ground_left_out: 0,
            placed_lights: true,
            object_reach_ft: f32::INFINITY,
            uniforms,
            frame_layout,
            samples,
            frame,
            passes,
            lights,
            halos,
            stretch: Stretch::new(&gpu.device),
            targets: None,
            started: std::time::Instant::now(),
            held_at: None,
            times: None,
        }
    }

    /// Samples a pixel, for smooth edges.
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// Draws with `samples` a pixel from now on: 1 draws no smooth edges. Every pass is made
    /// again, so what they'd loaded is loaded again. The settings' `smooth_edges` sets it as each
    /// frame's drawn.
    fn set_samples(&mut self, gpu: &Gpu, samples: u32) {
        if samples == self.samples {
            return;
        }
        let context = Context {
            device: &gpu.device,
            queue: &gpu.queue,
            frame_layout: &self.frame_layout,
            samples,
            cache: gpu.pipeline_cache(),
        };
        (self.passes, self.halos) = Renderer::passes_for(&context);
        self.samples = samples;
        self.targets = None;
    }

    /// Every pass, in the order they draw, and the halos drawn after them.
    fn passes_for(context: &Context<'_>) -> (Vec<Box<dyn Pass>>, Halos) {
        let bake = crate::passes::ground_bake::SharedBake::default();
        let paint = PaintTextures::new(context.device);
        let paint = std::sync::Arc::new(std::sync::Mutex::new(paint));
        let objects = ObjectPass::new(context, bake.clone(), paint.clone());
        let moving = objects.moving();
        let marks = objects.marks_pass();
        let passes: Vec<Box<dyn Pass>> = vec![
            Box::new(SkyPass::new(context)),
            Box::new(SkylinePass::new(context)),
            // Before the caves, whose shapes show through it.
            Box::new(OverheadPass::new(context)),
            Box::new(CavePass::new(context, paint.clone())),
            Box::new(SlabPass::new(context)),
            Box::new(objects),
            Box::new(CharacterPass::new(context)),
            Box::new(ClutterPass::new(context)),
            // After the slabs' lids, which hide it inside boats.
            Box::new(SeaPass::new(context)),
            Box::new(crate::passes::scenery::SceneryPass::new(context)),
            Box::new(GroundPass::new(context, paint, bake)),
            // Laid over the ground, see-through.
            Box::new(marks),
            // After the water, which waterfalls and foam show over.
            Box::new(MovingPass::new(context, moving)),
            // Over everything, writing no depth.
            Box::new(ShapePass::new(context)),
            Box::new(ParticlePass::new(context)),
            // Over what they stand behind, hidden by what's nearer.
            Box::new(MarkPass::new(context)),
        ];
        (passes, Halos::new(context))
    }

    /// Times each pass's parts on the GPU from now on, drawing each as a render pass of its own. Gives
    /// whether it can: not where the GPU takes no timestamps.
    pub fn time_passes(&mut self, gpu: &Gpu) -> bool {
        let names = self.timed();
        self.times = crate::gpu_times::GpuTimes::new(gpu, names);
        self.times.is_some()
    }

    /// Times each frame whole on the GPU from now on, drawn as one render pass as it is untimed.
    /// Gives whether it can.
    pub fn time_frames(&mut self, gpu: &Gpu) -> bool {
        self.times = crate::gpu_times::GpuTimes::new(gpu, vec!["frame"]);
        self.times.is_some()
    }

    /// The last passes' times on the GPU to come back, in milliseconds, while it's timing them.
    pub fn pass_times(&mut self) -> Option<Vec<(&'static str, f64)>> {
        self.times.as_mut().and_then(|times| times.take())
    }

    /// The names of what's timed, in the order it's drawn: each pass's parts, then the halos.
    pub fn timed(&self) -> Vec<&'static str> {
        let parts = self.passes.iter().flat_map(|pass| pass.parts());
        parts.chain([HALOS]).collect()
    }

    /// The names of all that can be left out (`left_out`): the passes and the halos.
    pub fn can_leave_out(&self) -> Vec<&'static str> {
        self.passes().into_iter().chain([HALOS]).collect()
    }

    /// The passes' names, in the order they draw.
    pub fn passes(&self) -> Vec<&'static str> {
        self.passes.iter().map(|pass| pass.name()).collect()
    }

    /// The fog: as the settings have it, or the murk under water.
    pub fn fog(&self) -> Fog {
        if self.within == Within::Water {
            Fog::WATER
        } else if self.fogged && self.within == Within::Air {
            self.settings.fog()
        } else {
            Fog::NONE
        }
    }

    /// The moment it's drawing at, in seconds.
    fn seconds(&self) -> f32 {
        self.held_at
            .unwrap_or_else(|| self.started.elapsed().as_secs_f32())
    }

    /// Makes ready what `camera` sees, as a frame does.
    fn prepare(&mut self, gpu: &Gpu, camera: &Camera, settling: bool) {
        let seconds = (!settling).then(|| self.seconds());
        let timed = crate::timing::part("placed lights");
        self.lights
            .prepare(gpu, self.ground.as_ref(), camera.at, self.settings.sight_ft);
        drop(timed);
        let mut prepare = Prepare {
            seconds,
            gpu,
            camera,
            settings: &self.settings,
            ground_left_out: self.ground_left_out
                | if self.settings.flat_ground {
                    ground::FLAT
                } else {
                    0
                },
            object_reach_ft: if self.settings.objects_past_fog {
                self.object_reach_ft
            } else {
                self.object_reach_ft.min(self.settings.sight_ft)
            },
            fogged: self.fogged,
            behind: self.behind,
            within: self.within,
            ground: self.ground.as_ref(),
            particles: self.particles.as_ref(),
            shapes: self.shapes.as_ref(),
            marks: &self.marks,
            figures: self.figures.as_ref(),
            caves_light: (&self.lights.caves, self.lights.caves_key),
            backdrop: self.backdrop.as_ref(),
            budget: &mut self.budget,
        };
        for each in &mut self.passes {
            let _timed = crate::timing::part(each.name());
            each.prepare(&mut prepare);
        }
    }

    /// Whether any pass is still making ready what it would draw.
    pub fn busy(&self) -> bool {
        self.lights.busy() || self.passes.iter().any(|pass| pass.busy())
    }

    /// Whether it's waiting on threads for what it would draw, as `busy` can be for however many
    /// frames.
    pub fn reading(&self) -> bool {
        self.lights.busy() || self.passes.iter().any(|pass| pass.reading())
    }

    /// Whether what's drawn around (x, z), the place someone stands, is ready: the buildings they
    /// might be in among it.
    pub fn ready_around(&self, x: f64, z: f64) -> bool {
        self.passes.iter().all(|pass| pass.ready_around(x, z))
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
        let timed = crate::timing::part("building the passes");
        self.set_samples(gpu, if self.settings.smooth_edges { SAMPLES } else { 1 });
        drop(timed);
        self.prepare(gpu, camera, false);
        let seconds = self.seconds();
        let outside = self.ground.as_ref().is_none_or(|g| g.has_outside());
        // A dungeon with no sky over it is dark, and lit the same at every hour.
        let dark = !outside && self.backdrop.is_none();
        let dark_air = self.air.dark.filter(|_| dark);
        let murk =
            self.within.murk().or(dark.then(|| {
                dark_air.map_or(crate::frame::NOWHERE, |a| crate::frame::linear(Vec3::from(a.fog)))
            }));
        let sky = if dark {
            let mut sky = self.sky.nowhere();
            if let Some(a) = dark_air {
                // Its light whole, as a cave's: from above and from below by its shade.
                sky.sky_light = (crate::frame::linear_to_srgb(Vec3::from(a.light)), 1.0);
                sky.ground_light =
                    crate::frame::linear_to_srgb(Vec3::from(a.light) * a.shade[0] / a.shade[1].max(0.001));
                sky.sky_light.1 = a.shade[1];
            }
            sky
        } else {
            self.air.tinted(&self.sky)
        };
        let mut fog = self.fog();
        if let (Some(a), Within::Air, true) = (dark_air, self.within, self.fogged) {
            fog = Fog {
                start_ft: a.fog_ft[0],
                end_ft: a.fog_ft[1].min(fog.end_ft.max(a.fog_ft[0] + 1.0)),
                cap: 1.0,
            };
        }
        let mut uniforms = FrameUniforms::new(camera, murk, fog, &sky, &self.air, seconds);
        uniforms.look.y = if self.settings.faceted { 1.0 } else { 0.0 };
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.lights.write(
            gpu,
            seconds,
            sky.darkness,
            camera.at,
            self.placed_lights && self.settings.placed_lights,
        );
        let drawn = self.settings.drawn(size);
        let timed = crate::timing::part("halos");
        self.halos.prepare(
            &gpu.device,
            &gpu.queue,
            &self.lights.halos,
            camera,
            drawn.1,
            seconds,
        );
        drop(timed);
        let smaller = drawn != size;
        if self
            .targets
            .as_ref()
            .is_none_or(|targets| targets.size != drawn || targets.smaller.is_some() != smaller)
        {
            let _timed = crate::timing::part("the picture to draw in");
            self.targets = Some(Targets::new(gpu, drawn, smaller, self.samples));
        }
        let targets = self.targets.as_ref().expect("just made");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for each in &self.passes {
            each.draw_ahead(&mut encoder, &self.frame);
        }
        let resolve = targets.smaller.as_ref().unwrap_or(target);
        let single = self.samples == 1;
        // One render pass for them all, or while timing the parts, one for each, the first clearing
        // and the last resolving the samples into the picture.
        if let Some(times) = self.times.as_mut() {
            times.begin();
        }
        let split = self.times.as_ref().is_some_and(|times| times.count() > 1);
        let timed: Vec<(&dyn Pass, usize)> = if split {
            let each = self.passes.iter().map(|each| each.as_ref());
            each.flat_map(|each| (0..each.parts().len()).map(move |n| (each, n)))
                .collect()
        } else {
            Vec::new()
        };
        let parts = timed.len() + 1;
        let shown = |each: &dyn Pass| {
            let name = each.name();
            let cut = !self.settings.clutter && name == "clutter";
            (self.within != Within::Rock || each.in_rock())
                && (outside || name != "sea")
                && (self.backdrop.is_some() || name != "scenery")
                && !self.left_out.contains(&name)
                && !cut
        };
        for part in 0..parts {
            let first = part == 0;
            let last = part + 1 == parts;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    // With one sample a pixel, there's nothing to resolve: it's drawn straight in.
                    view: if single { resolve } else { &targets.color },
                    depth_slice: None,
                    resolve_target: (last && !single).then_some(resolve),
                    ops: wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: if last && !single {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(0.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: if last {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self.times.as_ref().and_then(|times| times.writes(part)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame, &[]);
            if parts == 1 {
                for each in self.passes.iter().filter(|each| shown(each.as_ref())) {
                    each.draw(&mut pass);
                }
            } else if let Some(&(each, n)) = timed.get(part).filter(|(each, _)| shown(*each)) {
                each.draw_part(n, &mut pass);
            }
            if last && self.within != Within::Rock && !self.left_out.contains(&HALOS) {
                // Last, added over everything.
                self.halos.draw(&mut pass);
            }
        }
        if let Some(smaller) = &targets.smaller {
            self.stretch.draw(&gpu.device, &mut encoder, smaller, target);
        }
        {
            let _timed = crate::timing::part("submitting the world");
            gpu.queue.submit([encoder.finish()]);
        }
        if let Some(times) = self.times.as_mut() {
            times.submitted(gpu);
        }
    }
}

impl Targets {
    fn new(gpu: &Gpu, size: (u32, u32), smaller: bool, samples: u32) -> Targets {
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
            color: texture("color", COLOR_FORMAT, samples, attachment),
            depth: texture("depth", DEPTH_FORMAT, samples, attachment),
            smaller: smaller.then(|| {
                let usage = attachment | wgpu::TextureUsages::TEXTURE_BINDING;
                texture("smaller", COLOR_FORMAT, 1, usage)
            }),
        }
    }
}
