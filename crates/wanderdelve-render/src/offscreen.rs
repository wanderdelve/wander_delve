//! Drawing into a picture rather than a window, for screenshots and tests.

use crate::Gpu;
use crate::renderer::COLOR_FORMAT;

/// A picture `width` by `height` the renderer draws into, read back as an image.
pub struct Offscreen {
    pub width: u32,
    pub height: u32,
    pub texture: wgpu::Texture,
}

impl Offscreen {
    pub fn new(gpu: &Gpu, width: u32, height: u32) -> Offscreen {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Offscreen {
            width,
            height,
            texture,
        }
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.texture.create_view(&Default::default())
    }

    /// What's been drawn, waiting for the GPU to finish.
    pub fn read(&self, gpu: &Gpu) -> image::RgbaImage {
        read_texture(gpu, &self.texture)
    }
}

/// What's been drawn into `texture`, which can be copied from, waiting for the GPU to finish.
pub fn read_texture(gpu: &Gpu, texture: &wgpu::Texture) -> image::RgbaImage {
    let (width, height) = (texture.width(), texture.height());
    let row = width * 4;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| {
        result.expect("the GPU gives back what it drew");
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes drawing");
    let mapped = slice.get_mapped_range().expect("the readback is mapped");
    let mut pixels = Vec::with_capacity((row * height) as usize);
    for line in mapped.chunks(padded as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    image::RgbaImage::from_raw(width, height, pixels).expect("a whole picture")
}
