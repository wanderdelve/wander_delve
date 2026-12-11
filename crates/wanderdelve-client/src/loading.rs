//! Work done off the UI thread, so a slow read never freezes a screen.

use std::sync::{Arc, Mutex};

/// Something being worked out on another thread. The screen asks each frame whether it's done;
/// the thread asks for a frame when it is.
#[derive(Debug)]
pub struct Loading<T> {
    slot: Arc<Mutex<Option<T>>>,
}

impl<T: Send + 'static> Loading<T> {
    /// Starts `work` on another thread.
    pub fn start(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Self {
        let slot = Arc::new(Mutex::new(None));
        let filled = slot.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let done = work();
            *filled.lock().unwrap_or_else(|e| e.into_inner()) = Some(done);
            ctx.request_repaint();
        });
        Loading { slot }
    }

    /// Work already done, giving `done`.
    pub fn done(done: T) -> Self {
        Loading {
            slot: Arc::new(Mutex::new(Some(done))),
        }
    }

    /// What the work gave, once it's done. It's given once.
    pub fn take(&self) -> Option<T> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// Something read off the UI thread once, then kept till it's forgotten.
#[derive(Debug)]
pub struct Fetched<T> {
    loading: Option<Loading<T>>,
    have: Option<T>,
}

impl<T> Default for Fetched<T> {
    fn default() -> Self {
        Fetched {
            loading: None,
            have: None,
        }
    }
}

impl<T: Send + 'static> Fetched<T> {
    /// What it has, starting `work` on another thread if it has nothing and isn't reading yet.
    pub fn get(&mut self, ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Option<&T> {
        if let Some(done) = self.loading.as_ref().and_then(Loading::take) {
            self.have = Some(done);
            self.loading = None;
        }
        if self.have.is_none() && self.loading.is_none() {
            self.loading = Some(Loading::start(ctx, work));
        }
        self.have.as_ref()
    }

    /// Forgets it, so it's read again when next asked for; what's being read now is dropped.
    pub fn forget(&mut self) {
        *self = Fetched::default();
    }
}
