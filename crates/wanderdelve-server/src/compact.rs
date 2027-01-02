//! The compactor: checks a package's source as fully as the game can, and builds its release only
//! when nothing's wrong, giving back every problem found, each saying where.
//!
//! It reads the source strictly (`Package::read`), builds the release, then loads the package as
//! the game would, among the newest installed packages it depends on: a World's every record kind,
//! every Land's ground, plate by plate, and its dungeons (`dungeons.rs`). What the game's loaders skip as they read, they warn of
//! (`tracing::warn!`), naming the file; the compactor gathers those warnings as its problems. Then
//! it checks that what each record names is there, by the schemas' `x-refers` marks
//! (`wanderdelve_world::references`): a quest's giver, a loot table's items, a spawn's creature.
//! An icon is checked apart, since a bare icon name is any package's (`wanderdelve_source::icons`),
//! and a body against the models it's drawn from (`wanderdelve_models::offers`).

mod dungeons;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wanderdelve_ground::biome_assets::BiomeAsset;

use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, SubscriberExt};
use wanderdelve_source::{Package, PackageSet, release};

/// What the compactor found: the release, where nothing was wrong, and every problem.
pub struct Compacted {
    pub release: Option<release::Release>,
    pub problems: Vec<String>,
}

/// Checks the package source at `source`, among the installed packages in `packages` it needs,
/// the newest of each that meets what's needed of it, and builds its release if there are no problems.
pub fn compact(source: &Path, packages: &Path) -> Compacted {
    let failed = |problem: String| Compacted {
        release: None,
        problems: vec![problem],
    };
    let package = match Package::read(source) {
        Ok(package) => package,
        Err(e) => return failed(e.to_string()),
    };
    let built = match release::build(source) {
        Ok(built) => built,
        Err(e) => return failed(e.to_string()),
    };
    // Releases among the packages that don't read, such as old ones, are warned of and skipped
    // as the game skips them, and aren't the package's problems.
    let set = set_with(source, packages, &package.manifest);
    let mispinned = mispinned(&package.manifest, packages);
    let mut problems = gathered(|problems| match set {
        Ok(set) => load(Arc::new(set), &package, problems),
        Err(e) => problems.push(e),
    });
    problems.extend(mispinned);
    Compacted {
        release: problems.is_empty().then_some(built),
        problems,
    }
}

/// Loads the package as the game would, among `set`, adding to `problems` what stops it loading.
fn load(set: Arc<PackageSet>, package: &Package, problems: &mut Vec<String>) {
    let slug = &package.manifest.slug;
    let biomes = wanderdelve_ground::biome_assets::biome_assets(&set).unwrap_or_else(|e| {
        problems.push(format!("biomes: {e}"));
        Vec::new()
    });
    problems.extend(wanderdelve_ground::biome_assets::biome_problems(
        &set, slug, &biomes,
    ));
    problems.extend(undeclared(package, &set));
    problems.extend(unoffered(package, &set));
    problems.extend(unfit_colorations(package, &set));
    problems.extend(unknown_icons(package, &set));
    if !package.is_world() {
        problems.extend(changes(package));
    }
    // Any package is read as a World of its own would be, to check what it names.
    let checks = match package.is_world() {
        true => Checks::Whole,
        false => Checks::Alone,
    };
    let world_source = match wanderdelve_world::World::read_package(set.clone(), slug) {
        Ok(world) => {
            if checks == Checks::Whole {
                problems.extend(playable(&world));
            }
            problems.extend(references(&world, package, checks));
            problems.extend(dungeons::problems(&world, package));
            Ok(world.source)
        }
        Err(e) => Err(e.to_string()),
    };
    if package.lands.is_empty() {
        return problems.extend(world_source.err());
    }
    // A World that didn't read is said so, and its Lands' ground is checked all the same.
    let source = match world_source.or_else(|e| {
        problems.push(e);
        wanderdelve_world::source::Source::package(set.clone(), slug)
            .map(Arc::new)
            .map_err(|e| e.to_string())
    }) {
        Ok(source) => source,
        Err(e) => return problems.push(e),
    };
    for (key, land) in &package.lands {
        problems.extend(unknown_biomes(&set, &biomes, slug, key));
        let ground = wanderdelve_ground::Ground::of(source.clone(), key);
        problems.extend(unknown_objects(&ground, key, land));
        problems.extend(unknown_flags(&source, slug, key, land));
        if let Err(e) = ground.platters() {
            problems.push(format!("lands/{key}: {e}"));
        }
        for (cx, cz) in land.ground.chunks() {
            let (cx, cz) = (i64::from(cx), i64::from(cz));
            let checked = ground
                .plate_slabs(cx, cz)
                .and_then(|_| ground.plate_structures(cx, cz));
            if let Err(e) = checked {
                problems.push(format!("lands/{key}/ground/{cx}_{cz}: {e}"));
            }
        }
    }
}

