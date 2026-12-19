//! Asking for a file or folder with the OS's own window. A phone's is another app's, over this
//! one, so it's asked through `Files`, and what's picked comes later.

use std::path::{Path, PathBuf};

use crate::Shared;
use crate::loading::Loading;

/// Picks files with a window that can't be waited on, and gives them to other apps.
pub trait Files: Send + Sync {
    /// Shows the window, and gives copies of what's picked once it closes: none if nothing was.
    /// `many` lets more than one be picked. It waits, so it's called on a thread of its own.
    fn pick(&self, many: bool) -> Result<Vec<PathBuf>, String>;

    /// Keeps a copy of the zip at `path` where the phone's owner can get at it, called as it is
    /// there, and offers to send it on. It copies, so it's called on a thread of its own.
    fn give(&self, path: &Path) -> Result<(), String>;
}

/// Files being picked.
pub type Picking = Loading<Result<Vec<PathBuf>, String>>;

/// Asks for a file there is, of `kind`.
pub fn one(ctx: &egui::Context, shared: &Shared, title: &str, kind: Kind) -> Picking {
    if let Some(files) = shared.files.clone() {
        return Loading::start(ctx, move || files.pick(false));
    }
    Loading::done(Ok(file(title, kind).into_iter().collect()))
}

/// Asks for files there are, of `kind`.
pub fn files(ctx: &egui::Context, shared: &Shared, title: &str, kind: Kind) -> Picking {
    if let Some(files) = shared.files.clone() {
        return Loading::start(ctx, move || files.pick(true));
    }
    Loading::done(Ok(files_now(title, kind)))
}

#[cfg(not(target_os = "android"))]
fn files_now(title: &str, (called, endings): Kind) -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(called, endings)
        .pick_files()
        .unwrap_or_default()
}

#[cfg(target_os = "android")]
fn files_now(title: &str, _kind: Kind) -> Vec<PathBuf> {
    cant(title).into_iter().collect()
}

/// A kind of file: what it's called, and the endings its names have.
pub type Kind<'a> = (&'a str, &'a [&'a str]);

/// A file there is, of `kind`, if one's picked.
#[cfg(not(target_os = "android"))]
pub fn file(title: &str, (called, endings): Kind) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(called, endings)
        .pick_file()
}

/// Where to write a file of `kind`, named `name` unless another's given, if somewhere's picked.
#[cfg(not(target_os = "android"))]
pub fn place_for(title: &str, (called, endings): Kind, name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(called, endings)
        .set_file_name(name)
        .save_file()
}

/// A folder there is, if one's picked.
#[cfg(not(target_os = "android"))]
pub fn folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

#[cfg(target_os = "android")]
pub fn file(title: &str, _kind: Kind) -> Option<PathBuf> {
    cant(title)
}

#[cfg(target_os = "android")]
pub fn place_for(title: &str, _kind: Kind, _name: &str) -> Option<PathBuf> {
    cant(title)
}

#[cfg(target_os = "android")]
pub fn folder(title: &str) -> Option<PathBuf> {
    cant(title)
}

#[cfg(target_os = "android")]
fn cant(title: &str) -> Option<PathBuf> {
    tracing::warn!("no way to pick a file here yet: {title}");
    None
}
