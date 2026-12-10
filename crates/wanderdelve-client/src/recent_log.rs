//! The app's recent warnings and errors, kept for problem reports to carry. The app's logging
//! writes them here as it writes them to its log file.

use std::collections::VecDeque;
use std::sync::Mutex;

/// The most lines kept.
pub const KEPT: usize = 50;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Keeps each line of `text`, dropping the oldest past [`KEPT`].
pub fn keep(text: &str) {
    let Ok(mut lines) = LINES.lock() else { return };
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if lines.len() == KEPT {
            lines.pop_front();
        }
        lines.push_back(line.to_string());
    }
}

/// The lines kept, oldest first, a line each.
pub fn recent() -> String {
    LINES
        .lock()
        .map(|l| Vec::from(l.clone()).join("\n"))
        .unwrap_or_default()
}

/// Something logging writes an event to, that keeps its lines once it's dropped. Logging makes
/// one an event.
#[derive(Default)]
pub struct Keeper(Vec<u8>);

impl std::io::Write for Keeper {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        keep(&String::from_utf8_lossy(&self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_last_lines_written_are_kept() {
        for i in 0..KEPT + 5 {
            writeln!(Keeper::default(), "WARN line {i}").unwrap();
        }
        Keeper::default().write_all(b"\n  \nERROR last one\n").unwrap();
        let recent = recent();
        let lines: Vec<&str> = recent.lines().collect();
        assert_eq!(lines.len(), KEPT);
        assert_eq!(lines.last(), Some(&"ERROR last one"));
        assert_eq!(lines[0], "WARN line 6");
    }
}
