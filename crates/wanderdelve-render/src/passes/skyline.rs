//! The skyline pass: far land's outlines (`ground/skyline.rs`), worked out on a thread of their own
//! as the camera moves, past and behind the ground.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use wgpu::util::DeviceExt;

use crate::ground::TileSource;
use crate::ground::loader::Shared;
use crate::ground::skyline::Skyline;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};

/// Where the outlines are wanted from: the eye, and how far off the nearest band starts.
type Wanted = ([f64; 3], f64);

#[derive(Default)]
struct State {
    wanted: Option<Wanted>,
    working: bool,
    stop: bool,
}

/// The thread working the outlines out, for one source.
struct Worker {
    source: Shared,
    state: Arc<(Mutex<State>, Condvar)>,
    done: Receiver<Vec<[f32; 3]>>,
    thread: Option<JoinHandle<()>>,
    /// What was last asked for.
    asked: Option<Wanted>,
}

impl Worker {
    fn new(source: Shared) -> Worker {
        let state = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let (send, done) = channel();
        let thread = {
            let (source, state) = (source.clone(), state.clone());
            std::thread::Builder::new()
                .name("skyline".into())
                .spawn(move || work(&*source, &state, &send))
                .expect("the skyline's worker starts")
        };
        Worker {
            source,
            state,
            done,
            thread: Some(thread),
            asked: None,
        }
    }

    fn want(&mut self, wanted: Wanted) {
        if self.asked == Some(wanted) {
            return;
        }
        self.asked = Some(wanted);
        let (lock, wake) = &*self.state;
        lock.lock().expect("the skyline's state").wanted = Some(wanted);
        wake.notify_one();
    }

    fn busy(&self) -> bool {
        let state = self.state.0.lock().expect("the skyline's state");
        state.wanted.is_some() || state.working
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        {
            let (lock, wake) = &*self.state;
            lock.lock().expect("the skyline's state").stop = true;
            wake.notify_all();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(source: &dyn TileSource, state: &(Mutex<State>, Condvar), done: &Sender<Vec<[f32; 3]>>) {
    let (lock, wake) = state;
    // Every platter, read once: a continent's take a few milliseconds.
    let mut skyline = Skyline::new(source.platters());
    loop {
        let (eye, start_ft) = {
            let mut state = lock.lock().expect("the skyline's state");
            loop {
                if state.stop {
                    return;
                }
                if let Some(wanted) = state.wanted.take() {
                    state.working = true;
                    break wanted;
                }
                state = wake.wait(state).expect("the skyline's state");
            }
        };
        // Sent before it's no longer working, so a worker that's not busy has nothing to come.
        let sent = match skyline.update(eye, start_ft) {
            Some(faces) => done.send(faces).is_ok(),
            None => true,
        };
        lock.lock().expect("the skyline's state").working = false;
        if !sent {
            return;
        }
    }
}

pub struct SkylinePass {
    pipeline: wgpu::RenderPipeline,
    worker: Option<Worker>,
    /// The outlines' corners, and how many.
    faces: Option<(wgpu::Buffer, u32)>,
}

impl SkylinePass {
    pub fn new(context: &Context<'_>) -> SkylinePass {
        let module = shader(context, "skyline", include_str!("skyline.wgsl"));
        let layout = context
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("skyline"),
                bind_group_layouts: &[Some(context.frame_layout)],
                immediate_size: 0,
            });
        let pipeline = context
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("skyline"),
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
                // Ribbons face both ways round the eye.
                primitive: Default::default(),
                // Drawn after the sky and before everything else, all further than the ground.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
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
        SkylinePass {
            pipeline,
            worker: None,
            faces: None,
        }
    }
}

impl Pass for SkylinePass {
    fn name(&self) -> &'static str {
        "skyline"
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        // With no fog, far land's drawn itself; from under water or ground there's none to see.
        let Some(source) = prepare
            .ground
            .filter(|_| prepare.fogged && prepare.within == crate::Within::Air)
        else {
            self.worker = None;
            self.faces = None;
            return;
        };
        if self
            .worker
            .as_ref()
            .is_none_or(|w| !Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.faces = None;
        }
        let worker = self.worker.as_mut().expect("just made");
        let at = prepare.camera.at;
        worker.want((
            [at.x as f64, at.y as f64, at.z as f64],
            prepare.settings.sight_ft as f64,
        ));
        // Only the newest outlines matter.
        let Some(faces) = worker.done.try_iter().last() else {
            return;
        };
        self.faces = (!faces.is_empty()).then(|| {
            let buffer = prepare
                .gpu
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("skyline"),
                    contents: bytemuck::cast_slice(&faces),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            (buffer, faces.len() as u32)
        });
    }

    fn busy(&self) -> bool {
        self.worker.as_ref().is_some_and(Worker::busy)
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((buffer, count)) = &self.faces else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..*count, 0..1);
    }
}
