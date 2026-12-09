//! The bot's log: info and warnings always, verbose lines (what's sent and heard) at verbosity 1,
//! and debug lines (every moved message) at 2.

use std::io::Write;
use std::sync::{Arc, Mutex};

/// A log, which copies share: a sim's runs log to the one it's given.
#[derive(Clone)]
pub struct Log {
    pub verbosity: u8,
    out: Arc<Mutex<Box<dyn Write + Send>>>,
}

impl Log {
    pub fn new(out: Box<dyn Write + Send>, verbosity: u8) -> Log {
        Log {
            verbosity,
            out: Arc::new(Mutex::new(out)),
        }
    }

    fn line(&self, line: &str) {
        if let Ok(mut out) = self.out.lock() {
            let _ = writeln!(out, "{line}");
        }
    }

    /// A log that writes nothing.
    pub fn discard() -> Log {
        Log::new(Box::new(std::io::sink()), 0)
    }

    pub fn info(&mut self, line: &str) {
        self.line(line);
    }

    pub fn warn(&mut self, line: &str) {
        self.line(&format!("WARN: {line}"));
    }

    pub fn verbose(&mut self, line: impl FnOnce() -> String) {
        if self.verbosity >= 1 {
            self.line(&line());
        }
    }

    pub fn debug(&mut self, line: impl FnOnce() -> String) {
        if self.verbosity >= 2 {
            self.line(&line());
        }
    }
}
