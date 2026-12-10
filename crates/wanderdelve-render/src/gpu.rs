//! The GPU the renderer draws with.

use anyhow::Context;

/// A GPU's device and queue, and what it is.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// The best GPU there is, with no window, for drawing off the screen.
    pub fn headless() -> anyhow::Result<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .context("no GPU to draw with")?;
        Gpu::on(adapter)
    }

    /// The device on `adapter`.
    pub fn on(adapter: wgpu::Adapter) -> anyhow::Result<Gpu> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("wanderdelve"),
            required_features: timestamps(&adapter),
            ..Default::default()
        }))
        .context("the GPU wouldn't give us a device")?;
        Ok(Gpu {
            adapter,
            device,
            queue,
        })
    }

    /// The GPU's name and how it's reached, such as "Apple M2 (Metal)".
    pub fn name(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
    }
}

/// Timestamps where the GPU takes them, for timing the passes.
pub fn timestamps(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TIMESTAMP_QUERY
}