/// The objects Land `key`'s placements and caves name that aren't in the set, each saying how
/// many name it and where the first is.
fn unknown_objects(
    ground: &wanderdelve_ground::Ground,
    key: &str,
    land: &wanderdelve_source::land::Land,
) -> Vec<String> {
    let mut named: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    let mut name = |kind: &str, at: String| {
        named.entry(kind.to_string()).or_insert((0, at)).0 += 1;
    };
    for p in land.placements.all() {
        name(&p.kind, format!("lands/{key}/placements, at {:?}", p.at));
    }
    for net in land.caves.nets() {
        for p in land
            .caves
            .get(net)
            .map(|c| c.objects.as_slice())
            .unwrap_or_default()
        {
            name(&p.kind, format!("lands/{key}/caves/{net}.objects.jsonl"));
        }
    }
    named
        .into_iter()
        .filter(|(kind, _)| ground.object_key(kind).is_none())
        .map(|(kind, (count, first))| format!("{first}: {kind} names no object here ({count} placed)"))
        .collect()
}

/// What's wrong with who Land `key`'s objects are there for: `present` settings that say nothing, or
/// name flags there aren't.
fn unknown_flags(
    source: &wanderdelve_world::source::Source,
    slug: &str,
    key: &str,
    land: &wanderdelve_source::land::Land,
) -> Vec<String> {
    let caves = land.caves.nets().flat_map(|net| {
        let placed = land.caves.get(net).map(|c| c.objects.as_slice());
        let file = format!("lands/{key}/caves/{net}.objects.jsonl");
        placed.unwrap_or_default().iter().map(move |p| (file.clone(), p))
    });
    let placed = land
        .placements
        .all()
        .map(|p| (format!("lands/{key}/placements"), p));
    placed
        .chain(caves)
        .flat_map(|(file, p)| {
            present_problems(source, slug, p)
                .into_iter()
                .map(move |problem| format!("{file}, {} at {:?}: {problem}", p.kind, p.at))
        })
        .collect()
}

/// What's wrong with who placement `p` of package `slug` is there for.
fn present_problems(
    source: &wanderdelve_world::source::Source,
    slug: &str,
    p: &wanderdelve_source::Placement,
) -> Vec<String> {
    let said = p
        .settings
        .as_ref()
        .and_then(wanderdelve_source::placements::Present::of);
    match said {
        None => Vec::new(),
        Some(Err(problem)) => vec![problem],
        Some(Ok(present)) => present
            .flags()
            .filter(|f| source.record("flags", &source.as_seen(slug, f)).is_none())
            .map(|f| format!("its present names flag {f}, which isn't there"))
            .collect(),
    }
}

/// The biomes Land `key` of package `slug` lists in its biomes.json that none of the set's
/// biomes `all` is, or why the list can't be read.
fn unknown_biomes(set: &PackageSet, all: &[BiomeAsset], slug: &str, key: &str) -> Vec<String> {
    let Some(member) = set.get(slug) else {
        return Vec::new();
    };
    let file = format!("lands/{key}/biomes.json");
    match wanderdelve_ground::biome_assets::land_biomes_among(&member.folder, slug, key, all) {
        Ok((_, missing)) => missing
            .into_iter()
            .map(|name| format!("{file}: {name} names no biome here"))
            .collect(),
        Err(e) => vec![format!("{file}: {e}")],
    }
}

