//! Built objects: their definitions, from assets packages such as stock-objects and stock-trees
//! (`recipe.rs`), the primitives they're made of (`primitives.rs`) and their meshes (`build.rs`).

pub mod build;
pub mod primitives;
pub mod recipe;

use std::collections::HashMap;

use recipe::Recipe;
use wanderdelve_source::package::Package;

/// The object definitions a package has, by id, placed as `built:<id>`.
pub fn recipes(package: &Package) -> anyhow::Result<HashMap<String, Recipe>> {
    package
        .assets
        .of("objects")
        .map(|(id, asset)| {
            let recipe = Recipe::parse(&asset.bytes)
                .map_err(|e| anyhow::anyhow!("{}: object {id}: {e}", package.manifest.slug))?;
            Ok((id.to_string(), recipe))
        })
        .collect()
}

#[cfg(test)]
mod tests;
