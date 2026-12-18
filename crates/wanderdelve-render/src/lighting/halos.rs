//! The placed lights' glows on the GPU (`passes/halos.wgsl`), as the old client's
//! `lighting/lighting.js` draws them (makeHalos, seeHalos): each a disc facing the camera, added
//! over what's drawn. Those within NEAR_HALO_FT are drawn over everything, each faded in or out
//! at HALO_FADE_PER_S as its light's seen from the camera or not, so a floor or wall by a light
//! doesn't cut its disc off in a hard line. Those further are too small for that to show, and are
//! hidden by what's in front.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};

use super::window::Halo;
use crate::Camera;
use crate::passes::{Context, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// How much of a near glow's showing changes a second as it comes into sight or goes.
pub const HALO_FADE_PER_S: f32 = 6.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Look {
    right: Vec4,
    up: Vec4,
}

/// One glow, as the shader takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub struct HaloInstance {
    /// Where it is, and how big across.
    pub at: [f32; 4],
    /// Its palette entry, how bright, how much it's shown, and nothing.
    pub light: [f32; 4],
}

/// How much each near glow shows, by its light's id, eased toward whether it's seen.
#[derive(Debug, Default)]
pub struct Fades {
    shown: HashMap<String, f32>,
}

impl Fades {
    /// The near and far glows of `halos` to draw, the near ones moved `dt` seconds' fade toward
    /// whether they're seen. One new to the near ones shows as it's seen at once.
    pub fn step(&mut self, halos: &[Halo], dt: f32) -> (Vec<HaloInstance>, Vec<HaloInstance>) {
        let step = (dt * HALO_FADE_PER_S).clamp(0.0, 1.0);
        let mut shown = HashMap::new();
        let (mut near, mut far) = (Vec::new(), Vec::new());
        for h in halos {
            let amount = if h.near {
                let want = if h.seen { 1.0 } else { 0.0 };
                let was = self.shown.get(&h.id).copied().unwrap_or(want);
                let now = if want > was {
                    (was + step).min(want)
                } else {
                    (was - step).max(want)
                };
                shown.insert(h.id.clone(), now);
                now
            } else {
                1.0
            };
            let instance = HaloInstance {
                at: [h.at[0] as f32, h.at[1] as f32, h.at[2] as f32, h.size as f32],
                light: [f32::from(h.palette), h.bright as f32, amount, 0.0],
            };
            if h.near { &mut near } else { &mut far }.push(instance);
        }
        self.shown = shown;
        (near, far)
    }
}

/// The glows' pipelines and what they draw.
pub struct Halos {
    near: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    look: wgpu::Buffer,
    bind: wgpu::BindGroup,
    fades: Fades,
    /// Each list's buffer, and how many it holds.
    drawn: [Option<(wgpu::Buffer, u32)>; 2],
    at: Option<f32>,
}

impl Halos {
    pub fn new(context: &Context<'_>) -> Halos {
        let device = context.device;
        let module = shader(context, "halos", include_str!("../passes/halos.wgsl"));
        let look = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("halo look"),
            size: std::mem::size_of::<Look>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halos"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("halos"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: look.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("halos"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        // Added on, as much as each pixel glows.
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |label, compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<HaloInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: blend,
                            alpha: blend,
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: context.samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: context.cache,
            })
        };
        Halos {
            near: pipeline("near halos", wgpu::CompareFunction::Always),
            far: pipeline("far halos", wgpu::CompareFunction::GreaterEqual),
            look,
            bind,
            fades: Fades::default(),
            drawn: [None, None],
            at: None,
        }
    }

    /// Makes ready `halos` as `camera` sees them, `seconds` into the frame's clock, in a picture
    /// `height` pixels high.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        halos: &[Halo],
        camera: &Camera,
        height: u32,
        seconds: f32,
    ) {
        let dt = self.at.map_or(1.0, |at| seconds - at);
        self.at = Some(seconds);
        let turn = camera.turn();
        let per_px = 2.0 * (camera.fov.to_radians() / 2.0).tan() / height.max(1) as f32;
        let look = Look {
            right: (turn * Vec3::X).extend(per_px),
            up: (turn * Vec3::Y).extend(0.0),
        };
        queue.write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        let (near, far) = self.fades.step(halos, dt);
        for (k, list) in [near, far].into_iter().enumerate() {
            if list.is_empty() {
                self.drawn[k] = None;
                continue;
            }
            let bytes: &[u8] = bytemuck::cast_slice(&list);
            let fits = self.drawn[k]
                .as_ref()
                .is_some_and(|(b, _)| b.size() >= bytes.len() as u64);
            if !fits {
                self.drawn[k] = Some((
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("halos"),
                        size: (bytes.len() * 2) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    0,
                ));
            }
            let (buffer, count) = self.drawn[k].as_mut().expect("just made");
            queue.write_buffer(buffer, 0, bytes);
            *count = list.len() as u32;
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(1, &self.bind, &[]);
        for (pipeline, drawn) in [(&self.far, &self.drawn[1]), (&self.near, &self.drawn[0])] {
            if let Some((buffer, count)) = drawn {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..*count);
            }
        }
    }
}
