//! How long each pass takes on the GPU, for finding what's slow. Apple's GPUs only take the time at
//! a render pass's start and end, so while it's timing the renderer draws each of its passes as a
//! render pass of its own, which costs a little more than drawing them as one. The times come back
//! a frame or two later, read from a few buffers taken in turn.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::Gpu;

/// How many frames' times can be on their way back at once.
const READS: usize = 3;
const FREE: u8 = 0;
const WAITING: u8 = 1;
const MAPPED: u8 = 2;

/// Each pass's time on the GPU, in milliseconds, from the ticks at each one's start and end
/// (`ticks`, two a pass) and the nanoseconds a tick is.
pub fn durations(ticks: &[u64], period_ns: f32) -> Vec<f64> {
    ticks
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[start, end]| end.saturating_sub(*start) as f64 * f64::from(period_ns) / 1e6)
        .collect()
}

struct Read {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

/// The passes' timers: a query set with two timestamps a pass, and the buffers they're read from.
pub struct GpuTimes {
    names: Vec<&'static str>,
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    reads: Vec<Read>,
    period_ns: f32,
    /// The read the frame being drawn copies its times into, if one was free.
    copying: Option<usize>,
    latest: Option<Vec<(&'static str, f64)>>,
}

impl GpuTimes {
    /// Timers for passes `names`, or None where the GPU can't take timestamps.
    pub fn new(gpu: &Gpu, names: Vec<&'static str>) -> Option<GpuTimes> {
        if !gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let count = 2 * names.len() as u32;
        let size = u64::from(count) * wgpu::QUERY_SIZE as u64;
        let queries = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("pass times"),
            ty: wgpu::QueryType::Timestamp,
            count,
        });
        let resolve = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pass times"),
            size,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let reads = (0..READS)
            .map(|_| Read {
                buffer: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("pass times read"),
                    size,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
            })
            .collect();
        Some(GpuTimes {
            names,
            queries,
            resolve,
            reads,
            period_ns: gpu.queue.get_timestamp_period(),
            copying: None,
            latest: None,
        })
    }

    /// Where pass `n` writes its times.
    pub fn writes(&self, n: usize) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(2 * n as u32),
            end_of_pass_write_index: Some(2 * n as u32 + 1),
        }
    }

    /// Copies the frame's times out after its passes, into a read that's free, if one is.
    pub fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let count = 2 * self.names.len() as u32;
        encoder.resolve_query_set(&self.queries, 0..count, &self.resolve, 0);
        self.copying = self
            .reads
            .iter()
            .position(|read| read.state.load(Ordering::Acquire) == FREE);
        if let Some(n) = self.copying {
            let read = &self.reads[n];
            encoder.copy_buffer_to_buffer(&self.resolve, 0, &read.buffer, 0, read.buffer.size());
        }
    }

    /// Once the frame's submitted, asks for its times back, and takes in any that have come.
    pub fn submitted(&mut self, gpu: &Gpu) {
        if let Some(n) = self.copying.take() {
            let state = self.reads[n].state.clone();
            state.store(WAITING, Ordering::Release);
            self.reads[n]
                .buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    state.store(if result.is_ok() { MAPPED } else { FREE }, Ordering::Release);
                });
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        for read in &self.reads {
            if read.state.load(Ordering::Acquire) != MAPPED {
                continue;
            }
            let ticks: Vec<u64> = {
                let mapped = read.buffer.slice(..).get_mapped_range().expect("mapped");
                mapped
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|b| u64::from_le_bytes(*b))
                    .collect()
            };
            read.buffer.unmap();
            read.state.store(FREE, Ordering::Release);
            let ms = durations(&ticks, self.period_ns);
            self.latest = Some(self.names.iter().copied().zip(ms).collect());
        }
    }

    /// The last frame's times that came back, each pass's by name, once.
    pub fn take(&mut self) -> Option<Vec<(&'static str, f64)>> {
        self.latest.take()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pass_lasts_from_its_start_tick_to_its_end_tick() {
        // Two passes, ticks of 41.67 ns, as Apple's GPUs count.
        let ms = super::durations(&[1_000, 25_000, 25_000, 1_225_000], 41.666);
        assert!(
            (ms[0] - 1.0).abs() < 0.01 && (ms[1] - 50.0).abs() < 0.01,
            "{ms:?}"
        );
        // A clock that went backwards counts as nothing.
        assert_eq!(super::durations(&[10, 5], 1.0), vec![0.0]);
    }
}
