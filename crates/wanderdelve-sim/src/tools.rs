//! The command-line tools, each a function of its arguments and where it writes, so tests can
//! run them: nothing in the game server runs them.

pub mod balance;
pub mod botsim;
pub mod combatcompare;
pub mod fight;
pub mod sweep;

use std::io::Write;

use crate::sim::Spread;
use crate::table::Table;

/// A list like 1,2,3 of whole numbers over 0, or none from "".
pub(crate) fn numbers(list: &str) -> Result<Vec<i64>, String> {
    if list.is_empty() {
        return Ok(Vec::new());
    }
    list.split(',')
        .map(|part| match part.trim().parse::<i64>() {
            Ok(n) if n >= 1 => Ok(n),
            _ => Err(format!("{part:?} isn't a whole number over 0")),
        })
        .collect()
}

/// A spread as a table row: its name, median, p10, p90 and worst as format has them, and any
/// rule after.
pub(crate) fn spread_row(t: &mut Table, name: &str, sp: Spread, format: fn(f64) -> String, rule: &[&str]) {
    let mut cells = vec![name.to_string()];
    cells.extend([sp.median, sp.p10, sp.p90, sp.worst].map(format));
    cells.extend(rule.iter().map(|r| r.to_string()));
    t.row(cells);
}

/// Writes, turning a failed write into the tools' errors.
pub(crate) fn put(out: &mut dyn Write, text: &str) -> Result<(), String> {
    out.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

pub(crate) fn print(t: &Table, out: &mut dyn Write) -> Result<(), String> {
    t.print(out).map_err(|e| e.to_string())
}

/// Splits class/spec, where the class's id can have a slash of its own (stock-gameplay:warrior): it's a
/// class alone when the world has a class by that whole id.
pub(crate) fn class_and_spec(w: &wanderdelve_world::World, both: &str) -> (String, String) {
    match both.rfind('/') {
        Some(i) if !w.classes.iter().any(|c| c.id == both) => {
            (both[..i].to_string(), both[i + 1..].to_string())
        }
        _ => (both.to_string(), String::new()),
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh folder for a test.
    pub fn temp_dir() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("wanderdelve-tools-{}-{n}", std::process::id()));
        // A run long gone with the same process id may have left it behind.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        dir
    }

    /// The test world's folder.
    pub fn world() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/world")
    }

    /// Writes a file in a fresh folder, WORLD in it the test world's folder.
    pub fn file(name: &str, body: &str) -> String {
        let path = temp_dir().join(name);
        std::fs::write(&path, body.replace("WORLD", &world().to_string_lossy())).expect("a file");
        path.to_string_lossy().into_owned()
    }

    /// A tool's run: its arguments, and where it writes out and errs.
    pub type Tool = fn(&[String], &mut dyn std::io::Write, &mut dyn std::io::Write) -> Result<(), String>;

    /// Runs a tool on its arguments, giving what it wrote out and to errs.
    pub fn run(tool: Tool, args: &[&str]) -> (Result<(), String>, String, String) {
        let mut argv = vec!["tool".to_string()];
        argv.extend(args.iter().map(|a| a.to_string()));
        let (mut out, mut errs) = (Vec::new(), Vec::new());
        let r = tool(&argv, &mut out, &mut errs);
        (
            r,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&errs).into_owned(),
        )
    }
}
