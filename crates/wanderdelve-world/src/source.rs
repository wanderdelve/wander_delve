//! Where a world's content comes from: a World package (`.agents/package-source.md`), answering
//! in records, a JSON object each with an id: the world's settings, the game's records of a kind, a
//! Land's records of a kind, and its assets' bytes.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Map, Value};
use wanderdelve_source::PackageSet;
use wanderdelve_source::dungeon::{DUNGEONS, Dungeon};
use wanderdelve_source::files::Folder;
use wanderdelve_source::land::Land;
use wanderdelve_source::records::Texts;

/// The metadata field by which a record of the World's changes another package's:
/// `"$overrides": "stock-gameplay:wolf"`.
pub const OVERRIDES: &str = "$overrides";

/// Fields `over` laid over `fields`, a null taking one away.
pub(crate) fn laid_over(mut fields: Map<String, Value>, over: &Map<String, Value>) -> Map<String, Value> {
    for (key, value) in over {
        if value.is_null() {
            fields.remove(key);
        } else {
            fields.insert(key.clone(), value.clone());
        }
    }
    fields
}

/// A Land the World is played on: one of its own, or one a package it needs holds.
pub struct LandOf {
    /// Its continent's key in the World: the Land's key where it's the World's own, else
    /// `<slug>:<key>`.
    pub continent: String,
    /// The package that holds it, and the Land's key there.
    pub slug: String,
    pub key: String,
    pub folder: Folder,
    /// Its settings, `land.json`.
    pub settings: Map<String, Value>,
    pub records: Arc<Texts>,
}

impl LandOf {
    /// Whether it's instanced, played only in copies made per party: its `land.json` has an
    /// `instanced` object, holding its dungeon settings.
    pub fn instanced(&self) -> bool {
        is_instanced(&self.settings)
    }
}

/// Whether a Land with settings `settings`, its `land.json`, is instanced.
pub fn is_instanced(settings: &Map<String, Value>) -> bool {
    settings.get(INSTANCED).is_some_and(Value::is_object)
}

/// The field of `land.json` that makes a Land instanced, holding its dungeon settings.
pub const INSTANCED: &str = "instanced";

/// A dungeon the World has: one of its own, or one a package it needs holds.
pub struct DungeonOf {
    /// Its id as the World names it: its own by the dungeon's id, else `<slug>:<id>`.
    pub id: String,
    /// The package that holds it, and the dungeon's id there.
    pub slug: String,
    pub key: String,
    pub folder: Folder,
    /// Its settings, `dungeon.json`.
    pub settings: Map<String, Value>,
    pub records: Arc<Texts>,
}

/// A World package's content, its records kept as their text (a release's shared with its records
/// file) and parsed as each is asked for, since the game reads them once into its own types; its
/// ground left for the ground to read.
pub struct Source {
    pub set: Arc<PackageSet>,
    pub slug: String,
    pub folder: Folder,
    /// Its name and settings, `records/world/settings.json`.
    pub settings: Map<String, Value>,
    pub records: Arc<Texts>,
    /// The Lands it's played on: its own and those of the packages it needs, in order of
    /// continent.
    pub lands: Vec<LandOf>,
    /// Its dungeons, its own and those of the packages it needs, in order of id.
    pub dungeons: Vec<DungeonOf>,
    /// The records of the packages the World needs, and those they need, by slug, in order of slug.
    pub others: Vec<(String, Arc<Texts>)>,
    /// Whether its professions keep only the recipes it has the makings of though it has no World
    /// record, as a World's do (`alone`).
    pub(crate) alone: bool,
}

