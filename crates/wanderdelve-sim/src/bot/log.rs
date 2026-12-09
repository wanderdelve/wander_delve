//! The bot's log: info and warnings always, verbose lines (what's sent and heard) at verbosity 1,
//! and debug lines (every moved message) at 2.

use std::io::Write;

pub struct Log {
    pub verbosity: u8,
    out: Box<dyn Write + Send>,
}

impl Log {
    pub fn new(out: Box<dyn Write + Send>, verbosity: u8) -> Log {
        Log { verbosity, out }
    }

    /// A log that writes nothing.
    pub fn discard() -> Log {
        Log::new(Box::new(std::io::sink()), 0)
    }

    pub fn info(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
    }

    pub fn warn(&mut self, line: &str) {
        let _ = writeln!(self.out, "WARN: {line}");
    }

    pub fn verbose(&mut self, line: impl FnOnce() -> String) {
        if self.verbosity >= 1 {
            let _ = writeln!(self.out, "{}", line());
        }
    }

    pub fn debug(&mut self, line: impl FnOnce() -> String) {
        if self.verbosity >= 2 {
            let _ = writeln!(self.out, "{}", line());
        }
    }
}
