//! The GPU the renderer draws with.

use std::path::{Path, PathBuf};

use anyhow::Context;

/// Makes a pipeline cache on a device from what an earlier one saved, if anything.
pub type MakeCache = fn(&wgpu::Device, Option<&[u8]>) -> wgpu::PipelineCache;

/// A GPU's device and queue, and what it is. A clone is the same GPU, for another thread.
#[derive(Clone)]
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The pipelines built, kept to build them faster next time, and the file they're kept in.
    pub pipelines: Option<(wgpu::PipelineCache, PathBuf)>,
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
            pipelines: None,
        })
    }

    /// Keeps the pipelines built from now on, starting from those kept in a file in `folder`
    /// named for the GPU and its driver, where the device keeps them: Vulkan's do. A phone's GPU
    /// takes seconds to build them afresh. `make` makes the cache from what the file holds,
    /// which only code allowed to vouch for the file can do.
    pub fn keep_pipelines_in(&mut self, folder: &Path, make: MakeCache) {
        if !self.device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return;
        }
        let Some(key) = wgpu::util::pipeline_cache_key(&self.adapter.get_info()) else {
            return;
        };
        let file = folder.join(key);
        let kept = std::fs::read(&file).ok();
        tracing::info!(
            kept = kept.as_ref().map_or(0, Vec::len),
            "keeping the GPU's pipelines"
        );
        self.pipelines = Some((make(&self.device, kept.as_deref()), file));
    }

    /// The cache the pipelines built are kept in, if they are.
    pub fn pipeline_cache(&self) -> Option<&wgpu::PipelineCache> {
        self.pipelines.as_ref().map(|(cache, _)| cache)
    }

    /// Saves the pipelines built so far, for the next time the app runs.
    pub fn save_pipelines(&self) {
        let Some((cache, file)) = &self.pipelines else {
            return;
        };
        let Some(data) = cache.get_data() else {
            return;
        };
        // Its own part file, as two threads may save at once.
        static SAVES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let part = file.with_extension(format!("part{n}"));
        if let Err(e) = std::fs::write(&part, &data).and_then(|()| std::fs::rename(&part, file)) {
            tracing::warn!("couldn't keep the GPU's pipelines: {e}");
        }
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

/// What to ask of `adapter`: timestamps, and keeping pipelines, where it can.
pub fn features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & (wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::PIPELINE_CACHE)
}
