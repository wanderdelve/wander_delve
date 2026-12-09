//! Caves' rock (`ground/caves.rs`, `caves.wgsl`): each network within sight, its mesh made on a
//! thread of its own from its bake and kept on the GPU while it stays near.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use crate::ground::caves::CaveVertex;
use crate::ground::loader::Shared;
use crate::ground::tiles::CaveNetwork;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};

/// How much further than sight a network's kept once made.
const KEEP_SHARE: f32 = 1.5;

/// The thread making networks' meshes, for one source.
struct Worker {
    source: Shared,
    networks: Vec<CaveNetwork>,
    ask: Option<Sender<String>>,
    done: Receiver<(String, Option<Vec<CaveVertex>>)>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let networks = source.caves();
        let (ask, asked) = channel::<String>();
        let (send, done) = channel();
        let thread = {
            let source = source.clone();
            std::thread::Builder::new()
                .name("caves".into())
                .spawn(move || {
                    for slug in asked {
                        let mesh = source.cave_mesh(&slug);
                        if send.send((slug, mesh)).is_err() {
                            return;
                        }
                    }
                })
                .expect("the caves' thread starts")
        };
        Worker {
            source,
            networks,
            ask: Some(ask),
            done,
            thread: Some(thread),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.ask = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct CavePass {
    pipeline: wgpu::RenderPipeline,
    worker: Option<Worker>,
    /// The networks asked for, and those made: their meshes, and how many corners each has.
    asked: HashSet<String>,
    meshes: HashMap<String, Option<(wgpu::Buffer, u32)>>,
    drawn: Vec<String>,
}

/// How far (x, z) is from a network's box, across the ground.
pub(crate) fn gap(network: &CaveNetwork, x: f32, z: f32) -> f32 {
    let b = network.bounds;
    let dx = (b[0] - x).max(x - b[3]).max(0.0);
    let dz = (b[2] - z).max(z - b[5]).max(0.0);
    dx.hypot(dz)
}

impl CavePass {
    pub fn new(context: &Context<'_>) -> CavePass {
        let device = context.device;
        let module = shader(context, "caves", include_str!("caves.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("caves"),
            bind_group_layouts: &[Some(context.frame_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("caves"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<CaveVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32,
                        4 => Float32x3, 5 => Float32, 6 => Float32x3
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            // Its faces face the air, so it's seen only from inside.
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        CavePass {
            pipeline,
            worker: None,
            asked: HashSet::new(),
            meshes: HashMap::new(),
            drawn: Vec::new(),
        }
    }
}

impl Pass for CavePass {
    fn name(&self) -> &'static str {
        "caves"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        let Some(source) = prepare.ground else {
            self.worker = None;
            self.drawn.clear();
            return;
        };
        if !self
            .worker
            .as_ref()
            .is_some_and(|w| std::sync::Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.asked.clear();
            self.meshes.clear();
        }
        let worker = self.worker.as_ref().expect("just made");
        while let Ok((slug, mesh)) = worker.done.try_recv() {
            let made = mesh.filter(|m| !m.is_empty()).map(|corners| {
                let buffer = prepare
                    .gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("cave"),
                        contents: bytemuck::cast_slice(&corners),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (buffer, corners.len() as u32)
            });
            self.meshes.insert(slug, made);
        }
        let at = prepare.camera.at;
        let sight = prepare.settings.sight_ft;
        self.drawn.clear();
        for network in &worker.networks {
            let gap = gap(network, at.x, at.z);
            if gap > sight * KEEP_SHARE {
                if self.asked.remove(&network.slug) {
                    self.meshes.remove(&network.slug);
                }
                continue;
            }
            if gap > sight {
                continue;
            }
            if self.asked.insert(network.slug.clone())
                && let Some(ask) = &worker.ask
            {
                let _ = ask.send(network.slug.clone());
            }
            self.drawn.push(network.slug.clone());
        }
    }

    fn busy(&self) -> bool {
        self.drawn.iter().any(|slug| !self.meshes.contains_key(slug))
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for slug in &self.drawn {
            if let Some(Some((buffer, count))) = self.meshes.get(slug) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }
}
