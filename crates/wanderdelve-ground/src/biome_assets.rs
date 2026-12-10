//! Biomes from packages: each package's `biomes` assets, a definition each, named `<slug>:<id>`.
//! A World package's Land lists the biomes its cells store, by name, in
//! `lands/<land>/biomes.json`: a cell stores a biome as its place in that list. Old-format world
//! files store a biome by the number its metadata gives it.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde_json::{Map, Value};
use wanderdelve_source::PackageSet;
use wanderdelve_source::assets::Assets;
use wanderdelve_source::files::Folder;

use crate::biomes::Biomes;

/// The asset kind biomes are.
pub const KIND: &str = "biomes";

/// The biomes grounds of old-format world files store, once a program says where they are.
static WORLD_FILES: RwLock<Option<Arc<Biomes>>> = RwLock::new(None);

/// From here on, grounds of old-format world files store the biomes numbered among `set`'s
/// packages. A program reading world files says this once, as it starts, with the packages it
/// has installed.
pub fn use_for_world_files(set: &PackageSet) {
    let biomes = biome_assets(set)
        .map(|all| numbered_biomes(&all))
        .unwrap_or_else(|e| {
            eprintln!("couldn't read the packages' biomes: {e}");
            Biomes::default()
        });
    *WORLD_FILES.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(biomes));
}

/// The biomes grounds of old-format world files store: none till a program says where they are.
pub fn world_files() -> Arc<Biomes> {
    let kept = WORLD_FILES.read().unwrap_or_else(|e| e.into_inner());
    kept.clone().unwrap_or_default()
}

/// The fields of a sub-biome that name another biome, to take its ground or clutter.
const BORROWS: [&str; 2] = ["groundAs", "clutterAs"];

/// A biome among a set's packages: its name, the number world files store it by, if it has one,
/// and its definition.
#[derive(Debug, Clone, PartialEq)]
pub struct BiomeAsset {
    pub name: String,
    pub number: Option<usize>,
    pub definition: Value,
}

/// Every biome in `set`'s packages, by package in order of slug. A biome's definition has its
/// metadata's name where it has none of its own, and the biomes its sub-biomes borrow from by
/// their full names.
pub fn biome_assets(set: &PackageSet) -> Result<Vec<BiomeAsset>, String> {
    let mut out = Vec::new();
    for m in set.members() {
        let assets = set.assets(m.slug(), &[KIND]).map_err(|e| e.to_string())?;
        out.extend(package_biomes(m.slug(), &assets)?);
    }
    Ok(out)
}

/// The biomes among package `slug`'s `assets`, as biome_assets gives them.
pub fn package_biomes(slug: &str, assets: &Assets) -> Result<Vec<BiomeAsset>, String> {
    let mut out = Vec::new();
    for (id, asset) in assets.of(KIND) {
        let name = format!("{slug}:{id}");
        let mut definition: Value =
            serde_json::from_slice(&asset.bytes).map_err(|e| format!("{name}: {e}"))?;
        let Some(fields) = definition.as_object_mut() else {
            return Err(format!("{name}: isn't a JSON object"));
        };
        if !fields.contains_key("name") {
            let shown = asset.meta.get("name").cloned().unwrap_or_else(|| id.into());
            fields.insert("name".into(), shown);
        }
        for sub in subs(fields) {
            for field in BORROWS {
                if let Some(Value::String(other)) = sub.get_mut(field)
                    && !other.contains(':')
                {
                    *other = format!("{slug}:{other}");
                }
            }
        }
        let number = asset
            .meta
            .get("number")
            .and_then(Value::as_u64)
            .map(|n| n as usize);
        out.push(BiomeAsset {
            name,
            number,
            definition,
        });
    }
    Ok(out)
}

fn subs(fields: &mut Map<String, Value>) -> impl Iterator<Item = &mut Map<String, Value>> {
    fields
        .get_mut("subBiomes")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
}

