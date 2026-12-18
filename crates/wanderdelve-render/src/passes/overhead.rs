//! The ground over a camera in the rock under it, as a ceiling (`overhead.wgsl`): its height every
//! 64 ft round the camera, enough to tell where going up comes out, as the old editor's
//! `create/overhead.js` drew it.

use wgpu::util::DeviceExt;

use crate::Within;
use crate::ground::tiles::TileSource;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

const EVERY_FT: f64 = 64.0;
/// How many squares it reaches each way from the camera.
const REACH: i64 = 8;

pub struct OverheadPass {
    pipeline: wgpu::RenderPipeline,
    ceiling: Option<(wgpu::Buffer, u32)>,
}

/// The ceiling round (x, z): two triangles a square, where there's ground at all its corners.
fn ceiling(source: &dyn TileSource, x: f32, z: f32) -> Vec<[f32; 3]> {
    let side = 2 * REACH + 1;
    let first = |v: f32| (f64::from(v) / EVERY_FT).round() as i64 - REACH;
    let (i0, j0) = (first(x), first(z));
    let corner = |k: i64| {
        let (x, z) = (
            (i0 + k % side) as f64 * EVERY_FT,
            (j0 + k / side) as f64 * EVERY_FT,
        );
        source.ground_height(x, z).map(|y| [x, y, z].map(|v| v as f32))
    };
    let corners: Vec<Option<[f32; 3]>> = (0..side * side).map(corner).collect();
    let at = |i: i64, j: i64| corners[(j * side + i) as usize];
    let mut out = Vec::new();
    for j in 0..side - 1 {
        for i in 0..side - 1 {
            if let (Some(nw), Some(ne), Some(sw), Some(se)) =
                (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1))
            {
                out.extend([nw, sw, ne, ne, sw, se]);
            }
        }
    }
    out
}

impl OverheadPass {
    pub fn new(context: &Context<'_>) -> OverheadPass {
        let device = context.device;
        let module = shader(context, "overhead", include_str!("overhead.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overhead"),
            bind_group_layouts: &[Some(context.frame_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overhead"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: context.samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: context.cache,
        });
        OverheadPass {
            pipeline,
            ceiling: None,
        }
    }
}

impl Pass for OverheadPass {
    fn name(&self) -> &'static str {
        "overhead"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.ceiling = None;
        let Some(source) = prepare.ground.filter(|_| prepare.within == Within::Rock) else {
            return;
        };
        // Made each frame, so it's the ground as it is.
        let at = prepare.camera.at;
        let corners = ceiling(&**source, at.x, at.z);
        if !corners.is_empty() {
            let contents = bytemuck::cast_slice(&corners);
            let buffer = wgpu::util::BufferInitDescriptor {
                label: Some("overhead"),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            };
            let buffer = prepare.gpu.device.create_buffer_init(&buffer);
            self.ceiling = Some((buffer, corners.len() as u32));
        }
    }

    fn in_rock(&self) -> bool {
        true
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((buffer, count)) = &self.ceiling {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }
}
