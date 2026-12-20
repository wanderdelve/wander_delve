//! Texts and finds (game/readables.go, secrets.go and chat.go's discovery): placed objects with
//! text to read, the Library of what each character has read, secrets each character finds once,
//! and the locations each discovers by walking into them. The server keeps what each has read,
//! found and discovered, with the zone it was in; what each says comes from the world, never from
//! what's kept.

use std::collections::BTreeMap;

use wanderdelve_combat::quests::look_or;
use wanderdelve_ground::lootables::{Readable, Secret};
use wanderdelve_protocol::messages::{
    DiscoveredFromServer, FoundEntry, FoundItem, FoundSecretsFromServer, FoundZone, LibraryEntry,
    LibraryFromServer, LibrarySet, ReadTextFromServer, ReadableSpot, ReadablesFromServer,
    SecretFoundFromServer, SecretSpot, SecretsFromServer, ServerMessage,
};
use wanderdelve_protocol::rails::{FoundSecret, ReadText};

use super::Game;
use super::layer::Layer;

/// A readable placed object's key in useObject: read:<object id>.
pub const READABLE_PREFIX: &str = "read:";
/// How near a readable's edge you read it, in feet.
pub const READ_REACH_FT: f64 = 15.0;

/// The readable placed objects and secrets on each continent, and the placed objects players
/// asked lootables to show the text of.
#[derive(Default)]
pub struct Texts {
    pub readables: BTreeMap<String, Vec<Readable>>,
    pub secrets: BTreeMap<String, Vec<Secret>>,
    pub reading: Vec<(i64, String)>,
}

impl Texts {
    pub fn readable(&self, continent: &str, id: &str) -> Option<&Readable> {
        self.readables.get(continent)?.iter().find(|r| r.id == id)
    }

    pub fn secret(&self, continent: &str, id: &str) -> Option<&Secret> {
        self.secrets.get(continent)?.iter().find(|s| s.id == id)
    }
}

/// The key a placed object's reading or finding is kept by, the same in every copy of a dungeon.
pub fn object_key(continent: &str, object: &str) -> String {
    format!(
        "object:{}:{object}",
        wanderdelve_world::dungeons::place_of(continent)
    )
}

impl Layer {
    /// Keeps that a player has read a readable, filed under the zone it's in, the first time.
    pub(super) fn note_read_text(&mut self, id: i64, readable: &str) -> bool {
        let Some(mut p) = self.player_mut(id) else {
            return false;
        };
        if p.read.contains_key(readable) {
            return false;
        }
        let zone = p.zone.clone();
        p.read.insert(readable.into(), zone.clone());
        drop(p);
        if let Some(saver) = &self.saver {
            saver.save_read(
                id,
                ReadText {
                    readable: readable.into(),
                    zone,
                },
            );
        }
        true
    }

    /// Keeps that a player has found a secret on a continent, and tells it, the first time.
    pub(super) fn find_secret(&mut self, id: i64, continent: &str, object: &str) {
        let key = object_key(continent, object);
        let Some(mut p) = self.player_mut(id) else { return };
        if p.found.contains_key(&key) {
            return;
        }
        let zone = p.zone.clone();
        p.found.insert(key.clone(), zone.clone());
        drop(p);
        if let Some(saver) = &self.saver {
            saver.save_found(id, FoundSecret { secret: key, zone });
        }
        let m = ServerMessage::SecretFound(SecretFoundFromServer { id: object.into() });
        wanderdelve_combat::CombatState::send(self, id, &m);
    }
}

impl Game {
    /// Reads the readable placed objects and secrets on each continent.
    pub(super) fn read_texts(&mut self) {
        let mut texts = Texts::default();
        for (key, g) in self.grounds().iter() {
            let lootables = wanderdelve_ground::lootables::read_lootables(&self.world, g);
            let (readables, secrets) = wanderdelve_ground::lootables::read_texts(&self.world, g, &lootables);
            if !readables.is_empty() {
                texts.readables.insert(key.clone(), readables);
            }
            if !secrets.is_empty() {
                texts.secrets.insert(key.clone(), secrets);
            }
        }
        self.combat.state.texts = texts;
    }

