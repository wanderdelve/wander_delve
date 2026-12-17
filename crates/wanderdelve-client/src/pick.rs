//! Asking for a file or folder with the OS's own window. Android has none yet, so there every
//! asking comes to nothing picked.

use std::path::PathBuf;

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
