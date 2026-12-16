//! Something worked out from the Land on another thread, and worked out again once the Land's
//! changed and stayed as it is a moment. What it gave last shows till then.

use crate::loading::Loading;

/// How long the Land stays as it is before it's looked at again, seconds.
pub const SETTLE_S: f64 = 0.4;

/// What was worked out for `K`, the Land as it was and whatever else was asked.
pub struct Checked<K, T> {
    have: Option<(K, Result<T, String>)>,
    waiting: Option<(K, f64)>,
    running: Option<(K, Loading<Result<T, String>>)>,
}

impl<K, T> Default for Checked<K, T> {
    fn default() -> Self {
        Checked {
            have: None,
            waiting: None,
            running: None,
        }
    }
}

impl<K: PartialEq + Clone, T: Send + 'static> Checked<K, T> {
    /// Takes what's been worked out, and where that's not for `key`, has `start` work it out once
    /// `key`'s been the same a while. The first time, it doesn't wait.
    pub fn keep_up(
        &mut self,
        ctx: &egui::Context,
        key: K,
        start: impl FnOnce() -> Loading<Result<T, String>>,
    ) {
        if let Some(done) = self.running.as_ref().and_then(|(_, l)| l.take()) {
            let (of, _) = self.running.take().expect("running");
            self.have = Some((of, done));
        }
        if self.is_for(&key) || self.running.is_some() {
            self.waiting = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        let since = match &self.waiting {
            Some((k, since)) if *k == key => *since,
            _ => now,
        };
        if self.have.is_some() && now - since < SETTLE_S {
            self.waiting = Some((key, since));
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLE_S));
            return;
        }
        self.waiting = None;
        self.running = Some((key, start()));
    }

    /// What was worked out last, or why it couldn't be, for the Land as it is or was.
    pub fn have(&self) -> Option<&Result<T, String>> {
        self.have.as_ref().map(|(_, r)| r)
    }

    /// Whether what it has is for `key`.
    pub fn is_for(&self, key: &K) -> bool {
        self.have.as_ref().is_some_and(|(k, _)| k == key)
    }

    /// Whether it's being worked out now.
    pub fn working(&self) -> bool {
        self.running.is_some()
    }

    /// Forgets it, and what's being worked out.
    pub fn forget(&mut self) {
        *self = Checked::default();
    }
}
