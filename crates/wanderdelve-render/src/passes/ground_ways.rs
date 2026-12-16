//! The roads and worn ground near enough to draw in detail, as the ground's shader reads them,
//! group 3: each kept tile's place in the bins, then those tiles' bins, and their lines.

use std::sync::Arc;

use wgpu::util::DeviceExt;

use crate::Gpu;
use crate::ground::ways::{Binned, Line};

pub struct WayBuffers {
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
    /// The tiles they hold, each by its slot.
    held: Vec<(u32, Arc<Binned>)>,
    slots: u32,
}

/// The table and the lines of these tiles: first an entry a slot, where its bins start, or 0 and 0
/// for none; then the bins, each its first line and how many.
pub fn packed(slots: u32, tiles: &[(u32, Arc<Binned>)]) -> (Vec<[u32; 2]>, Vec<Line>) {
    let mut table = vec![[0u32; 2]; slots as usize];
    let mut lines: Vec<Line> = Vec::new();
    for (slot, tile) in tiles {
        table[*slot as usize] = [table.len() as u32, 1];
        let from = lines.len() as u32;
        table.extend(tile.bins.iter().map(|&[first, count]| [from + first, count]));
        lines.extend(&tile.lines);
    }
    (table, lines)
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    slots: u32,
    tiles: &[(u32, Arc<Binned>)],
) -> wgpu::BindGroup {
    let (table, mut lines) = packed(slots, tiles);
    if lines.is_empty() {
        // A buffer can't be empty.
        lines.push(bytemuck::Zeroable::zeroed());
    }
    let buffer = |label, contents: &[u8]| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage: wgpu::BufferUsages::STORAGE,
        })
    };
    let table = buffer("ground way bins", bytemuck::cast_slice(&table));
    let lines = buffer("ground way lines", bytemuck::cast_slice(&lines));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ground ways"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: table.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: lines.as_entire_binding(),
            },
        ],
    })
}

impl WayBuffers {
    /// For this many slots, with nothing held.
    pub fn new(device: &wgpu::Device, slots: u32) -> WayBuffers {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground ways"),
            entries: &[entry(0), entry(1)],
        });
        WayBuffers {
            group: group(device, &layout, slots, &[]),
            layout,
            held: Vec::new(),
            slots,
        }
    }

    /// Holds these tiles, in order of slot, making the buffers again only when they've changed.
    pub fn hold(&mut self, gpu: &Gpu, tiles: Vec<(u32, Arc<Binned>)>) {
        let same = tiles.len() == self.held.len()
            && tiles
                .iter()
                .zip(&self.held)
                .all(|(a, b)| a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1));
        if !same {
            self.group = group(&gpu.device, &self.layout, self.slots, &tiles);
            self.held = tiles;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_slot_finds_its_own_tiles_bins_and_lines() {
        let line = |v: f32| Line {
            ends: [v; 4],
            about: [0.0; 4],
        };
        let tile = |v: f32, bins| {
            Arc::new(Binned {
                bins,
                lines: vec![line(v), line(v + 1.0)],
            })
        };
        let tiles = [
            (1, tile(10.0, vec![[0, 2], [2, 0]])),
            (3, tile(20.0, vec![[0, 1], [1, 1]])),
        ];
        let (table, lines) = packed(4, &tiles);
        assert_eq!(table[..4], [[0, 0], [4, 1], [0, 0], [6, 1]]);
        let [first, count] = table[table[3][0] as usize + 1];
        assert_eq!((lines[first as usize], count), (line(21.0), 1));
        assert_eq!(table[table[1][0] as usize], [0, 2]);
    }
}
