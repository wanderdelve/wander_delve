//! What went wrong the last time the app ran, written down as it happens and shown the next time
//! it opens, for a machine where nobody sees the terminal.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use wanderdelve_client::{Folders, Nav, Screen, Shared, theme};

/// How much of the log's end goes with a crash shown on screen.
const TAIL: usize = 60_000;
/// How many of the newest logs a shared zip holds.
const LOGS_SHARED: usize = 3;

/// Where crashes are written down, in the app's root folder.
#[derive(Debug, Clone)]
pub struct Crashes {
    /// What panicked.
    said: PathBuf,
    /// There while the app's in front, so one left behind means it stopped without a word.
    running: PathBuf,
    logs: PathBuf,
}

impl Crashes {
    pub fn of(folders: &Folders) -> Crashes {
        Crashes {
            said: folders.root().join("crashed.txt"),
            running: folders.root().join("running"),
            logs: folders.logs(),
        }
    }

    /// Writes down every panic from here on, besides what's done with them already.
    pub fn write_down_panics(&self) {
        let said = self.said.clone();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            let thread = std::thread::current();
            // With each step's address, since a phone's app has no names in it.
            let trace = std::backtrace::Backtrace::force_capture();
            write_down(
                &said,
                &format!(
                    "{} on thread {:?}: {panic}\nloaded_at is at {:#x}\n{trace:#}",
                    crate::BUILD,
                    thread.name().unwrap_or("unnamed"),
                    loaded_at as fn() -> u32 as usize,
                ),
            );
            before(panic);
        }));
    }

    /// Notes whether the app's in front, where it should only stop when it's told to.
    pub fn in_front(&self, front: bool) {
        let noted = if front {
            std::fs::write(&self.running, "")
        } else {
            std::fs::remove_file(&self.running)
        };
        if let Err(e) = noted {
            tracing::debug!("couldn't note whether the app's in front: {e}");
        }
    }

    /// What went wrong the last time, if anything did, forgetting it.
    pub fn take_last(&self) -> Option<String> {
        let said = std::fs::read_to_string(&self.said).ok();
        let cut_off = self.running.exists();
        let _ = std::fs::remove_file(&self.said);
        let _ = std::fs::remove_file(&self.running);
        match (said, cut_off) {
            (None, false) => None,
            (Some(said), _) => Some(format!("{said}\n\nThe end of the log:\n{}", self.log())),
            (None, true) => Some(format!(
                "It stopped without saying why. The end of the log:\n{}",
                self.log()
            )),
        }
    }

    /// A zip of the newest logs, whole, with `note` as a file of its own if there is one: what's
    /// shared from a phone, which is too much to paste.
    pub fn zipped(&self, note: Option<(&str, &str)>) -> Vec<u8> {
        use zip::write::SimpleFileOptions;
        let mut logs: Vec<PathBuf> = std::fs::read_dir(&self.logs)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        logs.sort();
        let newest = logs.iter().rev().take(LOGS_SHARED);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut add = |name: &str, bytes: &[u8]| -> zip::result::ZipResult<()> {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(bytes)?;
            Ok(())
        };
        let mut written = note.map_or(Ok(()), |(name, text)| add(name, text.as_bytes()));
        for path in newest {
            let name = path
                .file_name()
                .map_or_else(Default::default, |n| n.to_string_lossy());
            if let Ok(bytes) = std::fs::read(path) {
                written = written.and_then(|()| add(&name, &bytes));
            }
        }
        if let Err(e) = written {
            tracing::warn!("couldn't zip the logs: {e}");
        }
        zip.finish().map(|c| c.into_inner()).unwrap_or_default()
    }

    /// The end of the newest log.
    pub fn log(&self) -> String {
        newest(&self.logs)
            .and_then(|path| std::fs::read(path).ok())
            .map(|bytes| tail(&bytes, TAIL))
            .unwrap_or_default()
    }
}

/// Does nothing but be somewhere: where it is in a run, against where it is in the names kept beside
/// an app without them, says what each address in a crash is (`bin/android-names`).
#[inline(never)]
fn loaded_at() -> u32 {
    std::hint::black_box(0x57444c41)
}

/// Adds `text` to the file at `to`, as well as it can.
fn write_down(to: &Path, text: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(to) {
        let _ = writeln!(file, "{text}");
    }
}

