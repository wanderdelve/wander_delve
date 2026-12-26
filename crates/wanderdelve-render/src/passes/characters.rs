//! Characters (`characters/figures.rs`, `characters.wgsl`): each body's mesh put on the GPU the
//! first time a figure wears it and kept while figures do, and every figure's bones in one buffer,
//! written each frame, each figure drawn from its own. Each is lit as a whole, as the old client's
//! `lighting/characters.js` lights it: by the placed lights' light at its middle and the way it
//! comes from, or in a cave the light through the cave's air, and with only as much of the sun and
//! sky as the day reaching it inside a structure lets in.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, mpsc};

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::{PLATE_FT, PreparedStructure, Structure, place, prepare as plan};
use wgpu::util::DeviceExt;

use crate::characters::figures::{FigureMesh, FigureVertex};
use crate::ground::loader::Shared;
use crate::lighting::caves::{CaveAir, CaveLit};
use crate::lighting::window::CaveShine;
use crate::passes::{Context, Pass, Prepare, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::structures::daylight::Daylight;

/// A mat4's bytes.
const MATRIX_BYTES: u64 = 64;

/// A mesh on the GPU, and how many corners.
struct Mesh {
    buffer: wgpu::Buffer,
    count: u32,
}

/// Bits of an instance's `first` that hold its first bone; those above hold its marks' seed.
const FIRST_BITS: u32 = 20;

/// A figure as an instance: its first bone and its marks' seed (Figure's), the day reaching it, where it's lit from and where it
/// stands, and in a cave the light through the air at its middle by channel, and the way it comes
/// from with w 1 (0 out of caves).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable, PartialEq)]
struct Instance {
    first: u32,
    day: f32,
    middle: [f32; 3],
    foot: [f32; 3],
    cave: CaveLit,
}

/// How far a figure moves before the light reaching it is looked again, in feet.
const MOVE_FT: f32 = 1.0;

/// A figure's light as last worked out: where, with which light through the caves, and what.
#[derive(Default)]
struct Probe {
    at: [f32; 3],
    caves_key: u64,
    day: f32,
    cave: CaveLit,
    /// Whether it's being worked out on the figures' thread.
    asked: bool,
}

/// What a structure's day is worked out from, made once: its plan as walked, and its day.
type Plan = (Arc<PreparedStructure>, Option<Arc<Daylight>>);

/// How many plates out from the camera's the structures' days are worked out ahead.
const AHEAD_PLATES: i64 = 2;

/// The plate `at` is in.
fn plate_of(at: [f64; 3]) -> (i64, i64) {
    let plate = |v: f64| (v / PLATE_FT).floor() as i64;
    (plate(at[0]), plate(at[2]))
}

/// The light reaching places on a ground: the caves' air there, and each structure's plan by name,
/// as made so far.
struct Reach {
    source: Shared,
    caves: CaveAir,
    plans: HashMap<String, Plan>,
}

impl Reach {
    fn new(source: Shared) -> Reach {
        Reach {
            source,
            caves: CaveAir::default(),
            plans: HashMap::new(),
        }
    }

    /// How much of the day reaches `p`, the least any structure placed near it lets in, and
    /// whether it's in a cave.
    fn at(&mut self, p: [f64; 3]) -> (f32, bool) {
        let (px, pz) = plate_of(p);
        let mut seen = HashSet::new();
        let mut day = 1.0f64;
        for z in pz - 1..=pz + 1 {
            for x in px - 1..=px + 1 {
                for (placement, structure) in self.source.plate_structures(x, z) {
                    if !seen.insert(placement.id.clone()) {
                        continue;
                    }
                    let (prepared, daylight) = self.plan(&placement.structure, &structure).clone();
                    let Some(daylight) = daylight else {
                        continue;
                    };
                    let local = place(prepared, placement.at, placement.turn).local3(p);
                    day = day.min(daylight.at(local, [0.0; 3]));
                }
            }
        }
        (day as f32, self.caves.in_cave(self.source.as_ref(), p))
    }

    /// The plan of `structure`, named `name`, made the first time it's asked for.
    fn plan(&mut self, name: &str, structure: &Structure) -> &Plan {
        self.plans
            .entry(name.to_string())
            .or_insert_with(|| plan_of(structure))
    }
}

/// Work done on a thread of its own, so no frame waits on it: figures' meshes copied to the GPU,
/// the light reaching them, and the day inside each kind of structure near the camera, worked out
/// before it's needed.
struct Behind {
    asks: mpsc::Sender<Ask>,
    done: mpsc::Receiver<Done>,
}

enum Ask {
    Mesh(Arc<FigureMesh>),
    /// The light at a figure's middle, by its mesh.
    Light(u64, [f32; 3]),
    /// The camera's plate.
    Around(i64, i64),
}

enum Done {
    Mesh(u64, Mesh),
    /// The day reaching a figure, and whether it's in a cave.
    Light(u64, f32, bool),
}

/// What's worked out ahead: a plate's structures, then each one's plan.
enum Ahead {
    Plate(i64, i64),
    Plan(String, Arc<Structure>),
}

impl Behind {
    fn start(device: wgpu::Device, source: Option<Shared>) -> Behind {
        let (asks, asked) = mpsc::channel();
        let (tell, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("figures".into())
            .spawn(move || behind(&device, source.map(Reach::new), &asked, &tell))
            .expect("the figures' thread");
        Behind { asks, done }
    }
}

/// Does what's `asked`, telling what's done, till no one asks any more: meshes first, then
/// figures' light, then what's worked out ahead, nearest the camera first.
fn behind(
    device: &wgpu::Device,
    mut reach: Option<Reach>,
    asked: &mpsc::Receiver<Ask>,
    tell: &mpsc::Sender<Done>,
) {
    let mut lights = VecDeque::new();
    let mut ahead = VecDeque::new();
    loop {
        let first = if lights.is_empty() && ahead.is_empty() {
            asked.recv().ok()
        } else {
            match asked.try_recv() {
                Err(mpsc::TryRecvError::Disconnected) => return,
                ask => ask.ok(),
            }
        };
        if first.is_none() && lights.is_empty() && ahead.is_empty() {
            return;
        }
        for ask in first.into_iter().chain(asked.try_iter()) {
            match ask {
                Ask::Mesh(mesh) => {
                    if tell.send(Done::Mesh(mesh.id, upload(device, &mesh))).is_err() {
                        return;
                    }
                }
                Ask::Light(id, at) => lights.push_back((id, at)),
                Ask::Around(px, pz) => {
                    let out = -AHEAD_PLATES..=AHEAD_PLATES;
                    let mut plates: Vec<(i64, i64)> = out
                        .clone()
                        .flat_map(|dz| out.clone().map(move |dx| (dx, dz)))
                        .collect();
                    plates.sort_by_key(|(dx, dz)| dx.abs().max(dz.abs()));
                    ahead = plates
                        .into_iter()
                        .map(|(dx, dz)| Ahead::Plate(px + dx, pz + dz))
                        .collect();
                }
            }
        }
        if let Some((id, at)) = lights.pop_front() {
            let (day, in_cave) = reach
                .as_mut()
                .map_or((1.0, false), |reach| reach.at(at.map(f64::from)));
            if tell.send(Done::Light(id, day, in_cave)).is_err() {
                return;
            }
            continue;
        }
        match (ahead.pop_front(), &mut reach) {
            (Some(Ahead::Plate(x, z)), Some(reach)) => {
                for (placement, structure) in reach.source.plate_structures(x, z) {
                    if !reach.plans.contains_key(&placement.structure) {
                        ahead.push_front(Ahead::Plan(placement.structure, structure));
                    }
                }
            }
            (Some(Ahead::Plan(name, structure)), Some(reach)) => {
                reach.plan(&name, &structure);
            }
            _ => {}
        }
    }
}

/// `structure`'s plan as walked, and the day inside it.
fn plan_of(structure: &wanderdelve_ground::Structure) -> Plan {
    let prepared = Arc::new(plan(structure));
    let daylight = Daylight::of(&prepared).map(Arc::new);
    (prepared, daylight)
}

/// `mesh` copied to the GPU.
fn upload(device: &wgpu::Device, mesh: &FigureMesh) -> Mesh {
    Mesh {
        buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("figure"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        count: mesh.vertices.len() as u32,
    }
}

pub struct CharacterPass {
    pipeline: wgpu::RenderPipeline,
    /// The same, but see-through, for those stealthed.
    see_through: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Every figure's bones, as many as it holds, and the group binding it.
    bones: wgpu::Buffer,
    capacity: u64,
    bind: wgpu::BindGroup,
    /// Each figure's first bone, as an instance.
    firsts: wgpu::Buffer,
    meshes: HashMap<u64, Mesh>,
    /// This frame's draws: a mesh, which first bone in `firsts`, and whether it's stealthed.
    draws: Vec<(u64, u32, bool)>,
    /// The ground the light was worked out on, what's worked out of it here rather than behind,
    /// and each figure's light by its mesh.
    source: Option<Shared>,
    reach: Option<Reach>,
    probes: HashMap<u64, Probe>,
    /// Where the work's done behind, if it is, the meshes asked of it, and the camera's plate
    /// it was last told.
    behind: Option<Behind>,
    asked: HashSet<u64>,
    told: Option<(i64, i64)>,
}

/// The cave light at `middle` from `shine`, with none out of caves.
fn cave_light(in_cave: bool, middle: [f32; 3], shine: &[CaveShine]) -> CaveLit {
    if in_cave {
        CaveLit::at(middle.map(f64::from), shine, 1.0)
    } else {
        CaveLit::default()
    }
}

/// The bones buffer holding `capacity` matrices, and the group binding it.
fn bones_buffer(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    capacity: u64,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("figures' bones"),
        size: capacity * MATRIX_BYTES,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("figures' bones"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    (buffer, bind)
}

/// The most figures drawn at once.
const MOST_FIGURES: u64 = 1024;

impl CharacterPass {
    pub fn new(context: &Context<'_>) -> CharacterPass {
        let device = context.device;
        let module = shader(context, "characters", include_str!("characters.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("figures' bones"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("characters"),
            bind_group_layouts: &[Some(context.frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<FigureVertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![
                                0 => Float32x3, 1 => Float32x3, 2 => Uint32x4, 3 => Float32x4,
                                4 => Float32x2, 5 => Float32x3, 13 => Uint32x4, 14 => Uint32x4, 15 => Float32x3
                            ],
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![
                                6 => Uint32, 7 => Float32, 8 => Float32x3, 9 => Float32x3,
                                10 => Float32x4, 11 => Float32x4, 12 => Float32x4
                            ],
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                // Seen from both sides, as the old client's flat-shaded bodies are.
                primitive: wgpu::PrimitiveState::default(),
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
            })
        };
        let see_through = if context.samples == 1 {
            pipeline("stealthed characters", "fs_stealthed_single")
        } else {
            pipeline("stealthed characters", "fs_stealthed")
        };
        let pipeline = pipeline("characters", "fs");
        let capacity = 256;
        let (bones, bind) = bones_buffer(device, &layout, capacity);
        let firsts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("figures' first bones"),
            size: MOST_FIGURES * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        CharacterPass {
            pipeline,
            see_through,
            layout,
            bones,
            capacity,
            bind,
            firsts,
            meshes: HashMap::new(),
            draws: Vec::new(),
            source: None,
            reach: None,
            probes: HashMap::new(),
            behind: None,
            asked: HashSet::new(),
            told: None,
        }
    }
}

impl Pass for CharacterPass {
    fn name(&self) -> &'static str {
        "characters"
    }

    /// While a mesh is being copied, or a figure's light worked out.
    fn busy(&self) -> bool {
        !self.asked.is_empty() || self.probes.values().any(|probe| probe.asked)
    }

    fn prepare(&mut self, prepare: &mut Prepare<'_>) {
        self.draws.clear();
        let Some(figures) = prepare.figures else {
            self.meshes.clear();
            self.probes.clear();
            return;
        };
        // New ground has its own caves and structures.
        if !match (&self.source, prepare.ground) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        } {
            self.source = prepare.ground.cloned();
            self.reach = None;
            self.probes.clear();
            self.behind = None;
            self.told = None;
        }
        if prepare.behind && self.behind.is_none() {
            let (device, source) = (prepare.gpu.device.clone(), self.source.clone());
            self.behind = Some(Behind::start(device, source));
            self.asked.clear();
            self.told = None;
            self.probes.clear();
            self.reach = None;
        }
        if !prepare.behind {
            self.behind = None;
            if self.reach.is_none() {
                self.reach = self.source.clone().map(Reach::new);
            }
        }
        let (shine, caves_key) = prepare.caves_light;
        if let Some(behind) = &self.behind {
            for done in behind.done.try_iter() {
                match done {
                    Done::Mesh(id, mesh) => {
                        self.asked.remove(&id);
                        self.meshes.insert(id, mesh);
                    }
                    Done::Light(id, day, in_cave) => {
                        if let Some(probe) = self.probes.get_mut(&id) {
                            probe.day = day;
                            probe.cave = cave_light(in_cave, probe.at, shine);
                            probe.asked = false;
                        }
                    }
                }
            }
            let at = prepare.camera.at;
            let at = plate_of([at.x, at.y, at.z].map(f64::from));
            if self.told != Some(at) {
                self.told = Some(at);
                let _ = behind.asks.send(Ask::Around(at.0, at.1));
            }
        }
        let figures = figures.lock().expect("the figures' lock");
        let device = &prepare.gpu.device;
        let mut matrices: Vec<[f32; 16]> = Vec::new();
        let mut firsts: Vec<Instance> = Vec::new();
        let mut worn = HashSet::new();
        for figure in figures.iter().take(MOST_FIGURES as usize) {
            let mesh = &figure.mesh;
            if mesh.vertices.is_empty() || figure.matrices.len() < mesh.bones {
                continue;
            }
            worn.insert(mesh.id);
            if !self.meshes.contains_key(&mesh.id) {
                match &self.behind {
                    Some(behind) => {
                        if self.asked.insert(mesh.id) {
                            let _ = behind.asks.send(Ask::Mesh(mesh.clone()));
                        }
                        continue;
                    }
                    None => {
                        let _timed = crate::timing::part("figures' meshes to the GPU");
                        self.meshes.insert(mesh.id, upload(device, mesh));
                    }
                }
            }
            self.draws.push((mesh.id, firsts.len() as u32, figure.stealthed));
            let first = matrices.len() as u32;
            let _timed = crate::timing::part("lighting figures");
            // Its light's looked again once it's moved or the caves' light has changed: worked out
            // behind, it's lit as it was till then, and out in the day the first time.
            let probe = self.probes.entry(mesh.id);
            let new = matches!(probe, Entry::Vacant(_));
            let probe = probe.or_default();
            if new {
                probe.day = 1.0;
            }
            let moved = [0, 1, 2]
                .map(|k| (probe.at[k] - figure.middle[k]).powi(2))
                .iter()
                .sum::<f32>()
                > MOVE_FT * MOVE_FT;
            if !probe.asked && (new || moved || probe.caves_key != caves_key) {
                probe.at = figure.middle;
                probe.caves_key = caves_key;
                if let Some(behind) = &self.behind {
                    probe.asked = behind.asks.send(Ask::Light(mesh.id, figure.middle)).is_ok();
                } else if let Some(reach) = &mut self.reach {
                    let (day, in_cave) = reach.at(figure.middle.map(f64::from));
                    probe.day = day;
                    probe.cave = cave_light(in_cave, probe.at, shine);
                }
            }
            debug_assert!(first < 1 << FIRST_BITS);
            firsts.push(Instance {
                first: first | figure.seed << FIRST_BITS,
                day: probe.day,
                middle: figure.middle,
                foot: figure.foot,
                cave: probe.cave,
            });
            matrices.extend(&figure.matrices);
        }
        self.meshes.retain(|id, _| worn.contains(id));
        self.probes.retain(|id, _| worn.contains(id));
        self.asked.retain(|id| worn.contains(id));
        if matrices.is_empty() {
            return;
        }
        if matrices.len() as u64 > self.capacity {
            self.capacity = (matrices.len() as u64).next_power_of_two();
            (self.bones, self.bind) = bones_buffer(device, &self.layout, self.capacity);
        }
        let queue = &prepare.gpu.queue;
        queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&matrices));
        queue.write_buffer(&self.firsts, 0, bytemuck::cast_slice(&firsts));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(1, self.firsts.slice(..));
        for (pipeline, stealthed) in [(&self.pipeline, false), (&self.see_through, true)] {
            pass.set_pipeline(pipeline);
            for (id, k, _) in self.draws.iter().filter(|d| d.2 == stealthed) {
                if let Some(mesh) = self.meshes.get(id) {
                    pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                    pass.draw(0..mesh.count, *k..*k + 1);
                }
            }
        }
    }
}