impl Source {
    /// World package `slug` of set `set`, its records read.
    pub fn package(set: Arc<PackageSet>, slug: &str) -> Result<Source, wanderdelve_source::Error> {
        let member = set.get(slug).ok_or_else(|| {
            wanderdelve_source::Error::Invalid(slug.to_string(), "isn't one of the packages".into())
        })?;
        let folder = member.folder.clone();
        let records = Texts::read(&folder, "records")?;
        let settings = records.get("world", "settings").unwrap_or_default();
        let mut lands = Vec::new();
        let mut dungeons = Vec::new();
        let mut others = Vec::new();
        for (m_slug, m_folder) in std::iter::once((slug, &folder))
            .chain(set.needed_by(slug).into_iter().map(|m| (m.slug(), &m.folder)))
        {
            for key in m_folder.folders("lands")? {
                lands.push(LandOf {
                    continent: if m_slug == slug {
                        key.clone()
                    } else {
                        format!("{m_slug}:{key}")
                    },
                    slug: m_slug.to_string(),
                    settings: Land::settings(m_folder, &key)?,
                    records: Texts::read(m_folder, &format!("lands/{key}/records"))?,
                    folder: m_folder.clone(),
                    key,
                });
            }
            for key in m_folder.folders(DUNGEONS)? {
                dungeons.push(DungeonOf {
                    id: match m_slug == slug {
                        true => key.clone(),
                        false => format!("{m_slug}:{key}"),
                    },
                    slug: m_slug.to_string(),
                    settings: Dungeon::settings(m_folder, &key)?,
                    records: Texts::read(m_folder, &format!("{DUNGEONS}/{key}/records"))?,
                    folder: m_folder.clone(),
                    key,
                });
            }
            if m_slug != slug {
                others.push((m_slug.to_string(), Texts::read(m_folder, "records")?));
            }
        }
        lands.sort_by(|a, b| a.continent.cmp(&b.continent));
        dungeons.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Source {
            set: set.clone(),
            slug: slug.to_string(),
            folder,
            settings,
            records,
            lands,
            dungeons,
            others,
            alone: false,
        })
    }

    /// It with the World's own Land `key`'s records as `records` has them, such as an editor's
    /// before they're saved.
    pub fn with_land(mut self, key: &str, records: Texts) -> Source {
        let own = self
            .lands
            .iter_mut()
            .find(|l| l.slug == self.slug && l.key == key);
        if let Some(land) = own {
            land.records = Arc::new(records);
        }
        self
    }

    /// It with the World's own dungeon `id`'s records as `records` has them, as `with_land` does.
    pub fn with_dungeon(mut self, id: &str, records: Texts) -> Source {
        let own = self
            .dungeons
            .iter_mut()
            .find(|d| d.slug == self.slug && d.key == id);
        if let Some(dungeon) = own {
            dungeon.records = Arc::new(records);
        }
        self
    }

    /// It judged as a World though it has no World record, such as a package of Lands: its
    /// professions keep only the recipes its own Lands and packages have the makings of.
    pub fn alone(mut self) -> Source {
        self.alone = true;
        self
    }

    /// A hash of every file of the World's package, by its path in it, for a server to say what
    /// it runs.
    pub fn hash(&self) -> Result<String, wanderdelve_source::Error> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        for path in self.folder.walk("")? {
            let bytes = self.folder.read(&path)?.unwrap_or_default();
            h.update(path.as_bytes());
            h.update([0]);
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(&bytes);
        }
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// The World's settings, its continents the Lands that aren't instanced, each with its
    /// continent's key.
    pub fn settings(&self) -> Value {
        let mut out = self.settings.clone();
        out.entry("version").or_insert(Value::from(2));
        let continents = self
            .lands
            .iter()
            .filter(|land| !land.instanced())
            .map(|land| {
                let mut c = Map::new();
                c.insert("key".into(), Value::from(land.continent.as_str()));
                c.extend(land.settings.clone());
                if land.slug != self.slug
                    && let Some(Value::String(score)) = c.get_mut("score")
                    && score != "none"
                {
                    *score = self.as_seen(&land.slug, score);
                }
                Value::Object(c)
            })
            .collect();
        out.insert("continents".into(), Value::Array(continents));
        Value::Object(out)
    }

    /// The game's records of kind `kind`, each with its id, in order of id. What doesn't read is
    /// left out, with a warning.
    pub fn records(&self, kind: &str) -> Vec<(String, Value)> {
        self.records
            .of(kind)
            .map(|(id, r)| (id.to_string(), Value::Object(r)))
            .collect()
    }

    /// The other packages' records of kind `kind`, each with its package's slug and its id, by
    /// package in order of slug, then in order of id. The sounds they play are named as the World
    /// names them (sounds_seen); the rest of what they name, as their package does.
    pub fn others_records(&self, kind: &str) -> Vec<(&str, String, Value)> {
        self.others
            .iter()
            .flat_map(|(slug, texts)| {
                texts.of(kind).map(move |(id, r)| {
                    let mut v = Value::Object(r);
                    self.sounds_seen(slug, &mut v);
                    (slug.as_str(), id.to_string(), v)
                })
            })
            .collect()
    }

    /// Package `slug`'s record `id` of kind `kind`, as `others_records` gives it; none where the
    /// World isn't played among that package or it hasn't the record.
    pub fn other_record(&self, slug: &str, kind: &str, id: &str) -> Option<Value> {
        let (_, texts) = self.others.iter().find(|(s, _)| s == slug)?;
        let mut v = Value::Object(texts.get(kind, id)?);
        self.sounds_seen(slug, &mut v);
        Some(v)
    }

    /// The ids of the other packages' records of kind `kind`, each with its package's slug, in
    /// `others_records`' order, without reading the records.
    pub fn others_ids(&self, kind: &str) -> Vec<(&str, &str)> {
        self.others
            .iter()
            .flat_map(|(slug, texts)| texts.ids(kind).map(move |id| (slug.as_str(), id)))
            .collect()
    }

    /// Names each sound that `v`, from package `from`, plays in a `sounds` list as the World names
    /// it (as_seen): a bare name is `from`'s own sound, so it becomes `<from>:<name>`.
    pub(crate) fn sounds_seen(&self, from: &str, v: &mut Value) {
        match v {
            Value::Object(map) => {
                for (key, field) in map.iter_mut() {
                    if key == "sounds"
                        && let Value::Array(sounds) = field
                    {
                        for sound in sounds {
                            if let Some(Value::String(name)) = sound.get_mut("sound") {
                                *name = self.as_seen(from, name);
                            }
                        }
                    }
                    self.sounds_seen(from, field);
                }
            }
            Value::Array(list) => list.iter_mut().for_each(|v| self.sounds_seen(from, v)),
            _ => {}
        }
    }

    /// The World's own records of kind `kind`, each with its id, that aren't changes to another
    /// package's, in order of id.
    pub fn own_records(&self, kind: &str) -> Vec<(String, Value)> {
        self.records(kind)
            .into_iter()
            .filter(|(_, v)| v.get(OVERRIDES).is_none())
            .collect()
    }

    /// The World's changes to other packages' records of kind `kind`, by the id each changes as
    /// the World names it, its fields less `$overrides`. One naming no package's record, or the
    /// World's own, is left out, with a warning.
    pub fn overrides(&self, kind: &str) -> BTreeMap<String, Map<String, Value>> {
        let mut out = BTreeMap::new();
        for (id, v) in self.records(kind) {
            let Value::Object(mut fields) = v else { continue };
            let Some(target) = fields.remove(OVERRIDES) else {
                continue;
            };
            match target.as_str().map(|t| self.as_seen(&self.slug, t)) {
                Some(t) if t.contains(':') => {
                    out.insert(t, fields);
                }
                _ => tracing::warn!(
                    "worlds: skipping {kind}/{id}: its {OVERRIDES} has to name another package's {kind}, <package>:<id>"
                ),
            }
        }
        out
    }

    /// The other packages' records of kind `kind`, each with its id as the World names it,
    /// `<slug>:<id>`, in its `id` field too, and with the World's change to it laid over it.
    /// Its fields name what they name as their package does.
    pub fn others_changed(&self, kind: &str) -> Vec<(String, Value)> {
        let mut changes = self.overrides(kind);
        let mut out = Vec::new();
        for (slug, id, v) in self.others_records(kind) {
            let Value::Object(fields) = v else { continue };
            let seen = self.as_seen(slug, &id);
            let mut fields = match changes.remove(&seen) {
                Some(change) => laid_over(fields, &change),
                None => fields,
            };
            fields.insert("id".into(), Value::String(seen.clone()));
            out.push((seen, Value::Object(fields)));
        }
        for key in changes.keys() {
            tracing::warn!("worlds: skipping the change to {key}: there's no such {kind} record");
        }
        out
    }

    /// What id `id`, as package `from` names it, is in the World: a bare id is `from`'s own, so
    /// another package's becomes `<from>:<id>`; `<slug>:<id>` stays, but the World's own slug comes
    /// off, so the World's own things are always bare.
    pub fn as_seen(&self, from: &str, id: &str) -> String {
        match wanderdelve_source::names::package_of(id) {
            Some(slug) if slug == self.slug => wanderdelve_source::names::own_id(id).to_string(),
            Some(_) => id.to_string(),
            None if from == self.slug || id.is_empty() => id.to_string(),
            None => wanderdelve_source::names::qualify(from, id),
        }
    }

    /// Record `id` of kind `kind` as the World names it: its own by a bare id, or another
    /// package's, `<slug>:<id>`, named as the World names things (`seen`).
    pub fn record(&self, kind: &str, id: &str) -> Option<Value> {
        let (slug, own) = wanderdelve_source::names::split(&self.slug, id);
        if slug == self.slug {
            return self.records.get(kind, own).map(Value::Object);
        }
        let (_, texts) = self.others.iter().find(|(s, _)| s == slug)?;
        let mut v = Value::Object(texts.get(kind, own)?);
        self.other_seen(slug, kind, &mut v);
        Some(v)
    }

    /// Package `slug`'s record `v` of kind `kind` as the World sees it: what it names named as the
    /// World names things (`seen`), and its own id `<slug>:<id>`.
    fn other_seen(&self, slug: &str, kind: &str, v: &mut Value) {
        self.seen(slug, kind, v);
        if let Some(Value::String(field)) = v.get_mut("id") {
            *field = self.as_seen(slug, field);
        }
    }

    /// Names what package `slug`'s record `id` names of its own parts, each `<id>/<name>` as the
    /// record's package has it, as the World names it: `<slug>:<id>/<name>`. A kit's abilities and
    /// a profession's items are such parts.
    pub(crate) fn own_parts_seen(&self, slug: &str, id: &str, v: &mut Value) {
        let own = format!("{id}/");
        match v {
            Value::String(s) if s.starts_with(&own) => *s = self.as_seen(slug, s),
            Value::Array(list) => list.iter_mut().for_each(|v| self.own_parts_seen(slug, id, v)),
            Value::Object(map) => map.values_mut().for_each(|v| self.own_parts_seen(slug, id, v)),
            _ => {}
        }
    }

    /// The records of kind `kind` of every package the World is played among: its own, by their
    /// ids, then the others', each `<slug>:<id>`, in its `id` field too, and named as the World
    /// names things (`seen`). Changes to other packages' records (`$overrides`) aren't among
    /// them.
    pub fn all_records(&self, kind: &str) -> Vec<(String, Value)> {
        let mut out = self.own_records(kind);
        for (slug, id, mut v) in self.others_records(kind) {
            if v.get(OVERRIDES).is_some() {
                continue;
            }
            self.other_seen(slug, kind, &mut v);
            out.push((self.as_seen(slug, &id), v));
        }
        out
    }

    /// The Land of continent `continent`, if the World is played on it.
    pub fn land(&self, continent: &str) -> Option<&LandOf> {
        self.lands.iter().find(|l| l.continent == continent)
    }

    /// Land `land`'s records of kind `kind`, each with its id, in order of id.
    /// Another package's Land's records name what they name as that package does: they come named
    /// as the World names them (`seen`), and a quest's id is `<slug>:<id>`.
    pub fn land_records(&self, land: &str, kind: &str) -> Vec<(String, Value)> {
        self.land(land)
            .map(|land| self.placed_records(&land.slug, &land.records, kind))
            .unwrap_or_default()
    }

    /// The dungeon the World names `id`, if it has it.
    pub fn dungeon(&self, id: &str) -> Option<&DungeonOf> {
        self.dungeons.iter().find(|d| d.id == id)
    }

    /// Dungeon `id`'s records of kind `kind`, as `land_records` gives a Land's.
    pub fn dungeon_records(&self, id: &str, kind: &str) -> Vec<(String, Value)> {
        self.dungeon(id)
            .map(|d| self.placed_records(&d.slug, &d.records, kind))
            .unwrap_or_default()
    }

    /// The records of kind `kind` in `records`, a Land's or dungeon's of package `slug`, named as
    /// the World names things.
    fn placed_records(&self, slug: &str, records: &Texts, kind: &str) -> Vec<(String, Value)> {
        records
            .of(kind)
            .map(|(id, r)| {
                let mut v = Value::Object(r);
                if slug != self.slug {
                    self.seen(slug, kind, &mut v);
                    if kind == "quests"
                        && let Some(Value::String(id)) = v.get_mut("id")
                    {
                        *id = self.as_seen(slug, id);
                    }
                }
                (id.to_string(), v)
            })
            .collect()
    }

    /// Names what record `record`, of kind `kind` and package `from`, names as the World does,
    /// where the schemas mark it (`references::rename`): a bare id is `from`'s, `<from>:<id>`. A
    /// zone and a placed NPC or object on the same Land stay as they are, and so does what a
    /// class or creature names of its own, such as its abilities and statuses. A profession is
    /// named by its name in the World, so it stays too.
    pub fn seen(&self, from: &str, kind: &str, record: &mut Value) {
        crate::references::rename(kind, record, &|refers, id| match refers {
            "zone" | "profession" | "ability" | "status" | "resource" | "unit" | "specialization" => None,
            "asset:scores" if id == "none" => None,
            "placed-npc" | "placed-object" => {
                let (continent, rest) = id.split_once('/')?;
                Some(format!("{}/{rest}", self.as_seen(from, continent)))
            }
            _ => Some(self.as_seen(from, id)),
        });
    }

    /// Land `land`'s records of each kind, as a JSON object of lists the way its files have them
    /// today: `lists` pairs each field with its kind, such as `("spawnAreas", "spawn-areas")`. Each
    /// list is in order of id.
    pub fn land_lists(&self, land: &str, lists: &[(&str, &str)]) -> Value {
        let mut out = Map::new();
        for (field, kind) in lists {
            let list = self
                .land_records(land, kind)
                .into_iter()
                .map(|(_, v)| v)
                .collect();
            out.insert(field.to_string(), Value::Array(list));
        }
        Value::Object(out)
    }

    /// The bytes of a file the world keeps as it is, under its `assets/`, such as `lore/<id>.md`.
    pub fn asset(&self, path: &str) -> Option<Vec<u8>> {
        self.folder.read(&format!("assets/{path}")).ok().flatten()
    }
}