/// The table of a Land's biomes: those `palette` names, each numbered by its place in it, `from`
/// being the package a bare name is in. Biomes its sub-biomes borrow from come after, numbered
/// past the palette's. Also the names it lists that aren't among `all`.
pub fn palette_biomes(palette: &[Option<String>], from: &str, all: &[BiomeAsset]) -> (Biomes, Vec<String>) {
    let by_name: HashMap<&str, &BiomeAsset> = all.iter().map(|b| (b.name.as_str(), b)).collect();
    let full = |name: &str| match name.contains(':') {
        true => name.to_string(),
        false => format!("{from}:{name}"),
    };
    let mut chosen: Vec<(usize, &BiomeAsset)> = Vec::new();
    let mut missing = Vec::new();
    for (k, name) in palette.iter().enumerate() {
        let Some(name) = name else { continue };
        match by_name.get(full(name).as_str()) {
            Some(b) => chosen.push((k, b)),
            None => missing.push(name.clone()),
        }
    }
    // The biomes borrowed from, in turn, until none is new.
    let mut next = palette.len();
    let mut k = 0;
    while k < chosen.len() {
        for other in borrowed(&chosen[k].1.definition) {
            if !chosen.iter().any(|(_, b)| b.name == other)
                && let Some(b) = by_name.get(other.as_str())
            {
                chosen.push((next, b));
                next += 1;
            }
        }
        k += 1;
    }
    (table(&chosen), missing)
}

/// A Land's `biomes.json`: the biomes its cells store, by name, each at the place cells store it
/// by; null for a place no biome is at.
#[derive(serde::Deserialize)]
struct LandBiomes {
    biomes: Vec<Option<String>>,
}

/// The table of Land `land`'s biomes, in World package `slug` in `folder`, found among `set`'s
/// packages, and the names it lists that none has. A Land without a `biomes.json` has none.
pub fn land_biomes(
    folder: &Folder,
    set: &PackageSet,
    slug: &str,
    land: &str,
) -> Result<(Biomes, Vec<String>), String> {
    let path = format!("lands/{land}/biomes.json");
    let Some(bytes) = folder.read(&path).map_err(|e| e.to_string())? else {
        return Ok((Biomes::default(), Vec::new()));
    };
    let palette: LandBiomes = serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let all = biome_assets(set)?;
    Ok(palette_biomes(&palette.biomes, slug, &all))
}

/// What package `slug`'s biomes name that `set` hasn't: biomes its sub-biomes borrow from, and
/// objects its scatters place, `<package>:<id>` or `<package>:<collection>/<set>`, a bare name
/// being its own. Each says which biome.
pub fn biome_problems(set: &PackageSet, slug: &str) -> Vec<String> {
    let all = match biome_assets(set) {
        Ok(all) => all,
        Err(e) => return vec![e],
    };
    let mut out = Vec::new();
    let mut objects: HashMap<String, Vec<(String, Option<String>)>> = HashMap::new();
    let mut has_object = |package: &str, name: &str| -> bool {
        let listed = objects.entry(package.to_string()).or_insert_with(|| {
            let Some(m) = set.get(package) else {
                return Vec::new();
            };
            let listed = wanderdelve_source::assets::list(&m.folder, "objects").unwrap_or_default();
            listed
                .into_iter()
                .map(|l| {
                    let field = |f: &str| l.meta.get(f).and_then(Value::as_str).map(str::to_string);
                    let grouped = field("collection")
                        .zip(field("set"))
                        .map(|(c, s)| format!("{c}/{s}"));
                    (l.id, grouped)
                })
                .collect()
        });
        listed
            .iter()
            .any(|(id, grouped)| id == name || grouped.as_deref() == Some(name))
    };
    let prefix = format!("{slug}:");
    for b in all.iter().filter(|b| b.name.starts_with(&prefix)) {
        let file = format!("assets/{KIND}/{}", &b.name[prefix.len()..]);
        for other in borrowed(&b.definition) {
            if !all.iter().any(|a| a.name == other) {
                out.push(format!(
                    "{file}: a sub-biome borrows from {other}, which no package has"
                ));
            }
        }
        let scatters = b.definition["scatters"].as_array().into_iter().flatten();
        for object in scatters.flat_map(|s| s["objects"].as_array().into_iter().flatten()) {
            let Some(object) = object.as_str() else { continue };
            let (package, name) = object.split_once(':').unwrap_or((slug, object));
            if !has_object(package, name) {
                out.push(format!("{file}: a scatter places {object}, which no package has"));
            }
        }
    }
    out
}

