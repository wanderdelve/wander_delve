//! The placed lights on the GPU, in every pass's group 0 beside the frame's uniforms: the
//! where the area grid and the ground window are, the camera they
//! fade from, and the day's dimming (binding 1); the area grid's channels (2); the ground's light
//! round the camera (3); how it's sampled between corners (4); the slab faces' light (5); and the
//! table of where each face's is (6); the light in the air over the ground window (7); and the
//! palette as it is this moment, an entry for each light setting seen (8). A
//! thread works out the lights
//! (window.rs) as the camera moves LOOK_EVERY_FT, and another which near glows it sees (sight.rs).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use bytemuck::{Pod, Zeroable};
use wanderdelve_ground::CELL_FT;

use super::air::{AIR_FT, LAYERS_PER_LEVEL};
use super::atlas::{ATLAS_TEXELS, TABLE};
use super::channels::AREA_FT;
use super::palette::{Entry, PALETTE, dim, value};
use super::sight::{Glances, Sight};
use super::window::{CaveShine, GRID_AREAS, Halo, LOOK_EVERY_FT, LightWork, Shown, WINDOW_TEXELS};
use crate::Gpu;
use crate::ground::loader::Shared;

/// The lights' uniforms, as `frame.wgsl` reads them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct LightUniforms {
    /// The area grid's corner in feet, how wide an area is, and its areas a side.
    grid: [f32; 4],
    /// The ground window's corner in feet, how far apart its texels are, and its texels a side.
    window: [f32; 4],
    /// The camera, which lights fade out from, and how much of a light the day leaves showing.
    focus: [f32; 4],
}

/// The bind group layout entries the lights add to the frame's.
pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 8] {
    let fragment = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: fragment,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    };
    [
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: fragment,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        texture(2, wgpu::TextureSampleType::Uint),
        texture(3, wgpu::TextureSampleType::Float { filterable: true }),
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        texture(5, wgpu::TextureSampleType::Float { filterable: true }),
        wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        texture(7, wgpu::TextureSampleType::Float { filterable: true }),
        wgpu::BindGroupLayoutEntry {
            binding: 8,
            visibility: fragment,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
    ]
}

/// What the lights are asked for: round the camera at `eye`, and the glows of those within
/// `sight`, with the tiles changed since it was last asked.
#[derive(Debug, Clone)]
struct Ask {
    eye: [f64; 3],
    sight: f64,
    changed: Vec<(i64, i64)>,
}

/// The thread working out the lights, for one source.
struct Worker {
    source: Shared,
    ask: Sender<Ask>,
    /// Each answer, with how many asks it answers.
    done: Receiver<(usize, Shown)>,
}

/// With no placed lights, how much light reaches everything as night falls and in caves, where
/// they'd light the way, as a stored light's amount.
pub const LEAST_LIGHT: f32 = 0.12;

impl Worker {
    fn new(source: Shared) -> Worker {
        let (ask, asked) = channel::<Ask>();
        let (send, done) = channel();
        let theirs = source.clone();
        std::thread::Builder::new()
            .name("lights".into())
            .spawn(move || {
                let mut work = LightWork::default();
                let mut caves = theirs.caves_version();
                while let Ok(mut at) = asked.recv() {
                    work.forget(&at.changed);
                    let mut asks = 1;
                    // Only the latest place matters.
                    while let Ok(later) = asked.try_recv() {
                        asks += 1;
                        at = later;
                        work.forget(&at.changed);
                    }
                    // Light through caves that have changed is worked out afresh.
                    let now = theirs.caves_version();
                    if caves != now {
                        (caves, work) = (now, LightWork::default());
                    }
                    let mut shown = work.work(theirs.as_ref(), at.eye[0], at.eye[2]);
                    let (halos, sight) = work.halos(theirs.as_ref(), at.eye, at.sight);
                    (shown.halos, shown.sight) = (halos, Arc::new(sight));
                    shown.entries = work.entries();
                    if send.send((asks, shown)).is_err() {
                        return;
                    }
                }
            })
            .expect("the lights' thread starts");
        Worker { source, ask, done }
    }
}

/// The placed lights' GPU side.
pub struct Lights {
    uniforms: wgpu::Buffer,
    /// Each light setting's value now, by its palette index.
    palette: wgpu::Buffer,
    grid: wgpu::Texture,
    window: wgpu::Texture,
    atlas: wgpu::Texture,
    table: wgpu::Buffer,
    air: wgpu::Texture,
    views: [wgpu::TextureView; 4],
    sampler: wgpu::Sampler,
    worker: Option<Worker>,
    /// Looks at which near glows the camera sees, as it moves.
    glances: Option<Glances>,
    /// Where the lights were last asked for, by LOOK_EVERY_FT cube, and how far glows show, and how many asks are still to be answered.
    /// And the version of the caves it was with.
    asked: Option<(i64, i64, i64, u32, u64)>,
    waiting: usize,
    entries: Vec<Entry>,
    grid_at: (i64, i64),
    window_at: (i64, i64),
    /// How many lights shine, as last worked out.
    pub lights: usize,
    /// Their glows, as last worked out, the near ones seen or not as of the camera's last glance,
    /// and what could hide those.
    pub halos: Vec<Halo>,
    sight: Arc<Sight>,
    /// The light through caves' air, as last worked out, and a key that changes when it does.
    pub caves: Arc<Vec<CaveShine>>,
    pub caves_key: u64,
}