impl Source {
    /// The key object kind `kind` is known by in this world, `<slug>:<id>`, or None for an object
    /// it hasn't: a bare id is its own, `<slug>:<id>` another package's.
    pub fn object_key(&self, kind: &str) -> Option<String> {
        self.object_key_from(&self.slug, kind)
    }

    /// As `object_key`, for kind `kind` as package `from` names it, a bare id being `from`'s own.
    /// A Linkstone's holder is the game's own, and known by its kind.
    pub fn object_key_from(&self, from: &str, kind: &str) -> Option<String> {
        if crate::linkstones::built_in(kind).is_some() {
            return Some(kind.to_string());
        }
        let world = self;
        let has = |slug: &str, id: &str| {
            world.set.get(slug).is_some_and(|m| {
                matches!(
                    wanderdelve_source::assets::meta(&m.folder, "objects", id),
                    Ok(Some(_))
                )
            })
        };
        let found = world
            .set
            .resolve(from, kind)
            .ok()
            .filter(|(slug, id)| has(slug, id));
        found.map(|(slug, id)| format!("{slug}:{id}"))
    }

    /// The world's own score `name`: its `score.json`, and the folder its pieces are in, for
    /// `asset`. It keeps it as the stock music does, asset `<name>` of kind `scores` naming its
    /// score, its pieces in `assets/scores/<name>/`.
    pub fn score(&self, name: &str) -> Option<(Vec<u8>, String)> {
        self.music("scores", name)
    }

    /// The world's own boss track `name`: its `boss.json`, and the folder its parts are in, kept
    /// as a score is, as asset `<name>` of kind `bosses`.
    pub fn boss_track(&self, name: &str) -> Option<(Vec<u8>, String)> {
        self.music("bosses", name)
    }

    fn music(&self, kind: &str, name: &str) -> Option<(Vec<u8>, String)> {
        let meta = wanderdelve_source::assets::meta(&self.folder, kind, name).ok()??;
        let file = meta.get("file")?.as_str()?;
        Some((self.asset(&format!("{kind}/{file}"))?, format!("{kind}/{name}")))
    }
}