    /// Tells a player entering where the readable placed objects and secrets on its continent
    /// are, in a world that has any, which of the secrets it's found, and the locations it's
    /// discovered.
    pub(super) fn greet_texts(&mut self, id: i64) {
        let Some((continent, found, discovered)) = self
            .player(id)
            .map(|p| (p.continent.clone(), p.found.clone(), p.discovered.clone()))
        else {
            return;
        };
        let texts = &self.combat.state.texts;
        let readables = (!texts.readables.is_empty()).then(|| {
            let spots = texts.readables.get(&continent).into_iter().flatten();
            ReadablesFromServer {
                readables: spots
                    .map(|r| ReadableSpot {
                        key: format!("{READABLE_PREFIX}{}", r.id),
                        at: [r.x, r.z],
                    })
                    .collect(),
            }
        });
        let secrets = (!texts.secrets.is_empty()).then(|| {
            let spots = texts.secrets.get(&continent).into_iter().flatten();
            SecretsFromServer {
                secrets: spots
                    .map(|s| SecretSpot {
                        id: s.id.clone(),
                        at: [s.x, s.z],
                        y: s.y,
                        found: found.contains_key(&object_key(&continent, &s.id)),
                    })
                    .collect(),
            }
        });
        if let Some(m) = readables {
            self.send(id, &ServerMessage::Readables(m));
        }
        if let Some(m) = secrets {
            self.send(id, &ServerMessage::Secrets(m));
        }
        if !discovered.is_empty() {
            let m = DiscoveredFromServer {
                locations: discovered.into_iter().collect(),
                ..DiscoveredFromServer::default()
            };
            self.send(id, &ServerMessage::Discovered(m));
        }
    }

    /// Reads the placed objects lootables asked to show the text of.
    pub(super) fn read_asked_texts(&mut self) {
        for (id, object) in std::mem::take(&mut self.combat.state.texts.reading) {
            self.read_object(id, &format!("{READABLE_PREFIX}{object}"));
        }
    }

    /// Shows a player a placed object's text (readText), within reach of its edge, and keeps that
    /// it's read it, finding it when it's a secret with only text. One that gives a quest the
    /// player can take now offers it, as a talk with the object.
    pub(super) fn read_object(&mut self, id: i64, key: &str) {
        let Some((continent, at)) = self.player(id).map(|p| (p.continent.clone(), p.at)) else {
            return;
        };
        let object = key.strip_prefix(READABLE_PREFIX).unwrap_or(key);
        let found = self.combat.state.texts.readable(&continent, object).cloned();
        let there = |r: &Readable| self.combat.object_there(id, &r.id, [r.x, r.z]);
        let Some(r) = found.filter(there) else {
            return self.answer(id, "error", "You can't read that.");
        };
        if (r.x - at[0]).hypot(r.z - at[2]) > READ_REACH_FT + r.edge {
            return self.answer(id, "error", "You're too far away to read that.");
        }
        let readable = object_key(&continent, &r.id);
        self.combat.state.note_read_text(id, &readable);
        let lootable = self.world_lootable(&continent, &r.id);
        if r.secret && !lootable {
            self.combat.state.find_secret(id, &continent, &r.id);
        }
        let mut m = ReadTextFromServer {
            readable,
            name: r.label.clone(),
            kind: r.r#type.clone(),
            text: r.text.clone(),
            look: look_or(&r.look),
            ..ReadTextFromServer::default()
        };
        if let Some((quest, object)) = self.combat.object_offer(id, &continent, &r.id) {
            (m.quest, m.object) = (quest, object);
        }
        self.send(id, &ServerMessage::ReadText(m));
    }

    /// Whether a placed object on a continent has loot.
    fn world_lootable(&self, continent: &str, id: &str) -> bool {
        self.combat.lootable_named(continent, id).is_some()
    }

    /// The name of the zone with an id on any continent, or empty.
    fn zone_title(&self, id: &str) -> String {
        self.world
            .zones
            .values()
            .flatten()
            .find(|z| z.id == id)
            .map(|z| z.name.clone())
            .unwrap_or_default()
    }

    /// A readable a player has read, as its Library shows it, or None when it's gone from the
    /// world or isn't kept in the Library.
    fn library_entry(&self, readable: &str, zone: &str) -> Option<LibraryEntry> {
        if let Some(item) = readable.strip_prefix("item:") {
            let it = self.world.items.items.get(item)?;
            if it.text.is_empty() || it.in_library == Some(false) {
                return None;
            }
            return Some(LibraryEntry {
                readable: readable.into(),
                zone: self.zone_title(zone),
                name: it.name.clone(),
                text: it.text.clone(),
                look: look_or(&it.look),
                set: it.set.clone(),
                ..LibraryEntry::default()
            });
        }
        let rest = readable.strip_prefix("object:")?;
        let (continent, id) = rest.rsplit_once(':')?;
        let r = self.combat.state.texts.readable(continent, id)?;
        if !r.in_library {
            return None;
        }
        let here = self
            .world
            .zones
            .get(continent)
            .and_then(|z| wanderdelve_world::zones::zone_at(z, r.x, r.z))
            .map(|z| z.name.clone());
        Some(LibraryEntry {
            readable: readable.into(),
            zone: here.unwrap_or_else(|| self.zone_title(zone)),
            name: r.label.clone(),
            kind: r.r#type.clone(),
            text: r.text.clone(),
            look: look_or(&r.look),
            set: r.set.clone(),
        })
    }