impl Lights {
    pub fn new(gpu: &Gpu) -> Lights {
        let texture = |label, side: usize, format: wgpu::TextureFormat, layers: usize| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: side as u32,
                    height: side as u32,
                    depth_or_array_layers: layers as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let grid = texture("light grid", GRID_AREAS, wgpu::TextureFormat::Rgba16Uint, 2);
        let window = texture("ground light", WINDOW_TEXELS, wgpu::TextureFormat::Rgba8Unorm, 2);
        let atlas = texture("face light", ATLAS_TEXELS, wgpu::TextureFormat::Rgba8Unorm, 2);
        let air = texture(
            "air light",
            WINDOW_TEXELS,
            wgpu::TextureFormat::Rgba8Unorm,
            AIR_FT.len() * LAYERS_PER_LEVEL,
        );
        let array = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        };
        let views = [
            grid.create_view(&array),
            window.create_view(&array),
            atlas.create_view(&array),
            air.create_view(&array),
        ];
        Lights {
            uniforms: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lights"),
                size: std::mem::size_of::<LightUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            palette: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("light palette"),
                size: (PALETTE * 16) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            grid,
            window,
            atlas,
            air,
            table: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("face table"),
                size: (TABLE * 8) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            views,
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ground light"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            worker: None,
            glances: None,
            asked: None,
            waiting: 0,
            entries: Vec::new(),
            grid_at: (0, 0),
            window_at: (0, 0),
            lights: 0,
            halos: Vec::new(),
            sight: Arc::default(),
            caves: Arc::default(),
            caves_key: 0,
        }
    }

    /// The bind group entries the lights add to the frame's.
    pub fn bind_entries(&self) -> [wgpu::BindGroupEntry<'_>; 8] {
        [
            wgpu::BindGroupEntry {
                binding: 1,
                resource: self.uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&self.views[0]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&self.views[1]),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&self.views[2]),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: self.table.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&self.views[3]),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: self.palette.as_entire_binding(),
            },
        ]
    }

    /// Asks for the lights round the camera at `eye` from `source`, and the glows
    /// within `sight` of it, when the camera's moved on, and takes up what's been worked out.
    pub fn prepare(&mut self, gpu: &Gpu, source: Option<&Shared>, eye: glam::Vec3, sight: f32) {
        let Some(source) = source else {
            self.worker = None;
            self.glances = None;
            self.asked = None;
            self.entries.clear();
            self.lights = 0;
            self.halos.clear();
            self.sight = Arc::default();
            self.caves = Arc::default();
            self.caves_key = 0;
            return;
        };
        if !self
            .worker
            .as_ref()
            .is_some_and(|w| Arc::ptr_eq(&w.source, source))
        {
            self.worker = Some(Worker::new(source.clone()));
            self.glances = Some(Glances::new(source.clone()));
            self.asked = None;
            self.waiting = 0;
        }
        let worker = self.worker.as_ref().expect("just made");
        let cube = |v: f32| (f64::from(v) / LOOK_EVERY_FT).floor() as i64;
        let look = (
            cube(eye.x),
            cube(eye.y),
            cube(eye.z),
            sight as u32,
            source.caves_version(),
        );
        let changed = source.lights_changed();
        if self.asked != Some(look) || !changed.is_empty() {
            self.asked = Some(look);
            self.waiting += 1;
            // A worker gone is a source gone; the next frame makes another.
            let _ = worker.ask.send(Ask {
                eye: eye.as_dvec3().to_array(),
                sight: f64::from(sight),
                changed,
            });
        }
        let mut latest = None;
        loop {
            match worker.done.try_recv() {
                Ok((asks, shown)) => {
                    self.waiting = self.waiting.saturating_sub(asks);
                    latest = Some(shown);
                }
                Err(TryRecvError::Empty) => break,
                // Its thread's gone: nothing more is coming.
                Err(TryRecvError::Disconnected) => {
                    self.waiting = 0;
                    break;
                }
            }
        }
        if let Some(shown) = latest {
            self.show(gpu, shown);
        }
        if let Some(glances) = self.glances.as_mut() {
            glances.follow(&self.sight, eye.as_dvec3().to_array(), &mut self.halos);
        }
    }

    /// Whether lights asked for, or which glows are seen, are still being worked out.
    pub fn busy(&self) -> bool {
        (self.worker.is_some() && self.waiting > 0) || self.glances.as_ref().is_some_and(Glances::busy)
    }

    fn show(&mut self, gpu: &Gpu, shown: Shown) {
        // Each texel `texel` bytes.
        let write = |texture: &wgpu::Texture, side: usize, rows: usize, texel: usize, layers: &[&[u8]]| {
            for (layer, bytes) in layers.iter().enumerate() {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((side * texel) as u32),
                        rows_per_image: Some(rows as u32),
                    },
                    wgpu::Extent3d {
                        width: side as u32,
                        height: rows as u32,
                        depth_or_array_layers: 1,
                    },
                );
            }
        };
        let grid: Vec<&[u8]> = shown.grid.iter().map(|g| bytemuck::cast_slice(g)).collect();
        write(&self.grid, GRID_AREAS, GRID_AREAS, 8, &grid);
        write(
            &self.window,
            WINDOW_TEXELS,
            WINDOW_TEXELS,
            4,
            &bytes(&shown.window),
        );
        write(
            &self.atlas,
            ATLAS_TEXELS,
            shown.atlas.rows,
            4,
            &bytes(&shown.atlas.images),
        );
        write(&self.air, WINDOW_TEXELS, WINDOW_TEXELS, 4, &bytes(&shown.air));
        gpu.queue
            .write_buffer(&self.table, 0, bytemuck::cast_slice(&shown.atlas.table));
        self.entries = shown.entries;
        self.grid_at = shown.grid_at;
        self.window_at = shown.window_at;
        self.lights = shown.lights;
        self.caves = shown.caves;
        self.caves_key = shown.caves_key;
        self.halos = shown.halos;
        self.sight = shown.sight;
    }

    /// The palette's entries' values `seconds` into the frame's clock, `darkness` 0 by day to 1
    /// at night, up to the last entry used.
    pub fn palette(&self, seconds: f32, darkness: f32) -> Vec<[f32; 4]> {
        let (now, dark) = (f64::from(seconds) * 1000.0, f64::from(darkness));
        let used = self
            .entries
            .iter()
            .map(|e| usize::from(e.index) + 1)
            .max()
            .unwrap_or(1);
        let mut palette = vec![[0.0; 4]; used];
        for e in &self.entries {
            palette[e.index as usize] = value(e, now, dark, true, 1.0);
        }
        palette
    }

    /// Sets the palette as it is `seconds` into the frame's clock, `darkness` 0 by day to 1 at
    /// night, with the camera at `focus`.
    /// `on` false leaves every placed light out: an area grid of none, which the shaders take for
    /// a little light everywhere instead (`LEAST_LIGHT`).
    pub fn write(&self, gpu: &Gpu, seconds: f32, darkness: f32, focus: glam::Vec3, on: bool) {
        let dark = f64::from(darkness);
        let uniforms = LightUniforms {
            grid: [
                (self.grid_at.0 as f64 * AREA_FT) as f32,
                (self.grid_at.1 as f64 * AREA_FT) as f32,
                if on { AREA_FT as f32 } else { LEAST_LIGHT },
                if on { GRID_AREAS as f32 } else { 0.0 },
            ],
            window: [
                (self.window_at.0 as f64 * CELL_FT) as f32,
                (self.window_at.1 as f64 * CELL_FT) as f32,
                CELL_FT as f32,
                WINDOW_TEXELS as f32,
            ],
            focus: [focus.x, focus.y, focus.z, dim(dark) as f32],
        };
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let palette = self.palette(seconds, darkness);
        gpu.queue
            .write_buffer(&self.palette, 0, bytemuck::cast_slice(&palette));
    }
}

/// Each layer's bytes.
fn bytes(layers: &[Vec<u8>]) -> Vec<&[u8]> {
    layers.iter().map(Vec::as_slice).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Nothing at all, read slowly.
    struct Slow;

    impl crate::ground::TileSource for Slow {
        fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
            None
        }
        fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
            None
        }
        fn caves_version(&self) -> u64 {
            std::thread::sleep(Duration::from_millis(50));
            0
        }
    }

    #[test]
    fn every_ask_is_answered_though_one_answer_does_for_several() {
        let worker = Worker::new(Arc::new(Slow));
        for _ in 0..5 {
            let ask = Ask {
                eye: [0.0; 3],
                sight: 100.0,
                changed: Vec::new(),
            };
            worker.ask.send(ask).unwrap();
        }
        let (mut answers, mut answered) = (0, 0);
        while answered < 5 {
            let (asks, _) = worker.done.recv_timeout(Duration::from_secs(10)).unwrap();
            (answers, answered) = (answers + 1, answered + asks);
        }
        assert_eq!(answered, 5);
        assert!(answers < 5, "{answers}");
    }
}