/// What a World lacks for anyone to play it: a Land, its own or a package's it needs, and a class.
fn playable(world: &wanderdelve_world::World) -> Vec<String> {
    let mut out = Vec::new();
    if world.continents.is_empty() {
        out.push("the World has no Land: it needs one of its own or from a package it needs".to_string());
    }
    if world.classes.is_empty() {
        out.push("the World has no class for its characters to take".to_string());
    }
    out
}

/// The records of a package that isn't a World that change another package's (`$overrides`):
/// only a World's records change what it's played among.
fn changes(package: &Package) -> Vec<String> {
    let mut out = Vec::new();
    for kind in package.records.kinds() {
        for (id, record) in package.records.of(kind) {
            if let Some(target) = record.get(wanderdelve_world::source::OVERRIDES) {
                out.push(format!(
                    "records/{kind}/{id}.json changes {target}, but only a World's records can change another package's"
                ));
            }
        }
    }
    out
}

/// What of the package's own colorations for bodies (its `colorations` records, by body) can't
/// be added to the bodies among `set`: a body no package has, or a coloration or pattern named as
/// one the body has, or naming a pattern it hasn't. A body drawn from a model's preset is checked
/// only against its own file, the preset's looks being the model's.
fn unfit_colorations(package: &Package, set: &PackageSet) -> Vec<String> {
    use wanderdelve_models::bodies::BodyDef;
    let slug = &package.manifest.slug;
    let Some(member) = set.get(slug) else {
        return Vec::new();
    };
    let records =
        match wanderdelve_source::records::Records::read_kind(&member.folder, "records", "colorations") {
            Ok(records) => records,
            Err(e) => return vec![format!("records/colorations: {e}")],
        };
    if records.is_empty() {
        return Vec::new();
    }
    let mut bodies = std::collections::HashMap::new();
    for m in set.members() {
        let Ok(assets) = set.assets(m.slug(), &["bodies"]) else {
            continue;
        };
        for (name, asset) in assets.of("bodies") {
            if let Some(body) = std::str::from_utf8(&asset.bytes)
                .ok()
                .and_then(|t| BodyDef::parse(t).ok())
            {
                bodies.insert(name.to_string(), body);
            }
        }
    }
    let mut out = Vec::new();
    for (name, record) in records {
        let at = format!("records/colorations/{name}.json");
        let Some(body) = bodies.get(name.strip_prefix("core:").unwrap_or(&name)) else {
            out.push(format!("{at}: no package it's played among has the body {name}"));
            continue;
        };
        let mut body = body.clone();
        let preset = body.preset.is_some();
        for why in body.add_colorations(&record) {
            if !(preset && why.contains("has no pattern")) {
                out.push(format!("{at}: {why}"));
            }
        }
    }
    out
}

