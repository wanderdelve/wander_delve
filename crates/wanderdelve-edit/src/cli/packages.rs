//! The commands on packages as a whole: starting one.

use super::Printed;
use crate::packages::{new_package, slug_for};
use anyhow::{Result, anyhow, bail};
use serde_json::json;

pub(super) fn new(dir: &std::path::Path, name: &str, slug: Option<&str>) -> Result<Printed> {
    let name = name.trim();
    let slug = slug.map_or_else(|| slug_for(name), str::to_string);
    if slug.is_empty() {
        bail!("{name:?} has no letters to make a slug from. Give one with --slug.");
    }
    let folder = new_package(dir, &slug, name).map_err(|e| anyhow!(e))?;
    Printed::json(&json!({"slug": slug, "name": name, "folder": folder}))
}
