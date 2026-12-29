//! Ground paint's textures on the GPU, shared by the ground's pass and the caves': the textures as one array, a
//! layer each, colour in RGB and height in alpha; each look's place among them, as a column of
//! five texels: its layer, how many times it repeats a foot and whether it has a texture, then its
//! tint and its texture's together, then its veins' (ground/caves.rs's `vein_rows`, their colour
//! made linear); and the mask veins are drawn from (ground/cave_veins.rs). With no textures, every
//! look is drawn in its colour.

use std::sync::{Arc, Mutex, mpsc};

use wgpu::util::DeviceExt;

use crate::Gpu;
use crate::ground::cave_veins::{VEIN_PX, vein_mask};
use crate::ground::textures::{GroundTextures, LEVELS, PX};
use crate::looks::LOOKS;

pub type SharedPaint = Arc<Mutex<PaintTextures>>;

pub struct PaintTextures {
    pub layout: wgpu::BindGroupLayout,
    /// What's drawn with, once there is any, and what's being made to draw with next.
    group: Option<wgpu::BindGroup>,
    making: Option<mpsc::Receiver<wgpu::BindGroup>>,
    sampler: wgpu::Sampler,
    /// What it was made from, so it's made again only when that changes.
    from: Option<Arc<GroundTextures>>,
}