/// The table of every biome among `all` with a number, as world files store them; for a number
/// two have, the first.
pub fn numbered_biomes(all: &[BiomeAsset]) -> Biomes {
    let mut chosen: Vec<(usize, &BiomeAsset)> = Vec::new();
    for b in all {
        if let Some(n) = b.number
            && !chosen.iter().any(|(m, _)| *m == n)
        {
            chosen.push((n, b));
        }
    }
    chosen.sort_by_key(|(n, _)| *n);
    table(&chosen)
}

/// The names of the biomes a definition's sub-biomes borrow from.
fn borrowed(definition: &Value) -> Vec<String> {
    let subs = definition["subBiomes"].as_array().into_iter().flatten();
    subs.flat_map(|s| BORROWS.iter().filter_map(|f| s[f].as_str().map(str::to_string)))
        .collect()
}

/// The table of `chosen` biomes, each with its number, the biomes their sub-biomes borrow from
/// named by their numbers there, and left out where they aren't there.
fn table(chosen: &[(usize, &BiomeAsset)]) -> Biomes {
    let numbers: HashMap<&str, usize> = chosen.iter().map(|(n, b)| (b.name.as_str(), *n)).collect();
    let definitions = chosen
        .iter()
        .map(|(n, b)| {
            let mut definition = b.definition.clone();
            if let Some(fields) = definition.as_object_mut() {
                for sub in subs(fields) {
                    for field in BORROWS {
                        match sub
                            .get(field)
                            .and_then(Value::as_str)
                            .and_then(|o| numbers.get(o))
                        {
                            Some(&n) => sub.insert(field.into(), n.into()),
                            None => sub.remove(field),
                        };
                    }
                }
            }
            (*n, definition)
        })
        // A broken definition is left out.
        .filter(|one| Biomes::of(vec![one.clone()]).is_ok())
        .collect();
    Biomes::of(definitions).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_source::files::Folder;

    /// The stock-biomes package, as checked in for tests.
    fn stock_package() -> Biomes {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/stock-biomes");
        let folder = Folder::open(std::path::Path::new(path)).unwrap();
        let assets = Assets::read_kinds(&folder, &[KIND]).unwrap();
        numbered_biomes(&package_biomes("stock-biomes", &assets).unwrap())
    }

    #[test]
    fn the_stock_biomes_package_reads_as_the_built_in_table() {
        let (package, built_in) = (stock_package(), Biomes::stock());
        assert_eq!(package.biomes.len(), built_in.biomes.len());
        assert_eq!(package.first, built_in.first);
        for (ours, theirs) in package.biomes.iter().zip(&built_in.biomes) {
            assert_eq!(
                (ours.number, &ours.name, &ours.tags),
                (theirs.number, &theirs.name, &theirs.tags)
            );
            assert_eq!(ours.water, theirs.water);
            let (mut a, mut b) = (ours.definition.clone(), theirs.definition.clone());
            // Scatters name objects by package now, and the built-in table's biomes have ids.
            for d in [&mut a, &mut b] {
                let fields = d.as_object_mut().unwrap();
                fields.remove("scatters");
                fields.remove("id");
            }
            assert_eq!(a, b, "{}", ours.name);
        }
    }
}
