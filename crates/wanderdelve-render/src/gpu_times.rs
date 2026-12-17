//! How long each pass takes on the GPU, for finding what's slow. Apple's GPUs only take the time at
//! a render pass's start and end, so while it's timing parts the renderer draws each as a render
//! pass of its own, which costs a little more than drawing them as one. They may also copy times
//! out before the last pass has written its end, so a frame's are only copied once it's drawn.
//! The times come back a few frames later, read from a few sets taken in turn; a frame begun with
//! none free isn't timed.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::Gpu;

/// How many frames' times can be on their way back at once.
const SETS: usize = 4;
const FREE: u8 = 0;
/// Its frame is being drawn, or its times copied.
const WAITING: u8 = 1;
/// Its frame's drawn, so its times can be copied.
const DRAWN: u8 = 2;
const MAPPED: u8 = 3;

/// Each pass's time on the GPU, in milliseconds, from the ticks at each one's start and end
/// (`ticks`, two a pass) and the nanoseconds a tick is. A pass starts on its corners while the one
/// before is still filling pixels, so it counts from when those before it ended: the times add up
/// to the frame's, and a pass with nothing to draw takes next to nothing.
pub fn durations(ticks: &[u64], period_ns: f32) -> Vec<f64> {
    let mut done = 0;
    ticks
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[start, end]| {
            let took = end.saturating_sub(start.max(done));
            done = done.max(end);
            took as f64 * f64::from(period_ns) / 1e6
        })
        .collect()
}

/// One frame's times: two timestamps a pass, and the buffers they're copied to and read from.
struct Set {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

impl Set {
    fn is(&self, state: u8) -> bool {
        self.state.load(Ordering::Acquire) == state
    }

    /// Copies its times out and asks for them back.
    fn fetch(&self, gpu: &Gpu) {
        self.state.store(WAITING, Ordering::Release);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.queries, 0..self.queries.count(), &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, self.read.size());
        gpu.queue.submit([encoder.finish()]);
        let state = self.state.clone();
        self.read.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            state.store(if result.is_ok() { MAPPED } else { FREE }, Ordering::Release);
        });
    }

    /// Its ticks, once they're back, leaving it free.
    fn take(&self) -> Vec<u64> {
        let ticks = {
            let mapped = self.read.slice(..).get_mapped_range().expect("mapped");
            let each = mapped.as_chunks::<8>().0.iter();
            each.map(|b| u64::from_le_bytes(*b)).collect()
        };
        self.read.unmap();
        self.state.store(FREE, Ordering::Release);
        ticks
    }
}

/// The passes' timers, a few frames' sets of them.
pub struct GpuTimes {
    names: Vec<&'static str>,
    sets: Vec<Set>,
    period_ns: f32,
    /// The set the frame being drawn writes its times into, if one was free.
    writing: Option<usize>,
    latest: Option<Vec<(&'static str, f64)>>,
}

impl GpuTimes {
    /// Timers for passes `names`, or None where the GPU can't take timestamps.
    pub fn new(gpu: &Gpu, names: Vec<&'static str>) -> Option<GpuTimes> {
        if !gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let count = 2 * names.len() as u32;
        let buffer = |usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass times"),
                size: u64::from(count) * wgpu::QUERY_SIZE as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        let sets = (0..SETS)
            .map(|_| Set {
                queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("pass times"),
                    ty: wgpu::QueryType::Timestamp,
                    count,
                }),
                resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                read: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                state: Arc::new(AtomicU8::new(FREE)),
            })
            .collect();
        Some(GpuTimes {
            names,
            sets,
            period_ns: gpu.queue.get_timestamp_period(),
            writing: None,
            latest: None,
        })
    }

    /// How many passes it times.
    pub fn count(&self) -> usize {
        self.names.len()
    }

    /// Begins a frame, to be timed if a set is free.
    pub fn begin(&mut self) {
        self.writing = self.sets.iter().position(|set| set.is(FREE));
    }

    /// Where pass `n` writes its times, if the frame's timed.
    pub fn writes(&self, n: usize) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.sets[self.writing?].queries,
            beginning_of_pass_write_index: Some(2 * n as u32),
            end_of_pass_write_index: Some(2 * n as u32 + 1),
        })
    }

    /// Once the frame's submitted: copies out the times of frames drawn by now, and takes in any
    /// that have come back.
    pub fn submitted(&mut self, gpu: &Gpu) {
        if let Some(n) = self.writing.take() {
            let state = self.sets[n].state.clone();
            state.store(WAITING, Ordering::Release);
            gpu.queue
                .on_submitted_work_done(move || state.store(DRAWN, Ordering::Release));
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        for set in &self.sets {
            if set.is(DRAWN) {
                set.fetch(gpu);
            } else if set.is(MAPPED) {
                let ms = durations(&set.take(), self.period_ns);
                self.latest = Some(self.names.iter().copied().zip(ms).collect());
            }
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
        // A pass begun while the last was drawing counts from the last's end, and one done before
        // it counts as nothing.
        let ms = super::durations(&[0, 2_000_000, 500_000, 3_000_000, 600_000, 2_500_000], 1.0);
        assert_eq!(ms, vec![2.0, 1.0, 0.0]);
        // A clock that went backwards counts as nothing.
        assert_eq!(super::durations(&[10, 5], 1.0), vec![0.0]);
    }
}
