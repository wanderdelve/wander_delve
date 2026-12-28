//! Which atmosphere you're in, as `music_places` finds a score. In a cave it's its network's own, or
//! its cave theme's, or a cave's cool dark. On the surface the most specific place round the camera
//! that names one wins: a location, inside its outline; its region; a zone; the biome under the
//! camera; the Land, an instanced Land by its dungeon's settings; the World. Under a black sky the
//! surface's is the whole light, as a cave's. Each fades to the next over a moment.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;
use wanderdelve_ground::Ground;
use wanderdelve_render::frame::Air;
use wanderdelve_world::areas::in_polygon;
use wanderdelve_world::atmospheres::{Atmosphere, Tint, Whole};
use wanderdelve_world::source::Source;

/// How often play looks where you are, in seconds.
const LOOK_S: f64 = 0.5;
/// How long an atmosphere takes to fade most of the way to the next, in seconds.
const FADE_S: f32 = 1.5;

#[derive(Debug, Clone, Default)]
struct Spot {
    id: String,
    own: Option<Atmosphere>,
    region_own: Option<Atmosphere>,
    region: Vec<[f64; 2]>,
}

/// The atmospheres places name on a Land.
#[derive(Debug, Clone, Default)]
pub struct Places {
    land: String,
    world: Option<Atmosphere>,
    /// The Land's own: an instanced Land's dungeon's, or a continent's from the World's settings.
    own: Option<Atmosphere>,
    zones: HashMap<String, Atmosphere>,
    spots: Vec<Spot>,
    biomes: HashMap<String, Atmosphere>,
    /// Cave networks' own or their themes', by network.
    caves: HashMap<String, Atmosphere>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Named {
    id: String,
    atmosphere: Option<Value>,
    #[serde(rename = "regionAtmosphere")]
    region_atmosphere: Option<Value>,
}

impl Places {
    /// The atmospheres places name on `land`, from the World's settings, the Land's records,
    /// `ground`'s biomes and cave themes, and `own`, an instanced Land's.
    pub fn read(source: &Source, land: &str, ground: &Ground, own: Option<&Atmosphere>) -> Places {
        let settings = source.settings();
        let continent = settings
            .get("continents")
            .and_then(Value::as_array)
            .and_then(|cs| {
                cs.iter()
                    .find(|c| c.get("key").and_then(Value::as_str) == Some(land))
            })
            .and_then(|c| Atmosphere::of(c.get("atmosphere")));
        let named = |kind: &str| -> Vec<Named> {
            source
                .land_records(land, kind)
                .into_iter()
                .filter_map(|(id, mut v)| {
                    v.as_object_mut()?.entry("id").or_insert(Value::String(id));
                    serde_json::from_value(v).ok()
                })
                .collect()
        };
        let (_, locations) = wanderdelve_world::World::zones_in(source, land);
        let spots = named("locations")
            .into_iter()
            .map(|l| Spot {
                region: locations
                    .iter()
                    .find(|o| o.id == l.id)
                    .map(|o| o.region.clone())
                    .unwrap_or_default(),
                own: Atmosphere::of(l.atmosphere.as_ref()),
                region_own: Atmosphere::of(l.region_atmosphere.as_ref()),
                id: l.id,
            })
            .collect();
        let zones = named("zones")
            .into_iter()
            .filter_map(|z| Some((z.id, Atmosphere::of(z.atmosphere.as_ref())?)))
            .collect();
        let caves = source
            .land_records(land, "cave-networks")
            .into_iter()
            .filter_map(|(id, v)| {
                let slug = v.get("slug").and_then(Value::as_str).unwrap_or(&id).to_string();
                let own = Atmosphere::of(v.get("atmosphere")).or_else(|| ground.cave_theme(&slug).atmosphere);
                Some((slug, own?))
            })
            .collect();
        let biomes = ground
            .biomes()
            .biomes
            .iter()
            .filter_map(|b| Some((b.name.clone(), Atmosphere::of(b.definition.get("atmosphere"))?)))
            .collect();
        Places {
            land: land.to_string(),
            world: Atmosphere::of(settings.get("atmosphere")),
            own: own.cloned().or(continent),
            zones,
            spots,
            biomes,
            caves,
        }
    }