/// The last file in `folder` by name, as each day's log is named for its day.
fn newest(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .max()
}

/// The last `most` bytes of `bytes` as text, from the start of a line.
fn tail(bytes: &[u8], most: usize) -> String {
    if bytes.len() <= most {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let end = &bytes[bytes.len() - most..];
    let line = end.iter().position(|b| *b == b'\n').map_or(0, |at| at + 1);
    String::from_utf8_lossy(&end[line..]).into_owned()
}

/// Shows what went wrong the last time.
pub struct Crashed {
    text: String,
    /// What sends the text to someone.
    share: Box<dyn Fn(&str)>,
}

impl Crashed {
    pub fn new(text: String, share: Box<dyn Fn(&str)>) -> Crashed {
        Crashed { text, share }
    }
}

impl Screen for Crashed {
    fn title(&self) -> &str {
        "It stopped last time"
    }

    fn ui(&mut self, ui: &mut egui::Ui, _shared: &mut Shared) -> Nav {
        if theme::primary_button(ui, "Share", true).clicked() {
            (self.share)(&self.text);
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(egui::RichText::new(&self.text).monospace().small());
        });
        Nav::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crashes() -> (tempfile::TempDir, Crashes) {
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders::at(dir.path());
        folders.create().unwrap();
        std::fs::write(folders.logs().join("wanderdelve.2026-12-16.log"), "yesterday\n").unwrap();
        std::fs::write(folders.logs().join("wanderdelve.2026-12-17.log"), "today\n").unwrap();
        (dir, Crashes::of(&folders))
    }

    #[test]
    fn nothing_is_told_of_a_run_that_went_away_in_the_background() {
        let (_dir, crashes) = crashes();
        crashes.in_front(true);
        crashes.in_front(false);
        assert_eq!(crashes.take_last(), None);
    }

    #[test]
    fn a_run_cut_off_in_front_is_told_once_with_the_newest_log() {
        let (_dir, crashes) = crashes();
        crashes.in_front(true);
        let told = crashes.take_last().unwrap();
        assert!(
            told.contains("without saying why") && told.contains("today"),
            "{told}"
        );
        assert!(!told.contains("yesterday"));
        assert_eq!(crashes.take_last(), None);
    }

    #[test]
    fn what_a_panic_said_is_told() {
        let (_dir, crashes) = crashes();
        write_down(&crashes.said, "the GPU went away");
        let told = crashes.take_last().unwrap();
        assert!(told.starts_with("the GPU went away"), "{told}");
        assert!(told.contains("today"));
    }

    #[test]
    fn the_newest_logs_zip_whole_with_a_note() {
        use std::io::Read as _;
        let (dir, crashes) = crashes();
        let logs = Folders::at(dir.path()).logs();
        for day in 10..14 {
            std::fs::write(logs.join(format!("wanderdelve.2026-12-{day}.log")), "older\n").unwrap();
        }
        let bytes = crashes.zipped(Some(("what-went-wrong.txt", "the GPU went away")));
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "wanderdelve.2026-12-13.log",
                "wanderdelve.2026-12-16.log",
                "wanderdelve.2026-12-17.log",
                "what-went-wrong.txt"
            ]
        );
        let mut today = String::new();
        zip.by_name("wanderdelve.2026-12-17.log")
            .unwrap()
            .read_to_string(&mut today)
            .unwrap();
        assert_eq!(today, "today\n");
    }

    #[test]
    fn a_long_logs_end_starts_at_a_line() {
        assert_eq!(tail(b"one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail(b"one\n", 8), "one\n");
    }

    #[test]
    fn sharing_sends_what_went_wrong() {
        use egui_kittest::kittest::Queryable as _;
        let (dir, _) = crashes();
        let sent = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let kept = sent.clone();
        let screen = Crashed::new(
            "the GPU went away".into(),
            Box::new(move |text| *kept.borrow_mut() = text.into()),
        );
        let shared = Shared::new(Folders::at(dir.path()), Default::default());
        let mut harness = wanderdelve_client::testing::harness(wanderdelve_client::App::new(screen, shared));
        harness.get_by_label("Share").click();
        harness.run();
        assert_eq!(*sent.borrow(), "the GPU went away");
    }
}