/// What each of the package's bodies names that the models among `set` don't offer: a model, a
/// preset, or an option of its look. Of each model id, the last package's is the one read.
fn unoffered(package: &Package, set: &PackageSet) -> Vec<String> {
    use wanderdelve_models::bodies::BodyDef;
    use wanderdelve_models::offers::{PERSON_MODELS, people_of, person_model, unoffered_by};
    let slug = &package.manifest.slug;
    let bodies = match set.assets(slug, &["bodies"]) {
        Ok(assets) => assets,
        Err(e) => return vec![format!("bodies: {e}")],
    };
    let mut out = Vec::new();
    let mut files = Vec::new();
    for (name, asset) in bodies.of("bodies") {
        match std::str::from_utf8(&asset.bytes)
            .map_err(|e| e.to_string())
            .and_then(|t| BodyDef::parse(t).map_err(|e| e.to_string()))
        {
            Ok(body) => files.push((name.to_string(), body)),
            Err(e) => out.push(format!("bodies/{name}: {e}")),
        }
    }
    // Only the models a body may be drawn from are read.
    let mut wanted: std::collections::BTreeSet<String> =
        PERSON_MODELS.iter().map(|(_, id)| id.to_string()).collect();
    for (name, body) in &files {
        wanted.insert(body.model_of(name).to_string());
        for (t, _) in PERSON_MODELS {
            wanted.extend(person_model(people_of(body), t));
        }
    }
    let mut models = std::collections::HashMap::new();
    for member in set.members() {
        let Ok(assets) = set.assets(member.slug(), &["models"]) else {
            continue;
        };
        for (id, asset) in assets.of("models") {
            if !wanted.contains(id) {
                continue;
            }
            match wanderdelve_models::gltf::read(&asset.bytes) {
                Ok(model) => {
                    models.insert(id.to_string(), model);
                }
                Err(e) => out.push(format!("{}'s models/{id}: {e}", member.slug())),
            }
        }
    }
    let model = |id: &str| models.get(id);
    for (name, body) in &files {
        for missing in unoffered_by(name, body, &model) {
            out.push(format!("bodies/{name}: {missing}"));
        }
    }
    out
}

/// What the package's records and placements name from a package of `set` it doesn't depend on
/// itself, such as one only its System needs, each saying where: a package names only its own
/// things and those of the packages it needs. A package that isn't there at all is reported as
/// what's named not being there.
fn undeclared(package: &Package, set: &PackageSet) -> Vec<String> {
    let slug = &package.manifest.slug;
    let known = |other: &str| {
        other == slug
            || set.get(other).is_none()
            || package.manifest.dependencies.iter().any(|d| d.slug == other)
    };
    let mut out = Vec::new();
    each_record(package, |file, _, kind, record| {
        let named = std::cell::RefCell::new(Vec::new());
        let mut record = record.clone();
        wanderdelve_world::references::rename(kind, &mut record, &|_, name| {
            named.borrow_mut().push(name.to_string());
            None
        });
        for name in named.into_inner() {
            if let Some(other) = wanderdelve_source::names::package_of(&name)
                && !known(other)
            {
                let problem = format!("{file} names {name}, from {other}, which {slug} doesn't depend on");
                if !out.contains(&problem) {
                    out.push(problem);
                }
            }
        }
    });
    let lands = package.lands.iter().map(|(key, l)| ("lands", key, &l.placements));
    for (of, key, placements) in lands {
        let mut first: std::collections::BTreeMap<&str, usize> = Default::default();
        for p in placements.all() {
            if let Some(other) = wanderdelve_source::names::package_of(&p.kind)
                && !known(other)
            {
                *first.entry(other).or_default() += 1;
            }
        }
        for (other, count) in first {
            out.push(format!(
                "{of}/{key}/placements: {count} name objects from {other}, which {slug} doesn't depend on"
            ));
        }
    }
    out
}

/// The icons the package's records name that no package of `set` has, each saying which record and
/// which of its abilities or statuses, or why the icons can't be listed.
fn unknown_icons(package: &Package, set: &PackageSet) -> Vec<String> {
    use wanderdelve_source::icons::Icons;
    let icons = match Icons::of(set, &package.manifest.slug) {
        Ok(icons) => icons,
        Err(e) => return vec![format!("icons: {e}")],
    };
    let mut out = Vec::new();
    each_record(package, |file, _, kind, record| {
        out.extend(
            icons
                .missing(kind, record)
                .into_iter()
                .map(|p| format!("{file}: {p}")),
        );
    });
    out
}

/// Which of what a package's records name the compactor checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Checks {
    /// A World's: everything.
    Whole,
    /// Any other package's, read as a World alone: all but what a World picks, its classes,
    /// origins and professions.
    Alone,
}