    /// The Land they're on.
    pub fn land(&self) -> &str {
        &self.land
    }

    /// The atmosphere in cave network `net`.
    pub fn cave(&self, net: &str) -> Whole {
        self.caves.get(net).map(Atmosphere::whole).unwrap_or_default()
    }

    /// The atmosphere on the surface in `zone` and `location`, as the server says you're in them,
    /// at `at` ([x, z]) over biome `biome`: None where nothing names one.
    pub fn surface(
        &self,
        zone: &str,
        location: &str,
        at: [f64; 2],
        biome: Option<&str>,
    ) -> Option<&Atmosphere> {
        let inside = self
            .spots
            .iter()
            .find(|s| !location.is_empty() && s.id == location);
        let region = self
            .spots
            .iter()
            .find(|s| s.region_own.is_some() && s.region.len() >= 3 && in_polygon(&s.region, at));
        inside
            .and_then(|s| s.own.as_ref())
            .or_else(|| region.and_then(|s| s.region_own.as_ref()))
            .or_else(|| self.zones.get(zone))
            .or_else(|| biome.and_then(|b| self.biomes.get(b)))
            .or(self.own.as_ref())
            .or(self.world.as_ref())
    }
}

/// Where the camera and you are, for the atmosphere.
pub struct Here<'a> {
    pub source: &'a Source,
    pub land: &'a str,
    pub ground: &'a Ground,
    /// An instanced Land's own atmosphere, from its dungeon's settings.
    pub own: Option<&'a Atmosphere>,
    pub zone: &'a str,
    pub location: &'a str,
    /// Where you are, for the cave network you're in.
    pub you: [f64; 3],
    /// The camera's [x, z].
    pub at: [f64; 2],
    /// Whether the sky over you is black.
    pub black: bool,
}

/// The atmosphere play draws in, fading as you go.
#[derive(Debug, Default)]
pub struct Atmospheres {
    places: Option<Places>,
    since_look: f64,
    /// What it's fading to.
    to: Air,
    /// What it's drawn in now.
    now: Air,
}

impl Atmospheres {
    /// Looks where you are now and then, `dt` seconds on, and fades toward it; what to draw in.
    pub fn frame(&mut self, dt: f64, here: Option<Here>) -> Air {
        self.since_look += dt;
        let first = self.places.is_none();
        if let Some(here) = here.filter(|_| first || self.since_look >= LOOK_S) {
            self.since_look = 0.0;
            self.to = self.look(&here);
            if first {
                self.now = self.to;
            }
        }
        let t = 1.0 - (-(dt as f32) * 3.0 / FADE_S).exp();
        self.now = Air {
            cave: self.now.cave.toward(&self.to.cave, t),
            tint: self.now.tint.toward(&self.to.tint, t),
            dark: match (self.now.dark, self.to.dark) {
                (Some(a), Some(b)) => Some(a.toward(&b, t)),
                (_, to) => to,
            },
        };
        self.now
    }

    /// What it's drawn in now.
    pub fn now(&self) -> Air {
        self.now
    }

    fn look(&mut self, here: &Here) -> Air {
        if self.places.as_ref().is_none_or(|p| p.land() != here.land) {
            self.places = Some(Places::read(here.source, here.land, here.ground, here.own));
        }
        let places = self.places.as_ref().expect("just read");
        let [x, y, z] = here.you;
        let net = here.ground.cave_net(x, y, z).ok().flatten();
        // Out of the caves, they stay as the last one was, to fade from as you go back in.
        let cave = net.map(|c| places.cave(&c)).unwrap_or(self.to.cave);
        let biome = here.ground.biome_at(here.at[0], here.at[1]).ok().flatten();
        let surface = places.surface(
            here.zone,
            here.location,
            here.at,
            biome.as_ref().map(|b| b.0.as_str()),
        );
        Air {
            cave,
            tint: surface.map_or(Tint::NONE, Atmosphere::tint),
            dark: here.black.then(|| surface.map(Atmosphere::whole)).flatten(),
        }
    }
}