    /// Sends a player its Library (library): what it's read that's kept in it, by zone and then
    /// key, and for each set it's read some of, how much of the set that is.
    pub(super) fn send_library(&mut self, id: i64) {
        let read = self.player(id).map(|p| p.read.clone()).unwrap_or_default();
        let mut entries: Vec<LibraryEntry> = read
            .iter()
            .filter_map(|(readable, zone)| self.library_entry(readable, zone))
            .collect();
        entries.sort_by(|a, b| a.zone.cmp(&b.zone).then(a.readable.cmp(&b.readable)));
        let mut have: BTreeMap<String, i64> = BTreeMap::new();
        for e in entries.iter().filter(|e| !e.set.is_empty()) {
            *have.entry(e.set.clone()).or_default() += 1;
        }
        let mut of: BTreeMap<String, i64> = BTreeMap::new();
        for it in self.world.items.items.values() {
            if !it.text.is_empty() && it.in_library != Some(false) && !it.set.is_empty() {
                *of.entry(it.set.clone()).or_default() += 1;
            }
        }
        for r in self.combat.state.texts.readables.values().flatten() {
            if r.in_library && !r.set.is_empty() {
                *of.entry(r.set.clone()).or_default() += 1;
            }
        }
        let sets = have
            .into_iter()
            .map(|(name, read)| LibrarySet {
                of: of.get(&name).copied().unwrap_or(0),
                name,
                read,
            })
            .collect();
        let m = LibraryFromServer {
            readables: entries,
            sets,
        };
        self.send(id, &ServerMessage::Library(m));
    }

    /// Sends a player the secrets it's found (foundSecrets), by the zone each stands in as the
    /// world has it now, by name with none last, and then key: each with the items it gave and its
    /// text, and how many of each zone's counted secrets it's found of how many there are.
    pub(super) fn send_found_secrets(&mut self, id: i64) {
        let found = self.player(id).map(|p| p.found.clone()).unwrap_or_default();
        let mut zones: BTreeMap<String, FoundZone> = BTreeMap::new();
        for key in found.keys() {
            let Some((continent, sid)) = key.strip_prefix("object:").and_then(|r| r.rsplit_once(':')) else {
                continue;
            };
            let Some(s) = self.combat.state.texts.secret(continent, sid).cloned() else {
                continue;
            };
            let title = self.zone_title(&s.zone);
            let entry = self.found_entry(key, continent, &s, &title);
            let z = zones.entry(s.zone.clone()).or_insert_with(|| FoundZone {
                zone: title,
                ..FoundZone::default()
            });
            z.secrets.push(entry);
            if s.counted {
                z.found += 1;
            }
        }
        for s in self.combat.state.texts.secrets.values().flatten() {
            if let Some(z) = zones.get_mut(&s.zone).filter(|_| s.counted) {
                z.of += 1;
            }
        }
        let mut out: Vec<FoundZone> = zones.into_values().collect();
        for z in &mut out {
            z.secrets.sort_by(|a, b| a.secret.cmp(&b.secret));
        }
        out.sort_by(|a, b| {
            a.zone
                .is_empty()
                .cmp(&b.zone.is_empty())
                .then(a.zone.cmp(&b.zone))
        });
        self.send(
            id,
            &ServerMessage::FoundSecrets(FoundSecretsFromServer { zones: out }),
        );
    }

    /// A found secret as the world has it now, filed under the zone named `zone`.
    fn found_entry(&self, key: &str, continent: &str, s: &Secret, zone: &str) -> FoundEntry {
        let mut e = FoundEntry {
            secret: key.into(),
            name: s.label.clone(),
            kind: s.r#type.clone(),
            counted: s.counted,
            ..FoundEntry::default()
        };
        if let Some(l) = self.combat.lootable_named(continent, &s.id) {
            for f in &l.items {
                if let Some(it) = self.world.items.items.get(&f.item) {
                    e.items.push(FoundItem {
                        item: it.id.clone(),
                        name: it.name.clone(),
                        quality: it.quality.clone(),
                        count: f.counts().0,
                    });
                }
            }
        }
        if let Some(r) = self.combat.state.texts.readable(continent, &s.id) {
            e.readable = Some(LibraryEntry {
                readable: key.into(),
                zone: zone.into(),
                name: r.label.clone(),
                kind: r.r#type.clone(),
                text: r.text.clone(),
                look: look_or(&r.look),
                set: r.set.clone(),
            });
        }
        e
    }

    /// Notes the location a player's walked into, discovering it the first time: it hears so, and
    /// it's saved. Says whether it discovered one.
    pub(super) fn check_location(&mut self, id: i64, location: &str, name: &str) -> bool {
        let Some(mut p) = self.player_mut(id) else {
            return false;
        };
        if location.is_empty() || !p.discovered.insert(location.into()) {
            return false;
        }
        drop(p);
        let m = DiscoveredFromServer {
            locations: vec![location.into()],
            name: name.into(),
        };
        self.send(id, &ServerMessage::Discovered(m));
        if let Some(saver) = self.saver() {
            saver.save_discovered(id, location.into());
        }
        self.check_achievements(id, false, &["explore"]);
        true
    }
}