/// What the package's records name that the World hasn't got, each saying which record and field,
/// as far as `checks` goes.
fn references(world: &wanderdelve_world::World, package: &Package, checks: Checks) -> Vec<String> {
    use wanderdelve_world::references::missing;
    let mut out = Vec::new();
    each_record(package, |file, land, kind, record| {
        let objects: std::collections::HashSet<&str> = land
            .and_then(|key| package.lands.get(key))
            .map(|l| l.placements.all().filter_map(|p| p.id.as_deref()).collect())
            .unwrap_or_default();
        let has = |kind: &str, id: &str| match kind {
            "placed-object" => match id.split_once('/') {
                None => Some(objects.contains(id)),
                Some((other, id)) => package
                    .lands
                    .get(other)
                    .map(|l| l.placements.all().any(|p| p.id.as_deref() == Some(id))),
            },
            "class" | "origin" | "profession" if checks != Checks::Whole => None,
            _ => world.has(kind, id, land),
        };
        for problem in missing(kind, record, &has) {
            out.push(format!("{file}: {problem}"));
        }
    });
    out
}

/// Runs `each` on every record of the package, its own then each Land's, with
/// its file, the Land it's in, its kind and the record.
fn each_record(package: &Package, mut each: impl FnMut(&str, Option<&str>, &str, &serde_json::Value)) {
    let lands = package
        .lands
        .iter()
        .map(|(key, land)| (format!("lands/{key}/records"), Some(key.as_str()), &land.records));
    let own = std::iter::once(("records".to_string(), None, &package.records));
    for (dir, land, records) in own.chain(lands) {
        for kind in records.kinds() {
            for (id, record) in records.of(kind) {
                let record = serde_json::Value::Object(record.clone());
                each(&format!("{dir}/{kind}/{id}.json"), land, kind, &record);
            }
        }
    }
}

/// The package at `source`, of manifest `manifest`, with the installed releases in `packages` it
/// needs, and those they need in turn (`Packages::for_needs`).
fn set_with(
    source: &Path,
    packages: &Path,
    manifest: &wanderdelve_source::Manifest,
) -> Result<PackageSet, String> {
    let mut paths: Vec<PathBuf> = wanderdelve_game::installed::Packages::new(packages)
        .for_needs(&manifest.dependencies)
        .into_iter()
        .filter(|p| p.manifest.slug != manifest.slug)
        .map(|p| p.path)
        .collect();
    paths.push(source.to_path_buf());
    PackageSet::open(&paths).map_err(|e| e.to_string())
}

/// The dependencies of `manifest` whose version and hash name different releases among those in
/// `packages`: no release could ever meet one.
fn mispinned(manifest: &wanderdelve_source::Manifest, packages: &Path) -> Vec<String> {
    let installed = wanderdelve_game::installed::Packages::new(packages).list();
    let mut out = Vec::new();
    for need in &manifest.dependencies {
        let (Some(version), Some(hash)) = (need.version, &need.hash) else {
            continue;
        };
        let hashed = installed
            .iter()
            .filter(|p| p.manifest.slug == need.slug)
            .find(|p| wanderdelve_source::release::hash_of(&p.path).is_ok_and(|h| h == *hash));
        if let Some(found) = hashed
            && found.manifest.version != version
        {
            let (slug, short) = (&need.slug, &hash[..8.min(hash.len())]);
            out.push(format!(
                "package.json: it needs {slug} {version} by the hash of {slug} {} ({short})",
                found.manifest.version
            ));
        }
    }
    out
}

/// Runs `then` on this thread, giving back its problems with the warnings logged meanwhile
/// before them, each once and in order.
fn gathered(then: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let warnings = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Warnings(warnings.clone()));
    let mut problems = Vec::new();
    tracing::subscriber::with_default(subscriber, || then(&mut problems));
    let mut out: Vec<String> = warnings.lock().expect("no one panics holding it").clone();
    out.extend(problems);
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// A layer that keeps each warning's message, and worse.
struct Warnings(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if *event.metadata().level() > tracing::Level::WARN {
            return;
        }
        let mut message = Message(String::new());
        event.record(&mut message);
        let text = message.0;
        let text = text.strip_prefix("worlds: ").unwrap_or(&text).to_string();
        self.0.lock().expect("no one panics holding it").push(text);
    }
}

struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        }
    }
}