impl PaintTextures {
    /// With nothing to draw with yet.
    pub fn new(device: &wgpu::Device) -> PaintTextures {
        let entry = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: if binding == 0 {
                    wgpu::TextureViewDimension::D2Array
                } else {
                    wgpu::TextureViewDimension::D2
                },
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground paint"),
            entries: &[
                entry(0, true),
                entry(1, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Past the baked ground's 3 to 6, which take this group's place when it's drawn.
                entry(7, true),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground paint"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        PaintTextures {
            layout,
            group: None,
            making: None,
            sampler,
            from: None,
        }
    }

    /// The group to draw with `textures`, made again if they're others than it was made from.
    /// With `behind` they're copied to the GPU on a thread of their own, a phone taking a sixth of
    /// a second: till then it's what was drawn with before, or None the first time.
    pub fn take(
        &mut self,
        gpu: &Gpu,
        textures: Option<Arc<GroundTextures>>,
        behind: bool,
    ) -> Option<wgpu::BindGroup> {
        let same = match (&self.from, &textures) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same || (self.group.is_none() && self.making.is_none()) {
            let _timed = crate::timing::part("ground paint's textures");
            let (gpu, layout, sampler) = (gpu.clone(), self.layout.clone(), self.sampler.clone());
            let theirs = textures.clone();
            let make = move || group(&gpu.device, &gpu.queue, &layout, &sampler, theirs.as_deref());
            if behind {
                let (tell, made) = mpsc::channel();
                std::thread::spawn(move || tell.send(make()));
                self.making = Some(made);
            } else {
                self.group = Some(make());
                self.making = None;
            }
            self.from = textures;
        }
        if let Some(made) = self.making.as_ref().and_then(|making| making.try_recv().ok()) {
            self.group = Some(made);
            self.making = None;
        }
        self.group.clone()
    }
}

/// How many texels each look has.
pub const LOOK_ROWS: usize = 5;

/// Each look's texels, as `PaintTextures` has them, from `textures`.
pub fn look_rows(textures: Option<&GroundTextures>) -> Vec<f32> {
    let count = LOOKS.names.len();
    let mut out = vec![0.0; count * LOOK_ROWS * 4];
    for id in 0..count {
        let layer = usize::from(LOOKS.texture[id]);
        let look_tint = LOOKS.tint[id];
        let texture = textures.and_then(|t| t.textures.get(layer)?.as_ref());
        let (place, tint) = match texture {
            Some(t) => (
                [layer as f32, 1.0 / t.ft, 1.0, 0.0],
                [0, 1, 2].map(|c| look_tint[c] * t.tint[c]),
            ),
            None => ([0.0; 4], look_tint),
        };
        out[id * 4..id * 4 + 4].copy_from_slice(&place);
        out[(count + id) * 4..(count + id) * 4 + 4].copy_from_slice(&[tint[0], tint[1], tint[2], 1.0]);
        let veins = textures.and_then(|t| t.veins.get(id)?.as_ref());
        let mut rows = crate::ground::caves::vein_rows(veins);
        let [r, g, b, _] = &mut rows[0];
        [*r, *g, *b] = [*r, *g, *b].map(|c| c.powf(2.2));
        for (n, row) in rows.iter().enumerate() {
            let at = ((2 + n) * count + id) * 4;
            out[at..at + 4].copy_from_slice(row);
        }
    }
    out
}

fn group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    textures: Option<&GroundTextures>,
) -> wgpu::BindGroup {
    let textures = textures.filter(|t| t.any());
    // A layer for each texture the looks name, grey where there's none; or one small grey one.
    let (side, levels, layers) = match textures {
        Some(t) => (PX, LEVELS, t.textures.len() as u32),
        None => (1, 1, 1),
    };
    let mut data = Vec::new();
    for layer in 0..layers as usize {
        match textures.and_then(|t| t.textures[layer].as_ref()) {
            Some(t) => {
                for level in &t.levels {
                    data.extend_from_slice(level);
                }
            }
            None => {
                for level in 0..levels {
                    let s = (side >> level).max(1) as usize;
                    data.extend(std::iter::repeat_n(128u8, s * s * 4));
                }
            }
        }
    }
    let array = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("ground paint textures"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    );
    let rows = look_rows(textures);
    let looks = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("ground paint looks"),
            size: wgpu::Extent3d {
                width: LOOKS.names.len() as u32,
                height: LOOK_ROWS as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&rows),
    );
    let array_view = array.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let looks_view = looks.create_view(&Default::default());
    let veins = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("ground veins"),
            size: wgpu::Extent3d {
                width: VEIN_PX as u32,
                height: VEIN_PX as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &vein_mask(),
    );
    let veins_view = veins.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ground paint"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&array_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&looks_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&veins_view),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::textures::Texture;

    #[test]
    fn a_looks_row_says_its_textures_layer_repeat_and_tints_or_none() {
        let count = LOOKS.names.len();
        let rows = look_rows(None);
        let grass = usize::from(LOOKS.id("grass").unwrap());
        assert_eq!(&rows[grass * 4..grass * 4 + 4], &[0.0; 4]);
        let tint = LOOKS.tint[grass];
        assert_eq!(
            &rows[(count + grass) * 4..(count + grass) * 4 + 4],
            &[tint[0], tint[1], tint[2], 1.0]
        );

        let layer = usize::from(LOOKS.texture[grass]);
        let mut textures = GroundTextures {
            textures: LOOKS.textures.iter().map(|_| None).collect(),
            veins: Vec::new(),
        };
        textures.textures[layer] = Some(Texture {
            ft: 4.0,
            tint: [0.5, 1.0, 2.0],
            levels: Vec::new(),
        });
        let rows = look_rows(Some(&textures));
        assert_eq!(&rows[grass * 4..grass * 4 + 4], &[layer as f32, 0.25, 1.0, 0.0]);
        assert_eq!(
            &rows[(count + grass) * 4..(count + grass) * 4 + 3],
            &[tint[0] * 0.5, tint[1], tint[2] * 2.0]
        );
        let mud = usize::from(LOOKS.id("mud").unwrap());
        assert_eq!(rows[mud * 4 + 2], 0.0, "mud has no texture here");
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn made_behind_theres_nothing_to_draw_with_till_its_ready_and_then_it_stays() {
        let gpu = Gpu::headless().unwrap();
        let mut paint = PaintTextures::new(&gpu.device);
        let textures = Some(Arc::new(GroundTextures::default()));
        let first = paint.take(&gpu, textures.clone(), true);
        assert!(first.is_none() || paint.making.is_none());
        let made = std::iter::repeat_with(|| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            paint.take(&gpu, textures.clone(), true)
        })
        .take(1000)
        .flatten()
        .next();
        assert!(made.is_some() && paint.making.is_none());
        assert_eq!(paint.take(&gpu, textures, true), made);
        // Waited for, it's there at once, with no textures too.
        assert!(PaintTextures::new(&gpu.device).take(&gpu, None, false).is_some());
    }

    #[test]
    fn a_looks_veins_follow_its_tint_their_colour_linear_and_none_are_all_0() {
        let count = LOOKS.names.len();
        let basalt = usize::from(LOOKS.id("basalt").unwrap());
        let mut textures = GroundTextures {
            veins: LOOKS.names.iter().map(|_| None).collect(),
            ..Default::default()
        };
        textures.veins[basalt] = Some(
            serde_json::from_value(serde_json::json!({
                "color": [255, 0, 0], "size": 12, "width": 0.05,
                "glow": {"color": [255, 128, 0], "share": 0.9}
            }))
            .unwrap(),
        );
        let rows = look_rows(Some(&textures));
        let texel = |row: usize, id: usize| &rows[(row * count + id) * 4..(row * count + id) * 4 + 4];
        assert_eq!(texel(2, basalt), &[1.0, 0.0, 0.0, 0.8]);
        assert_eq!(texel(3, basalt), &[12.0, 0.05, 0.5, 0.9]);
        let glow = texel(4, basalt);
        assert_eq!(glow[0], 1.0);
        assert!((glow[1] - 0.5f32.powf(2.2)).abs() < 0.01, "{glow:?}");
        let grass = usize::from(LOOKS.id("grass").unwrap());
        assert!((2..LOOK_ROWS).all(|row| texel(row, grass) == [0.0; 4]));
    }
}
